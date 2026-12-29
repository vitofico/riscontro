//! Retrieval uses the current reader's filtered edition only. Rank locally,
//! then spend at most one chat request on grounded answers.
use crate::{App, Error, Event, Mode, Reader, Result, answers, live, normalized_question};
use axum::{Extension, Json, extract::State};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};

fn terms(input: &str) -> BTreeSet<String> {
    let mut terms = live::terms(input);
    terms.retain(|t| {
        !matches!(
            t.as_str(),
            "which"
                | "when"
                | "where"
                | "does"
                | "could"
                | "would"
                | "been"
                | "happened"
                | "changed"
                | "news"
                | "reports"
                | "compare"
                | "between"
                | "cosa"
                | "quale"
                | "quali"
                | "quanto"
                | "quando"
                | "perche"
                | "successo"
                | "notizie"
                | "cambiato"
                | "confronta"
                | "cual"
                | "cuales"
                | "cuando"
                | "donde"
                | "porque"
                | "noticias"
                | "pasado"
                | "cambiado"
                | "compara"
                | "quels"
                | "quelles"
                | "quelle"
                | "comment"
                | "pourquoi"
                | "actualites"
                | "comparer"
                | "welche"
                | "warum"
                | "nachrichten"
                | "passiert"
                | "vergleiche"
                | "zwischen"
        )
    });
    terms
}

const LIMIT: usize = 8;
const REGIONS: [(&str, &str); 4] = [
    ("italy", "IT"),
    ("spain", "ES"),
    ("europe", "EU"),
    ("world", "WORLD"),
];

fn region(term: &str) -> Option<&'static str> {
    REGIONS
        .iter()
        .find(|(name, _)| *name == term)
        .map(|(_, code)| *code)
}

fn year(term: &str) -> bool {
    term.len() == 4
        && term
            .parse::<u16>()
            .is_ok_and(|value| (1900..=2100).contains(&value))
}

enum Scope<'a> {
    Selected(&'a [String]),
    Search(Query),
}

impl<'a> Scope<'a> {
    fn parse(question: &str, ids: Option<&'a [String]>) -> Result<Self> {
        let Some(ids) = ids else {
            return Ok(Self::Search(Query::new(question)));
        };
        if ids.is_empty()
            || ids.len() > LIMIT
            || ids.iter().collect::<HashSet<_>>().len() != ids.len()
        {
            return Err(Error("invalid"));
        }
        Ok(Self::Selected(ids))
    }

    fn select(self, mut events: Vec<Event>) -> Result<Vec<Event>> {
        match self {
            Self::Selected(ids) => ids
                .iter()
                .map(|id| {
                    let pos = events
                        .iter()
                        .position(|event| event.id == *id)
                        .ok_or(Error("stale"))?;
                    evidence(events.swap_remove(pos)).ok_or(Error("stale"))
                })
                .collect(),
            Self::Search(query) => Ok(query.select(events)),
        }
    }
}

// Use the same evidence for retrieval, inference, cache identity and display.
fn evidence(mut event: Event) -> Option<Event> {
    let restricted = event.sources.iter().any(|s| s.local_only());
    event.sources.retain(|s| !s.social && !s.local_only());
    let first = event.sources.first()?;
    if restricted {
        // A mixed story's display title or summary can belong to a removed
        // publisher. Search and cite only the remaining reports.
        event.title.clone_from(&first.title);
        event.summary.clone_from(&first.text);
    }
    event.claims.clear();
    event.timeline.clear();
    Some(event)
}

struct Query {
    terms: BTreeSet<String>,
    countries: Vec<&'static str>,
    regional_only: bool,
    exclusive_region: bool,
    topical: bool,
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Debug)]
struct Score {
    regional_scope: bool,
    relevance: usize,
    passage: usize,
    origins: usize,
    excerpt: bool,
}

