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
        "riot protests violencia unrest violence scontri proteste revueltas",
    ) {
        ("unrest", 1)
    } else if has(h, "barred at the border|denied entry|refused entry")
        && has(h, "vows to try again|plans to try again")
    {
        ("retry-announced", 1)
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

// Two visible outlets must name the same person in a report of refusal.
// A preview can only join a nearby, corroborated outcome. The common
// grouping pass rechecks the outlets within each three-day window.
pub(super) fn resolve(members: Vec<Member>, events: &[Event]) -> Vec<Member> {
    let mut anchors = BTreeMap::<_, Vec<_>>::new();
    for (day, i, item) in &members {
        if item.strong && item.step == "entry-denied" {
            let s = &events[*i].sources[0];
            for name in super::person_names(&s.title) {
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
            let ((first, last), sources) = matches.next()?;
            if matches.next().is_some()
                || super::person_names(title)
                    .iter()
                    .any(|(f, l)| l == last && f != first)
            {
                return None;
            }
            item.strong &= item.step == "entry-denied" && has(&h, &format!("{first} {last}"));
            item.family.push_str(&format!("-{first}-{last}"));
            // Group a follow-up with the most recent corroborated refusal.
            // Keep the real article date for sorting and reading checkpoints.
            let group_day = if item.step == "retry-announced" {
                let latest = sources
                    .iter()
                    .map(|(d, _)| *d)
                    .filter(|d| *d <= day)
                    .max()?;
                if (day - latest).num_days() > 2 {
                    return None;
                }
                latest
            } else {
                day
            };
            Some((group_day, i, item))
        })
        .collect()
}
