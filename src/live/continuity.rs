use crate::types::Event;
use std::collections::{BTreeMap, HashMap, HashSet};

// Keep follows and read cursors attached when a new report sorts before the
// previous seed, or that seed drops out of the catalogue. Source IDs identify
// canonical publisher URLs. Title similarity alone never transfers an ID.
// Decisions depend only on source overlap and IDs, not language or feed order.
pub fn retain_ids(current: &mut [Event], previous: &[Event]) {
    let mut origin = HashMap::new();
    for prior in previous {
        for source in &prior.sources {
            origin.insert(source.id.as_str(), prior.id.as_str());
        }
    }

    // Existing seeds take precedence, even on a split. Never give two cards
    // the same identity or recycle an ID from another card in this edition.
    let mut reserved: HashSet<_> = current.iter().map(|event| event.id.as_str()).collect();
    let mut candidates = Vec::new();
    for event in current.iter() {
        let mut votes = BTreeMap::<&str, usize>::new();
        for source in &event.sources {
            if let Some(&prior) = origin.get(source.id.as_str()) {
                *votes.entry(prior).or_default() += 1;
            }
        }
        if votes.contains_key(event.id.as_str()) {
            continue;
        }
        for (prior, count) in votes {
            if !reserved.contains(prior) {
                candidates.push((std::cmp::Reverse(count), event.id.as_str(), prior));
            }
        }
    }
    candidates.sort_unstable();
    let mut replacements = HashMap::new();
    for (_, fresh, old) in candidates {
        if !replacements.contains_key(fresh) && reserved.insert(old) {
            replacements.insert(fresh.to_owned(), old.to_owned());
        }
    }
    for event in current {
        for id in std::iter::once(&mut event.id).chain(&mut event.timeline) {
            if let Some(old) = replacements.get(id) {
                id.clone_from(old);
            }
        }
    }
}
