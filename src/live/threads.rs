//! Contextual edges are deliberately less strict than co-reporting.
//! A reaction, legislative preview and vote remain separately attributable.
use super::{Event, Index, Terms, Vectors, matching, similarity};
use crate::types::Link;

fn has(t: &Terms, words: &str) -> bool {
    words.split_whitespace().any(|word| t.contains(word))
}

fn relation(a: &Terms, b: &Terms, same_day: bool, score: f32) -> Option<(usize, &'static str)> {
    if matching::different_place(a, b) || matching::different_years(a, b) {
        return None;
    }
    let shared = |w: &str| a.contains(w) && b.contains(w);
    if (shared("airport")
        && matching::common_city(a, b)
        && shared("fire")
        && a.contains("reopens") != b.contains("reopens"))
        || (shared("walkout")
            && (shared("rail") || shared("aviation"))
            && matching::common_country(a, b)
            && a.contains("cancelled") != b.contains("cancelled"))
    {
        return Some((175, "reversal"));
    }
    if shared("milleproroghe") && (a.contains("cabinet") || b.contains("cabinet")) {
        return Some((180, "decree"));
    }
    if shared("congress")
        && shared("deputies")
        && a.intersection(b)
            .any(|w| w.parse::<u16>().is_ok_and(|n| n > 100 && n < 1000))
    {
        return Some((175, "membership"));
    }
    if shared("ceasefire") && matching::common_country(a, b) && shared("christmas") {
        return Some((165, "truce"));
    }
    if matching::common_actor(a, b)
        && matching::common_country(a, b)
        && shared("military")
        && (a.contains("visit") || b.contains("visit"))
    {
        return Some((165, "visit"));
    }
    if shared("teachers")
        && shared("walkout")
        && (matching::common_city(a, b) || (has(a, "madrid ayuso") && has(b, "madrid ayuso")))
    {
        return Some((165, "walkout"));
    }
    if shared("budget") {
        let explainer =
            |t: &Terms| has(t, "irpef bollo") || (t.contains("pensions") && has(t, "auto misure"));
        let vote = |t: &Terms| has(t, "camera senate") && has(t, "approves vote");
        if (a.contains("camera") && vote(a) && explainer(b))
            || (b.contains("camera") && vote(b) && explainer(a))
        {
            return Some((168, "budget"));
        }
        if vote(a)
            && vote(b)
            && (shared("camera") || shared("senate"))
            && (a.contains("vote") != b.contains("vote") || (!same_day && shared("approves")))
        {
            return Some((170, "budget"));
        }
    }
    // Do not infer the order of unrelated same-day votes from URL hashes.
    if same_day {
        return None;
    }
    let rank = matching::rank(a, b, score, matching::Mode::Timeline)?;
    let reason = if shared("budget") {
        "budget"
    } else if shared("ceasefire") {
        "truce"
    } else if shared("walkout") {
        "walkout"
    } else if shared("law") || shared("parliament") {
        "policy"
    } else {
        "coverage"
    };
    Some((rank, reason))
}

fn intraday(a: &str, b: &str) -> std::cmp::Ordering {
    match (
        chrono::DateTime::parse_from_rfc3339(a),
        chrono::DateTime::parse_from_rfc3339(b),
    ) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => std::cmp::Ordering::Equal,
    }
}

#[test]
fn same_day_direction_needs_two_known_times() {
    let early = "2026-03-01T10:00:00+02:00";
    let late = "2026-03-01T09:00:00Z";
    assert!(intraday(early, late).is_lt());
    assert!(intraday(late, early).is_gt());
    assert!(intraday(early, "").is_eq());
    assert_eq!(
        kind(&Terms::new(), &Terms::new(), "topic", intraday(early, "")),
        "related"
    );
}

fn kind(source: &Terms, target: &Terms, reason: &str, order: std::cmp::Ordering) -> &'static str {
    if reason == "reversal" {
        return if has(target, "reopens cancelled") {
            "follow-up"
        } else {
            "background"
        };
    }
    if target.contains("phonecall") && reason == "truce" {
        return "reaction";
    }
    if source.contains("phonecall") && reason == "truce" {
        return "background";
    }
    if reason == "decree" && source.contains("budget") != target.contains("budget") {
        return "related";
    }
    if reason == "budget" {
        if source.contains("vote") && target.contains("approves") {
            return "follow-up";
        }
        if target.contains("vote") && source.contains("approves") {
            return "background";
        }
    }
    match order {
        std::cmp::Ordering::Less => "follow-up",
        std::cmp::Ordering::Greater => "background",
        std::cmp::Ordering::Equal => "related",
    }
}

