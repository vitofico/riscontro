//! Secondary pass for likely translations. All inputs are already collected
//! headlines and permitted excerpts. A cosine score can retrieve candidates
//! but cannot establish a relationship or an additional reporting origin.
use super::{Partition, Source, Terms, Vectors, matching, similarity, terms};
use chrono::NaiveDate;
use std::collections::BTreeMap;

pub fn order_sources(sources: &mut [Source], lang: &str) {
    sources.sort_by(|a, b| {
        let rank = |s: &Source| {
            (
                s.lang != lang,
                s.format == "video" || s.url.contains("/video/"),
                s.primary,
            )
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| b.published_at.cmp(&a.published_at))
            .then_with(|| a.id.cmp(&b.id))
    });
}

pub(super) fn add_source(group: &mut Vec<Source>, mut item: Source) {
    let s = &item;
    // An uncredited copy may arrive before the item carrying the
    // wire credit. Resolve the whole duplicate set together so a
    // later rewrite from that agency cannot count as a new origin.
    let normalized = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let title = normalized(&s.title);
    let duplicate = |old: &Source| {
        (!title.is_empty() && title == normalized(&old.title))
            || old.title.eq_ignore_ascii_case(&s.title)
            || (!old.text.is_empty() && old.text == s.text)
    };
    if let Some(first) = group.iter().find(|old| duplicate(old)) {
        let wire = [
            "Reuters",
            "ANSA",
            "AFP",
            "EFE",
            "Associated Press",
            "dpa",
            "Adnkronos",
            "Europa Press",
        ];
        let mut credits = std::iter::once(s)
            .chain(group.iter().filter(|old| duplicate(old)))
            .map(|report| report.origin.as_str())
            .filter(|origin| wire.contains(origin));
        let canonical = match credits.next() {
            Some(name) if credits.all(|other| other == name) => name,
            Some(_) => "unknown",
            None => &first.origin,
        }
        .to_owned();
        for old in group.iter_mut().filter(|old| duplicate(old)) {
            old.origin.clone_from(&canonical);
        }
        item.origin = canonical;
    }
    group.push(item);
}
pub(super) mod coverage;
mod lexicon;

pub(super) fn headline(title: &str) -> Terms {
    let mut keys = lexicon::tokens(title);
    let lower = title.to_lowercase();
    if lower.contains("madrid")
        && [
            "italian official",
            "portavoz italiano",
            "funzionario italiano",
            "responsable italien",
            "italienischer sprecher",
        ]
        .iter()
        .any(|label| lower.contains(label))
        && !lower
            .split_whitespace()
            .any(|w| matches!(w, "italy" | "italia" | "italie" | "italien"))
    {
        keys.remove("italy");
        keys.insert("spain".into());
    }
    if keys.contains("budget") {
        let words: Vec<_> = lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        for pair in words.windows(2) {
            if matches!(pair[0], "budget" | "bilancio" | "presupuesto" | "haushalt")
                && pair[1]
                    .parse::<u16>()
                    .is_ok_and(|y| (2000..=2100).contains(&y))
            {
                keys.insert(format!("bill:budget:{}", pair[1]));
            }
        }
    }
    if keys.contains("badalona")
        && (lower.contains("palau olimpic") || lower.contains("palau olímpic"))
    {
        keys.insert("barcelona".into());
    }
    // Containment supports a regional caption paired to a national report.
    // The country alone never establishes an incident.
    for (region, country) in [
        ("chiapas", "mexico"),
        ("texas", "america"),
        ("california", "america"),
        ("paris", "france"),
        ("badalona", "spain"),
        ("badajoz", "spain"),
        ("bilbao", "spain"),
    ] {
        if keys.contains(region) {
            keys.insert(country.into());
        }
    }
    keys
}

fn eligible(group: &[Source]) -> bool {
    let first = &group[0];
    !first.primary
        && !first.origin.is_empty()
        && group.iter().all(|s| {
            !s.primary && !s.clipped_title && s.origin == first.origin && s.outlet == first.outlet
        })
}

