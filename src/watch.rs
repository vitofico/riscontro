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

pub struct Watch(Vec<String>);
impl Watch {
    pub fn from_profile(p: &Value) -> Self {
        let mut seen = HashSet::new();
        Self(
            p["watch"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|phrase| {
                    (2..=64).contains(&phrase.chars().count())
                        && !phrase.chars().any(|c| {
                            c.is_control()
                                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                        })
                })
                .map(normalize)
                .filter(|s| !s.trim().is_empty() && seen.insert(s.clone()))
                .take(30)
                .collect(),
        )
    }

    pub fn matches(&self, event: &Event) -> bool {
        if self.0.is_empty() {
            return false;
        }
        [&event.title, &event.summary, &event.topic, &event.genre]
            .into_iter()
            .chain(event.tags.iter())
            .chain(event.tag_keys.iter())
            .chain(event.places.iter())
            .chain(event.regions.iter())
            .chain(
                event
                    .sources
                    .iter()
                    .filter(|s| !s.social)
                    .flat_map(|s| [&s.title, &s.text]),
            )
            .any(|value| {
                let text = normalize(value);
                self.0.iter().any(|needle| text.contains(needle))
            })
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
