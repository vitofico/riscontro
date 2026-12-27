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
        Some(values) if !values.is_empty() || profile["initialized"] == true => {
            values.iter().filter_map(Value::as_str).take(2).collect()
        }
        _ => defaults.iter().map(String::as_str).collect(),
    };
    let watch = crate::watch::Watch::from_profile(profile);
    let following: std::collections::HashSet<_> = profile["following"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let today = chrono::Utc::now().date_naive().to_string();
    let priority = |event: &Event| {
        let direct = std::iter::once(&event.id)
            .chain(&event.aliases)
            .map(|id| &profile["read"][id])
            .max_by_key(|row| row["at"].as_i64())
            .unwrap_or(&Value::Null);
        let correction = event
            .claims
            .iter()
            .any(|claim| claim.kind == "correction" && !claim.sources.is_empty());
        let unseen = if direct.is_null() && correction {
            true
        } else if direct.is_null() {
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
            direct["version"].as_i64()
                != Some(i64::from(event.read_version.unwrap_or(event.version)))
        };
        if !unseen {
            return (false, false, false);
        }
        let direct_follow = std::iter::once(&event.id)
            .chain(&event.aliases)
            .chain(event.timeline.iter().filter(|id| {
                !event
                    .links
                    .iter()
                    .any(|link| link.id.as_str() == id.as_str() && link.kind == "related")
            }))
            .any(|id| {
                if !following.contains(id.as_str()) {
                    return false;
                }
                let rule = &profile["rules"][id];
                rule["until"]
                    .as_str()
                    .is_none_or(|day| day >= today.as_str())
                    && (rule["confirm"] != true || event.comparable())
            });
        (
            true,
            direct_follow || watch.matches(event),
            event.comparable(),
        )
    };
    events.sort_by_cached_key(|e| std::cmp::Reverse(priority(e)));
    // Reservations are only for new developments. Once all are read, fall
    // back to the existing editorial order.
    let unseen = events.partition_point(|e| priority(e).0);
    let events = &mut events[..unseen];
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
                "SELECT jsonb_build_object('pins',profile->'pins','initialized',profile->'initialized',
                   'following',profile->'following','watch',profile->'watch',
                   'rules',profile->'rules','read',profile->'read')
                 FROM accounts WHERE reader=$1 AND NOT disabled",
                &[&reader],
            )
            .await?;
        let Some(row) = row else {
            return Ok(Vec::new());
        };
        let profile = row.get::<_, Option<Value>>(0).unwrap_or_default();
        if self.live {
            let now = chrono::Utc::now();
            events.retain(|e| {
                e.recent_comparison(now)
                    && crate::answers::can_use(e)
                    && crate::answers::preflight(e, &[]).is_ok()
            });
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
    fn fresh_follow_displaces_read_pins_and_world() {
        let mut events = crate::ingest::events("it");
        events.truncate(4);
        let mut profile = json!({"pins":["IT","ES"],"following":[events[3].id]});
        for (i, country) in ["IT", "ES", "WORLD", "EU"].iter().enumerate() {
            events[i].country = country.to_string();
            events[i].timeline.clear();
            if i < 3 {
                profile["read"][&events[i].id] = json!({"at":42,"version":events[i].version});
            }
        }
        prioritize(&mut events, &profile, &[]);
        assert_eq!(events[0].country, "EU");
    }
    #[test]
    fn empty_pins_use_defaults_only_before_initialization() {
        for initialized in [false, true] {
            let mut events = crate::ingest::events("it");
            events.truncate(2);
            events[0].country = "WORLD".into();
            events[0].confidence = "high".into();
            events[1].country = "ES".into();
            prioritize(
                &mut events,
                &json!({"initialized":initialized,"pins":[]}),
                &["ES".to_string()],
            );
            assert_eq!(events[0].country, if initialized { "WORLD" } else { "ES" });
        }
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
