//! Match explicitly stated rate changes for edition navigation only.
use super::{Event, usable};

// A rate decision can be reported in active or future form. Only group
// explicit changes to the same rate by the same actor for the same market.
// This is a navigation hint, never a new evidence or citation relationship.
pub(super) struct RateChange {
    actor: String,
    market: Vec<String>,
    increase: Option<bool>,
    target: u32,
    previous: Option<u32>,
}

pub(super) fn rate_change(event: &Event) -> Option<RateChange> {
    let source = event.sources.iter().find(|s| usable(s))?;
    let title = &source.title;
    if source.local_only() || title.contains('?') {
        return None;
    }
    if source.lang == "de" {
        return german_tariff(title, &source.text);
    }
    if source.lang != "en" {
        return None;
    }
    let lower = title.to_lowercase();
    if !lower.contains('%') && !lower.contains(" percent") {
        return None;
    }
    let (main, tail) = lower.split_once(',').unwrap_or((&lower, ""));
    // Only trim an explanatory clause, never a second figure or a reversal.
    if !tail.is_empty()
        && (!tail.split_whitespace().next()?.ends_with("ing")
            || tail.chars().any(|c| c.is_ascii_digit())
            || tail.split_whitespace().any(|w| {
                matches!(
                    w,
                    "not" | "denying" | "but" | "instead" | "canceling" | "reversing"
                )
            }))
    {
        return None;
    }
    // Percentages may share a unit in “from A to B percent”. Never
    // assume a unit when the target is missing one or accept a delta.
    let percent = |s: &str| {
        s.strip_suffix('%')
            .or_else(|| s.strip_suffix(" percent"))
            .and_then(|n| n.parse::<u32>().ok())
    };
    let (left, right) = main.rsplit_once(" to ")?;
    let (body, target, previous) = if let Some((target, before)) = right.split_once(" from ") {
        (left, percent(target)?, Some(percent(before)?))
    } else if let Some((body, before)) = left.rsplit_once(" from ") {
        let before = percent(before).or_else(|| before.parse::<u32>().ok())?;
        (body, percent(right)?, Some(before))
    } else {
        (left, percent(right)?, None)
    };
    let (actor, rest) = body.split_once(' ')?;
    let (market, increase) = if let Some(subject) = rest.strip_prefix("says ") {
        let (subject, verb) = subject.rsplit_once(" to ")?;
        (
            subject,
            match verb {
                "rise" | "increase" => true,
                "fall" | "decrease" => false,
                _ => return None,
            },
        )
    } else {
        let (verb, subject) = rest.split_once(' ')?;
        (
            subject,
            match verb {
                "raises" | "increases" | "hikes" => true,
                "cuts" | "reduces" | "lowers" => false,
                _ => return None,
            },
        )
    };
    if previous.is_some_and(|from| from == target || (from < target) != increase) {
        return None;
    }
    let mut market = market
        .split_whitespace()
        .map(|w| match w {
            "tariff" => "tariffs",
            "auto" | "autos" | "vehicles" | "cars" => "vehicle",
            _ => w,
        })
        .collect::<Vec<_>>();
    if market.ends_with(&["vehicle", "and", "vehicle", "parts"]) {
        market.truncate(market.len() - 3);
    }
    if market.len() < 4 || !matches!(market[0], "tariffs" | "tax" | "duties") || market[1] != "on" {
        return None;
    }
    Some(RateChange {
        actor: actor.to_owned(),
        market: market.into_iter().map(str::to_owned).collect(),
        increase: Some(increase),
        target,
        previous,
    })
}

impl RateChange {
    pub(super) fn key(&self) -> (&str, &[String], u32) {
        (&self.actor, &self.market, self.target)
    }

    pub(super) fn matches(&self, other: &Self) -> bool {
        self.key() == other.key()
            && !matches!((self.increase, other.increase), (Some(x), Some(y)) if x != y)
            && !matches!((self.previous, other.previous), (Some(x), Some(y)) if x != y)
    }
}

// German headlines can name the duty as a compound word or put its
// amount in the opening sentence. In the latter case the opening must
// repeat the same actor, action and product as the headline.
fn german_tariff(title: &str, text: &str) -> Option<RateChange> {
    let title = title.to_lowercase();
    let headline = if let Some((prefix, claim)) = title.split_once(" – ") {
        if prefix.split_whitespace().any(|w| {
            matches!(
                w,
                "falsch" | "falschmeldung" | "gerücht" | "dementi" | "nicht" | "kein"
            )
        }) || prefix.chars().any(|c| c.is_ascii_digit())
        {
            return None;
        }
        claim
    } else {
        &title
    };
    let (actor, goods, target, previous, increase) =
        if let Some((actor, change)) = headline.split_once(" kündigen ") {
            let actor = match actor.split_once(": ") {
                Some((label, name)) if label == name => name,
                Some(_) => return None,
                None => actor,
            };
            let (rate, goods) = change
                .strip_suffix(" an")?
                .split_once("-prozent-zoll auf ")?;
            (actor, goods.to_owned(), rate.parse().ok()?, None, None)
        } else {
            let (actor, subject) = headline.split_once(" erhöhen zölle auf ")?;
            let opening = text
                .split_once('.')
                .map_or(text, |(first, _)| first)
                .to_lowercase();
            let (change, action) = opening.strip_prefix("von ")?.split_once(" prozent: ")?;
            let (from, to) = change.split_once(" auf ")?;
            let previous: u32 = from.parse().ok()?;
            let target = to.parse().ok()?;
            let goods = action
                .strip_prefix("die ")
                .unwrap_or(action)
                .strip_prefix(actor)?
                .strip_prefix(" erhöhen die zölle auf ")?;
            let product = goods.split_whitespace().next()?;
            // Only accept regular demonyms whose stem can be verified
            // against the country in the sentence (Japan, Kanada, etc.).
            let country = goods.split_once(" aus ")?.1;
            let stem = country.strip_suffix('a').unwrap_or(country);
            if previous >= target
                || stem.chars().count() < 4
                || subject != format!("{stem}ische {product}")
            {
                return None;
            }
            (actor, goods.to_owned(), target, Some(previous), Some(true))
        };
    let (product, country) = goods.split_once(" aus ")?;
    // Include only a matching parts compound, never an unrelated second product.
    let product = match product.split_once(" und ") {
        Some((main, parts)) if parts.strip_suffix("teile") == Some(main.trim_end_matches('s')) => {
            main
        }
        Some(_) => return None,
        None => product,
    };
    if ![actor, product, country]
        .iter()
        .all(|word| !word.is_empty() && word.chars().all(char::is_alphabetic))
    {
        return None;
    }
    Some(RateChange {
        actor: actor.to_owned(),
        market: vec!["zoll".into(), product.to_owned(), country.to_owned()],
        target,
        previous,
        increase,
    })
}
