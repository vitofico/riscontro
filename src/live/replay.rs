//! Offline diagnostics compiled only into test binaries. Record the last
//! decision for each retrieved pair in each matching pass. No network, DB
//! writes, credentials, or runtime telemetry.
//!
//! Run `cargo test --locked live::pairing::tests::replay_catalogue -- --ignored --exact`.
//! RISCONTRO_REPLAY_SOURCES points at a local JSON array of Source records.
//! RISCONTRO_REPLAY_OUTPUT must be a new path in a private directory. The
//! file includes publisher text and must remain outside source control.
//! Optional RISCONTRO_REPLAY_VECTORS maps source IDs to normalized float arrays.
//! Optional RISCONTRO_REPLAY_LABELS takes an array of objects containing
//! left and right source IDs, plus expected set to same-origin, translation,
//! distinct-origins, thread or none. The distinct-origins class measures
//! recorded provenance only. Review editorial independence separately.
//!
//! counters and samples count source pairs rather than event edges. For
//! each stage, vetoed means retrieved but rejected, outranked includes
//! display-cap exclusions, and selected means the pair joined in that pass.
//! The labels output also records absent candidates as not-retrieved.
use super::{Event, Source};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;

type Trace = BTreeMap<(&'static str, String, String), &'static str>;
thread_local! {
    static LINKS: RefCell<Option<Vec<Value>>> = const { RefCell::new(None) };
    static TRACE: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

fn pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    (a.min(b), a.max(b))
}

pub(super) fn edge(a: &Event, b: &Event, rank: usize, reason: &str, status: &str) {
    LINKS.with_borrow_mut(|entries| {
        if let Some(list) = entries {
            list.push(
                json!({"left":a.id,"right":b.id,"rank":rank,"reason":reason,"status":status}),
            );
        }
    });
}

pub(super) fn record(stage: &'static str, lhs: &[Source], rhs: &[Source], status: &'static str) {
    TRACE.with_borrow_mut(|state| {
        if let Some(trace) = state {
            for a in lhs {
                for b in rhs {
                    let (x, y) = pair(&a.id, &b.id);
                    trace.insert((stage, x.to_string(), y.to_string()), status);
                }
            }
        }
    })
}

#[derive(Deserialize)]
pub(super) struct Label {
    left: String,
    right: String,
    expected: String,
}

pub(super) fn run(build: impl FnOnce() -> Vec<Event>, labels: Vec<Label>) -> Value {
    TRACE.with(|s| s.replace(Some(Trace::new())));
    LINKS.with(|s| s.replace(Some(Vec::new())));
    let cards = build();
    let edges = LINKS.with(|s| s.take().unwrap());
    let trace = TRACE.with(|s| s.take().unwrap());
    let mut counters = BTreeMap::new();
    let mut samples = BTreeMap::<String, Vec<Value>>::new();
    // Deterministic strata for both selected edges and near misses. Source
    // IDs are URL digests, so selection is independent of ingestion order.
    for ((stage, a, b), status) in &trace {
        let key = format!("{stage}.{status}");
        *counters.entry(key.clone()).or_insert(0usize) += 1;
        let sample = samples.entry(key).or_default();
        if sample.len() < 12 {
            sample.push(json!([a, b]));
        }
    }
    let mut scored = vec![];
    let mut confusion = BTreeMap::new();
    let find = |id: &str| {
        cards
            .iter()
            .find_map(|card| card.sources.iter().find(|s| s.id == id).map(|s| (card, s)))
            .expect("label must reference a non-social report ID")
    };
    for Label {
        left,
        right,
        expected,
    } in labels
    {
        assert_ne!(left, right);
        assert!(matches!(
            expected.as_str(),
            "same-origin" | "distinct-origins" | "translation" | "thread" | "none"
        ));
        let (a, b) = pair(&left, &right);
        let (event, x) = find(a);
        let (other, y) = find(b);
        let actual = if event.id == other.id {
            if !x.primary
                && !y.primary
                && !x.outlet.eq_ignore_ascii_case(&y.outlet)
                && !x.origin.eq_ignore_ascii_case(&y.origin)
            {
                "distinct-origins"
            } else if x.lang != y.lang {
                "translation"
            } else {
                "same-origin"
            }
        } else if event.timeline.contains(&other.id) {
            "thread"
        } else {
            "none"
        };
        let states = ["cluster", "translation", "thread"]
            .map(|stage| {
                (
                    stage,
                    trace
                        .get(&(stage, a.into(), b.into()))
                        .copied()
                        .unwrap_or("not-retrieved"),
                )
            })
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        *confusion
            .entry(format!("{expected} / {actual}"))
            .or_insert(0usize) += 1;
        let (diversity, shared) = crate::native::diversity(x, y);
        scored
            .push(json!({"diversity":diversity,"common_terms":shared,"left":a,"right":b,"expected":expected,"actual":actual,"stages":states}));
    }
    json!({"edges":edges,"model":std::env::var("RISCONTRO_REPLAY_MODEL").unwrap_or_else(|_|"unspecified".into()),"cards":cards,"counters":counters,"samples":samples,"labels":scored,"confusion":confusion})
}
