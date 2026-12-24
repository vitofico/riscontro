//! Literal, accent-insensitive topic and name matching. Never interpret a
//! reader's phrase as a regex, search expression or remote request.
use crate::Event;
use serde_json::Value;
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
        Self(
            p["watch"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(normalize)
                .filter(|s| !s.trim().is_empty())
                .take(30)
                .collect(),
        )
    }

    pub fn matches(&self, event: &Event) -> bool {
        if self.0.is_empty() {
            return false;
        }
        [&event.title, &event.summary, &event.topic]
            .into_iter()
            .chain(event.tags.iter())
            .chain(event.places.iter())
            .chain(event.sources.iter().flat_map(|s| [&s.title, &s.text]))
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
}
