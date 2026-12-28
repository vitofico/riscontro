//! Optional time-bounded navigation hints. Do not merge article identities,
//! change evidence versions or infer an independent reporting origin.
use super::{Index, Signature, Terms, matching};
use crate::{
    live::{Vectors, similarity},
    types::Event,
};

// Below the strongest range, require another concrete clue beyond
// the common headline words. Compare only locally available excerpts.
fn supporting_detail(lead: &Signature, other: &Signature, excerpt: &str) -> bool {
    let details = other
        .words
        .difference(&lead.words)
        .filter(|w| w.len() >= 5 && matching::specific(w))
        .collect::<Vec<_>>();
    if details.len() < 2 {
        return false;
    }
    let words: Terms = excerpt
        .split(|c: char| !c.is_alphabetic())
        .map(super::normalized)
        .collect();
    details
        .into_iter()
        .filter(|w| words.contains(*w))
        .take(2)
        .count()
        == 2
}

fn equivalent(a: &Signature, b: &Signature, rare: &Terms) -> bool {
    if (a.day - b.day).num_days().abs() > 1
        || a.names.is_disjoint(&b.names)
        || a.time
            .zip(b.time)
            .is_none_or(|(x, y)| x.abs_diff(y) > 12 * 3600)
        || a.numbers != b.numbers
        || a.conflicting_actions(b)
        || [
            "opens",
            "closes",
            "reopens",
            "closed",
            "cancelled",
            "delayed",
            "released",
            "arrested",
            "denies",
            "confirmed",
            "apre",
            "chiude",
            "cierra",
            "ouvre",
            "ferme",
            "offnet",
            "schliesst",
        ]
        .iter()
        .any(|w| a.words.contains(*w) != b.words.contains(*w))
        || (!a.names.is_subset(&b.names)
            && !b.names.is_subset(&a.names)
            && a.names.intersection(&b.names).count() < 2)
        || matching::conflict(&a.terms, &b.terms)
        || matching::different_subject(&a.terms, &b.terms)
        || a.terms
            .symmetric_difference(&b.terms)
            .any(|s| s.contains(':'))
    {
        return false;
    }
    // A name alone (or two politicians' names) is not an event.
    let details = a
        .words
        .intersection(&b.words)
        .filter(|&w| {
            w.chars().count() >= 5
                && rare.contains(w)
                && a.terms.contains(w)
                && b.terms.contains(w)
                && matching::specific(w)
                && !matches!(
                    w.as_str(),
                    "remarks"
                        | "rejects"
                        | "calls"
                        | "dichiara"
                        | "afirma"
                        | "declares"
                        | "smentisce"
                )
                && !a.names.contains(w)
                && !b.names.contains(w)
        })
        .count();
    // In German ordinary nouns are capitalized as well. A distinctive
    // shared phrase can supply the missing action clue.
    let phrase = !a.phrases.is_disjoint(&b.phrases)
        && a.names
            .intersection(&b.names)
            .any(|w| w.len() >= 10 && rare.contains(w));
    let shared = a.terms.intersection(&b.terms).count();
    let named = a.names.intersection(&b.names).any(|w| rare.contains(w));
    (details >= 2 || details >= 1 && named || phrase)
        && shared >= 3
        && shared * 3 >= a.terms.len().min(b.terms.len())
}