pub(super) fn connect(cards: &mut [Event], terms: &[Terms], vectors: &Vectors) {
    #[cfg(not(test))]
    let reservation = 130;
    #[cfg(test)]
    let reservation = match std::env::var("RISCONTRO_REPLAY_RESERVATION").as_deref() {
        Ok("125") => 125,
        Ok("135") => 135,
        _ => 130,
    };
    let mut index = Index::default();
    let corrected: Vec<_> = cards
        .iter()
        .map(|card| {
            card.sources.iter().any(|s| {
                let lower = s.title.to_lowercase();
                [
                    "correction:",
                    "rettifica:",
                    "corrección:",
                    "rectificatif:",
                    "korrektur:",
                    "erratum:",
                ]
                .iter()
                .any(|prefix| lower.starts_with(prefix))
            })
        })
        .collect();
    let mut edges = Vec::new();
    for (i, tokens) in terms.iter().enumerate() {
        let mut candidates = Vec::new();
        let mut indices = index.candidates(tokens, 2);
        // An explainer and a vote can have just one shared policy token.
        let policy: Terms = tokens
            .iter()
            .filter(|s| matches!(s.as_str(), "budget" | "milleproroghe"))
            .cloned()
            .collect();
        if !policy.is_empty() {
            indices.extend(index.candidates(&policy, 1));
            indices.sort_unstable();
            indices.dedup();
        }
        for j in indices {
            let previous = &cards[j];
            #[cfg(test)]
            super::replay::record("thread", &previous.sources, &cards[i].sources, "vetoed");
            if let Some((rank, reason)) = relation(
                tokens,
                &terms[j],
                cards[i].date == previous.date,
                similarity(vectors, &cards[i].sources[0].id, &previous.sources[0].id),
            ) {
                #[cfg(test)]
                super::replay::record("thread", &previous.sources, &cards[i].sources, "outranked");
                // Promote only already qualified relations. A correction label
                // on its own must never link two otherwise unrelated stories.
                let priority = if corrected[i] || corrected[j] {
                    1000
                } else {
                    0
                };
                let milestone = if has(
                    &terms[j],
                    "implementation implemented attuazione aplicacion entrata vigueur inkrafttreten",
                ) {
                    25
                } else {
                    0
                };
                candidates.push((priority + rank + milestone, j, reason));
            }
        }
        candidates.sort_unstable_by(|a, b| b.cmp(a));
        // Reserve strong context from distinct branches of a compound story.
        // On repeated ties keep both the first announcement and recent results.
        let mut chosen = Vec::new();
        let limit = if policy.len() > 1 { 4 } else { 3 };
        for &(rank, j, reason) in &candidates {
            if chosen.len() < limit && !chosen.iter().any(|&(_, _, r)| r == reason) {
                chosen.push((rank, j, reason));
            }
        }
        if policy.len() > 1 {
            for branch in ["budget", "decree"] {
                if chosen.len() < limit
                    && let Some(&first) = candidates
                        .iter()
                        .filter(|x| x.2 == branch && x.0 >= reservation)
                        .min_by_key(|x| {
                            (
                                &cards[x.1].date,
                                &cards[x.1].sources[0].published_at,
                                &cards[x.1].id,
                            )
                        })
                    && !chosen.contains(&first)
                {
                    chosen.push(first);
                }
            }
        }
        if chosen.len() < limit
            && !tokens.contains("budget")
            && let Some(&first) = candidates
                .iter()
                .filter(|x| x.0 >= reservation)
                .min_by_key(|x| x.1)
            && !chosen.contains(&first)
        {
            chosen.push(first);
        }
        for &candidate in &candidates {
            if chosen.len() == limit {
                break;
            }
            if candidate.0 < 1000
                && has(
                    &terms[candidate.1],
                    "reaction reactions comment reactions reacciones reazioni reaktionen",
                )
                && chosen.iter().any(|&(_, other, branch)| {
                    branch == candidate.2
                        && has(
                            &terms[other],
                            "reaction reactions comment reacciones reazioni reaktionen",
                        )
                })
            {
                continue;
            }
            if !chosen.contains(&candidate) {
                chosen.push(candidate);
            }
        }
        #[cfg(test)]
        for &(rank, j, reason) in &candidates {
            if !chosen.contains(&(rank, j, reason)) {
                super::replay::edge(
                    &cards[i],
                    &cards[j],
                    rank,
                    reason,
                    if rank < reservation {
                        "not-reserved"
                    } else {
                        "branch-cap"
                    },
                );
            }
        }
        for (rank, j, reason) in chosen {
            // Reserve the first qualified stage at the final, symmetric cap too.
            // Corrections still take precedence over a branch reservation.
            let initial = policy.len() > 1
                && matches!(reason, "budget" | "decree")
                && rank >= reservation
                && candidates
                    .iter()
                    .filter(|x| x.2 == reason && x.0 >= reservation)
                    .min_by_key(|x| {
                        (
                            &cards[x.1].date,
                            &cards[x.1].sources[0].published_at,
                            &cards[x.1].id,
                        )
                    })
                    .is_some_and(|x| x.1 == j);
            edges.push((rank + if initial { 100 } else { 0 }, i, j, reason));
        }
        index.insert(tokens, i);
    }
    // Score both endpoints before applying the six-link display budget, so
    // early, weaker connections cannot crowd out a later strong update.
    edges.sort_unstable_by(|a, b| b.cmp(a));
    let mut neighbors = vec![vec![]; cards.len()];
    for (_rank, i, j, reason) in edges {
        #[cfg(test)]
        super::replay::edge(
            &cards[i],
            &cards[j],
            _rank,
            reason,
            if neighbors[i].len() < 6 && neighbors[j].len() < 6 {
                "selected"
            } else {
                "endpoint-cap"
            },
        );
        if neighbors[i].len() < 6 && neighbors[j].len() < 6 {
            #[cfg(test)]
            super::replay::record("thread", &cards[j].sources, &cards[i].sources, "selected");
            neighbors[i].push((j, reason));
            neighbors[j].push((i, reason));
        } else {
            // Navigation only. Never count overflow links as evidence or follows.
            for (from, to) in [(i, j), (j, i)] {
                if cards[from].more_history.len() < 24 {
                    let id = cards[to].id.clone();
                    cards[from].more_history.push(id);
                }
            }
        }
    }
    for (i, mut neighbors) in neighbors.into_iter().enumerate() {
        neighbors.sort_unstable_by_key(|&(j, _)| {
            (
                &cards[j].date,
                &cards[j].sources[0].published_at,
                &cards[j].id,
            )
        });
        for (j, reason) in neighbors {
            let order = cards[i].date.cmp(&cards[j].date).then_with(|| {
                let a = &cards[i].sources[0];
                let b = &cards[j].sources[0];
                if a.update_only || b.update_only {
                    std::cmp::Ordering::Equal
                } else {
                    intraday(&a.published_at, &b.published_at)
                }
            });
            let id = cards[j].id.clone();
            cards[i].timeline.push(id.clone());
            let historical = cards[i]
                .sources
                .iter()
                .chain(&cards[j].sources)
                .any(|s| super::retrospective(&s.title));
            let source = cards[i].sources[0].id.clone();
            cards[i].links.push(Link {
                source,
                id,
                reason: reason.into(),
                kind: if historical {
                    "related"
                } else {
                    kind(&terms[i], &terms[j], reason, order)
                }
                .into(),
            });
        }
    }
}

