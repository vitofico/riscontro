//! A second pass for reports about the same named event. A matching topic,
//! two names, or a high vector score alone cannot trigger a merge here.
use super::{Partition, Source, Terms, headline, matching};
use crate::live::{Index, normalized_title as normalized};
use chrono::{DateTime, NaiveDate};

pub(in crate::live) mod semantic;

struct Signature {
    terms: Terms,
    english: Terms,
    quote: Terms,
    names: Terms,
    named_pairs: Terms,
    words: Terms,
    phrases: Terms,
    numbers: Terms,
    day: NaiveDate,
    time: Option<i64>,
}

// A chief runs a bank only beside its name, as in "Fed chief" or "chief of
// the central bank". A police chief is not a governor.
fn bank_chief(words: &[String]) -> bool {
    let bank = |w: &String| matches!(w.as_str(), "bank" | "fed");
    (0..words.len()).any(|i| {
        words[i] == "chief"
            && (words[i.saturating_sub(2)..i].iter().any(bank)
                || (words.get(i + 1).is_some_and(|w| w == "of")
                    && words.iter().skip(i + 2).take(3).any(bank)))
    })
}

impl Signature {
    fn new(s: &Source, pivot: Option<&String>) -> Option<Self> {
        if s.clipped_title || s.primary || s.social || s.title.contains('?') {
            return None;
        }
        let ordered: Vec<_> = s
            .title
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(normalized)
            .collect();
        let words: Terms = ordered.iter().cloned().collect();
        let phrases = s
            .title
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 4)
            .map(normalized)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| format!("{} {}", w[0], w[1]))
            .collect();
        let mut names: Terms = s
            .title
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| w.starts_with(char::is_uppercase) && w.chars().count() >= 4)
            .map(normalized)
            .collect();
        let named_pairs = s
            .title
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .filter_map(|pair| {
                let [a, b] =
                    [pair[0], pair[1]].map(|w| w.trim_matches(|c: char| !c.is_alphabetic()));
                if [a, b]
                    .iter()
                    .all(|w| w.chars().count() >= 3 && w.starts_with(char::is_uppercase))
                    && !matches!(
                        normalized(a).as_str(),
                        "muere"
                            | "morto"
                            | "dies"
                            | "addio"
                            | "actor"
                            | "actress"
                            | "artist"
                            | "obituary"
                            | "president"
                            | "minister"
                            | "professor"
                            | "professore"
                    )
                {
                    Some(format!("{} {}", normalized(a), normalized(b)))
                } else {
                    None
                }
            })
            .collect();
        let numbers = words
            .iter()
            .filter(|w| w.chars().all(|c| c.is_ascii_digit()))
            .cloned()
            .collect();
        let mut terms = headline(&s.title);
        let english = if s.lang == "en" {
            terms.clone()
        } else {
            pivot.map(|t| headline(t)).unwrap_or_default()
        };
        // Keep these extra aliases local to the corroboration pass. They
        // supply a clue about a report, never a substitute for the original.
        for word in &words {
            let topic = match word.as_str() {
                "despide" | "saluta" | "farewell" | "verabschiedet" => "farewell",
                "tropas" | "truppe" | "soldiers" | "truppen" => "troops",
                "exterior" | "estero" | "etranger" | "ausland" => "abroad",
                "gafas" | "occhiali" | "lunettes" | "brille" => "glasses",
                "prohibe" | "vietano" | "interdit" | "verbietet" | "bans" | "stop" => "banned",
                "privacidad" | "datenschutz" => "privacy",
                "ralentizo" | "rallentato" | "gedrosselt" | "ralenti" => "slowed",
                "serbi" | "serbe" | "serbes" => "serbia",
                "scelgono" | "scelto" | "pick" | "eligen" | "choisissent" => "chosen",
                "studenti" | "estudiantes" | "etudiants" | "studierende" => "students",
                "banca" | "banco" | "banque" => "bank",
                "gouverneur" | "governatore" | "gobernador" => "governor",
                "premier" | "kanzler" => "premier",
                "suicida" => "suicide",
                "dutch" | "neerlandes" | "olandese" => "netherlands",
                "halt" | "prohibits" => "banned",
                "bombing" => "attack",
                "explosion" | "atentado" | "attentat" | "anschlag" => "attack",
                "trauerfeier" | "funebre" | "funerailles" => "funeral",
                "rescatados" | "salvati" | "gerettet" | "secourus" => "rescued",
                "mineros" | "minatori" | "bergleute" => "miners",
                "bolivian" => "bolivia",
                "atrapados" | "intrappolati" | "eingeschlossen" => "trapped",
                "flashflood" | "flooded" | "inundado" | "sturzflut" | "uberfluteter" | "riada"
                | "inundada" | "inondation" | "alluvione" => "floods",
                "trovato" | "hallado" | "retrouve" | "gefunden" => "found",
                "morto" | "muerto" | "morta" | "corpo" | "cadavere" | "cadaver" | "leiche"
                | "body" => "deceased",
                "paraliza" | "suspende" | "sospende" | "suspend" => "suspends",
                "valenciana" | "valencia" => "valencia",
                _ => continue,
            };
            terms.insert(topic.to_owned());
        }
        let has = |word: &str| words.contains(word);
        if bank_chief(&ordered) {
            terms.insert("governor".into());
        }
        // The French word is also "minors".
        if has("mineurs")
            && [
                "mine", "mines", "puits", "piege", "pieges", "bloques", "coinces",
            ]
            .into_iter()
            .any(has)
        {
            terms.insert("miners".into());
        }
        for place in ["netherlands", "serbia", "bolivia", "valencia"] {
            if terms.contains(place) {
                names.insert(place.to_string());
            }
        }
        if has("prime") && has("minister") {
            terms.insert("premier".into());
        }
        let quote = s
            .title
            .split(['“', '”', '«', '»', '"'])
            .nth(1)
            .map(|s| s.split_whitespace().map(normalized).collect())
            .unwrap_or_default();
        Some(Self {
            terms,
            english,
            named_pairs,
            names,
            words,
            phrases,
            numbers,
            quote,
            day: s.date.parse().ok()?,
            time: DateTime::parse_from_rfc3339(&s.published_at)
                .ok()
                .map(|t| t.timestamp()),
        })
    }
    fn any(&self, options: &[&str]) -> bool {
        options.iter().any(|w| self.words.contains(*w))
    }
    fn conflicting_actions(&self, b: &Self) -> bool {
        [
            ("arrested", "released"),
            ("acquitted", "sentenced"),
            ("banned", "allows"),
            ("rescued", "missing"),
            ("cancelled", "delayed"),
            ("closed", "reopened"),
            ("accepts", "rejects"),
            ("defeats", "loses"),
        ]
        .iter()
        .any(|&(x, y)| {
            (self.terms.contains(x) && b.terms.contains(y))
                || (self.terms.contains(y) && b.terms.contains(x))
        })
    }
    fn agrees(&self, b: &Self, rare: &Terms) -> Option<usize> {
        let days = (self.day - b.day).num_days().abs();
        if days > 1
            || (days == 1
                && self
                    .time
                    .zip(b.time)
                    .is_none_or(|(x, y)| x.abs_diff(y) > 10 * 3600))
            || matching::conflict(&self.terms, &b.terms)
        {
            return None;
        }
        let names = self.names.intersection(&b.names).count();
        let overlap = self.terms.intersection(&b.terms).count();
        let both = |options: &[&str]| self.any(options) && b.any(options);
        let shared = |key: &str| self.terms.contains(key) && b.terms.contains(key);
        let shorter = self.terms.len().min(b.terms.len());
        let same_name = !self.named_pairs.is_disjoint(&b.named_pairs);
        let death = &[
            "muere",
            "fallece",
            "morto",
            "morta",
            "addio",
            "dies",
            "died",
            "mort",
            "deces",
            "gestorben",
            "tot",
            "obituary",
            "necrologio",
            "nachruf",
        ];
        if both(death) && !same_name {
            return None;
        }
        if self.conflicting_actions(b) {
            return None;
        }

        let common_number = !self.numbers.is_disjoint(&b.numbers);
        let compatible_numbers =
            self.numbers.is_empty() || b.numbers.is_empty() || self.numbers == b.numbers;
        let quote = self.quote.intersection(&b.quote).count();
        // Updated tolls are compatible only when both the incident type
        // and setting are explicit. Rescue and search stay separate.
        let close_time = self
            .time
            .zip(b.time)
            .is_some_and(|(x, y)| x.abs_diff(y) <= 6 * 3600);
        let same_toll = self.terms.intersection(&b.terms).any(|w| {
            w.strip_prefix("dead:")
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| n >= 10)
        });
        let incident = names >= 1
            && shared("attack")
            && shared("dead")
            && ((shared("suicide") && (shared("funeral") || same_toll))
                || (close_time
                    && same_toll
                    && (self.terms.contains("suicide")
                        || b.terms.contains("suicide")
                        || shared("funeral"))));
        if (!compatible_numbers && !incident) || matching::different_subject(&self.terms, &b.terms)
        {
            return None;
        }
        let identity = names >= 2
            && (
                // Require a shared age, office or role to avoid merging a
                // profile or an unrelated story about the same person.
                ((common_number
                    || self.any(&["obituary", "necrologio", "nachruf"])
                    || b.any(&["obituary", "necrologio", "nachruf"]))
                    && both(death))
                    || (same_name
                        && both(&["onu", "un", "uno"])
                        && both(&[
                            "secretaria",
                            "secretario",
                            "segretaria",
                            "segretario",
                            "secretary",
                            "secretaire",
                        ])
                        && both(&["interina", "interino", "interim", "interimaire", "acting"]))
                    || (same_name
                        && shared("congress")
                        && both(&["president", "presidente", "presidenta", "speaker"])
                        && both(&[
                            "electo", "electa", "elige", "elected", "eletta", "eletto", "elu",
                            "elue", "gewahlt",
                        ])
                        && days == 0)
                    || (quote >= 3
                        && overlap >= 4
                        && (quote >= 5
                            || both(&[
                                "sentencia",
                                "condena",
                                "verdict",
                                "sentence",
                                "sentenza",
                                "urteil",
                            ])))
                    || (names >= 3
                        && overlap >= 5
                        && both(&["incontro", "meeting", "reunion", "rencontre", "treffen"]))
                    || (names >= 3 && shared("found") && shared("deceased"))
            );
        let strong = self
            .terms
            .intersection(&b.terms)
            .filter(|t| rare.contains(*t) && matching::specific(t))
            .count();
        let action = [
            "chosen",
            "slowed",
            "banned",
            "suspends",
            "rescued",
            "farewell",
            "evacuated",
            "arrested",
            "sentenced",
            "acquitted",
            "cancelled",
            "delayed",
            "recalled",
        ]
        .into_iter()
        .any(shared);
        // Rarer evidence counts more than common terms. Require an action
        // and named participant, or unusually high overlap with two names.
        let specific = (names >= 1
            || (strong >= 5 && common_number)
            || (strong >= 5 && shared("rescued") && shared("trapped")))
            && action
            && overlap >= 4
            && strong >= 3;
        let close = names >= 2 && overlap >= 5 && overlap * 4 >= shorter * 3 && strong >= 2;
        // Local desks often paraphrase an incident with unfamiliar names
        // outside the controlled vocabulary. Demand a distinctive phrase
        // plus independent lexical clues within the publication window.
        let long_overlap = self
            .words
            .intersection(&b.words)
            .filter(|w| w.chars().count() >= 4 && rare.contains(*w))
            .count();
        let details = self
            .words
            .intersection(&b.words)
            .filter(|w| {
                w.chars().count() >= 4
                    && rare.contains(*w)
                    && !self.names.contains(*w)
                    && !b.names.contains(*w)
                    && matching::specific(w)
            })
            .count();
        let phrase = names >= 1
            && details >= 2
            && !self.phrases.is_disjoint(&b.phrases)
            && long_overlap >= 4
            && (close_time || long_overlap >= 6)
            && (names >= 2 || common_number || long_overlap >= 6)
            && self.words.intersection(&b.words).count() * 2 >= self.words.len().min(b.words.len());
        let translated = overlap >= 2
            && !self.english.is_empty()
            && !b.english.is_empty()
            && names >= 1
            && !matching::conflict(&self.english, &b.english)
            && !matching::different_subject(&self.english, &b.english)
            && {
                let hits = self.english.intersection(&b.english).count();
                hits >= 5
                    && hits * 3 >= self.english.len().min(b.english.len()) * 2
                    && self
                        .english
                        .intersection(&b.english)
                        .filter(|k| matching::specific(k) && rare.contains(*k))
                        .count()
                        >= 3
            };
        (identity || incident || specific || close || phrase || translated)
            .then_some(names * 10 + overlap + strong * 2)
    }
}

