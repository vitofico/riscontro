//! An unattended briefing never needs device-local behavioural data.
use crate::{Database, Result, types::Event};
use serde_json::Value;

pub fn defaults() -> Vec<String> {
    std::env::var("DEFAULT_COUNTRIES")
        .unwrap_or_default()
        .split(',')
        .filter(|v| matches!(*v, "IT" | "ES" | "EU" | "WORLD"))
        .take(2)
        .map(str::to_string)
        .collect()
}

fn prioritize(events: &mut [Event], profile: &Value, defaults: &[String]) {
    let pins: Vec<_> = match profile["pins"].as_array() {
        Some(values) => values.iter().filter_map(Value::as_str).take(2).collect(),
        None => defaults.iter().map(String::as_str).collect(),
    };
    let watch = crate::watch::Watch::from_profile(profile);
    let following = profile["following"].as_array();
    let priority = |event: &Event| {
        let direct = &profile["read"][&event.id];
        let tracked = watch.matches(event)
            || following.is_some_and(|ids| {
                ids.iter()
                    .any(|id| id == &event.id || event.timeline.iter().any(|other| id == other))
            });
        let unseen = if direct.is_null() {
            !event.timeline.iter().any(|id| {
                profile["read"][id]["date"]
                    .as_str()
                    .is_some_and(|d| d >= event.date.as_str())
            })
        } else {
            direct["version"].as_i64() != Some(i64::from(event.version))
        };
        let mut reports = event.sources.iter().filter(|s| !s.primary && !s.social);
        let independent = reports
            .next()
            .is_some_and(|first| reports.any(|s| s.origin != first.origin));
        (tracked && unseen, unseen && independent, unseen)
    };
    events.sort_by_cached_key(|e| std::cmp::Reverse(priority(e)));
    let mut next = 0;
    let mut countries = std::collections::BTreeSet::new();
    for country in pins.into_iter().chain(["WORLD"]) {
        if !countries.insert(country) {
            continue;
        }
        let Some(offset) = events[next..]
            .iter()
            .position(|event| event.country == country)
        else {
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
        prioritize(&mut events, &profile, &defaults());
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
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