#[test]
fn compound_and_milestone_survive_saturation() {
    let mut cards = Vec::new();
    let mut terms = Vec::new();
    let mut add = |id: &str, words: &str| {
        let date = format!("2026-03-{:02}", cards.len() + 1);
        cards.push(Event {
            id: id.into(),
            date: date.clone(),
            sources: vec![crate::types::Source {
                id: id.into(),
                date,
                ..Default::default()
            }],
            ..Default::default()
        });
        terms.push(
            words
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Terms>(),
        );
    };
    add("origin", "budget irpef");
    add("decree", "milleproroghe cabinet");
    for i in 0..8 {
        add(&format!("reaction{i}"), "budget irpef reaction");
    }
    add("effective", "budget irpef implementation");
    add("compound", "budget camera approves milleproroghe");
    connect(&mut cards, &terms, &Vectors::new());
    let last = cards.last().unwrap();
    for target in ["origin", "decree", "effective"] {
        assert!(last.timeline.iter().any(|id| id == target), "{target}");
    }
    assert!(cards.iter().all(|e| e.timeline.len() <= 6));
    for event in &cards {
        for link in &event.links {
            assert_eq!(link.source, event.sources[0].id);
        }
    }
    assert!(
        last.timeline
            .iter()
            .filter(|id| id.starts_with("reaction"))
            .count()
            <= 1
    );
}
