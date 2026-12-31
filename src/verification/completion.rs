//! A completed bilateral prisoner exchange is symmetric. Match the entire
//! assertion and both countries in original-language prose. A proposal,
//! accusation, ordinal, per-side count or other qualifier is a different claim.
use super::*;
use crate::live::{normalized_title, places};

fn country(name: &str) -> Option<&'static str> {
    if !name.starts_with(char::is_uppercase) || !name.chars().all(char::is_alphabetic) {
        return None;
    }
    let word = normalized_title(name);
    let key = places::word(&word)?;
    places::names(key)
        .split('|')
        .any(|n| n == word)
        .then_some(key)
}

pub(super) struct Exchange([&'static str; 2]);

impl Exchange {
    pub(super) fn parse(headline: &str, lang: &str) -> Option<Self> {
        let (join, verb) = match lang {
            "de" => (" und ", " beenden Gefangenenaustausch"),
            "en" => (" and ", " complete prisoner exchange"),
            "it" => (" e ", " completano lo scambio di prigionieri"),
            "es" => (" y ", " completan el intercambio de prisioneros"),
            "fr" => (" et ", " terminent un échange de prisonniers"),
            _ => return None,
        };
        let (section, claim) = match headline.split_once(": ") {
            Some((s, t)) if lang == "de" => (Some(s.strip_prefix("Krieg in der ")?), t),
            Some(_) => return None,
            None => (None, headline),
        };
        let (a, b) = claim.strip_suffix(verb)?.split_once(join)?;
        if section.is_some_and(|s| s != a && s != b) {
            return None;
        }
        let mut pair = [country(a)?, country(b)?];
        pair.sort();
        (pair[0] != pair[1]).then_some(Self(pair))
    }

    pub(super) fn candidate(&self, lead: &Source, s: &Source) -> bool {
        if s.lang != "en" || !has(&s.title, "exchange") || s.title.contains('?') {
            return false;
        }
        if !super::contemporaries(lead, s) {
            return false;
        }
        let mut pair = s
            .title
            .split(|c: char| !c.is_alphabetic())
            .filter_map(country)
            .collect::<Vec<_>>();
        pair.sort();
        pair == self.0
    }

    pub(super) fn confirmed(&self, s: &Source) -> bool {
        let Some((a, rest)) = s.text.split_once(" and ") else {
            return false;
        };
        let Some((b, _)) = rest.split_once(' ') else {
            return false;
        };
        let (Some(left), Some(right)) = (country(a), country(b)) else {
            return false;
        };
        let mut pair = [left, right];
        pair.sort();
        if pair != self.0 {
            return false;
        }
        let direct = format!("{a} and {b} complete prisoner exchange");
        let counts = numbers(&s.text);
        if counts.is_empty() {
            return s.title == direct
                && ["a prisoner exchange", "a prisoner-of-war exchange"]
                    .iter()
                    .any(|kind| {
                        s.text.trim_end_matches('.') == format!("{a} and {b} have completed {kind}")
                    });
        }
        let [n] = counts.as_slice() else {
            return false;
        };
        if !n.parse::<u32>().is_ok_and(|v| v > 0)
            || !exchange(&format!("{a} and {b} exchange {n} prisoners"), &s.text)
        {
            return false;
        }
        // The second dispatch's own headline must identify this release,
        // with no future, disputed or previous-year qualification.
        if s.title == direct || s.title == format!("{a} and {b} exchange {n} prisoners") {
            return true;
        }
        let Some(year) = s.date.get(..4) else {
            return false;
        };
        let Some(title) = s.title.strip_prefix(&format!("{n} prisoners freed in ")) else {
            return false;
        };
        let title = title.strip_prefix("final ").unwrap_or(title);
        let title = title.strip_suffix(&format!(" of {year}")).unwrap_or(title);
        title == format!("{a}-{b} exchange") || title == format!("{b}-{a} exchange")
    }
}
