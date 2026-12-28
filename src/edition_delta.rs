//! An opt-in transfer encoding for a fully authorized, localized edition.
//! Keep only bounded fingerprints. A restart, miss or eviction means a full response.
use super::{EditionResponse, Error, Event, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

type Hash = [u8; 32];
struct Manifest {
    scope: (String, String),
    tag: String,
    hashes: Vec<Hash>,
}

static RECENT: Mutex<VecDeque<Manifest>> = Mutex::new(VecDeque::new());

fn fingerprints(events: &[Event]) -> Result<Vec<Hash>> {
    // A translation or claim may change without advancing the reading version.
    events
        .iter()
        .map(|event| {
            let bytes = serde_json::to_vec(event).map_err(|_| Error("database"))?;
            Ok(Sha256::digest(bytes).into())
        })
        .collect()
}

fn remember(current: Manifest, base: Option<&str>) -> Option<Vec<Hash>> {
    let mut recent = RECENT.lock().ok()?;
    let prior = recent
        .iter()
        .find(|m| m.scope == current.scope && Some(m.tag.as_str()) == base && m.tag != current.tag)
        .map(|m| m.hashes.clone());
    recent.retain(|m| m.scope != current.scope || m.tag != current.tag);
    recent.push_back(current);
    while recent.len() > 256 || recent.iter().map(|m| m.hashes.len()).sum::<usize>() > 131_072 {
        recent.pop_front();
    }
    prior
}

#[derive(Serialize)]
struct Compact<'a> {
    #[serde(flatten)]
    edition: EditionResponse,
    delta: Delta<'a>,
}

#[derive(Serialize)]
struct Delta<'a> {
    base: &'a str,
    previous: usize,
    // Each -1 consumes the next transmitted event. Other positions refer to
    // the exact base, in the new display order. Omitted stories disappear.
    order: Vec<i32>,
}

fn positions(previous: &[Hash], current: &[Hash]) -> Vec<i32> {
    let mut indices: HashMap<_, _> = previous
        .iter()
        .enumerate()
        .map(|(i, h)| (h, i as i32))
        .collect();
    current
        .iter()
        .map(|h| indices.remove(h).unwrap_or(-1))
        .collect()
}

pub(super) fn encode(
    owner: &str,
    language: &str,
    tag: &str,
    base: Option<&str>,
    mut edition: EditionResponse,
    full: Vec<u8>,
) -> Result<Vec<u8>> {
    if edition.events.len() > 12_000 {
        return Ok(full);
    }
    let hashes = fingerprints(&edition.events)?;
    let previous = remember(
        Manifest {
            scope: (owner.to_owned(), language.to_owned()),
            tag: tag.to_owned(),
            hashes: hashes.clone(),
        },
        base,
    );
    let (Some(base), Some(previous)) = (base, previous) else {
        return Ok(full);
    };
    let order = positions(&previous, &hashes);
    let mut keep = order.iter();
    edition.events.retain(|_| keep.next() == Some(&-1));
    let delta = Delta {
        base,
        previous: previous.len(),
        order,
    };
    let compact = serde_json::to_vec(&Compact { edition, delta }).map_err(|_| Error("database"))?;
    Ok(if compact.len() < full.len() {
        compact
    } else {
        full
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reorders_removes_adds_and_replaces_new_text_at_same_version() {
        let event = |id: &str| Event {
            id: id.into(),
            ..Default::default()
        };
        let mut changed = event("b");
        changed.summary = "translated".into();
        let before = fingerprints(&[event("a"), event("b"), event("c"), event("d")]).unwrap();
        let after = fingerprints(&[event("d"), changed, event("a"), event("e")]).unwrap();
        assert_eq!(positions(&before, &after), vec![3, -1, 0, -1]);
    }
    #[test]
    fn only_exact_reader_language_and_tag_match() {
        let save = |user: &str, lang: &str, tag: &str, base| {
            remember(
                Manifest {
                    scope: (user.into(), lang.into()),
                    tag: tag.into(),
                    hashes: vec![[1; 32]],
                },
                base,
            )
        };
        assert!(save("a", "it", "one", None).is_none());
        assert!(save("b", "it", "two", Some("one")).is_none());
        assert!(save("a", "de", "two", Some("one")).is_none());
        assert!(save("a", "it", "two", Some("missing")).is_none());
        assert_eq!(save("a", "it", "three", Some("one")), Some(vec![[1; 32]]));
    }
}
