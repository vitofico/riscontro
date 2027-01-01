//! Match explicitly stated rate changes for edition navigation only.
use super::{Event, Reporting, Source, live, usable};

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
    let mut reports = event.sources.iter().filter(|s| usable(s));
    let source = reports.next()?;
    if let Some(rate) = explicit_change(source) {
        return Some(rate);
    }

    // An announcement may replace the original wire as the headline.
    // It names the market and target but need not name the jurisdiction
    // or direction. Require two independent originals in this event to
    // establish those facts. Never add these sources to a claim.
    let (speaker, rest) = source.title.split_once(" announces ")?;
    if source.lang != "en"
        || speaker.is_empty()
        || !speaker.chars().all(char::is_alphabetic)
        || !eligible(source)
    {
        return None;
    }
    // A named country or acronym cannot silently change to another actor.
    let jurisdiction = speaker.chars().all(char::is_uppercase)
        || live::places::word(&speaker.to_lowercase()).is_some();
    let rest = rest.to_lowercase();
    let (amount, subject) = rest.split_once("% ")?;
    let target: u32 = amount.parse().ok()?;
    let subject = if let Some((main, reaction)) = subject.split_once(';') {
        let (person, warning) = reaction.trim().split_once(" warns of ")?;
        if !person.chars().all(char::is_alphabetic)
            || !matches!(
                warning,
                "response" | "retaliation" | "reprisals" | "countermeasures"
            )
        {
            return None;
        }
        main
    } else {
        subject
    };
    let market = market_words(&subject.replace(", auto parts", " and auto parts"))?;
    let mut origins = Reporting::default();
    let mut consensus: Option<RateChange> = None;
    for report in reports.filter(|s| {
        s.lang == "en"
            && s.date == source.date
            && eligible(s)
            && !s.primary
            && s.joint_agencies.is_empty()
    }) {
        let Some(mut rate) = explicit_change(report) else {
            continue;
        };
        if rate.target != target
            || rate.market != market
            || (jurisdiction && !speaker.eq_ignore_ascii_case(&rate.actor))
        {
            return None;
        }
        if let Some(prior) = &consensus {
            if !prior.matches(&rate) {
                return None;
            }
            rate.previous = rate.previous.or(prior.previous);
        }
        origins.add(&report.outlet, &report.origin);
        consensus = Some(rate);
    }
    consensus.filter(|_| origins.count() >= 2)
}

fn eligible(source: &Source) -> bool {
    !source.local_only()
        && !source.clipped_title
        && !source.update_only
        && !source.title.contains('?')
        && !crate::verification::is_correction(source)
}

fn explicit_change(source: &Source) -> Option<RateChange> {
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
    Some(RateChange {
        actor: actor.to_owned(),
        market: market_words(market)?,
        increase: Some(increase),
        target,
        previous,
    })
}

