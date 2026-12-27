use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Source {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub translations: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joint_agencies: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub update_only: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clipped_title: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub context_only: bool,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub byline: String,
    #[serde(default)]
    pub guid: String,
    pub id: String,
    pub outlet: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub social: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local_only: bool,
    // Stored separately until presentation. Never part of matching, evidence
    // versions, embeddings, claims or hosted model inputs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub private_preview: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub country_hint: String,
    pub origin: String,
    pub lang: String,
    pub title: String,
    pub text: String,
    pub date: String,
}
// Match the original serialized field order so adding collection metadata
// neither invalidates existing comparisons nor sends a wave of false updates.
#[derive(Serialize)]
pub struct Evidence<'a> {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    context_only: bool,
    pub id: &'a str,
    outlet: &'a str,
    url: &'a str,
    social: bool,
    primary: bool,
    country_hint: &'a str,
    origin: &'a str,
    lang: &'a str,
    title: &'a str,
    text: &'a str,
    date: &'a str,
}

impl Source {
    // Honor explicit restrictions on legacy data, never infer them from outlet names.
    pub(crate) fn local_only(&self) -> bool {
        self.local_only
    }

    pub fn evidence(&self) -> Evidence<'_> {
        Evidence {
            context_only: self.context_only,
            id: &self.id,
            outlet: &self.outlet,
            url: &self.url,
            social: self.social,
            primary: self.primary,
            country_hint: &self.country_hint,
            origin: &self.origin,
            lang: &self.lang,
            title: &self.title,
            text: &self.text,
            date: &self.date,
        }
    }
}

pub fn evidence_version(sources: &[Source]) -> i32 {
    use sha2::{Digest, Sha256};
    let evidence: Vec<_> = sources.iter().map(Source::evidence).collect();
    let bytes = serde_json::to_vec(&evidence).expect("serializable evidence");
    i32::from_be_bytes(Sha256::digest(bytes)[..4].try_into().unwrap()) & i32::MAX
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CitedPassage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
    pub source: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Claim {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<crate::verification::Check>,
    // Kept with cached claims, moved into response.background on delivery.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub web_sources: Vec<Source>,
    // Preserve the full reading in the existing per-reader result cache.
    // The response assembler moves supplementary claims into their sections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<(String, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passages: Vec<CitedPassage>,
    pub kind: String, // agreement | emphasis | disputed | uncertain | correction
    pub text: String,
    pub sources: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Event {
    // Presentation only. Original evidence and revision identifiers stay intact.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub display_lang: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary_kind: String,
    #[serde(default)]
    pub places: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub topic_key: String,
    #[serde(default)]
    pub tag_keys: Vec<String>,
    #[serde(default)]
    pub regions: Vec<String>,
    #[serde(default)]
    pub directory: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub confidence: String,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    pub classification_basis: String,
    pub id: String,
    pub version: i32,
    pub date: String,
    pub country: String, // ES IT EU WORLD
    pub topic: String,   // localized
    pub title: String,
    pub summary: String, // localized editorial fixture
    pub sources: Vec<Source>,
    pub timeline: Vec<String>, // other event ids in date order
    pub claims: Vec<Claim>,    // localized deterministic fixture comparison
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub kind: String,
    pub reason: String,
}

#[derive(Default)]
pub struct Reporting {
    outlets: std::collections::HashSet<String>,
    origins: std::collections::HashSet<String>,
}
impl Reporting {
    pub fn add(&mut self, outlet: &str, origin: &str) {
        let outlet = outlet.trim().to_lowercase();
        let origin = origin.trim().to_lowercase();
        if [outlet.as_str(), origin.as_str()]
            .iter()
            .any(|s| s.is_empty() || *s == "unknown")
        {
            return;
        }
        self.outlets.insert(outlet);
        self.origins.insert(origin);
    }
    pub fn count(&self) -> usize {
        self.outlets.len().min(self.origins.len())
    }
}
impl Event {
    pub fn reporting_origins(&self) -> usize {
        let mut reporting = Reporting::default();
        for s in &self.sources {
            if !s.primary && !s.social {
                reporting.add(&s.outlet, &s.origin);
            }
        }
        reporting.count()
    }
    pub fn recent_comparison(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        if !self.comparable() {
            return false;
        }
        let latest = self
            .sources
            .iter()
            .filter(|s| s.date == self.date && !s.primary && !s.social)
            .filter_map(|s| chrono::DateTime::parse_from_rfc3339(&s.published_at).ok())
            .max();
        match latest {
            Some(at) => at <= now && at >= now - chrono::Duration::hours(24),
            None => self.date == now.date_naive().to_string(),
        }
    }
    pub fn comparable(&self) -> bool {
        self.reporting_origins() >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_distinct_reporting_can_trigger_automatic_comparison() {
        let mut event = Event::default();
        for (origin, primary, social) in [
            ("A", false, false),
            (" a ", false, false),
            ("unknown", false, false),
            ("Ministry", true, false),
            ("lead", false, true),
        ] {
            event.sources.push(Source {
                outlet: "Newsroom".into(),
                origin: origin.into(),
                primary,
                social,
                ..Default::default()
            });
            assert!(!event.comparable());
        }
        event.sources.push(Source {
            outlet: "Second".into(),
            origin: "B".into(),
            ..Default::default()
        });
        assert!(event.comparable());
        let now = chrono::DateTime::parse_from_rfc3339("2026-03-03T22:00:00Z")
            .unwrap()
            .to_utc();
        event.date = "2026-03-02".into();
        event.sources[0].date = event.date.clone();
        event.sources[0].published_at = "2026-03-02T21:59:59Z".into();
        assert!(!event.recent_comparison(now));
        event.sources[0].published_at = "2026-03-02T22:00:00Z".into();
        assert!(event.recent_comparison(now));
        event.sources.last_mut().unwrap().outlet = " NEWSROOM ".into();
        assert!(!event.comparable());
    }
}
