//! Candidate navigation only. Never mutate the news graph or send posts to inference.
use crate::{live::terms, types::Event};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

fn years(text: &str) -> BTreeSet<u16> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter_map(|s| s.parse::<u16>().ok())
        .filter(|n| (1900..=2100).contains(n))
        .collect()
}

fn incident_dates(text: &str) -> BTreeSet<chrono::NaiveDate> {
    text.split(|c: char| !c.is_ascii_digit() && c != '-')
        .filter(|s| s.len() == 10)
        .filter_map(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .collect()
}

fn identifiers(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|s| {
            (3..=18).contains(&s.len())
                && s.bytes().any(|b| b.is_ascii_alphabetic())
                && s.bytes().any(|b| b.is_ascii_digit())
        })
        .map(|s| s.to_ascii_lowercase().replace('-', ""))
        .collect()
}
fn lead_terms(text: &str) -> BTreeSet<String> {
    let mut keys = terms(text);
    keys.extend(identifiers(text));
    keys
}
pub fn relate(posts: &mut [Value], events: &[Event]) {
    if posts.is_empty() {
        return;
    }
    let mut titles = Vec::new();
    for e in events {
        for title in std::iter::once(&e.title)
            .chain(e.sources.iter().filter(|s| !s.social).map(|s| &s.title))
        {
            titles.push((
                &e.id,
                lead_terms(title),
                years(title),
                identifiers(title),
                incident_dates(title),
            ));
        }
    }
    let mut index: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, title) in titles.iter().enumerate() {
        for key in &title.1 {
            index.entry(key).or_default().push(i);
        }
    }
    for p in posts {
        let Some(text) = p["title"].as_str() else {
            continue;
        };
        let keys = lead_terms(text);
        let codes = identifiers(text);
        let dates = years(text);
        let explicit = incident_dates(text);
        let retrospective = crate::live::retrospective(text);
        let mut hits = vec![0; titles.len()];
        for key in &keys {
            if key.chars().all(char::is_numeric) {
                continue;
            }
            if let Some(matches) = index.get(key.as_str()) {
                for &i in matches {
                    hits[i] += 1;
                }
            }
        }
        let mut scores: Vec<_> = hits
            .into_iter()
            .enumerate()
            .filter(|&(_, n)| n >= 3)
            .filter_map(|(i, n)| {
                let (id, ref terms, ref incident, ref ids, ref days) = titles[i];
                if !explicit.is_empty()
                    && ((!days.is_empty() && explicit.is_disjoint(days))
                        || (retrospective && days.is_empty()))
                {
                    return None;
                }
                if !codes.is_empty() && !ids.is_empty() && codes.is_disjoint(ids) {
                    return None;
                }
                let size = terms.len();
                if (!dates.is_empty() || retrospective) && dates.is_disjoint(incident) {
                    return None;
                }
                let score = 200 * n / (keys.len() + size);
                let distinctive = keys
                    .intersection(terms)
                    .filter(|k| index[k.as_str()].len() * 3 < titles.len())
                    .count();
                (score >= 35).then_some((score + distinctive.min(5) * 6, n, id, i))
            })
            .collect();
        scores.sort_unstable_by(|a, b| b.cmp(a));
        let mut reasons = std::collections::BTreeMap::new();
        for (_, _, id, i) in &scores {
            if reasons.len() == 3 {
                break;
            }
            reasons.entry(*id).or_insert_with(|| {
                keys.intersection(&titles[*i].1)
                    .filter(|k| !k.chars().all(char::is_numeric))
                    .take(6)
                    .cloned()
                    .collect::<Vec<_>>()
            });
        }
        let mut seen = BTreeSet::new();
        let related: Vec<_> = scores
            .into_iter()
            .map(|(_, _, id, _)| id)
            .filter(|id| seen.insert(*id))
            .take(3)
            .collect();
        let clean = text
            .split_whitespace()
            .filter(|w| !w.contains("://") && !w.starts_with('@'))
            .collect::<Vec<_>>()
            .join(" ");
        p["keywords"] = json!(crate::research::keywords(&clean).join(" "));
        p["related"] = json!(related);
        p["reasons"] = json!(reasons);
    }
}

#[test]
fn matching_is_conservative_and_deduplicates_visible_stories() {
    let event = Event {
        id: "a".into(),
        title: "Solar eclipse visible across Spain".into(),
        ..Default::default()
    };
    let mut posts = [
        json!({"title":"Solar eclipse visible across Spain today"}),
        json!({"title":"Spain 2026 eclipse"}),
        json!({"title":"Anniversary of 1999 solar eclipse visible across Spain"}),
    ];
    relate(&mut posts, &[event]);
    assert_eq!(posts[0]["related"], json!(["a"]));
    assert_eq!(posts[1]["related"], json!([]));
    assert_eq!(posts[2]["related"], json!([]));
}

#[test]
fn mission_codes_keep_similar_launches_separate() {
    let events = ["AX-3", "AX-4"].map(|code| Event {
        id: code.into(),
        title: format!("Space station launch mission {code}"),
        ..Default::default()
    });
    let mut posts = [json!({"title":"Space station launch mission AX4"})];
    relate(&mut posts, &events);
    assert_eq!(posts[0]["related"], json!(["AX-4"]));
    assert!(
        posts[0]["reasons"]["AX-4"]
            .as_array()
            .unwrap()
            .contains(&json!("ax4"))
    );
}

#[test]
fn same_year_anniversaries_need_the_right_day() {
    let events = ["2025-03-01", "2025-05-01"].map(|day| Event {
        id: day.into(),
        title: format!("Madrid central station strike {day}"),
        ..Default::default()
    });
    let mut posts = [json!({"title":"Anniversary of Madrid central station strike 2025-03-01"})];
    relate(&mut posts, &events);
    assert_eq!(posts[0]["related"], json!(["2025-03-01"]));
}
