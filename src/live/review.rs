//! Operator-only feed probe. Use precisely the same download restrictions,
//! source parser and freshness criteria as a real refresh, without a database.
use super::{Feed, Source, download};
use chrono::{NaiveDate, Utc};
use futures::{StreamExt, stream};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs::File, io::Read, time::Duration};

fn proposed(bytes: &[u8]) -> Result<Vec<Feed>, String> {
    if bytes.is_empty() || bytes.len() > 65536 {
        return Err("Supply a nonempty feed list of at most 64 KiB".into());
    }
    crate::catalogue::combined(bytes).map_err(|_| "List rejected by the operator catalogue")?;
    let feeds: Vec<Feed> = serde_json::from_slice(bytes).map_err(|_| "Invalid feed list")?;
    if feeds.is_empty()
        || feeds
            .iter()
            .any(|f| !matches!(f.kind.as_str(), "primary" | "news"))
    {
        return Err("Expected candidate feeds with kind news or primary".into());
    }
    Ok(feeds)
}

fn metrics(rows: &[Source], today: NaiveDate) -> (usize, Option<NaiveDate>) {
    let mut ids = HashSet::new();
    let mut latest = None;
    for row in rows {
        if let Ok(date) = row.date.parse::<NaiveDate>()
            && (0..=14).contains(&(today - date).num_days())
            && ids.insert(&row.id)
        {
            latest = latest.max(Some(date));
        }
    }
    (ids.len(), latest)
}

pub async fn run(path: &str) -> Result<(), String> {
    let mut bytes = vec![];
    File::open(path)
        .and_then(|file| file.take(65537).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read the proposed feed list")?;
    let feeds = proposed(&bytes)?;
    let today = Utc::now().date_naive();
    let checks = stream::iter(feeds.into_iter().enumerate()).map(|(index, feed)| async move {
        let response = tokio::time::timeout(Duration::from_secs(10), download(&feed, None)).await;
        let (status, count, latest) = match response {
            Err(_) => ("timeout", 0, None),
            Ok(None) => ("unavailable_or_rejected", 0, None),
            Ok(Some(rows)) => {
                let (count, latest) = metrics(&rows, today);
                let status = if rows.is_empty() {
                    "no_eligible_articles"
                } else if count == 0 {
                    "no_recent_articles"
                } else {
                    "usable"
                };
                (status, count, latest)
            }
        };
        json!({"index":index, "status":status, "recent":count, "latest":latest.map(|d| d.to_string())})
    }).buffered(4).collect::<Vec<Value>>().await;
    let usable = checks.iter().all(|check| check["status"] == "usable");
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let report = json!({
        "sha256":hash,
        "date":today.to_string(),
        "checks":checks
    });
    println!("{report}");
    if !usable {
        return Err("One or more candidates failed. See the JSON report on stdout.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_operator_rules_before_any_requests() {
        let valid=br#"[{"kind":"primary","outlet":"Test","lang":"it","url":"https://news.example.org/feed"}]"#;
        assert!(proposed(valid).is_ok());
        for invalid in [b"[]".as_slice(),
            br#"[{"outlet":"Test","lang":"it","url":"https://news.example.org/feed"}]"#,
            br#"[{"outlet":"Test","kind":"news","lang":"it","url":"http://127.0.0.1/feed"}]"#,
            br#"[{"outlet":"Test","kind":"news","lang":"it","url":"https://news.example.org/feed","excerpt":true}]"#] {
            assert!(proposed(invalid).is_err());
        }
    }

    #[test]
    fn counts_recent_unique_articles_only() {
        let today = NaiveDate::from_ymd_opt(2026, 1, 16).unwrap();
        let mut rows = crate::ingest::events("it")[0].sources.clone();
        for (row, date) in
            rows.iter_mut()
                .zip(["2026-01-01", "2026-01-02", "2026-01-16", "2026-01-17"])
        {
            row.date = date.to_owned();
        }
        rows.push(rows[1].clone());
        assert_eq!(metrics(&rows, today), (2, Some(today)));
    }
}
