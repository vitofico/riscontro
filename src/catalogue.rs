//! Operators select network destinations. Readers select outlets by name.
use crate::{App, Database, Error, Reader, Result, types::Event};
use axum::{Extension, Json, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    io::Read,
    sync::{Arc, OnceLock},
};
use tokio_postgres::Client;

mod polls;
pub(crate) use polls::{recent_articles, record_polls, save_articles};

// The reason is for the operator only. It never quotes the file.
type Checked = std::result::Result<Value, String>;
static CONFIG: OnceLock<Checked> = OnceLock::new();

pub(crate) fn configured() -> &'static Checked {
    CONFIG.get_or_init(|| {
        let mut bytes = vec![];
        if let Some(path) = std::env::var_os("RISCONTRO_FEEDS_FILE") {
            std::fs::File::open(path)
                .and_then(|f| f.take(65537).read_to_end(&mut bytes))
                .map_err(|e| format!("cannot read the file ({})", e.kind()))?;
            if bytes.is_empty() || bytes.len() > 65536 {
                return Err("the file must hold between 1 byte and 64 KiB".into());
            }
        }
        combined(&bytes)
    })
}

pub fn feeds() -> Result<Value> {
    configured().clone().map_err(|_| Error("feeds"))
}

pub(crate) fn combined(bytes: &[u8]) -> Checked {
    let mut list: Vec<Value> = serde_json::from_str(include_str!("../sources.json"))
        .map_err(|_| "the built-in catalogue is unreadable")?;
    if !bytes.is_empty() {
        let extra: Vec<Value> = serde_json::from_slice(bytes).map_err(|e| {
            format!(
                "expected a JSON array of feeds, see line {} column {}",
                e.line(),
                e.column()
            )
        })?;
        if extra.len() > 32 {
            return Err("at most 32 feeds are allowed".into());
        }
        for (at, entry) in extra.into_iter().enumerate() {
            validate(&entry, &list).map_err(|rule| format!("entry {}: {rule}", at + 1))?;
            list.push(entry);
        }
    }
    Ok(Value::Array(list))
}

fn validate(entry: &Value, list: &[Value]) -> std::result::Result<(), String> {
    let rule = |valid: bool, message: &str| {
        if valid { Ok(()) } else { Err(message.into()) }
    };
    let item = entry.as_object().ok_or("must be an object")?;
    rule(
        item.keys()
            .all(|k| matches!(k.as_str(), "url" | "outlet" | "country" | "lang" | "kind")),
        "only url, outlet, country, lang and kind are allowed",
    )?;
    let name = entry["outlet"].as_str().ok_or("outlet must be text")?;
    rule(
        name.trim() == name && !name.is_empty() && name.len() <= 80,
        "outlet must have 1 to 80 bytes without spaces around it",
    )?;
    rule(
        !name.starts_with('@') && !name.chars().any(char::is_control),
        "outlet must not start with @ or contain control characters",
    )?;
    if !entry["lang"]
        .as_str()
        .is_some_and(|lang| crate::LANGUAGES.contains(&lang))
    {
        return Err(format!(
            "lang must be one of {}",
            crate::LANGUAGES.join(", ")
        ));
    }
    let optional = |key, allowed: &[&str]| {
        item.get(key)
            .is_none_or(|v| v.as_str().is_some_and(|v| allowed.contains(&v)))
    };
    rule(
        optional("country", &["IT", "ES", "EU", "WORLD"]),
        "country must be one of IT, ES, EU, WORLD",
    )?;
    rule(
        optional("kind", &["primary", "news"]),
        "kind must be primary or news",
    )?;
    let url = entry["url"]
        .as_str()
        .and_then(|url| reqwest::Url::parse(url).ok())
        .ok_or("url must be a complete address")?;
    rule(url.scheme() == "https", "url must use https")?;
    rule(
        url.domain().is_some() && url.port().is_none(),
        "url must name a domain, without an IP address or a port",
    )?;
    rule(
        url.username().is_empty() && url.password().is_none() && url.fragment().is_none(),
        "url must not contain credentials or a fragment",
    )?;
    rule(
        url.as_str().len() <= 2048,
        "url must have at most 2048 bytes",
    )?;
    rule(
        list.iter().all(|s| s["url"] != entry["url"]),
        "url is already in the catalogue or in an earlier entry",
    )
}

#[derive(Serialize, Default)]
pub struct Selection {
    outlets: BTreeSet<String>,
    muted: BTreeSet<String>,
}

