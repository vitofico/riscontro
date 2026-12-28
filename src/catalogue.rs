//! Operators select network destinations. Readers select outlets by name.
use crate::{App, Database, Error, Reader, Result, types::Event};
use axum::{Extension, Json, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::Read, sync::OnceLock};

mod polls;
pub(crate) use polls::{recent_articles, record_polls, save_articles};

static CONFIG: OnceLock<Result<Value>> = OnceLock::new();

pub fn feeds() -> Result<Value> {
    CONFIG
        .get_or_init(|| {
            let mut bytes = vec![];
            if let Some(path) = std::env::var_os("RISCONTRO_FEEDS_FILE") {
                std::fs::File::open(path)
                    .and_then(|f| f.take(65537).read_to_end(&mut bytes))
                    .map_err(|_| Error("feeds"))?;
                if bytes.is_empty() || bytes.len() > 65536 {
                    return Err(Error("feeds"));
                }
            }
            combined(&bytes)
        })
        .as_ref()
        .cloned()
        .map_err(|_| Error("feeds"))
}

pub(crate) fn combined(bytes: &[u8]) -> Result<Value> {
    let mut list: Vec<Value> =
        serde_json::from_str(include_str!("../sources.json")).map_err(|_| Error("feeds"))?;
    if !bytes.is_empty() {
        let extra: Vec<Value> = serde_json::from_slice(bytes).map_err(|_| Error("feeds"))?;
        if extra.len() > 32 {
            return Err(Error("feeds"));
        }
        for entry in extra {
            let item = entry.as_object().ok_or(Error("feeds"))?;
            let name = entry["outlet"].as_str().ok_or(Error("feeds"))?;
            let url = reqwest::Url::parse(entry["url"].as_str().ok_or(Error("feeds"))?)
                .map_err(|_| Error("feeds"))?;
            if name.trim() != name
                || name.is_empty()
                || name.len() > 80
                || name.starts_with('@')
                || name.chars().any(char::is_control)
                || !entry["lang"]
                    .as_str()
                    .is_some_and(|lang| crate::LANGUAGES.contains(&lang))
                || item
                    .get("country")
                    .is_some_and(|v| !matches!(v.as_str(), Some("IT" | "ES" | "EU" | "WORLD")))
                || item
                    .get("kind")
                    .is_some_and(|v| !matches!(v.as_str(), Some("primary" | "news")))
                || item
                    .keys()
                    .any(|k| !matches!(k.as_str(), "url" | "outlet" | "country" | "lang" | "kind"))
                || url.scheme() != "https"
                || url.domain().is_none()
                || url.port().is_some()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.fragment().is_some()
                || url.as_str().len() > 2048
                || list.iter().any(|s| s["url"] == entry["url"])
            {
                return Err(Error("feeds"));
            }
            list.push(entry);
        }
    }
    Ok(Value::Array(list))
}

#[derive(Serialize, Default)]
pub struct Selection {
    outlets: BTreeSet<String>,
    muted: BTreeSet<String>,
}

impl Selection {
    fn new(mut muted: BTreeSet<String>) -> Result<Self> {
        let outlets: BTreeSet<_> = feeds()?
            .as_array()
            .ok_or(Error("feeds"))?
            .iter()
            .filter_map(|v| v["outlet"].as_str().map(str::to_owned))
            .collect();
        muted.retain(|name| outlets.contains(name));
        Ok(Self { outlets, muted })
    }

    pub(crate) fn allows(&self, outlet: &str) -> bool {
        self.outlets.contains(outlet) && !self.muted.contains(outlet)
    }