// Use an inverted index of names to avoid scanning every pair in the rolling
// catalogue. A new group must agree with every member of the earlier one.
pub(super) fn combine(groups: Partition, pivot: &crate::live::Pivot) -> Partition {
    let mut frequency = std::collections::HashMap::<String, usize>::new();
    let mut reports = 0;
    let prepared: Vec<_> = groups
        .into_iter()
        .map(|(keys, sources)| {
            reports += sources.len();
            let incoming: Vec<_> = sources
                .iter()
                .filter_map(|s| Signature::new(s, pivot.get(&s.id)))
                .collect();
            for signature in &incoming {
                let mut keys = signature.terms.clone();
                keys.extend(signature.words.iter().cloned());
                for key in keys.union(&signature.english) {
                    *frequency.entry(key.clone()).or_default() += 1;
                }
            }
            (keys, sources, incoming)
        })
        .collect();
    let rare = frequency
        .into_iter()
        .filter_map(|(term, n)| (n <= (reports / 75).max(5)).then_some(term))
        .collect();
    let mut result = Partition::new();
    let mut signatures = Vec::<Vec<Signature>>::new();
    let mut index = Index::default();
    for (keys, sources, incoming) in prepared {
        let names: Terms = incoming
            .iter()
            .flat_map(|s| s.terms.iter().chain(&s.names).chain(&s.english).cloned())
            .collect();
        let candidate = if incoming.len() == sources.len() && names.len() >= 2 {
            index
                .candidates(&names, 2)
                .into_iter()
                .filter_map(|i| {
                    let existing = &result[i].1;
                    if existing.len() + sources.len() > 8 || signatures[i].len() != existing.len() {
                        return None;
                    }
                    if existing
                        .iter()
                        .any(|a| sources.iter().any(|b| a.outlet == b.outlet))
                    {
                        return None;
                    }
                    let mut score = usize::MAX;
                    for a in &signatures[i] {
                        for b in &incoming {
                            score = score.min(a.agrees(b, &rare)?);
                        }
                    }
                    Some((score, i))
                })
                .max()
        } else {
            None
        };
        if let Some((_, i)) = candidate {
            let (terms, existing) = &mut result[i];
            #[cfg(test)]
            crate::live::replay::record("coverage", existing, &sources, "selected");
            terms.extend(keys);
            signatures[i].extend(incoming);
            for item in sources {
                super::add_source(existing, item);
            }
        } else {
            index.insert(&names, result.len());
            signatures.push(incoming);
            result.push((keys, sources));
        }
    }
    result
}

#[test]
fn aliases_need_the_right_context() {
    let terms = |title: &str| {
        let source = Source {
            title: title.into(),
            date: "2026-12-03".into(),
            ..Default::default()
        };
        Signature::new(&source, None).unwrap().terms
    };
    for (title, key, expected) in [
        ("Police chief resigns in Rome", "governor", false),
        ("Fed chief resigns", "governor", true),
        ("Central bank's chief resigns", "governor", true),
        ("Chief of the central bank resigns", "governor", true),
        ("Deux mineurs blessés à Lyon", "miners", false),
        ("Trois mineurs piégés dans une mine", "miners", true),
        ("Wahlen in Berlin", "chosen", false),
        ("Wahlen in Berlin", "election", true),
        (
            "Olandesi, niederländische Truppen in den Niederlanden",
            "netherlands",
            true,
        ),
    ] {
        assert_eq!(terms(title).contains(key), expected, "{title}");
    }
}