impl Query {
    fn new(question: &str) -> Self {
        let mut words = terms(question);
        for filler in [
            "please",
            "explain",
            "versus",
            "spiega",
            "spiegami",
            "explica",
            "explicame",
        ] {
            words.remove(filler);
        }
        let mut countries = Vec::new();
        // Keep mention order, which the sorted term set intentionally discards.
        if words.iter().any(|term| region(term).is_some()) {
            for word in question
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
            {
                for term in live::terms(word) {
                    if let Some(code) = region(&term)
                        && words.contains(&term)
                        && !countries.contains(&code)
                    {
                        countries.push(code);
                    }
                }
            }
        }
        // Narrow only for an unambiguous single-region instruction. A
        // comparison or "not only in ..." must not silently lose a side.
        let exclusive_region = countries.len() == 1
            && !words.contains("negation")
            && question
                .to_lowercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .windows(3)
                .any(|chunk| {
                    matches!(
                        (chunk[0], chunk[1]),
                        ("only" | "exclusively", "in" | "from")
                            | ("nur" | "ausschliesslich", "in" | "aus")
                            | ("seulement" | "uniquement", "en" | "de")
                            | ("solo" | "sólo" | "solamente", "en" | "in" | "de" | "da")
                    ) && live::terms(chunk[2])
                        .iter()
                        .any(|term| region(term) == Some(countries[0]))
                });
        if exclusive_region {
            for modifier in [
                "only",
                "exclusively",
                "solo",
                "solamente",
                "nur",
                "ausschliesslich",
                "seulement",
                "uniquement",
            ] {
                words.remove(modifier);
            }
        }
        let regional_only = words.iter().all(|term| region(term).is_some());
        let topical = words
            .iter()
            .any(|term| region(term).is_none() && !year(term));
        Self {
            terms: words,
            countries,
            regional_only,
            exclusive_region,
            topical,
        }
    }

    fn score(&self, event: &Event) -> Option<Score> {
        let in_region = self.countries.contains(&event.country.as_str());
        if self.exclusive_region && !in_region {
            return None;
        }
        let mut headline = BTreeSet::new();
        let mut body = BTreeSet::new();
        let mut metadata = BTreeSet::new();
        let mut passage = 0;
        // Exact duplicates, including a lead title repeated in a source, are
        // analyzed once. A repeated wire story cannot accumulate extra hits.
        for (fields, target) in [
            (
                std::iter::once(&event.title)
                    .chain(event.sources.iter().map(|s| &s.title))
                    .collect::<HashSet<_>>(),
                &mut headline,
            ),
            (
                std::iter::once(&event.summary)
                    .chain(event.sources.iter().map(|s| &s.text))
                    .collect(),
                &mut body,
            ),
        ] {
            for field in fields {
                let tokens = terms(field);
                passage = passage.max(tokens.intersection(&self.terms).count());
                target.extend(tokens);
            }
        }
        for tag in std::iter::once(&event.topic)
            .chain(&event.tags)
            .chain(&event.tag_keys)
        {
            metadata.extend(terms(tag));
        }
        let mut subject = false;
        let mut relevance = 0;
        for term in &self.terms {
            let weight = if headline.contains(term) {
                6
            } else if body.contains(term) {
                4
            } else if metadata.contains(term) {
                2
            } else {
                continue;
            };
            relevance += weight;
            subject |= region(term).is_none() && (!self.topical || !year(term));
        }
        if !(subject || self.regional_only && (in_region || relevance > 0)) {
            return None;
        }
        Some(Score {
            regional_scope: self.regional_only && in_region,
            relevance: relevance + usize::from(in_region),
            passage,
            origins: event.reporting_origins().min(2),
            excerpt: event.sources.iter().any(|s| !s.text.trim().is_empty()),
        })
    }

