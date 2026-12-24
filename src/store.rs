use crate::{
    Error, Result, ingest,
    types::{Claim, Event, Source},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::{Client, NoTls};
mod refresh;

#[derive(Clone)]
pub struct Database {
    url: String,
    adapter: String,
    pub live: bool,
    pub spending: Option<crate::spending::Ceilings>,
    last_edition: std::sync::Arc<tokio::sync::Mutex<refresh::LastEdition>>,
}

#[derive(Deserialize)]
pub struct Limits {
    pub limit: i32,
    pub automatic: i32,
}
#[derive(Serialize, Debug)]
pub struct Budget {
    pub limit: i32,
    pub automatic: i32,
    pub spent: i32,
    pub prepared: i32,
    pub reset: String,
}
pub enum Reservation {
    Cached(Vec<Claim>),
    New(i64),
}

const USAGE: &str = "SELECT maximum, r.automatic,
count(a.id)::int, count(a.id) FILTER (WHERE a.automatic)::int,
(current_date + 1)::text || 'T00:00:00Z'
FROM readers r LEFT JOIN attempts a ON a.reader=r.id AND started>=current_date
WHERE r.id=$1 GROUP BY r.id";
fn usage(row: tokio_postgres::Row) -> Budget {
    Budget {
        limit: row.get(0),
        automatic: row.get(1),
        spent: row.get(2),
        prepared: row.get(3),
        reset: row.get(4),
    }
}

impl Database {
    pub fn new(url: String, adapter: String) -> Self {
        Self {
            url,
            adapter,
            live: false,
            spending: None,
            last_edition: Default::default(),
        }
    }
    pub(crate) async fn connect(&self) -> Result<Client> {
        let (client, connection) = tokio_postgres::connect(&self.url, NoTls).await?;
        tokio::spawn(async move {
            if connection.await.is_err() {
                eprintln!("Postgres connection closed");
            }
        });
        client
            .batch_execute(if self.live {
                "SET TIME ZONE 'UTC'; SET search_path TO riscontro_live"
            } else {
                "SET TIME ZONE 'UTC'; SET search_path TO riscontro_demo"
            })
            .await?;
        Ok(client)
    }
    pub async fn load(&self) -> Result<()> {
        let mut db = self.connect().await?;
        let tx = db.transaction().await?;
        tx.batch_execute(if self.live {
            "CREATE SCHEMA IF NOT EXISTS riscontro_live"
        } else {
            "CREATE SCHEMA IF NOT EXISTS riscontro_demo"
        })
        .await?;
        tx.batch_execute(include_str!("schema.sql")).await?;
        if self.live {
            tx.commit().await?;
            return Ok(());
        }
        tx.batch_execute("DELETE FROM reports").await?;
        for lang in ["it", "es", "en"] {
            for (position, event) in ingest::events(lang).into_iter().enumerate() {
                crate::model::compare(&event, lang, None)
                    .await
                    .map_err(|_| Error("invalid"))?;
                tx.execute(
                    "INSERT INTO reports VALUES($1,$2,$3,$4)",
                    &[
                        &lang,
                        &event.id,
                        &(position as i32),
                        &serde_json::json!(event),
                    ],
                )
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
    pub async fn refresh(
        &self,
        vectors: &mut std::collections::HashMap<String, Vec<f32>>,
    ) -> Result<()> {
        let mut last = self.last_edition.lock().await;
        let mut db = self.connect().await?;
        let mut fetched = crate::live::fetch(Some(&db))
            .await
            .map_err(|_| Error("feeds"))?;
        let tx = db.transaction().await?;
        tx.execute("DELETE FROM articles WHERE seen_at < now()-interval '7 days' OR data->>'social'='true'",&[]).await?;
        tx.execute(
            "DELETE FROM attempts WHERE started < now()-interval '7 days'",
            &[],
        )
        .await?;
        crate::catalogue::save_articles(&tx, &mut fetched).await?;
        let sources = crate::catalogue::recent_articles(&tx)
            .await?
            .into_iter()
            .map(|r| serde_json::from_value(r).map_err(|_| Error("database")))
            .collect::<Result<Vec<Source>>>()?;
        tx.commit().await?;
        crate::embeddings::update(&db, &sources, vectors).await;
        let basis = crate::live::fingerprint(&sources, vectors);
        if last.unchanged(&db, basis).await? {
            println!(
                "Feed refresh: {} items, news edition unchanged",
                fetched.len()
            );
            return Ok(());
        }
        // All language editions share one event namespace. Match prior
        // evidence once to keep links stable across a change of lead report.
        let previous = db
            .query(
                "SELECT evidence FROM reports WHERE lang='it' ORDER BY id",
                &[],
            )
            .await?
            .into_iter()
            .map(|r| serde_json::from_value(r.get(0)).map_err(|_| Error("database")))
            .collect::<Result<Vec<Event>>>()?;
        let catalogue = last.days.build(&sources, vectors, &previous);
        let mut editions = Vec::new();
        for lang in ["it", "es", "en"] {
            let events = catalogue.edition(lang);
            if events.is_empty() {
                return Err(Error("feeds"));
            }
            for (position, event) in events.iter().enumerate() {
                editions
                    .push(json!({"lang":lang,"position":position,"id":event.id,"evidence":event}));
            }
        }
        let count = editions.len() / 3;
        last.publish(&db, basis, editions).await?;
        println!("Feed refresh: {} items, {} events", fetched.len(), count);
        Ok(())
    }
    pub async fn social(&self) -> Result<Vec<Value>> {
        if !self.live {
            return Ok(Vec::new());
        }
        Ok(self.connect().await?.query("SELECT data FROM articles WHERE data->>'social'='true' AND seen_at>now()-interval '1 hour' ORDER BY data->>'date' DESC LIMIT 25",&[]).await?.into_iter().map(|r|r.get(0)).collect())
    }
    pub async fn ready(&self) -> Result<bool> {
        let row = self
            .connect()
            .await?
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM reports WHERE lang='it')
            AND EXISTS (SELECT 1 FROM reports WHERE lang='es')
            AND EXISTS (SELECT 1 FROM reports WHERE lang='en')
            AND (NOT $1 OR EXISTS(SELECT 1 FROM articles WHERE seen_at>now()-interval '24 hours'))",
                &[&self.live],
            )
            .await?;
        Ok(row.get(0))
    }
    pub async fn schedule(&self, owner: &str, lang: &str, hour: Option<i32>) -> Result<()> {
        let db = self.connect().await?;
        if let Some(h) = hour {
            if !(0..24).contains(&h) || !matches!(lang, "it" | "es" | "en") {
                return Err(Error("invalid"));
            }
            db.execute("INSERT INTO schedules(reader,lang,hour_utc) VALUES ($1,$2,$3) ON CONFLICT(reader) DO UPDATE SET lang=$2,hour_utc=$3",&[&owner,&lang,&h]).await?;
        } else {
            db.execute("DELETE FROM schedules WHERE reader=$1", &[&owner])
                .await?;
        }
        Ok(())
    }
    pub async fn scheduled(&self, owner: &str) -> Result<Option<Value>> {
        Ok(self
            .connect()
            .await?
            .query_opt(
                "SELECT lang,hour_utc FROM schedules WHERE reader=$1",
                &[&owner],
            )
            .await?
            .map(|r| json!({"lang":r.get::<_,String>(0),"hour":r.get::<_,i32>(1)})))
    }
    pub async fn events(&self, lang: &str) -> Result<Vec<Event>> {
        if !matches!(lang, "it" | "es" | "en") {
            return Err(Error("invalid"));
        }
        self.connect()
            .await?
            .query(
                "SELECT evidence FROM reports WHERE lang=$1 AND (NOT $2 OR EXISTS (SELECT 1 FROM articles WHERE seen_at>now()-interval '24 hours')) ORDER BY position",
                &[&lang,&self.live],
            )
            .await?
            .into_iter()
            .map(|r| serde_json::from_value(r.get(0)).map_err(|_| Error("database")))
            .collect()
    }
    pub async fn budget(&self, owner: &str, limits: Option<Limits>) -> Result<Budget> {
        let db = self.connect().await?;
        if let Some(limits) = limits {
            if !(0..=1000).contains(&limits.limit) || !(0..=100).contains(&limits.automatic) {
                return Err(Error("invalid"));
            }
            db.execute(
                "UPDATE readers SET maximum=$2,automatic=$3 WHERE id=$1",
                &[&owner, &limits.limit, &limits.automatic],
            )
            .await?;
        }
        Ok(usage(
            db.query_opt(USAGE, &[&owner])
                .await?
                .ok_or(Error("session"))?,
        ))
    }
    // Include all source revisions, reviewed output and route in cache identity.
    fn key(&self, event: &Event, lang: &str) -> String {
        let raw = self.previous_key(event, lang);
        if self.live {
            format!("evidence3:{raw}")
        } else {
            raw
        }
    }

    fn previous_key(&self, event: &Event, lang: &str) -> String {
        use sha2::{Digest, Sha256};
        // An unrelated addition to the timeline does not alter a comparison.
        // Questions include their related evidence in the request key.
        let digest = if self.live {
            let mut reports: Vec<_> = event.sources.iter().map(Source::evidence).collect();
            reports.sort_by_key(|s| s.id);
            Sha256::digest(serde_json::to_vec(&(&self.adapter, lang, &event.id, reports)).unwrap())
        } else {
            Sha256::digest(serde_json::to_vec(&(&self.adapter, lang, event)).unwrap())
        };
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }
    pub async fn hydrate(&self, owner: &str, events: &mut [Event], lang: &str) -> Result<Budget> {
        let db = self.connect().await?;
        db.execute(
            "INSERT INTO readers(id) VALUES ($1) ON CONFLICT DO NOTHING",
            &[&owner],
        )
        .await?;
        let keys: Vec<_> = events.iter().map(|event| self.key(event, lang)).collect();
        if !keys.is_empty() {
            let rows = db
                .query(
                    "SELECT DISTINCT ON (fingerprint) fingerprint,result FROM attempts
                 WHERE reader=$1 AND fingerprint=ANY($2) AND state='done'
                 ORDER BY fingerprint,id DESC",
                    &[&owner, &keys],
                )
                .await?;
            let cached: std::collections::HashMap<&str, &tokio_postgres::Row> =
                rows.iter().map(|row| (row.get(0), row)).collect();
            for (event, key) in events.iter_mut().zip(keys) {
                event.claims.clear();
                if let Some(row) = cached.get(key.as_str()) {
                    event.claims = decode(row.get(1))?;
                }
            }
        }
        Ok(usage(db.query_one(USAGE, &[&owner]).await?))
    }
    pub async fn reserve(
        &self,
        owner: &str,
        event: &Event,
        lang: &str,
        auto: bool,
        authorized: bool,
    ) -> Result<Reservation> {
        let key = self.key(event, lang);
        let mut db = self.connect().await?;
        let tx = db.transaction().await?;
        // Serialize admission per reader, never hold the lock over a model call.
        tx.query_opt("SELECT id FROM readers WHERE id=$1 FOR UPDATE", &[&owner])
            .await?
            .ok_or(Error("session"))?;
        if let Some(row)=tx.query_opt("SELECT result, state='pending' AND started>now()-interval '2 minutes' FROM attempts WHERE reader=$1 AND fingerprint=$2 AND
            ($3 OR state='done' OR (state='pending' AND started>now()-interval '2 minutes')) ORDER BY result IS NULL,id DESC LIMIT 1",&[&owner,&key,&auto]).await? {
            return match row.get::<_,Option<Value>>(0) {
                Some(v)=>{
                    let claims=decode(v)?;
                    tx.execute("INSERT INTO cache_usage AS c(reader) VALUES ($1) ON CONFLICT(reader)
                        DO UPDATE SET hits=CASE WHEN c.day=current_date THEN c.hits+1 ELSE 1 END,day=current_date",
                        &[&owner]).await?;
                    tx.commit().await?;
                    Ok(Reservation::Cached(claims))
                },
                None if row.get::<_,bool>(1)=>Err(Error("busy")),
                None=>Err(Error("previous_attempt")),
            }
        }
        // Old evidence was validated under different rules. Do not serve it,
        // and never turn a validator upgrade into an automatic second debit.
        if self.live
            && auto
            && tx
                .query_opt(
                    "SELECT 1 FROM attempts WHERE reader=$1 AND fingerprint=$2 LIMIT 1",
                    &[&owner, &self.previous_key(event, lang)],
                )
                .await?
                .is_some()
        {
            return Err(Error("previous_attempt"));
        }
        if !authorized {
            return Err(Error("token"));
        }
        let b = usage(tx.query_one(USAGE, &[&owner]).await?);
        if b.spent >= b.limit || (auto && b.prepared >= b.limit * b.automatic / 100) {
            return Err(Error("exhausted"));
        }
        if let Some(caps) = self.spending {
            caps.reserve(&tx).await?;
        }
        let id=tx.query_one("INSERT INTO attempts(reader,fingerprint,automatic,started) VALUES ($1,$2,$3,now()) RETURNING id",&[&owner,&key,&auto]).await?.get(0);
        tx.commit().await?;
        Ok(Reservation::New(id))
    }
    pub async fn finish(&self, id: i64, result: Option<&Vec<Claim>>) -> Result<()> {
        let state = if result.is_some() { "done" } else { "failed" };
        let affected = self
            .connect()
            .await?
            .execute(
                "UPDATE attempts SET state=$2,result=$3 WHERE id=$1 AND state='pending'",
                &[&id, &state, &result.map(|v| serde_json::json!(v))],
            )
            .await?;
        if affected != 1 {
            return Err(Error("conflict"));
        }
        Ok(())
    }
}

fn decode(value: Value) -> Result<Vec<Claim>> {
    serde_json::from_value(value).map_err(|_| Error("database"))
}

#[cfg(test)]
pub(crate) async fn cache_test_db() -> Client {
    let url = std::env::var("RISCONTRO_CATALOGUE_TEST_URL").unwrap();
    let mut db = Database::new(url, "test".into());
    db.live = true;
    let client = db.connect().await.unwrap();
    // The isolated source fixture has already created the schema. Each test
    // uses private shadow tables and drops them by closing its own connection.
    client
        .batch_execute(
            "
        CREATE TEMP TABLE rss_cache (LIKE riscontro_live.rss_cache INCLUDING ALL);
        CREATE TEMP TABLE headline_vectors (LIKE riscontro_live.headline_vectors INCLUDING ALL);
        CREATE TEMP TABLE reports (LIKE riscontro_live.reports INCLUDING ALL);
        SET search_path TO pg_temp",
        )
        .await
        .unwrap();
    client
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn comparison_cache_tracks_material_evidence() {
        let mut db = Database::new(String::new(), "route".into());
        db.live = true;
        let mut event = ingest::events("it").remove(0);
        let key = db.key(&event, "it");
        event.sources[0].updated_at = "2026-12-24T11:00:00Z".into();
        event.sources[0].format = "video".into();
        event.timeline.clear();
        event.sources.reverse();
        assert_eq!(key, db.key(&event, "it"));
        assert_ne!(key, db.key(&event, "es"));
        event.sources[0].title.push_str(" correction");
        assert_ne!(key, db.key(&event, "it"));
    }

    #[tokio::test]
    #[ignore = "requires the disposable live schema after source isolation"]
    async fn refresh_cache_legacy_evidence_never_triggers_automatic_rebilling() {
        let mut db = Database::new(
            std::env::var("RISCONTRO_CATALOGUE_TEST_URL").unwrap(),
            "test".into(),
        );
        db.live = true;
        let client = db.connect().await.unwrap();
        let owner = Uuid::new_v4().to_string();
        let mut events = ingest::events("it");
        let event = events.remove(0);
        client
            .execute("INSERT INTO readers(id) VALUES ($1)", &[&owner])
            .await
            .unwrap();
        let old = db.previous_key(&event, "it");
        let current = db.key(&event, "it");
        let insert = "INSERT INTO attempts(reader,automatic,fingerprint,state,result) VALUES ($1,true,$2,'done',$3)";
        let original = json!(event.claims);
        client
            .execute(insert, &[&owner, &old, &original])
            .await
            .unwrap();
        let mut list = vec![event.clone()];
        db.hydrate(&owner, &mut list, "it").await.unwrap();
        assert!(list[0].claims.is_empty());
        assert!(matches!(
            db.reserve(&owner, &event, "it", true, true).await,
            Err(Error("previous_attempt"))
        ));
        assert_eq!(db.budget(&owner, None).await.unwrap().spent, 1);
        client
            .execute(insert, &[&owner, &current, &json!([])])
            .await
            .unwrap();
        client
            .execute(insert, &[&owner, &current, &original])
            .await
            .unwrap();
        db.hydrate(&owner, &mut list, "it").await.unwrap();
        assert_eq!(json!(list[0].claims), original);
        let Reservation::Cached(claims) =
            db.reserve(&owner, &event, "it", true, false).await.unwrap()
        else {
            panic!()
        };
        assert_eq!(json!(claims), original);
        client
            .execute("DELETE FROM readers WHERE id=$1", &[&owner])
            .await
            .unwrap();
    }

    #[tokio::test]
    #[ignore = "requires local Riscontro database with initialized schema"]
    async fn ledger() {
        let db = Database::new(
            std::env::var("DATABASE_URL").expect("set DATABASE_URL"),
            "test".into(),
        );
        let a = Uuid::new_v4().to_string();
        let b = Uuid::new_v4().to_string();
        let events = ingest::events("it");
        for owner in [&a, &b] {
            db.hydrate(owner, &mut events.clone(), "it").await.unwrap();
            db.budget(
                owner,
                Some(Limits {
                    limit: 2,
                    automatic: 50,
                }),
            )
            .await
            .unwrap();
        }
        let Reservation::New(id) = db.reserve(&a, &events[0], "it", true, true).await.unwrap()
        else {
            panic!()
        };
        assert!(matches!(
            db.reserve(&a, &events[0], "it", false, true).await,
            Err(Error("busy"))
        ));
        db.finish(id, Some(&events[0].claims)).await.unwrap();
        assert!(matches!(db.finish(id, None).await, Err(Error("conflict"))));
        let mut hydrated = vec![events[0].clone(), events[1].clone(), events[0].clone()];
        db.hydrate(&a, &mut hydrated, "it").await.unwrap();
        assert_eq!(hydrated[0].claims.len(), events[0].claims.len());
        assert!(hydrated[1].claims.is_empty());
        assert_eq!(hydrated[2].claims.len(), events[0].claims.len());
        assert!(matches!(
            db.reserve(&a, &events[0], "it", true, false).await,
            Ok(Reservation::Cached(_))
        ));
        assert!(matches!(
            db.reserve(&a, &events[1], "it", true, true).await,
            Err(Error("exhausted"))
        ));
        assert!(matches!(
            db.reserve(&b, &events[0], "it", false, false).await,
            Err(Error("token"))
        ));
        assert_eq!(db.budget(&b, None).await.unwrap().spent, 0);
        let (x, y) = tokio::join!(
            db.reserve(&a, &events[1], "it", false, true),
            db.reserve(&a, &events[2], "it", false, true)
        );
        assert!(matches!(
            (&x, &y),
            (Ok(_), Err(Error("exhausted"))) | (Err(Error("exhausted")), Ok(_))
        ));
        let i = if x.is_ok() { 1 } else { 2 };
        let Reservation::New(lost) = x.or(y).unwrap() else {
            panic!()
        };
        assert_eq!(db.budget(&a, None).await.unwrap().spent, 2);
        let client = db.connect().await.unwrap();
        client
            .execute(
                "UPDATE attempts SET started=now()-interval '1 day' WHERE reader=$1",
                &[&a],
            )
            .await
            .unwrap();
        assert_eq!(db.budget(&a, None).await.unwrap().spent, 0);
        assert!(matches!(
            db.reserve(&a, &events[i], "it", true, true).await,
            Err(Error("previous_attempt"))
        ));
        db.finish(lost, None).await.unwrap();
        assert!(matches!(
            db.reserve(&a, &events[i], "it", true, true).await,
            Err(Error("previous_attempt"))
        ));
        assert!(matches!(
            db.reserve(&a, &events[i], "it", false, true).await,
            Ok(Reservation::New(_))
        ));
        client
            .execute("DELETE FROM readers WHERE id IN ($1,$2)", &[&a, &b])
            .await
            .unwrap();
    }
}