    fn filter(&self, events: &mut Vec<Event>, lang: &str) {
        let mut changed = BTreeSet::new();
        events.retain_mut(|event| {
            let old = event.sources.len();
            event.sources.retain(|s| self.allows(&s.outlet));
            let Some(lead) = event.sources.first() else {
                return false;
            };
            if old != event.sources.len() {
                event.title.clone_from(&lead.title);
                event.summary.clone_from(&lead.text);
                event.claims.clear();
                changed.insert(event.id.clone());
                event.links.clear();
                event.aliases.clear();
                event.possible_predecessors.clear();
                event.more_history.clear();
                event.history_gap |= !event.timeline.is_empty();
                event.timeline.clear();
                if let Some(earliest) = event.sources.iter().map(|s| &s.date).min() {
                    event.date.clone_from(earliest);
                }
                crate::live::reclassify(event, lang);
                let mut evidence = event.sources.clone();
                evidence.sort_by(|a, b| a.id.cmp(&b.id));
                event.version = crate::types::evidence_version(&evidence);
                event.read_version = None;
                event.episode = None;
            }
            true
        });
        let ids: BTreeSet<_> = events.iter().map(|e| e.id.clone()).collect();
        for event in events {
            event
                .more_history
                .retain(|id| ids.contains(id) && !changed.contains(id));
            event.history_gap |= event
                .timeline
                .iter()
                .any(|id| !ids.contains(id) || changed.contains(id));
            event
                .timeline
                .retain(|id| ids.contains(id) && !changed.contains(id));
            event
                .links
                .retain(|link| ids.contains(&link.id) && !changed.contains(&link.id));
        }
    }
}

impl Database {
    pub async fn selected(
        &self,
        reader: &str,
        lang: &str,
    ) -> Result<(Vec<Event>, Option<Selection>)> {
        let (mut events, selection) = self.visible(reader, lang, None).await?;
        if selection.is_some() {
            crate::episodes::annotate(&mut events);
        }
        Ok((events, selection))
    }

    async fn visible(
        &self,
        reader: &str,
        lang: &str,
        ids: Option<&[&str]>,
    ) -> Result<(Vec<Event>, Option<Selection>)> {
        let db = self.connect().await?;
        let mut events = self.reports(&db, lang, ids).await?;
        if !self.live {
            return Ok((events, None));
        }
        let row = db
            .query_opt("SELECT muted FROM readers WHERE id=$1", &[&reader])
            .await?;
        let muted = row.map(|r| r.get::<_, Vec<String>>(0)).unwrap_or_default();
        let selection = Selection::new(muted.into_iter().collect())?;
        selection.filter(&mut events, lang);
        Ok((events, Some(selection)))
    }

    /// Named stories with this reader's sources. Links to stories outside
    /// `ids` and episodes are left out.
    pub async fn stories(&self, reader: &str, lang: &str, ids: &[&str]) -> Result<Vec<Event>> {
        Ok(self.visible(reader, lang, Some(ids)).await?.0)
    }

    pub async fn for_reader(&self, reader: &str, lang: &str) -> Result<Vec<Event>> {
        Ok(self.selected(reader, lang).await?.0)
    }

    pub async fn leads(
        &self,
        selection: Option<&Selection>,
        after: Option<&str>,
    ) -> Result<(Vec<Value>, Option<String>)> {
        let Some(s) = selection else {
            return Ok(Default::default());
        };
        let allowed = s
            .outlets
            .iter()
            .filter(|n| s.allows(n))
            .cloned()
            .collect::<Vec<_>>();
        self.social(&allowed, after).await
    }

