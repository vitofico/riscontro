//! Candidate navigation only. Never mutate the news graph or send posts to inference.
use crate::{live::terms, types::Event};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

pub fn relate(posts: &mut [Value], events: &[Event]) {
    if posts.is_empty() {
        return;
    }
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    let mut titles = Vec::new();
    for e in events {
        for title in std::iter::once(&e.title)
            .chain(e.sources.iter().filter(|s| !s.social).map(|s| &s.title))
        {
            let keys = terms(title);
            for k in &keys {
                index.entry(k.clone()).or_default().push(titles.len());
            }
            titles.push((&e.id, keys.len()));
        }
    }
    for p in posts {
        let Some(text) = p["title"].as_str() else {
            continue;
        };
        let keys = terms(text);
        let mut hits = HashMap::<usize, usize>::new();
        for key in &keys {
            if key.chars().all(char::is_numeric) {
                continue;
            }
            if let Some(matches) = index.get(key) {
                for &i in matches {
                    *hits.entry(i).or_default() += 1;
                }
            }
        }
        let mut scores: Vec<_> = hits
            .into_iter()
            .filter_map(|(i, n)| {
                let (id, size) = titles[i];
                let score = 200 * n / (keys.len() + size);
                (n >= 3 && score >= 35).then_some((score, n, id))
            })
            .collect();
        scores.sort_unstable_by(|a, b| b.cmp(a));
        let mut seen = BTreeSet::new();
        let related: Vec<_> = scores
            .into_iter()
            .map(|(_, _, id)| id)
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
    ];
    relate(&mut posts, &[event]);
    assert_eq!(posts[0]["related"], json!(["a"]));
    assert_eq!(posts[1]["related"], json!([]));
}
