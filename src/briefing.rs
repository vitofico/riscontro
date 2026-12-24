//! An unattended briefing never needs device-local behavioural data.
use crate::{Database, Result, types::Event};
use serde_json::Value;

pub fn defaults() -> Vec<String> {
    default_countries(&std::env::var("DEFAULT_COUNTRIES").unwrap_or_default())
}

fn default_countries(value: &str) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    value
        .split(',')
        .map(str::trim)
        .filter(|v| matches!(*v, "IT" | "ES" | "EU" | "WORLD") && seen.insert(*v))
        .take(2)
        .map(str::to_string)
        .collect()
}

/// Compute after applying source preferences. Never include a muted outlet.
pub fn coverage(events: &[Event]) -> Value {
    let mut groups = std::collections::BTreeMap::new();
    for event in events {
        let by_country = groups
            .entry(&event.date)
            .or_insert_with(std::collections::BTreeMap::new);
        let counts = by_country.entry(&event.country).or_insert([0usize; 5]);
        counts[0] += 1;
        counts[1] += usize::from(event.comparable());
        counts[2] += usize::from(event.sources.iter().any(|s| s.primary));
        counts[3] += usize::from(event.sources.iter().all(|s| s.text.is_empty()));
        counts[4] += usize::from(event.confidence == "low");
    }
    serde_json::json!({"fields":["total","multipleOrigins","primary","headlineOnly","unresolved"], "byDate":groups})
}

fn prioritize(events: &mut [Event], profile: &Value, defaults: &[String]) {
    let pins: Vec<_> = match profile["pins"].as_array() {
        Some(values) => values.iter().filter_map(Value::as_str).take(2).collect(),
        None => defaults.iter().map(String::as_str).collect(),
    };
    let watch = crate::watch::Watch::from_profile(profile);
    let following = profile["following"].as_array();
    let today = chrono::Utc::now().date_naive().to_string();
    let priority = |event: &Event| {
        let direct = std::iter::once(&event.id)
            .chain(&event.aliases)
            .map(|id| &profile["read"][id])
            .max_by_key(|row| row["at"].as_i64())
            .unwrap_or(&Value::Null);
        let tracked = watch.matches(event)
            || following.is_some_and(|ids| {
                ids.iter().filter_map(Value::as_str).any(|id| {
                    let rule = &profile["rules"][id];
                    (id == event.id
                        || event.aliases.iter().any(|other| other == id)
                        || event.timeline.iter().any(|other| {
                            id == other
                                && !event
                                    .links
                                    .iter()
                                    .any(|link| link.id == id && link.kind == "related")
                        }))
                        && rule["until"]
                            .as_str()
                            .is_none_or(|day| day >= today.as_str())
                        && (rule["confirm"] != true || event.comparable())
                })
            });
        let unseen = if direct.is_null() {
            !event.timeline.iter().any(|id| {
                let kind = event
                    .links
                    .iter()
                    .find(|l| &l.id == id)
                    .map(|l| l.kind.as_str());
                kind != Some("related")
                    && profile["read"][id]["date"].as_str().is_some_and(|d| {
                        d > event.date.as_str() || (d == event.date && kind == Some("follow-up"))
                    })
            })
        } else {
            direct["version"].as_i64() != Some(i64::from(event.version))
        };
        let independent = event.comparable();
        (tracked && unseen, unseen && independent, unseen)
    };
    events.sort_by_cached_key(|e| std::cmp::Reverse(priority(e)));
    let mut next = 0;
    let mut countries = std::collections::BTreeSet::new();
    for country in pins.into_iter().chain(["WORLD"]) {
        if !countries.insert(country) {
            continue;
        }
        let Some(offset) = events[next..].iter().position(|event| {
            event.country == country && (country != "WORLD" || event.confidence != "low")
        }) else {
            continue;
        };
        events[next..=next + offset].rotate_right(1);
        next += 1;
    }
}

impl Database {
    pub async fn scheduled_stories(&self, reader: &str, lang: &str) -> Result<Vec<Event>> {
        let mut events = self.for_reader(reader, lang).await?;
        let row = self
            .connect()
            .await?
            .query_opt(
                "SELECT profile FROM accounts WHERE reader=$1 AND NOT disabled",
                &[&reader],
            )
            .await?;
        let Some(row) = row else {
            return Ok(Vec::new());
        };
        let profile = row.get::<_, Option<Value>>(0).unwrap_or_default();
        if self.live {
            let now = chrono::Utc::now();
            events.retain(|e| e.recent_comparison(now));
        }
        prioritize(&mut events, &profile, &defaults());
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn pins_count_distinct_supported_countries_in_input_order() {
        assert_eq!(default_countries("IT,IT,ES"), ["IT", "ES"]);
        assert_eq!(default_countries("xx, ES, ES, WORLD,IT"), ["ES", "WORLD"]);
        assert!(default_countries(",bad,").is_empty());
    }
    #[test]
    fn coverage_with_followed_developments_first_within_a_country() {
        let mut events = crate::ingest::events("it");
        for (i, country) in ["IT", "IT", "WORLD", "ES"].iter().enumerate() {
            events[i].country = country.to_string();
            events[i].timeline.clear();
        }
        let followed = events[1].id.clone();
        let profile = json!({"pins":["IT","ES"],"following":[followed]});
        prioritize(&mut events, &profile, &[]);
        assert_eq!(events[0].id, followed);
        assert_eq!(events[1].country, "ES");
        assert_eq!(events[2].country, "WORLD");
    }
}