    pub async fn usage_stats(&self, reader: &str) -> Result<Value> {
        let db = self.connect().await?;
        let row=db.query_one(
            "SELECT COALESCE((SELECT hits FROM cache_usage WHERE reader=$1 AND day=current_date),0)",
            &[&reader]).await?;
        let mut usage = json!({"cacheHits":row.get::<_,i64>(0)});
        if self.live {
            usage["feeds"] = polls::status(&db, reader).await?;
        }
        Ok(usage)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    muted: BTreeSet<String>,
}

pub async fn update(
    State(app): State<App>,
    Extension(Reader(reader)): Extension<Reader>,
    Json(change): Json<Change>,
) -> Result<Json<Selection>> {
    if !app.db.live {
        return Err(Error("invalid"));
    }
    let count = change.muted.len();
    let selection = Selection::new(change.muted)?;
    if selection.muted.len() != count
        || !selection
            .outlets
            .iter()
            .any(|n| !n.starts_with('@') && selection.allows(n))
    {
        return Err(Error("invalid"));
    }
    let names: Vec<_> = selection.muted.iter().cloned().collect();
    let rows = app
        .db
        .connect()
        .await?
        .execute(
            "WITH cleared AS (UPDATE accounts SET profile=profile - '_library' WHERE reader=$1 AND profile ? '_library' AND EXISTS (SELECT 1 FROM readers WHERE id=$1 AND muted IS DISTINCT FROM $2)) UPDATE readers SET muted=$2 WHERE id=$1",
            &[&reader, &names],
        )
        .await?;
    if rows != 1 {
        return Err(Error("session"));
    }
    Ok(Json(selection))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_newspapers_are_standard_sources() {
        let feeds = combined(&[]).unwrap();
        let list = feeds.as_array().unwrap();
        let mut urls = BTreeSet::new();
        assert!(
            list.iter()
                .all(|row| urls.insert(row["url"].as_str().unwrap()))
        );
        for (name, count) in [
            ("Le Monde", 5),
            ("taz", 1),
            ("Der Spiegel", 3),
            ("The Indian Express", 1),
            ("Der Standard", 1),
            ("Die Welt", 2),
            ("The Straits Times", 1),
            ("Il Fatto Quotidiano", 3),
            ("Open", 1),
            ("EL PAÍS", 3),
            ("El Mundo", 3),
            ("Süddeutsche Zeitung", 2),
        ] {
            let papers: Vec<_> = list.iter().filter(|r| r["outlet"] == name).collect();
            assert_eq!(papers.len(), count, "{name}");
            for row in papers {
                let source = crate::types::Source {
                    id: "test-source".into(),
                    outlet: name.into(),
                    lang: row["lang"].as_str().unwrap().into(),
                    title: "A public news headline".into(),
                    ..Default::default()
                };
                assert!(crate::research::searchable(&source));
                let event = Event {
                    sources: vec![source],
                    ..Default::default()
                };
                assert!(crate::native::topic(&event).is_some());
                assert!(crate::answers::preflight(&event, &[]).is_ok());
            }
        }
        assert!(combined(br#"[{"outlet":"Test","lang":"en","url":"https://news.example.org/feed","private_preview":true}]"#).is_err());
    }
    #[test]
    fn operator_additions_are_public_headline_feeds() {
        let mut entry = json!({"outlet":"Test","lang":"es","url":"https://news.example.org/rss"});
        let parse = |v: &Value| combined(&serde_json::to_vec(&[v]).unwrap());
        assert!(parse(&entry).is_ok());
        entry["excerpt"] = json!(true);
        assert!(parse(&entry).is_err());
        entry.as_object_mut().unwrap().remove("excerpt");
        for bad in [
            "http://news.example.org/feed",
            "https://127.0.0.1/feed",
            "https://user@news.example.org/feed",
        ] {
            entry["url"] = json!(bad);
            assert!(parse(&entry).is_err());
        }
    }

    #[test]
    fn replacing_lead_removes_old_claims_and_dead_links() {
        let mut events = crate::ingest::events("it");
        events.truncate(1);
        let mut lead = events[0].sources[0].clone();
        lead.outlet = "Enabled".into();
        lead.title = "Visible".into();
        lead.text = "New excerpt".into();
        events[0].sources.push(lead);
        let mut choice = Selection::default();
        choice.outlets.insert("Enabled".into());
        choice.filter(&mut events, "it");
        assert_eq!(events[0].title, "Visible");
        assert_eq!(events[0].summary, "New excerpt");
        assert_eq!(events[0].sources.len(), 1);
        assert!(events[0].claims.is_empty() && events[0].timeline.is_empty());
        choice.muted.insert("Enabled".into());
        choice.filter(&mut events, "it");
        assert!(events.is_empty());
    }
}

#[cfg(test)]
mod postgres;
