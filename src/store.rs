use crate::{
    Error, Result, ingest,
    types::{Claim, Event, Source},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::{Client, NoTls};

#[derive(Clone)]
pub struct Database {
    url: String,
    adapter: String,
    pub live: bool,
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
        let fetched = crate::live::fetch().await.map_err(|_| Error("feeds"))?;
        if !fetched.iter().any(|s| !s.social) {
            return Err(Error("feeds"));
        }
        let mut db = self.connect().await?;
        let tx = db.transaction().await?;
        tx.execute("DELETE FROM articles WHERE seen_at < now()-interval '7 days' OR data->>'social'='true'",&[]).await?;
        tx.execute(
            "DELETE FROM attempts WHERE started < now()-interval '7 days'",
            &[],
        )
        .await?;
        tx.execute("INSERT INTO articles(id,data) SELECT DISTINCT ON (s->>'id') s->>'id',s FROM jsonb_array_elements($1::jsonb) AS s
          ON CONFLICT(id) DO UPDATE SET data=excluded.data,seen_at=now()",&[&json!(fetched)]).await?;
        let sources=tx.query("SELECT data FROM articles WHERE data->>'social'='false' ORDER BY data->>'date' DESC,id LIMIT 1800",&[]).await?.into_iter()
            .map(|r|serde_json::from_value(r.get(0)).map_err(|_|Error("database"))).collect::<Result<Vec<Source>>>()?;
        tx.commit().await?;
        crate::embeddings::update(&sources, vectors).await;
        let mut editions = Vec::new();
        for lang in ["it", "es", "en"] {
            let events = crate::live::events_with_vectors(lang, &sources, vectors);
            if events.is_empty() {
                return Err(Error("feeds"));
            }
            for (position, event) in events.iter().enumerate() {
                editions
                    .push(json!({"lang":lang,"position":position,"id":event.id,"evidence":event}));
            }
        }
        let tx = db.transaction().await?;
        tx.execute("DELETE FROM reports", &[]).await?;
        tx.execute(
            "INSERT INTO reports SELECT * FROM jsonb_populate_recordset(NULL::reports,$1)",
            &[&json!(editions)],
        )
        .await?;
        tx.commit().await?;
        println!(
            "Feed refresh: {} items, {} events",
            fetched.len(),
            editions.len() / 3
        );
        Ok(())
    }
    pub async fn social(&self) -> Result<Vec<Value>> {
        if !self.live {
            return Ok(Vec::new());
        }
        Ok(self.connect().await?.query("SELECT data FROM articles WHERE data->>'social'='true' AND seen_at>now()-interval '1 hour' ORDER BY data->>'date' DESC LIMIT 25",&[]).await?.into_iter().map(|r|r.get(0)).collect())
    }
    pub async fn ready(&self) -> Result<bool> {
        let row=self.connect().await?.query_one("SELECT EXISTS (SELECT 1 FROM reports) AND (NOT $1 OR EXISTS(SELECT 1 FROM articles WHERE seen_at>now()-interval '24 hours'))",&[&self.live]).await?;
        Ok(row.get(0))
    }
    pub async fn complete(&self, owner: &str) -> Result<()> {
        self.connect()
            .await?
            .execute(
                "UPDATE schedules SET last_run=current_date WHERE reader=$1",
                &[&owner],
            )
            .await?;
        Ok(())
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
    pub async fn due(&self) -> Result<Vec<(String, String)>> {
        Ok(self.connect().await?.query("SELECT reader,lang FROM schedules JOIN accounts USING(reader) WHERE NOT disabled AND (last_run IS NULL OR last_run<current_date) AND hour_utc=extract(hour from now())",&[]).await?.into_iter().map(|r|(r.get(0),r.get(1))).collect())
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
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(serde_json::to_vec(&(&self.adapter, lang, event)).unwrap());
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
        let rows=db.query("SELECT fingerprint,result FROM attempts WHERE reader=$1 AND fingerprint=ANY($2) AND state='done'",&[&owner,&keys]).await?;
        for (event, key) in events.iter_mut().zip(keys) {
            event.claims.clear();
            if let Some(row) = rows.iter().find(|r| r.get::<_, &str>(0) == key) {
                event.claims = decode(row.get(1))?;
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
        if let Some(row)=tx.query_opt("SELECT result FROM attempts WHERE reader=$1 AND fingerprint=$2 AND
            ($3 OR state='done' OR (state='pending' AND started>now()-interval '2 minutes')) ORDER BY result IS NULL LIMIT 1",&[&owner,&key,&auto]).await? {
            return match row.get::<_,Option<Value>>(0) {
                Some(v)=>Ok(Reservation::Cached(decode(v)?)),
                None=>Err(Error("busy")),
            }
        }
        if !authorized {
            return Err(Error("token"));
        }
        let b = usage(tx.query_one(USAGE, &[&owner]).await?);
        if b.spent >= b.limit || (auto && b.prepared >= b.limit * b.automatic / 100) {
            return Err(Error("exhausted"));
        }
        let id=tx.query_one("INSERT INTO attempts(reader,fingerprint,automatic,started) VALUES ($1,$2,$3,now()) RETURNING id",&[&owner,&key,&auto]).await?.get(0);
        tx.commit().await?;
        Ok(Reservation::New(id))
    }
    pub async fn finish(&self, id: i64, result: Option<&Vec<Claim>>) -> Result<()> {
        let state = if result.is_some() { "done" } else { "failed" };
        self.connect()
            .await?
            .execute(
                "UPDATE attempts SET state=$2,result=$3 WHERE id=$1 AND state='pending'",
                &[&id, &state, &result.map(|v| serde_json::json!(v))],
            )
            .await?;
        Ok(())
    }
}

fn decode(value: Value) -> Result<Vec<Claim>> {
    serde_json::from_value(value).map_err(|_| Error("database"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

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
            Err(Error("busy"))
        ));
        db.finish(lost, None).await.unwrap();
        assert!(matches!(
            db.reserve(&a, &events[i], "it", true, true).await,
            Err(Error("busy"))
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
