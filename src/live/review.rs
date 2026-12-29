//! Operator-only feed probe. Use precisely the same download restrictions,
//! source parser and freshness criteria as a real refresh, without a database.
use super::{Feed, Intake, Source, poll};
use chrono::{NaiveDate, Utc};
use futures::{StreamExt, stream};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs::File, io::Read, time::Duration};

fn proposed(bytes: &[u8]) -> Result<Vec<Feed>, String> {
    if bytes.is_empty() || bytes.len() > 65536 {
        return Err("Supply a nonempty feed list of at most 64 KiB".into());
    }
    crate::catalogue::combined(bytes)
        .map_err(|reason| format!("List rejected by the operator catalogue: {reason}"))?;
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

// Read a local JSON array of public Source objects, never credentials, profiles
// or a live database. One candidate at a time avoids cross-candidate credit.
fn baseline() -> Result<Option<Vec<Source>>, String> {
    let Some(path) = std::env::var_os("RISCONTRO_SHADOW_SOURCES") else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(8_388_609).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read the shadow source list")?;
    if bytes.len() > 8_388_608 {
        return Err("Baseline exceeds 8 MiB".into());
    }
    let rows: Vec<Source> = serde_json::from_slice(&bytes).map_err(|_| "Invalid baseline")?;
    if rows.is_empty()
        || rows.len() > 1800
        || rows
            .iter()
            .any(|r| r.social || r.id.is_empty() || r.title.len() > 1024 || r.text.len() > 1024)
    {
        return Err("Expected 1–1800 non-social public source records".into());
    }
    Ok(Some(rows))
}

fn shadow(existing: &[Source], candidate: &[Source]) -> Value {
    let known: HashSet<_> = existing.iter().map(|s| s.id.as_str()).collect();
    let mut batch = existing.to_vec();
    batch.extend_from_slice(candidate);
    let cards = super::DayCache::default()
        .build(&batch, &super::Vectors::new(), &[])
        .edition("en");
    let mut new_cards = 0;
    let mut matches = 0;
    let mut second_origins = 0;
    let mut with_primary = 0;
    for event in cards {
        let baseline = |s: &Source| known.contains(s.id.as_str());
        if event.sources.iter().all(baseline) {
            continue;
        }
        if !event.sources.iter().any(baseline) {
            new_cards += 1;
            continue;
        }
        matches += 1;
        let before: HashSet<_> = event
            .sources
            .iter()
            .filter(|s| baseline(s) && !s.primary)
            .map(|s| &s.origin)
            .collect();
        if event.sources.iter().any(|s| !baseline(s) && s.primary) {
            with_primary += 1;
        }
        if before.len() == 1
            && event.comparable()
            && event
                .sources
                .iter()
                .any(|s| !baseline(s) && !s.primary && !before.contains(&s.origin))
        {
            second_origins += 1;
        }
    }
    json!({"baselineSources":existing.len(), "newCards":new_cards,"matchedCards":matches,
           "secondOriginCandidates":second_origins,"primaryMatches":with_primary})
}

pub async fn run(path: &str) -> Result<(), String> {
    let mut bytes = vec![];
    File::open(path)
        .and_then(|file| file.take(65537).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read the proposed feed list")?;
    let feeds = proposed(&bytes)?;
    let today = Utc::now().date_naive();
    let base = baseline()?;
    let base = base.as_deref();
    let checks = stream::iter(feeds.into_iter().enumerate()).map(|(index, feed)| async move {
        let mut intake = Intake::default();
        let response = tokio::time::timeout(Duration::from_secs(10), poll(&super::Host::default(),&feed, None, &mut intake, today)).await;
        let mut results=None;
        let (status, count, latest) = match response {
            Err(_) => ("timeout", 0, None),
            Ok(None) => ("unavailable_or_rejected", 0, None),
            Ok(Some(rows)) => {
                let (count, latest) = metrics(&rows, today);
                if let Some(existing) = base {
                    results=Some(shadow(existing,&rows));
                }
                let status = if rows.is_empty() && intake.expired==0 {
                    "no_eligible_articles"
                } else if count == 0 {
                    "no_recent_articles"
                } else {
                    "usable"
                };
                (status, count, latest)
            }
        };
        json!({"index":index, "status":status, "collector":intake.status,"phase":intake.phase,"receivedBytes":intake.bytes,"missingTitle":intake.missing_title,"invalidDestination":intake.invalid_destination, "recent":count, "latest":latest.map(|d| d.to_string()), "shadow":results})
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
    fn shadow_discounts_institutions_and_copies() {
        let original = Source {
            id: "x".into(),
            outlet: "News".into(),
            origin: "News".into(),
            date: "2026-12-24".into(),
            title: "Earthquake hits Madrid center overnight".into(),
            ..Source::default()
        };
        let mut primary = original.clone();
        primary.id = "y".into();
        primary.primary = true;
        primary.origin = "Official".into();
        primary.outlet = "Official".into();
        let summary = shadow(std::slice::from_ref(&original), &[primary]);
        assert_eq!(summary["secondOriginCandidates"], 0);
        let mut copy = original.clone();
        copy.id = "z".into();
        let summary = shadow(&[original], &[copy]);
        assert_eq!(summary["secondOriginCandidates"], 0);
        assert_eq!(summary["matchedCards"], 1);
    }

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
