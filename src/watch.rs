//! Literal, accent-insensitive topic and name matching. Never interpret a
//! reader's phrase as a regex, search expression or remote request.
use crate::Event;
use serde_json::Value;
use std::collections::HashSet;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn normalize(s: &str) -> String {
    let mut value = String::from(" ");
    for c in s.to_lowercase().nfd().filter(|c| !is_combining_mark(*c)) {
        if c.is_alphanumeric() {
            value.push(c);
        } else if !value.ends_with(' ') {
            value.push(' ');
        }
    }
    if !value.ends_with(' ') {
        value.push(' ');
    }
    value
}

#[derive(Clone, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Rule {
    accents: bool,
    titles: bool,
    country: String,
    resume: String,
    aliases: Vec<String>,
}
impl Rule {
    pub(crate) fn valid(&self) -> bool {
        matches!(self.country.as_str(), "" | "IT" | "ES" | "EU" | "WORLD")
            && (self.resume.is_empty()
                || (self.resume.len() == 10
                    && chrono::NaiveDate::parse_from_str(&self.resume, "%Y-%m-%d").is_ok()))
            && self.aliases.len() <= 5
            && self.aliases.iter().all(|s| {
                (2..=64).contains(&s.chars().count())
                    && s.trim() == s
                    && !normalize(s).trim().is_empty()
                    && !s.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
            })
    }
}
fn literal(s: &str, accents: bool) -> String {
    if !accents {
        return normalize(s);
    }
    let letters: String = s
        .to_lowercase()
        .nfc()
        .map(|c| {
            if c.is_alphanumeric() || is_combining_mark(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    format!(
        " {} ",
        letters.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}
pub struct Watch(Vec<(Rule, Vec<String>)>);
impl Watch {
    pub fn from_profile(p: &Value) -> Self {
        let mut seen = HashSet::new();
        let today = chrono::Utc::now().date_naive().to_string();
        Self(
            p["watch"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| {
                    (2..=64).contains(&s.chars().count())
                        && !s.chars().any(|c| {
                            c.is_control()
                                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                        })
                        && !normalize(s).trim().is_empty()
                        && seen.insert(normalize(s))
                })
                .take(30)
                .filter_map(|s| {
                    let rule: Rule =
                        serde_json::from_value(p["watchRules"][s].clone()).unwrap_or_default();
                    if !rule.valid() || rule.resume > today {
                        return None;
                    }
                    let names = std::iter::once(s)
                        .chain(rule.aliases.iter().map(String::as_str))
                        .map(|s| literal(s, rule.accents))
                        .collect();
                    Some((rule, names))
                })
                .collect(),
        )
    }
    pub fn matches(&self, e: &Event) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let fields = std::iter::once((&e.title, true))
            .chain(
                e.sources
                    .iter()
                    .filter(|s| !s.social)
                    .map(|s| (&s.title, true)),
            )
            .chain(
                [&e.summary, &e.topic, &e.genre]
                    .into_iter()
                    .chain(&e.tags)
                    .chain(&e.tag_keys)
                    .chain(&e.places)
                    .chain(&e.regions)
                    .chain(e.sources.iter().filter(|s| !s.social).map(|s| &s.text))
                    .map(|s| (s, false)),
            );
        for (field, title) in fields {
            let mut cached = [None, None];
            for (r, terms) in &self.0 {
                if (!title && r.titles)
                    || (!r.country.is_empty()
                        && r.country != e.country
                        && !e.places.contains(&r.country))
                {
                    continue;
                }
                let text =
                    cached[r.accents as usize].get_or_insert_with(|| literal(field, r.accents));
                if terms.iter().any(|s| text.contains(s)) {
                    return true;
                }
            }
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_phrase_never_crosses_fields() {
        let watch = Watch::from_profile(&json!({"watch":["Pedro Sánchez","ONU"]}));
        let mut event = crate::ingest::events("it").remove(0);
        event.sources.clear();
        event.title = "Pedro".into();
        event.summary = "Sánchez".into();
        event.topic = "Bonus".into();
        assert!(!watch.matches(&event));
        event.title = "Il voto di PEDRO-SANCHEZ.".into();
        assert!(watch.matches(&event));
        event.title = "L’ONU".into();
        assert!(watch.matches(&event));
    }

    #[test]
    fn watch_only_uses_eligible_fields() {
        let watch = Watch::from_profile(&json!({"watch":["Madrid"]}));
        let mut event = Event::default();
        event.sources.push(crate::types::Source {
            title: "Madrid".into(),
            social: true,
            ..Default::default()
        });
        assert!(!watch.matches(&event));
        event.sources[0].social = false;
        assert!(watch.matches(&event));
        event.sources.clear();
        for field in ["tags", "tag_keys", "places", "regions", "genre"] {
            let mut value = serde_json::to_value(&event).unwrap();
            value[field] = if field == "genre" {
                json!("Madrid")
            } else {
                json!(["Madrid"])
            };
            assert!(
                watch.matches(&serde_json::from_value(value).unwrap()),
                "{field}"
            );
        }
    }

    #[test]
    fn valid_unique_phrases_count_toward_limit() {
        let mut phrases = vec![
            "Sánchez".to_string(),
            "SANCHEZ".into(),
            "San\u{301}chez".into(),
            "!!!".into(),
            "a".into(),
            "bad\u{202e}name".into(),
            "x".repeat(65),
        ];
        phrases.extend((1..=30).map(|i| format!("phrase {i}")));
        let watch = Watch::from_profile(&json!({"watch":phrases}));
        assert_eq!(watch.0.len(), 30);
        assert!(watch.matches(&Event {
            title: "phrase 29".into(),
            ..Default::default()
        }));
        assert!(!watch.matches(&Event {
            title: "phrase 30".into(),
            ..Default::default()
        }));
    }
}

#[test]
fn scoped_alias_watches() {
    let watch = Watch::from_profile(
        &serde_json::json!({"watch":["Sánchez"],"watchRules":{"Sánchez":{"country":"ES","accents":true,"aliases":["Senate"],"titles":true}}}),
    );
    let mut e = Event {
        country: "ES".into(),
        title: "Sanchez".into(),
        summary: "Senate".into(),
        ..Default::default()
    };
    assert!(!watch.matches(&e));
    e.title = "Senate".into();
    assert!(watch.matches(&e));
    e.country = "IT".into();
    assert!(!watch.matches(&e));
    let paused = Watch::from_profile(
        &serde_json::json!({"watch":["Senate"],"watchRules":{"Senate":{"resume":"2999-01-01"}}}),
    );
    assert!(!paused.matches(&e));
}