fn market_words(market: &str) -> Option<Vec<String>> {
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
    Some(market.into_iter().map(str::to_owned).collect())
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
                Some((label, name)) if label == name || trade_label(label) => name,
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

// Keep a section heading distinct from a denial or a conditional claim.
fn trade_label(label: &str) -> bool {
    let subject = match label.split_once(' ') {
        Some((owner, topic)) if owner.ends_with('s') && owner.chars().all(char::is_alphabetic) => {
            topic
        }
        Some(_) => return false,
        None => label,
    };
    matches!(subject, "handelsstreit" | "zollkrieg" | "zollstreit")
}

// A rise at the pump after a discount expires is distinct from coverage
// of queues, proposed tax cuts or the discount itself. Require the price
// movement in the original headline and the expiry and timing up front.
pub(super) struct PumpRise {
    cents: Option<(u32, u32)>,
}

impl PumpRise {
    pub(super) fn reported(event: &Event) -> Option<Self> {
        let s = event.sources.iter().find(|s| usable(s))?;
        if s.lang != "de" || s.local_only() || s.text.is_empty() {
            return None;
        }
        let title = crate::live::normalized_title(&s.title);
        let words = title
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>();
        let rise = words
            .windows(2)
            .any(|w| matches!(w, ["spritpreise", "steigen" | "explodieren"]))
            || words
                .windows(4)
                .any(|w| w == ["preissprung", "an", "den", "zapfsaulen"]);
        // The expiry can be past even when the price rise is still a
        // forecast. Check the headline separately from the opening.
        if !rise
            || words.iter().any(|w| {
                w.starts_with("nachst")
                    || w.starts_with("kommend")
                    || matches!(
                        *w,
                        "ab" | "erst"
                            | "bald"
                            | "demnachst"
                            | "kunftig"
                            | "spater"
                            | "erwartet"
                            | "voraussichtlich"
                            | "wohl"
                            | "sollen"
                            | "werden"
                    )
            })
        {
            return None;
        }
        let text = crate::live::normalized_title(&s.text);
        let opening = text.split('.').next()?;
        let expiry = words
            .windows(3)
            .any(|w| w == ["ende", "des", "tankrabatts"])
            || words.windows(2).any(|w| w == ["tankrabatt", "vorbei"])
            || opening.contains("ist der tankrabatt geschichte");
        if !expiry
            || !(opening.contains("seit mitternacht")
                || opening.contains("nach mitternacht")
                || opening.contains("mit dem jahreswechsel"))
        {
            return None;
        }
        let report = format!("{title} {text}");
        if report.contains('?')
            || event.claims.iter().any(|c| c.kind == "correction")
            || event.places.iter().any(|p| p != "DE")
            || report.split(|c: char| !c.is_alphabetic()).any(|w| {
                crate::live::places::word(w).is_some_and(|p| p != "germany")
                    || matches!(
                        w,
                        "nicht"
                            | "kein"
                            | "keine"
                            | "dementi"
                            | "korrektur"
                            | "richtigstellung"
                            | "berichtigung"
                            | "korrigiert"
                            | "erratum"
                            | "falschmeldung"
                            | "prognose"
                            | "vor"
                            | "falls"
                            | "droht"
                            | "wurden"
                            | "konnten"
                            | "morgen"
                            | "gestern"
                            | "fallen"
                            | "sinken"
                    )
            })
        {
            return None;
        }
        // Only accept an explicit delta. Don't interpret a price level,
        // decimal fraction, or another figure as a comparable change.
        let mut cents = None;
        let words = report
            .split_whitespace()
            .map(|w| w.trim_end_matches(['.', ',', ':']))
            .collect::<Vec<_>>();
        for (i, w) in words.iter().enumerate() {
            if *w == "cent" {
                if cents.is_some() {
                    return None;
                }
                let (low, high) = match &words[..i] {
                    [.., "um", lo, "bis", hi] => (lo.parse().ok()?, hi.parse().ok()?),
                    [.., "um", "rund", n] | [.., "um", n] => {
                        let amount = n.parse().ok()?;
                        (amount, amount)
                    }
                    _ => return None,
                };
                if low == 0 || low > high {
                    return None;
                }
                cents = Some((low, high));
            } else if w.chars().any(|c| c.is_ascii_digit())
                && !w
                    .strip_suffix("-uhr-regel")
                    .is_some_and(|hour| hour.parse::<u8>().is_ok_and(|h| h < 24))
                && !matches!(&words[i + 1..], ["cent", ..] | ["bis", _, "cent", ..])
            {
                return None;
            }
        }
        Some(Self { cents })
    }

    pub(super) fn overlaps(&self, other: &Self) -> bool {
        self.cents.is_some() && other.cents.is_some() && self.compatible(other)
    }

    pub(super) fn compatible(&self, other: &Self) -> bool {
        match (self.cents, other.cents) {
            (Some((a, b)), Some((x, y))) => a <= y && x <= b,
            _ => true,
        }
    }
}