    fn select(&self, events: Vec<Event>) -> Vec<Event> {
        if self.terms.is_empty() {
            return Vec::new();
        }
        let mut events: Vec<_> = events.into_iter().filter_map(evidence).collect();
        let mut top = Vec::with_capacity(LIMIT + 1);
        let mut winners: Vec<Option<Ranked<'_>>> = vec![None; self.countries.len()];
        for (index, event) in events.iter().enumerate() {
            let Some(score) = self.score(event) else {
                continue;
            };
            let candidate = Ranked {
                score,
                date: &event.date,
                id: std::cmp::Reverse(&event.id),
                index,
            };
            if let Some(slot) = self
                .countries
                .iter()
                .position(|code| *code == event.country)
                && winners[slot].is_none_or(|old| candidate > old)
            {
                winners[slot] = Some(candidate);
            }
            let at = top.partition_point(|old| *old >= candidate);
            if at < LIMIT {
                top.insert(at, candidate);
                top.truncate(LIMIT);
            }
        }
        let mut selected = Vec::with_capacity(LIMIT);
        for item in winners.into_iter().flatten().chain(top) {
            if !selected.contains(&item.index) {
                selected.push(item.index);
            }
            if selected.len() == LIMIT {
                break;
            }
        }
        selected
            .into_iter()
            .map(|index| std::mem::take(&mut events[index]))
            .collect()
    }
}

// Highest score, newest date, then lowest stable ID.
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
struct Ranked<'a> {
    score: Score,
    date: &'a str,
    id: std::cmp::Reverse<&'a str>,
    index: usize,
}

#[derive(serde::Deserialize)]
pub(crate) struct Survey {
    lang: String,
    question: String,
    token: Option<String>,
    ids: Option<Vec<String>>,
    history_days: Option<i64>,
}

pub(crate) async fn ask(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Json(req): Json<Survey>,
) -> Result<Json<Value>> {
    crate::detached(answer(app, owner, req)).await
}

