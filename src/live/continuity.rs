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
    for event in current.iter_mut() {
        event.aliases.clear();
        event.possible_predecessors.clear();
        for id in std::iter::once(&mut event.id)
            .chain(&mut event.timeline)
            .chain(&mut event.more_history)
            .chain(event.links.iter_mut().map(|link| &mut link.id))
        {
            if let Some(old) = replacements.get(id) {
                id.clone_from(old);
            }
        }
    }
    retain_aliases(current, previous);
    // Keep only the fact of a gap, never an expired publisher title or URL.
    let available: HashSet<_> = current
        .iter()
        .flat_map(|e| std::iter::once(e.id.clone()).chain(e.aliases.iter().cloned()))
        .collect();
    let incomplete: HashSet<_> = previous
        .iter()
        .filter(|e| e.history_gap || e.timeline.iter().any(|id| !available.contains(id)))
        .map(|e| e.id.as_str())
        .collect();
    for e in current {
        e.history_gap |= incomplete.contains(e.id.as_str())
            || e.aliases.iter().any(|a| incomplete.contains(a.as_str()));
    }
}

// Redirect merged IDs only through surviving evidence. On a subsequent
// split keep an alias with its original URL when possible. Otherwise use
// the branch retaining the parent ID, then the greatest source overlap.
fn retain_aliases(current: &mut [Event], previous: &[Event]) {
    let active: HashSet<_> = current.iter().map(|event| event.id.as_str()).collect();
    let mut owners = HashMap::new();
    for (index, event) in current.iter().enumerate() {
        for source in &event.sources {
            owners.insert(source.id.as_str(), index);
        }
    }
    let mut redirects = BTreeMap::<&str, std::collections::BTreeSet<usize>>::new();
    let mut unresolved = HashSet::new();
    for prior in previous {
        let mut votes = HashMap::<usize, usize>::new();
        let mut seeds = HashMap::new();
        for source in &prior.sources {
            if let Some(&index) = owners.get(source.id.as_str()) {
                *votes.entry(index).or_default() += 1;
                seeds.insert(source.id.as_str(), index);
            }
        }
        let Some((&survivor, _)) = votes.iter().max_by_key(|&(&index, &count)| {
            let id = &current[index].id;
            (id == &prior.id, count, std::cmp::Reverse(id))
        }) else {
            continue;
        };
        for id in &prior.possible_predecessors {
            if !active.contains(id.as_str()) && !id.is_empty() {
                unresolved.insert(id.as_str());
                redirects
                    .entry(id)
                    .or_default()
                    .extend(votes.keys().copied());
            }
        }
        for id in std::iter::once(&prior.id).chain(&prior.aliases) {
            if id.is_empty() || active.contains(id.as_str()) {
                continue;
            }
            let target = id
                .strip_prefix("live-")
                .and_then(|seed| seeds.get(seed))
                .copied()
                .unwrap_or(survivor);
            // Do not guess if inconsistent historical records claim one ID.
            redirects.entry(id).or_default().insert(target);
        }
    }
    for (id, candidates) in redirects {
        let ambiguous = candidates.len() != 1 || unresolved.contains(id);
        for index in candidates {
            if ambiguous {
                current[index].possible_predecessors.push(id.to_owned());
            } else {
                current[index].aliases.push(id.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Source;

    fn story(id: &str, sources: &[&str], aliases: &[&str]) -> Event {
        Event {
            id: format!("live-{id}"),
            sources: sources
                .iter()
                .map(|s| Source {
                    id: s.to_string(),
                    ..Default::default()
                })
                .collect(),
            aliases: aliases.iter().map(|s| format!("live-{s}")).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn missing_stage_survives_refresh() {
        let mut a = story("a", &["a"], &[]);
        a.timeline.push("live-b".into());
        let prior = [a, story("b", &["b"], &[])];
        let mut next = [story("a", &["a"], &[])];
        retain_ids(&mut next, &prior);
        assert!(next[0].history_gap);
        let mut later = [story("a", &["a"], &[])];
        retain_ids(&mut later, &next);
        assert!(later[0].history_gap);
    }
    #[test]
    fn year_of_merges() {
        let mut current = [story("seed", &["seed"], &[])];
        let start = std::time::Instant::now();
        for day in 1..=365 {
            let id = day.to_string();
            let previous = [current[0].clone(), story(&id, &[&id], &[])];
            current = [story("seed", &["seed", &id], &[])];
            retain_ids(&mut current, &previous);
        }
        let aliases = &current[0].aliases;
        assert_eq!(aliases.len(), 365);
        let build = start.elapsed();
        let lookup = std::time::Instant::now();
        for day in 1..=365 {
            assert!(aliases.contains(&format!("live-{day}")));
        }
        println!(
            "365 editions, {} aliases, build {:?}, lookup {:?}",
            aliases.len(),
            build,
            lookup.elapsed()
        );
    }

    #[test]
    fn merged_ids_and_inherited_aliases_survive_reordering_and_seed_expiry() {
        let mut previous = [
            story("a", &["a", "d"], &["old"]),
            story("b", &["b"], &["earlier", "earlier"]),
        ];
        for _ in 0..2 {
            let mut merged = [story("a", &["a", "b", "d"], &[])];
            retain_ids(&mut merged, &previous);
            assert_eq!(merged[0].aliases, ["live-b", "live-earlier", "live-old"]);
            let mut refresh = [story("d", &["d"], &[])];
            retain_ids(&mut refresh, &merged);
            assert_eq!(refresh[0].id, "live-a");
            assert_eq!(refresh[0].aliases, merged[0].aliases);
            previous.reverse();
            previous[1].sources.reverse();
        }
    }

    #[test]
    fn split_follows_alias_seed_and_excludes_all_live_ids() {
        let prior = [story("a", &["a", "b", "c", "d"], &["b", "c", "old", "a"])];
        let mut split = [
            story("a", &["a"], &[]),
            story("b", &["b"], &[]),
            story("d", &["c", "d"], &[]),
        ];
        for _ in 0..2 {
            retain_ids(&mut split, &prior);
            let aliases = |id: &str| &split.iter().find(|e| e.id == id).unwrap().aliases;
            assert_eq!(aliases("live-a"), &["live-old"]);
            assert!(aliases("live-b").is_empty());
            assert_eq!(aliases("live-d"), &["live-c"]);
            split.reverse();
        }
    }

    #[test]
    fn saved_branch_survives_merge_refresh_and_split() {
        let saved = "live-b";
        let initial = [story("a", &["a"], &[]), story("b", &["b"], &[])];
        let mut merged = [story("a", &["a", "b"], &[])];
        retain_ids(&mut merged, &initial);
        assert!(merged[0].aliases.iter().any(|id| id == saved));
        let mut refreshed = [story("a", &["a", "b", "c"], &[])];
        retain_ids(&mut refreshed, &merged);
        let mut split = [story("a", &["a", "c"], &[]), story("b", &["b"], &[])];
        retain_ids(&mut split, &refreshed);
        let found: Vec<_> = split
            .iter()
            .filter(|e| e.id == saved || e.aliases.iter().any(|id| id == saved))
            .collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].sources[0].id, "b");
    }

    #[test]
    fn ambiguous_and_expired_aliases_do_not_transfer() {
        let prior = [
            story("a", &["a"], &["shared"]),
            story("b", &["b"], &["shared"]),
            story("x", &["x"], &["expired"]),
        ];
        let mut current = [story("a", &["a"], &["stale"]), story("b", &["b"], &[])];
        retain_ids(&mut current, &prior);
        assert!(current.iter().all(|e| e.aliases.is_empty()));
        assert!(
            current
                .iter()
                .all(|e| e.possible_predecessors == ["live-shared"])
        );
        let mut next = [story("a", &["a"], &[])];
        retain_ids(&mut next, &current);
        assert!(next[0].aliases.is_empty());
        assert_eq!(next[0].possible_predecessors, ["live-shared"]);
    }
}