impl Selection {
    pub(crate) fn new(mut muted: BTreeSet<String>) -> Result<Self> {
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

    pub(crate) fn filter(&self, events: &mut Vec<Event>, lang: &str) {
        let mut changed = BTreeSet::new();
        events.retain_mut(|event| {
            let old = event.sources.len();
            event
                .sources
                .retain(|s| self.allows(&s.outlet) && !crate::live::programme_listing(s));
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

/// Stories of the current publication, by language and muted outlets. Readers
/// with the same choice share them, so keep nothing of a reader in here.
#[derive(Default)]
pub(crate) struct Published {
    revision: String,
    editions: HashMap<(String, BTreeSet<String>), Arc<Vec<Event>>>,
}

impl Published {
    /// Each edition takes several megabytes.
    const LIMIT: usize = 4;

    fn get(&self, revision: &str, lang: &str, muted: &BTreeSet<String>) -> Option<Arc<Vec<Event>>> {
        if self.revision != revision {
            return None;
        }
        self.editions.get(&(lang.into(), muted.clone())).cloned()
    }

    fn keep(&mut self, revision: String, lang: &str, muted: &BTreeSet<String>, events: Vec<Event>) {
        if self.revision != revision || self.editions.len() >= Self::LIMIT {
            self.revision = revision;
            self.editions.clear();
        }
        self.editions
            .insert((lang.into(), muted.clone()), events.into());
    }
}

impl Database {
    pub async fn selected(
        &self,
        reader: &str,
        lang: &str,
    ) -> Result<(Vec<Event>, Option<Selection>)> {
        self.selected_on(&self.connect().await?, reader, lang).await
    }

    pub async fn selected_on(
        &self,
        db: &Client,
        reader: &str,
        lang: &str,
    ) -> Result<(Vec<Event>, Option<Selection>)> {
        let Some(selection) = self.selection(db, reader).await? else {
            return Ok((self.reports(db, lang, None).await?, None));
        };
        // Read the revision first. If a publication follows in between, its
        // stories are kept under the old one and the next request reads again.
        let revision = self.revision(db).await?;
        if let Some(revision) = &revision {
            let kept = self
                .published
                .lock()
                .unwrap()
                .get(revision, lang, &selection.muted);
            if let Some(events) = kept {
                return Ok((Vec::clone(&events), Some(selection)));
            }
        }
        let mut events = self.reports(db, lang, None).await?;
        selection.filter(&mut events, lang);
        crate::episodes::annotate(&mut events);
        // An edition that expires in between reads as empty. Never keep that.
        if let Some(revision) = revision
            && !events.is_empty()
        {
            let mut published = self.published.lock().unwrap();
            published.keep(revision, lang, &selection.muted, events.clone());
        }
        Ok((events, Some(selection)))
    }

    async fn selection(&self, db: &Client, reader: &str) -> Result<Option<Selection>> {
        if !self.live {
            return Ok(None);
        }
        let row = db
            .query_opt("SELECT muted FROM readers WHERE id=$1", &[&reader])
            .await?;
        let muted = row.map(|r| r.get::<_, Vec<String>>(0)).unwrap_or_default();
        Selection::new(muted.into_iter().collect()).map(Some)
    }

    /// Named stories with this reader's sources. Links to stories outside
    /// `ids` and episodes are left out.
    pub async fn stories(&self, reader: &str, lang: &str, ids: &[&str]) -> Result<Vec<Event>> {
        let db = self.connect().await?;
        let mut events = self.reports(&db, lang, Some(ids)).await?;
        if let Some(selection) = self.selection(&db, reader).await? {
            selection.filter(&mut events, lang);
        }
        Ok(events)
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

    pub async fn usage_stats(&self, db: &Client, reader: &str) -> Result<Value> {
        let row=db.query_one(
            "SELECT COALESCE((SELECT hits FROM cache_usage WHERE reader=$1 AND day=current_date),0)",
            &[&reader]).await?;
        let mut usage = json!({"cacheHits":row.get::<_,i64>(0)});
        if self.live {
            usage["feeds"] = polls::status(db, reader).await?;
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
    fn rejected_additions_name_the_entry_and_the_rule() {
        let feed = |n: usize| json!({"outlet":"Test","lang":"en","url":format!("https://news.example.org/{n}")});
        let reason = |rows: &[Value]| combined(&serde_json::to_vec(rows).unwrap()).unwrap_err();
        let mut rows = [feed(1), feed(2), feed(3)];
        rows[2]["lang"] = json!("xx");
        let message = reason(&rows);
        assert!(message.starts_with("entry 3: lang must be one of "));
        assert!(message.contains("it") && message.contains("de"));
        rows[2] = feed(1);
        let message = reason(&rows);
        assert!(message.starts_with("entry 3: url is already"));
        assert!(!message.contains("example.org"));
        rows[0]["country"] = json!("XX");
        assert!(reason(&rows).starts_with("entry 1: country"));
        assert!(combined(b"[{]").unwrap_err().contains("line 1 column 3"));
    }

    #[test]
    fn old_programme_listings_disappear_without_losing_real_coverage() {
        let listing = crate::types::Source {
            lang: "it".into(),
            outlet: "Test".into(),
            title: "Speciale Tg1 del 09/03/2026".into(),
            ..Default::default()
        };
        let report = crate::types::Source {
            title: "Riapre il ponte".into(),
            ..listing.clone()
        };
        let mut events = vec![
            Event {
                id: "solo".into(),
                sources: vec![listing.clone()],
                ..Default::default()
            },
            Event {
                id: "mixed".into(),
                sources: vec![listing, report],
                ..Default::default()
            },
        ];
        let mut selection = Selection::default();
        selection.outlets.insert("Test".into());
        selection.filter(&mut events, "it");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, "mixed");
        assert_eq!(events[0].sources.len(), 1);
        assert_eq!(events[0].title, "Riapre il ponte");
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