async fn answer(app: App, owner: String, req: Survey) -> Result<Json<Value>> {
    let question = normalized_question(&req.question)?;
    if !crate::LANGUAGES.contains(&req.lang.as_str()) {
        return Err(Error("invalid"));
    }
    if req.history_days.is_some() && req.ids.is_some() {
        return Err(Error("invalid"));
    }
    let events = || async {
        match req.history_days {
            Some(days) => crate::library::archive(&app.db, &owner, &req.lang, days).await,
            None => app.db.for_reader(&owner, &req.lang).await,
        }
    };
    let scope = Scope::parse(question, req.ids.as_deref())?;
    if matches!(&scope, Scope::Search(query) if query.terms.is_empty()) {
        return Ok(Json(
            json!({"claims":[],"events":[],"status":"insufficient_query","budget":app.db.budget(&owner,None).await?}),
        ));
    }
    let mut selected = scope.select(events().await?)?;
    let Some((lead, others)) = selected.split_first() else {
        return Ok(Json(
            json!({"claims":[],"events":[],"budget":app.db.budget(&owner,None).await?}),
        ));
    };
    let token = app.payer(req.token.as_deref())?.token();
    answers::preflight(lead, others)?;
    let route = app.connection.as_ref().ok_or(Error("token"))?;
    let key = answers::question_key("survey-v1", &req.lang, question, &selected)?;
    let claims = app
        .infer(&owner, lead, &key, Mode::Manual, token.is_some(), async {
            answers::generate(
                lead,
                others,
                &req.lang,
                Some(question),
                true,
                &answers::Reading::default(),
                (&route.0, &route.1, token.unwrap_or_default()),
            )
            .await
        })
        .await?;
    if app.db.live {
        let current = events().await?;
        if selected.iter().any(|e| {
            !current
                .iter()
                .any(|c| c.id == e.id && c.version == e.version)
        }) {
            return Err(Error("stale"));
        }
        crate::translation::present(&mut selected, &req.lang).await;
    }
    Ok(Json(
        json!({"claims":claims,"events":selected,"budget":app.db.budget(&owner,None).await?}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn retrieve(events: Vec<Event>, question: &str, ids: Option<&[String]>) -> Result<Vec<Event>> {
        Scope::parse(question, ids)?.select(events)
    }
    #[test]
    fn multilingual_retrieval_and_explicit_scope() {
        let events = crate::ingest::events("en");
        for question in ["alquileres", "affitti", "rent"] {
            let result = retrieve(events.clone(), question, None).unwrap();
            assert!(result.iter().any(|e| e.id == "rent-vote"));
        }
        assert!(retrieve(events.clone(), "zzyyxx", None).unwrap().is_empty());
        assert!(retrieve(events.clone(), "?", Some(&["missing".into()])).is_err());
        let id = events[0].id.clone();
        assert!(retrieve(events.clone(), "?", Some(&[id.clone(), id.clone()])).is_err());
        assert_eq!(retrieve(events, "?", Some(&[id])).unwrap().len(), 1);
    }

    fn story(id: &str, title: &str, country: &str) -> Event {
        Event {
            id: id.into(),
            title: title.into(),
            country: country.into(),
            date: "2026-03-01".into(),
            sources: vec![crate::types::Source {
                title: title.into(),
                origin: "Desk".into(),
                outlet: "Desk".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn ids(events: &[Event]) -> Vec<&str> {
        events.iter().map(|event| event.id.as_str()).collect()
    }

    #[test]
    fn selected_order_limit_and_eligible_evidence() {
        let events: Vec<_> = (0..9)
            .map(|i| story(&i.to_string(), "Today", "IT"))
            .collect();
        let wanted: Vec<String> = [5, 4, 0, 2, 7, 3, 6, 1]
            .into_iter()
            .map(|i| i.to_string())
            .collect();
        let result = retrieve(events.clone(), "?", Some(&wanted)).unwrap();
        assert_eq!(ids(&result), wanted);
        assert!(Scope::parse("?", Some(&[])).is_err());
        assert!(
            Scope::parse(
                "?",
                Some(
                    &ids(&events)
                        .into_iter()
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                )
            )
            .is_err()
        );
        let mut social = story("news", "rent", "ES");
        social.sources[0].social = true;
        assert!(matches!(
            retrieve(vec![social.clone()], "rent", Some(&["news".into()])),
            Err(Error("stale"))
        ));
        let mut eligible = story("allowed", "rent", "IT");
        eligible.sources.push(social.sources[0].clone());
        eligible.timeline.push("removed".into());
        let mut mixed = vec![social; 8];
        mixed.push(eligible);
        let matches = retrieve(mixed, "rent", None).unwrap();
        assert_eq!(ids(&matches), ["allowed"]);
        assert_eq!(matches[0].sources.len(), 1);
        assert!(matches[0].timeline.is_empty());
    }

    #[test]
    fn personal_evidence_is_excluded_before_ranking() {
        let mut local = story("local", "elephants", "IT");
        local.sources[0].local_only = true;
        assert!(
            retrieve(vec![local.clone()], "elephants", None)
                .unwrap()
                .is_empty()
        );
        local.sources.push(
            story("allowed", "housing programme", "IT")
                .sources
                .remove(0),
        );
        assert!(
            retrieve(vec![local.clone()], "elephants", None)
                .unwrap()
                .is_empty()
        );
        let selected = retrieve(vec![local], "housing", None).unwrap();
        assert_eq!(selected[0].title, "housing programme");
        assert_eq!(selected[0].sources.len(), 1);
    }

    #[test]
    fn multilingual_comparison_preserves_order_and_world_slot() {
        let mut events: Vec<_> = (0..12)
            .map(|i| story(&format!("it{i}"), "rent", "IT"))
            .collect();
        events.push(story("es", "alquileres", "ES"));
        events.push(story("world", "rent", "WORLD"));
        for question in ["Spain versus Italy", "España e Italia", "Spagna e Italia"] {
            let result = retrieve(events.clone(), question, None).unwrap();
            assert_eq!(ids(&result)[..2], ["es", "it0"]);
        }
        let result = retrieve(events.clone(), "rent Italy versus world", None).unwrap();
        assert_eq!(ids(&result)[..2], ["it0", "world"]);
        assert_eq!(result.len(), LIMIT);
        for (code, term) in [
            ("ES", "España"),
            ("IT", "Italia"),
            ("EU", "Europa"),
            ("WORLD", "mondo"),
        ] {
            let mut list = vec![
                story("mentions", term, "unclassified"),
                story("classified", "rent", code),
            ];
            assert_eq!(
                ids(&retrieve(list.clone(), term, None).unwrap()),
                ["classified", "mentions"]
            );
            list[1].country = "unknown".into();
            assert_eq!(ids(&retrieve(list, term, None).unwrap()), ["mentions"]);
        }
    }

    #[test]
    fn year_and_geography_are_not_subjects_for_topical_questions() {
        let events = vec![
            story("sports", "Italy sports 2026", "IT"),
            story("survey", "rent", "ES"),
        ];
        for q in [
            "Please explain rent 2026",
            "affitti Italia 2026",
            "alquiler 2026",
        ] {
            assert_eq!(ids(&retrieve(events.clone(), q, None).unwrap()), ["survey"]);
        }
        assert!(
            retrieve(events.clone(), "Italian politics 2026", None)
                .unwrap()
                .is_empty()
        );
        assert_eq!(ids(&retrieve(events, "2026", None).unwrap()), ["sports"]);
        assert!(Query::new("What happened?").terms.is_empty());
    }

    #[test]
    fn prefers_supported_passages_and_independent_reporting() {
        let mut meta = story("a", "News", "ES");
        meta.topic = "rent".into();
        let mut article = story("b", "News", "ES");
        article.sources[0].text = "rent".into();
        assert_eq!(
            ids(&retrieve(vec![meta, article], "rent", None).unwrap()),
            ["b", "a"]
        );

        let mut split = story("a", "News", "ES");
        split.sources[0].text = "rent".into();
        split.sources.push(crate::types::Source {
            text: "budget".into(),
            ..split.sources[0].clone()
        });
        let mut together = story("b", "News", "ES");
        together.sources[0].text = "rent budget".into();
        assert_eq!(
            ids(&retrieve(vec![split, together], "rent budget", None).unwrap()),
            ["b", "a"]
        );

        let bare = story("a", "rent", "ES");
        let mut copy = story("b", "rent", "ES");
        copy.sources[0].text = "Supported".into();
        copy.sources.push(copy.sources[0].clone());
        let mut original = copy.clone();
        original.id = "c".into();
        original.sources[1].outlet = "New outlet".into();
        original.sources[1].origin = "Independent".into();
        assert_eq!(
            ids(&retrieve(vec![bare, copy, original], "rent", None).unwrap()),
            ["c", "b", "a"]
        );
    }

    #[test]
    fn bounded_order_matches_full_sort_including_rare_regional_winners() {
        for seed in 0..20 {
            let mut events: Vec<_> = (0..36)
                .map(|i| {
                    let mut event = story(
                        &format!("{i:02}"),
                        if (i + seed) % 3 == 0 {
                            "rent budget"
                        } else {
                            "rent"
                        },
                        match i {
                            0 => "WORLD",
                            1 => "ES",
                            _ => "IT",
                        },
                    );
                    event.date = format!("2026-02-{:02}", (i * 7 + seed) % 28 + 1);
                    event
                })
                .collect();
            events.rotate_left(seed);
            let query = Query::new("rent budget Italy Spain world");
            let actual = query.select(events.clone());
            events.sort_by_cached_key(|e| {
                (
                    std::cmp::Reverse(query.score(e).unwrap()),
                    std::cmp::Reverse(e.date.clone()),
                    e.id.clone(),
                )
            });
            let mut expected = Vec::new();
            for region in &query.countries {
                let index = events.iter().position(|e| e.country == *region).unwrap();
                expected.push(events.remove(index));
            }
            expected.extend(events.into_iter().take(LIMIT - expected.len()));
            assert_eq!(ids(&actual), ids(&expected));
        }
    }

    #[test]
    fn restricts_only_for_explicit_unambiguous_geography() {
        let events = vec![
            story("italian", "rent", "IT"),
            story("spanish", "rent", "ES"),
        ];
        for q in [
            "rent only in Italy?",
            "affitti solo in Italia",
            "alquileres sólo en Italia",
        ] {
            assert_eq!(
                ids(&retrieve(events.clone(), q, None).unwrap()),
                ["italian"]
            );
        }
        for q in [
            "rent not only in Italy",
            "rent only in Italy and Spain",
            "rent in Italy",
        ] {
            assert_eq!(retrieve(events.clone(), q, None).unwrap().len(), 2);
        }
    }
}