pub(crate) fn suggest(cards: &mut [Event], vectors: &Vectors) {
    if vectors.is_empty() {
        return;
    }
    let mut keys = Vec::new();
    let mut frequency = std::collections::HashMap::<String, usize>::new();
    for (i, e) in cards.iter().enumerate() {
        let [s] = e.sources.as_slice() else { continue };
        if !vectors.contains_key(&s.id)
            || !crate::research::searchable(s)
            || s.retrospective
            || e.claims.iter().any(|c| c.kind == "correction")
        {
            continue;
        }
        let Some(sig) = Signature::new(s, None) else {
            continue;
        };
        if sig.names.is_empty()
            || sig.any(&[
                "correction",
                "rettifica",
                "korrektur",
                "correccion",
                "rectificatif",
                "smentita",
                "retraction",
            ])
        {
            continue;
        }
        for word in &sig.words {
            *frequency.entry(word.clone()).or_default() += 1;
        }
        keys.push((i, sig));
    }
    let rare = frequency
        .into_iter()
        .filter_map(|(w, n)| (n <= 12).then_some(w))
        .collect();
    keys.sort_by_key(|(i, _)| &cards[*i].id);
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut index = Index::default();
    for (n, (i, a)) in keys.iter().enumerate() {
        let s = &cards[*i].sources[0];
        let found = index.candidates(&a.terms, 3).into_iter().find(|&k| {
            let group = &groups[k];
            group.len() < 8
                && group.iter().all(|&m| {
                    let (j, b) = &keys[m];
                    let t = &cards[*j].sources[0];
                    if t.outlet == s.outlet || !equivalent(a, b, &rare) {
                        return false;
                    }
                    let score = similarity(vectors, &s.id, &t.id);
                    score >= 0.91
                        || score >= 0.875
                            && (a.terms.intersection(&b.terms).count() >= 5
                                || supporting_detail(a, b, &s.text)
                                || supporting_detail(b, a, &t.text))
                })
        });
        if let Some(k) = found {
            groups[k].push(n)
        } else {
            index.insert(&a.terms, groups.len());
            groups.push(vec![n]);
        }
    }
    for group in groups.into_iter().filter(|g| g.len() > 1) {
        let members = group.iter().map(|&n| keys[n].0).collect::<Vec<_>>();
        crate::episodes::mark_repeats(cards, &members);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{episodes, types::Source};
    fn card(id: &str, title: &str) -> Event {
        Event {
            id: id.into(),
            date: "2026-03-01".into(),
            sources: vec![Source {
                id: id.into(),
                outlet: id.into(),
                lang: "en".into(),
                title: title.into(),
                date: "2026-03-01".into(),
                published_at: "2026-03-01T10:00:00Z".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    const MAIN: &str = "Norvale council opens riverside railway station";
    const COPY: &str = "Norvale opens new riverside railway station";
    fn vectors() -> Vectors {
        ["a", "b", "c"]
            .into_iter()
            .map(|id| (id.to_owned(), vec![1.0, 0.0]))
            .collect()
    }
    #[test]
    fn repeat_keeps_evidence_and_respects_visible_sources() {
        let mut rows = vec![card("a", MAIN), card("b", COPY)];
        suggest(&mut rows, &Vectors::new());
        assert!(rows.iter().all(|e| e.episode.is_none()));
        suggest(&mut rows, &vectors());
        episodes::annotate(&mut rows);
        assert!(rows[0].episode.as_ref().unwrap().same_report());
        let related = episodes::context(&rows[0], &rows);
        assert_eq!(related[0].id, "b");
        let leads =
            crate::native::with_developments(crate::native::topic(&rows[0]).unwrap(), &related);
        assert_eq!(leads[1]["development"], false);
        assert_eq!(rows[0].sources.len(), 1);
        rows.remove(0);
        episodes::annotate(&mut rows);
        assert!(rows[0].episode.is_none());
    }
    #[test]
    fn shared_names_high_scores_and_conflicting_updates_are_not_enough() {
        for (a, b) in [
            (MAIN, "Norvale council closes riverside railway station"),
            (MAIN, "Correction: Norvale opens riverside railway station"),
            (
                "Norvale airport opens terminal 3",
                "Norvale airport opens terminal 4",
            ),
            (
                "Norvale opens new station in Eastmere",
                "Norvale opens new station in Westmere",
            ),
            (
                "Norvale rejects remarks about trade",
                "Norvale rejects remarks about invasion",
            ),
            (
                "Norvale searchers rescued missing climbers",
                "Norvale searchers report missing climbers",
            ),
        ] {
            let mut rows = [card("a", a), card("b", b)];
            suggest(&mut rows, &vectors());
            assert!(rows.iter().all(|e| e.episode.is_none()), "{a} and {b}");
        }
        for change in 0..6 {
            let mut rows = [card("a", MAIN), card("b", COPY)];
            let s = &mut rows[1].sources[0];
            match change {
                0 => s.outlet = "a".into(),
                1 => s.private_preview = "private".into(),
                2 => s.local_only = true,
                3 => s.social = true,
                4 => s.published_at = "2026-03-01T23:00:00Z".into(),
                _ => s.clipped_title = true,
            }
            suggest(&mut rows, &vectors());
            assert!(rows.iter().all(|e| e.episode.is_none()));
        }
    }
    #[test]
    fn borderline_scores_require_support_beyond_the_common_words() {
        let mut vecs = vectors();
        vecs.insert("b".into(), vec![0.88, 0.475]);
        let mut rows = [
            card("a", "Norvale festival launches autumn programme"),
            card("b", "Norvale festival launches autumn riverside concerts"),
        ];
        suggest(&mut rows, &vecs);
        assert!(rows.iter().all(|e| e.episode.is_none()));
        rows[0].sources[0].text = "The riverside concerts will run until November.".into();
        suggest(&mut rows, &vecs);
        assert!(rows.iter().all(|e| e.episode.is_some()));
    }
    #[test]
    fn no_transitive_bridge_and_no_input_order_effect() {
        let mut vecs = vectors();
        vecs.insert("a".into(), vec![0.94, 0.341]);
        vecs.insert("c".into(), vec![0.94, -0.341]);
        let mut rows = [card("a", MAIN), card("b", COPY), card("c", MAIN)];
        for _ in 0..2 {
            suggest(&mut rows, &vecs);
            for row in &mut rows {
                assert_eq!(row.episode.take().is_some(), row.id != "c");
            }
            rows.reverse();
        }
    }
}