fn translation(
    a: &Source,
    b: &Source,
    left: &Terms,
    right: &Terms,
    vectors: &Vectors,
) -> Option<usize> {
    if a.lang == b.lang
        || matching::conflict(left, right)
        || matching::different_subject(left, right)
        // Different casualty units are not translation evidence. Actual
        // evolving reports may still join via the same-day incident rules.
        || left.symmetric_difference(right).any(|s| s.contains(':'))
    {
        return None;
    }
    // Retrieve within the newsroom before applying a headline overlap gate.
    let score = similarity(vectors, &a.id, &b.id);
    let common = left.intersection(right).count();
    let shorter = left.len().min(right.len());
    let longer = left.len().max(right.len());
    if common < 2 && score < 0.88 {
        return None;
    }
    let shared_body = if !a.text.is_empty() && !b.text.is_empty() {
        terms(&a.text)
            .intersection(&terms(&b.text))
            .filter(|s| s.len() > 3 && !left.contains(*s) && !right.contains(*s))
            .count()
    } else {
        0
    };
    // A translated title can stand alone if almost all its concepts agree.
    // For short or ambiguous titles require independent clues in the body.
    let close = common >= 4 && common * 4 >= shorter * 3 && common * 2 >= longer;
    let corroborated = common >= 2 && common * 2 >= shorter && shared_body >= 3;
    let semantic = score >= 0.88 && ((common >= 3 && common * 2 >= shorter) || shared_body >= 4);
    (close || corroborated || semantic)
        .then_some(common * 10 + shared_body.min(10) + (score * 10.) as usize)
}

pub(super) fn translations(
    groups: impl Iterator<Item = (Terms, Vec<Source>)>,
    vectors: &Vectors,
    pivot: &super::Pivot,
) -> Partition {
    // Bounded per-newsroom index. Match across the day cache so a late
    // translation doesn't invalidate unrelated days. Keep earliest date
    // for the original story and every variant's own publication date.
    let mut result = Partition::new();
    let mut titles = std::collections::HashMap::new();
    let mut outlets = BTreeMap::<String, Vec<(NaiveDate, usize)>>::new();
    for (tokens, mut group) in groups {
        let Ok(day) = group[0].date.parse::<NaiveDate>() else {
            result.push((tokens, group));
            continue;
        };
        if !eligible(&group) {
            result.push((tokens, group));
            continue;
        }
        for source in &group {
            titles.insert(source.id.clone(), headline(&source.title));
        }
        let candidates = outlets.entry(group[0].outlet.clone()).or_default();
        let best = candidates
            .iter()
            .rev()
            .take(64)
            .take_while(|(d, _)| (day - *d).num_days() <= 2)
            .filter_map(|&(_, i)| {
                let (_, existing) = &result[i];
                #[cfg(test)]
                super::replay::record("translation", existing, &group, "vetoed");
                if existing.len() + group.len() > 8 || existing[0].origin != group[0].origin {
                    return None;
                }
                let mut rank = usize::MAX;
                for a in existing {
                    for b in &group {
                        if a.lang == b.lang {
                            return None;
                        }
                        if a.translations.contains(&super::digest(&b.url))
                            || b.translations.contains(&super::digest(&a.url))
                        {
                            continue;
                        }
                        rank =
                            rank.min(translation(a, b, &titles[&a.id], &titles[&b.id], vectors)?);
                    }
                }
                #[cfg(test)]
                super::replay::record("translation", existing, &group, "outranked");
                Some((rank, i))
            })
            .max();
        if let Some((_, i)) = best {
            #[cfg(test)]
            super::replay::record("translation", &result[i].1, &group, "selected");
            result[i].0.extend(tokens);
            result[i].1.append(&mut group);
        } else {
            candidates.push((day, result.len()));
            result.push((tokens, group));
        }
    }
    coverage::combine(result, pivot)
}

#[cfg(test)]
mod tests;
