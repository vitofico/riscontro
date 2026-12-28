//! A reported refusal of entry needs a person, a destination and an outcome.
//! Only infer names from corroborating headlines in the visible edition.
use super::{Event, Match, casualty_count, fold, has, place, stem};
use chrono::NaiveDate;
use std::collections::BTreeMap;

pub(super) fn candidate(h: &str, both: &str) -> Option<Match> {
    if !stem(
        h,
        "return rientr tornare regreso retour ruckkehr einreise border frontier frontera",
    ) && !has(h, "entry|enter|entrada|entree|confine")
    {
        return None;
    }
    if has(
        h,
        "returns to court|return to court|tax return|return on investment|returns to action|returns to training",
    ) {
        return None;
    }
    let country = place(h, "")?;
    let denied = stem(
        h,
        "denied respint interdire refusee negada rechazad scheitert vereitel fallido",
    ) || has(h, "not allowed|refused entry|muss draussen bleiben");
    let (step, rank) = if stem(
        h,
        "riot protests violencia unrest violence scontri proteste",
    ) {
        ("unrest", 1)
    } else if denied && !has(h, "if|could|may|might|would|se|si|wenn|not denied") {
        ("entry-denied", 2)
    } else if has(h, "arrives at|arriva al|llega a|arrive a")
        && stem(h, "border frontier frontera confine")
    {
        ("border", 1)
    } else {
        ("background", 0)
    };
    Some(Match {
        family: format!("return-{country}"),
        step: if step == "unrest"
            && let Some(n) = casualty_count(h)
        {
            format!("unrest-{n}")
        } else {
            step.to_owned()
        },
        rank,
        strong: rank == 2
            && stem(
                both,
                "exil esil premier minister ministre ministr regierungschef leader",
            ),
    })
}

type Member = (NaiveDate, usize, Match);

fn names(title: &str) -> Vec<(String, String)> {
    let words = title
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    words
        .windows(2)
        .filter_map(|pair| {
            if !pair
                .iter()
                .all(|w| w.starts_with(char::is_uppercase) && w.chars().count() >= 3)
            {
                return None;
            }
            let (first, last) = (fold(pair[0]), fold(pair[1]));
            let phrase = format!("{first} {last}");
            if last.chars().count() < 4
                || place(&phrase, "").is_some()
                || stem(
                    &phrase,
                    "prime premier minister president former return border entry denied exile live",
                )
            {
                return None;
            }
            Some((first, last))
        })
        .collect()
}

// Two visible outlets must name the same person in a report of refusal.
// A preview can only join a nearby, corroborated outcome. The common
// grouping pass rechecks the outlets within each three-day window.
pub(super) fn resolve(members: Vec<Member>, events: &[Event]) -> Vec<Member> {
    let mut anchors = BTreeMap::<_, Vec<_>>::new();
    for (day, i, item) in &members {
        if item.strong && item.step == "entry-denied" {
            let s = &events[*i].sources[0];
            for name in names(&s.title) {
                anchors
                    .entry(name)
                    .or_default()
                    .push((*day, s.outlet.to_lowercase()));
            }
        }
    }
    anchors.retain(|_, sources| sources.len() >= 2);
    members
        .into_iter()
        .filter_map(|(day, i, mut item)| {
            let title = &events[i].sources[0].title;
            let h = fold(title);
            let mut matches = anchors.iter().filter(|((_, surname), sources)| {
                if !has(&h, surname) {
                    return false;
                }
                let mut nearby = sources
                    .iter()
                    .filter(|(d, _)| (*d - day).num_days().abs() <= 2);
                let Some((_, outlet)) = nearby.next() else {
                    return false;
                };
                nearby.any(|(_, other)| other != outlet)
            });
            let ((first, last), _) = matches.next()?;
            if matches.next().is_some() || names(title).iter().any(|(f, l)| l == last && f != first)
            {
                return None;
            }
            item.strong &= item.step == "entry-denied" && has(&h, &format!("{first} {last}"));
            item.family.push_str(&format!("-{first}-{last}"));
            Some((day, i, item))
        })
        .collect()
}
