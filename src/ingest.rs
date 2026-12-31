//! Offline, reviewed catalogue. The desk supplies multilingual topic and action
//! aliases, never an event ID on a report. Ambiguous reports remain unassigned.
use crate::types::{Claim, Event, Source};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

type Localized = BTreeMap<String, String>;

#[derive(Deserialize)]
struct Point {
    kind: String,
    text: Localized,
    sources: Vec<String>,
}

#[derive(Deserialize)]
struct Desk {
    id: String,
    thread: String,
    version: i32,
    date: String,
    country: String,
    nouns: Vec<String>,
    actions: Vec<String>,
    topic: Localized,
    title: Localized,
    summary: Localized,
    claims: Vec<Point>,
}

fn assignments(report: &Source, desks: &[Desk]) -> Option<usize> {
    let title = report.title.to_lowercase();
    let words: HashSet<_> = title.split(|c: char| !c.is_alphabetic()).collect();
    let matches = |terms: &[String]| terms.iter().any(|term| words.contains(term.as_str()));
    let mut candidates = desks.iter().enumerate().filter(|(_, desk)| {
        desk.date == report.date && matches(&desk.nouns) && matches(&desk.actions)
    });
    let (index, _) = candidates.next()?;
    candidates.next().is_none().then_some(index)
}

fn cluster(lang: &str, desks: &[Desk], reports: Vec<Source>) -> Vec<Event> {
    let tr = |values: &Localized| values.get(lang).unwrap_or(&values["en"]).clone();
    let mut groups = vec![vec![]; desks.len()];
    let mut ids = HashSet::new();
    for report in reports {
        let Some(i) = assignments(&report, desks) else {
            continue;
        };
        if ids.insert(report.id.clone()) {
            groups[i].push(report);
        }
    }

    // Editorial summaries were approved against a particular evidence set.
    // Withhold the entire card if a referenced passage has been withdrawn.
    let available: Vec<_> = desks
        .iter()
        .zip(groups)
        .filter(|(desk, sources)| {
            desk.claims
                .iter()
                .flat_map(|c| &c.sources)
                .all(|id| sources.iter().any(|s| &s.id == id))
        })
        .collect();
    let mut by_date: Vec<_> = available.iter().map(|(desk, _)| *desk).collect();
    by_date.sort_by_key(|desk| &desk.date);
    available
        .into_iter()
        .map(|(desk, sources)| Event {
            id: desk.id.clone(),
            // The first desk entry for a thread is its curated lead. Leave
            // every development independently addressable for citations.
            episode: by_date
                .iter()
                .any(|other| other.thread == desk.thread && other.id != desk.id)
                .then(|| crate::episodes::Episode {
                    key: format!("demo-{}", desk.thread),
                    step: desk.id.clone(),
                    rank: if desks
                        .iter()
                        .find(|other| other.thread == desk.thread)
                        .is_some_and(|lead| lead.id == desk.id)
                    {
                        2
                    } else {
                        1
                    },
                }),
            date: desk.date.clone(),
            country: desk.country.clone(),
            version: desk.version,
            title: tr(&desk.title),
            topic: tr(&desk.topic),
            summary: tr(&desk.summary),
            sources,
            timeline: by_date
                .iter()
                .filter(|other| other.thread == desk.thread && other.id != desk.id)
                .map(|other| other.id.clone())
                .collect(),
            claims: desk
                .claims
                .iter()
                .map(|p| Claim {
                    kind: p.kind.clone(),
                    text: tr(&p.text),
                    sources: p.sources.clone(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        })
        .collect()
}

fn desks() -> Vec<Desk> {
    serde_json::from_str(include_str!("../fixtures/edition.json")).expect("invalid edition fixture")
}

fn reports() -> Vec<Source> {
    serde_json::from_str(include_str!("../fixtures/reports.json")).expect("invalid reports fixture")
}

pub fn events(lang: &str) -> Vec<Event> {
    cluster(lang, &desks(), reports())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_reports_group_once_across_languages() {
        let mut titles = HashSet::new();
        for lang in ["it", "es", "en", "fr", "de"] {
            let cards = events(lang);
            assert_eq!(cards.len(), 7);
            let topics: HashSet<_> = cards
                .iter()
                .map(|e| e.episode.as_ref().map_or(&e.id, |p| &p.key))
                .collect();
            assert_eq!(topics.len(), 5);
            let stages: Vec<_> = cards.iter().filter_map(|e| e.episode.as_ref()).collect();
            assert_eq!(stages.len(), 3);
            assert_eq!(stages.iter().filter(|e| e.rank == 2).count(), 1);
            assert_eq!(
                stages.iter().map(|e| &e.step).collect::<HashSet<_>>().len(),
                3
            );
            assert_eq!(
                cards.iter().map(|event| event.sources.len()).sum::<usize>(),
                reports().len()
            );
            for card in &cards {
                assert!(titles.insert(card.title.clone()));
                assert_eq!(
                    card.sources
                        .iter()
                        .map(|s| s.lang.as_str())
                        .collect::<HashSet<_>>(),
                    HashSet::from(["it", "es", "en"])
                );
            }
            let lead = &cards[0];
            assert_eq!(lead.id, "rent-vote");
            assert_eq!(lead.timeline, ["rent-proposal", "rent-review"]);
            assert_eq!(lead.sources.len(), 4);
            assert_eq!(
                lead.sources
                    .iter()
                    .map(|s| &s.origin)
                    .collect::<HashSet<_>>()
                    .len(),
                3
            );
            assert_eq!(lead.version, 2);
            assert!(lead.claims.iter().any(|p| p.kind == "correction"));
        }
    }

    #[test]
    fn same_day_stages_are_distinct_and_ambiguity_fails_closed() {
        let mut desks = desks();
        let mut report = reports().remove(0);
        let date = report.date.clone();
        for desk in &mut desks {
            desk.date.clone_from(&date);
        }
        assert_eq!(assignments(&report, &desks), Some(0));
        report.title = "España propone limitar los alquileres".into();
        assert_eq!(
            desks[assignments(&report, &desks).unwrap()].id,
            "rent-proposal"
        );
        report.title.push_str(" y aprueba el tope");
        assert_eq!(assignments(&report, &desks), None);
    }

    #[test]
    fn replay_deduplicates_and_withdrawal_removes_stale_references() {
        let mut feed = reports();
        feed.extend(reports());
        assert_eq!(cluster("es", &desks(), feed.clone())[0].sources.len(), 4);
        feed.retain(|report| report.id != "en1");
        let cards = cluster("es", &desks(), feed);
        assert_eq!(cards.len(), 6);
        assert!(
            cards
                .iter()
                .all(|card| card.id != "rent-vote"
                    && !card.timeline.contains(&"rent-vote".to_owned()))
        );
    }
}
