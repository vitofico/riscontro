use crate::{
    Error, Result, ingest,
    types::{Claim, Event, Source},
};
use futures::TryStreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use tokio_postgres::{Client, NoTls};
mod refresh;

const SLOTS: usize = 32;
const WAIT: std::time::Duration = std::time::Duration::from_secs(5);
/// How long a shutdown waits for open requests and their transactions.
pub(crate) const DRAIN: std::time::Duration = std::time::Duration::from_secs(20);

#[derive(Clone)]
pub struct Database {
    url: String,
    slots: std::sync::Arc<tokio::sync::Semaphore>,
    adapter: String,
    pub live: bool,
    pub scheduling: bool,
    pub draining: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub reader_ceiling: i32,
    pub spending: Option<crate::spending::Ceilings>,
    last_edition: std::sync::Arc<tokio::sync::Mutex<refresh::LastEdition>>,
    pub(crate) published: std::sync::Arc<std::sync::Mutex<crate::catalogue::Published>>,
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
#[derive(Clone, Copy)]
pub(crate) enum Mode<'a> {
    Manual,
    Prepare,
    Scheduled(&'a crate::scheduler::Job),
}
impl Mode<'_> {
    pub fn automatic(self) -> bool {
        !matches!(self, Self::Manual)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Prepare => "prepare",
            Self::Scheduled(_) => "scheduled",
        }
    }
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
fn usage(row: tokio_postgres::Row, ceiling: i32) -> Budget {
    Budget {
        limit: row.get::<_, i32>(0).min(ceiling),
        automatic: row.get(1),
        spent: row.get(2),
        prepared: row.get(3),
        reset: row.get(4),
    }
}

/// Name a database failure without its message, which can quote row data.
pub(crate) fn failure(error: &tokio_postgres::Error) -> String {
    if let Some(code) = error.code() {
        return format!("SQLSTATE {}", code.code());
    }
    let text = error.to_string();
    let kind = text.split(':').next().unwrap_or_default();
    let cause = std::error::Error::source(error)
        .and_then(|cause| cause.downcast_ref::<std::io::Error>())
        .map(|cause| format!(" ({:?})", cause.kind()));
    format!("{kind}{}", cause.unwrap_or_default())
}

// A full pool fails many requests at once. One line per minute is enough.
fn pool_exhausted() {
    use std::time::{Duration, Instant};
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    if last.is_none_or(|at| at.elapsed() > Duration::from_secs(60)) {
        *last = Some(Instant::now());
        eprintln!("All {SLOTS} database connections stayed in use for {WAIT:?}");
    }
}

fn migration_error(error: tokio_postgres::Error) -> &'static str {
    use tokio_postgres::error::SqlState;
    match error.code() {
        Some(&SqlState::INSUFFICIENT_PRIVILEGE) => {
            "Migration permission denied. Run riscontro migrate with a schema owner"
        }
        Some(&SqlState::LOCK_NOT_AVAILABLE) => {
            "Migration lock timed out. Check PostgreSQL blockers before retrying"
        }
        _ => {
            eprintln!("Database migration failure: {}", failure(&error));
            "Database migration failed. Check schema compatibility"
        }
    }
}

impl Database {
    pub fn new(url: String, adapter: String) -> Self {
        Self {
            url,
            slots: tokio::sync::Semaphore::new(SLOTS).into(),
            adapter,
            live: false,
            spending: None,
            reader_ceiling: 1000,
            scheduling: false,
            draining: Default::default(),
            last_edition: Default::default(),
            published: Default::default(),
        }
    }
    pub(crate) async fn connect(&self) -> Result<Client> {
        // A request can hold one connection while it opens another. The shared
        // deadline ends such a wait when every holder does the same.
        let deadline = tokio::time::Instant::now() + WAIT;
        let slot = tokio::time::timeout_at(deadline, self.slots.clone().acquire_owned()).await;
        let Ok(Ok(permit)) = slot else {
            pool_exhausted();
            return Err(Error("unavailable"));
        };
        tokio::time::timeout_at(deadline, self.open(permit))
            .await
            .map_err(|_| {
                eprintln!("Database connection timed out");
                Error("unavailable")
            })?
    }
    async fn open(&self, permit: tokio::sync::OwnedSemaphorePermit) -> Result<Client> {
        let (client, connection) = tokio_postgres::connect(&self.url, NoTls).await?;
        tokio::spawn(async move {
            let _slot = permit;
            if let Err(error) = connection.await {
                eprintln!("Postgres connection lost: {}", failure(&error));
            }
        });
        client
            .batch_execute(if self.live {
                "SET statement_timeout='15s'; SET lock_timeout='4s'; SET idle_in_transaction_session_timeout='30s'; SET TIME ZONE 'UTC'; SET search_path TO riscontro_live"
            } else {
                "SET statement_timeout='15s'; SET lock_timeout='4s'; SET idle_in_transaction_session_timeout='30s'; SET TIME ZONE 'UTC'; SET search_path TO riscontro_demo"
            })
            .await?;
        Ok(client)
    }
    pub async fn migrate(&self, apply: bool) -> std::result::Result<(), &'static str> {
        let mut db = self.connect().await.map_err(
            |_| "Cannot connect to PostgreSQL. Check DATABASE_URL and server availability",
        )?;
        let tx = db.transaction().await.map_err(migration_error)?;
        let start = std::time::Instant::now();
        if apply {
            tx.batch_execute(
                "SET LOCAL statement_timeout='90s'; SET LOCAL lock_timeout='8s';
                SELECT pg_advisory_xact_lock(777201,1)",
            )
            .await
            .map_err(migration_error)?;
        }
        let acquired = std::time::Instant::now();
        let history: bool = tx
            .query_one("SELECT to_regclass('schema_migrations') IS NOT NULL", &[])
            .await
            .map_err(migration_error)?
            .get(0);
        let revision: i32 = if history {
            tx.query_one(
                "SELECT coalesce(max(revision),0) FROM schema_migrations",
                &[],
            )
            .await
            .map_err(migration_error)?
            .get(0)
        } else {
            0
        };
        match revision {
            0 if apply => {
                tx.batch_execute(if self.live {
                    "CREATE SCHEMA IF NOT EXISTS riscontro_live"
                } else {
                    "CREATE SCHEMA IF NOT EXISTS riscontro_demo"
                })
                .await
                .map_err(migration_error)?;
                tx.batch_execute(include_str!("schema.sql"))
                    .await
                    .map_err(migration_error)?;
                if self.live {
                    refresh::adopt_legacy(&tx).await.map_err(migration_error)?;
                }
            }
            0 => {
                return Err("Database upgrade required. Run riscontro migrate with a schema owner");
            }
            1..=3 => {
                let matches:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE revision=1 AND migration='publication-scheduler-and-ledger' AND oldest_compatible=1)",&[]).await.map_err(migration_error)?.get(0);
                if !matches {
                    return Err(
                        "Schema migration 1 identity mismatch. Check the database schema and restore matching migration history before retrying",
                    );
                }
            }
            _ => return Err("Unsupported schema revision. Use the matching application version"),
        }
        if revision < 2 {
            if !apply {
                return Err("Database upgrade required. Run riscontro migrate with a schema owner");
            }
            tx.batch_execute(include_str!("feed.sql"))
                .await
                .map_err(migration_error)?;
        } else {
            let valid: bool = tx.query_one(
                "SELECT migration='shared-event-briefs' AND oldest_compatible=1 AND to_regclass('feed_entries') IS NOT NULL FROM schema_migrations WHERE revision=2",
                &[],
            ).await.map_err(migration_error)?.get(0);
            if !valid {
                return Err("Schema migration 2 identity mismatch");
            }
        }
        if revision < 3 {
            if !apply {
                return Err("Database upgrade required. Run riscontro migrate with a schema owner");
            }
            tx.batch_execute(include_str!("retire_headlines.sql"))
                .await
                .map_err(migration_error)?;
        } else {
            let valid: bool = tx.query_one(
                "SELECT migration='retire-headline-history' FROM schema_migrations WHERE revision=3",
                &[],
            ).await.map_err(migration_error)?.get(0);
            if !valid {
                return Err("Schema migration 3 identity mismatch");
            }
        }
        let result = tx.commit().await.map_err(migration_error);
        if apply {
            eprintln!(
                "Schema lock_wait_ms={} migration_ms={} committed={}",
                (acquired - start).as_millis(),
                acquired.elapsed().as_millis(),
                result.is_ok()
            );
        }
        result
    }
    pub async fn load(&self, apply: bool) -> std::result::Result<(), &'static str> {
        self.migrate(apply).await?;
        if !self.live {
            self.fixtures().await.map_err(|_|"Demo fixture validation or write failed. Check reports permissions and fixture integrity")?;
        }
        Ok(())
    }
    async fn fixtures(&self) -> Result<()> {
        let mut db = self.connect().await?;
        let tx = db.transaction().await?;
        tx.batch_execute("SELECT pg_advisory_xact_lock(777201,2)")
            .await?;
        tx.batch_execute("DELETE FROM reports").await?;
        for lang in crate::LANGUAGES {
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
    pub async fn prune(&self) -> Result<()> {
        if expire(&self.connect().await?).await.is_empty() {
            Ok(())
        } else {
            Err(Error("database"))
        }
    }
    pub async fn refresh(
        &self,
        vectors: &mut std::collections::HashMap<String, Vec<f32>>,
    ) -> Result<()> {
        let mut last = self.last_edition.lock().await;
        let mut db = self.connect().await?;
        let (mut fetched, polled) = crate::live::fetch(Some(&db))
            .await
            .map_err(|_| Error("feeds"))?;
        let tx = db.transaction().await?;
        clear_leads(&tx, &polled).await?;
        crate::catalogue::save_articles(&tx, &mut fetched).await?;
        let rows = crate::catalogue::recent_articles(&tx).await?;
        let total = rows.len();
        let sources: Vec<Source> = rows
            .into_iter()
            .filter_map(|row| serde_json::from_value(row).ok())
            .map(crate::live::upgrade_article)
            .collect();
        if total != sources.len() {
            eprintln!(
                "Skipped {} incompatible article rows",
                total - sources.len()
            );
        }
        // Never replace a working catalogue with a mostly unreadable snapshot.
        if sources.is_empty() || sources.len() * 2 < total {
            return Err(Error("build"));
        }
        tx.commit().await?;
        crate::embeddings::update(&db, &sources, vectors).await;
        let pivot = last
            .headlines
            .update(&sources, std::time::Duration::from_secs(60))
            .await;
        let basis = crate::live::publication_fingerprint(&sources, vectors, &pivot);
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
        let catalogue = refresh::busy(|| {
            last.days
                .build_with_pivot(&sources, vectors, &previous, &pivot)
        });
        let count = last
            .publish(&mut db, basis, |lang| catalogue.edition(lang))
            .await?;
        println!("Feed refresh: {} items, {} events", fetched.len(), count);
        Ok(())
    }
    pub async fn social(
        &self,
        outlets: &[String],
        after: Option<&str>,
    ) -> Result<(Vec<Value>, Option<String>)> {
        if !self.live {
            return Ok(Default::default());
        }
        social_page(&self.connect().await?, outlets, after).await
    }
    pub(crate) async fn social_posts(&self) -> Result<Vec<Value>> {
        let rows = self
            .connect()
            .await?
            .query(
                "SELECT data FROM articles WHERE data->>'social'='true' AND seen_at>now()-interval '1 hour'",
                &[],
            )
            .await?;
        Ok(rows.into_iter().map(|row| row.get(0)).collect())
    }
    /// The caller keeps the connection for the next probe. A failure or a
    /// timeout drops it.
    pub async fn ready(&self, held: &mut Option<Client>) -> Result<bool> {
        let db = match held.take() {
            Some(client) if !client.is_closed() => client,
            _ => self.connect().await?,
        };
        let row = db
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM reports WHERE lang='it')
            AND EXISTS (SELECT 1 FROM reports WHERE lang='es')
            AND EXISTS (SELECT 1 FROM reports WHERE lang='en')
            AND EXISTS (SELECT 1 FROM reports WHERE lang='fr')
            AND EXISTS (SELECT 1 FROM reports WHERE lang='de')
            AND (NOT $1 OR (EXISTS(SELECT 1 FROM articles WHERE seen_at>now()-interval '24 hours' AND data->>'social' IS DISTINCT FROM 'true') AND EXISTS(SELECT 1 FROM publication WHERE verified_at>now()-interval '24 hours')))",
                &[&self.live],
            )
            .await?;
        *held = Some(db);
        Ok(row.get(0))
    }
    pub async fn schedule(&self, owner: &str, lang: &str, hour: Option<i32>) -> Result<()> {
        let db = self.connect().await?;
        if let Some(h) = hour {
            if !(0..24).contains(&h) || !crate::LANGUAGES.contains(&lang) {
                return Err(Error("invalid"));
            }
            db.execute("INSERT INTO schedules(reader,lang,hour_utc) VALUES ($1,$2,$3) ON CONFLICT(reader) DO UPDATE SET lang=$2,hour_utc=$3,retry_after=NULL,outcome=NULL,completed_at=NULL,attempted_at=NULL,attempts_today=0,prepared=0,skipped=0",&[&owner,&lang,&h]).await?;
        } else {
            db.execute("DELETE FROM schedules WHERE reader=$1", &[&owner])
                .await?;
        }
        Ok(())
    }
    pub async fn scheduled(&self, db: &Client, owner: &str) -> Result<Option<Value>> {
        Ok(db
            .query_opt(
                "SELECT jsonb_strip_nulls(jsonb_build_object('lang',lang,'hour',hour_utc,'outcome',outcome,
                    'active',$2::boolean,'attemptedAt',attempted_at,'completedAt',completed_at,'prepared',prepared,'skipped',skipped))
                  FROM schedules WHERE reader=$1",
                &[&owner,&self.scheduling],
            )
            .await?
            .map(|r| r.get(0)))
    }
    pub async fn events(&self, lang: &str) -> Result<Vec<Event>> {
        self.reports(&self.connect().await?, lang, None).await
    }
    pub(crate) async fn current_revision(&self) -> Result<Option<String>> {
        self.revision(&self.connect().await?).await
    }
    /// Names the current publication, and changes with every refresh. Nothing
    /// when the last one is more than a day old.
    pub(crate) async fn revision(&self, client: &Client) -> Result<Option<String>> {
        Ok(client
            .query_opt(
                "SELECT encode(basis,'hex')||' '||verified_at FROM publication
                 WHERE verified_at>now()-interval '24 hours'
                 AND EXISTS (SELECT 1 FROM articles WHERE seen_at>now()-interval '24 hours' AND data->>'social' IS DISTINCT FROM 'true')",
                &[],
            )
            .await?
            .map(|row| row.get(0)))
    }
    pub(crate) async fn reports(
        &self,
        client: &Client,
        lang: &str,
        ids: Option<&[&str]>,
    ) -> Result<Vec<Event>> {
        if !crate::LANGUAGES.contains(&lang) {
            return Err(Error("invalid"));
        }
        let rows=client.query_raw(
            "SELECT evidence FROM reports WHERE lang=$1 AND (NOT $2 OR
             EXISTS (SELECT 1 FROM publication WHERE verified_at>now()-interval '24 hours')
             AND EXISTS (SELECT 1 FROM articles WHERE seen_at>now()-interval '24 hours' AND data->>'social' IS DISTINCT FROM 'true'))
             AND ($3::text[] IS NULL OR id=ANY($3))
             ORDER BY position,id",
            [&lang as &(dyn tokio_postgres::types::ToSql + Sync), &self.live, &ids],
        ).await?;
        rows.map_ok(|row| {
            row.try_get::<_, tokio_postgres::types::Json<Event>>(0)
                .map(|event| event.0)
        })
        .and_then(std::future::ready)
        .try_collect()
        .await
        .map_err(Error::from)
    }
    pub async fn budget(&self, owner: &str, limits: Option<Limits>) -> Result<Budget> {
        let mut db = self.connect().await?;
        let row = if let Some(limits) = limits {
            if !(0..=1000).contains(&limits.limit) || !(0..=100).contains(&limits.automatic) {
                return Err(Error("invalid"));
            }
            let tx = db.transaction().await?;
            tx.execute(
                "UPDATE readers SET maximum=$2,automatic=$3 WHERE id=$1
                  AND (maximum,automatic) IS DISTINCT FROM ($2,$3)",
                &[&owner, &limits.limit, &limits.automatic],
            )
            .await?;
            let row = tx.query_opt(USAGE, &[&owner]).await?;
            tx.commit().await?;
            row
        } else {
            db.query_opt(USAGE, &[&owner]).await?
        };
        Ok(usage(row.ok_or(Error("session"))?, self.reader_ceiling))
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
    pub async fn hydrate(
        &self,
        db: &Client,
        owner: &str,
        events: &mut [Event],
        lang: &str,
    ) -> Result<Budget> {
        db.execute(
            "INSERT INTO readers(id) VALUES ($1) ON CONFLICT DO NOTHING",
            &[&owner],
        )
        .await?;
        let has_results: bool = db
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM attempts WHERE reader=$1 AND state='done')",
                &[&owner],
            )
            .await?
            .get(0);
        if has_results && !events.is_empty() {
            let keys: Vec<_> = events.iter().map(|event| self.key(event, lang)).collect();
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
                    if let Some(claims) = row
                        .get::<_, Option<Value>>(1)
                        .and_then(|v| decode(v).ok())
                        .filter(|claims| citations_present(event, claims))
                    {
                        event.claims = claims;
                    } else {
                        eprintln!("Discarded incompatible cached comparison");
                    }
                }
            }
        } else {
            for event in events {
                event.claims.clear();
            }
        }
        Ok(usage(
            db.query_one(USAGE, &[&owner]).await?,
            self.reader_ceiling,
        ))
    }
    #[cfg(test)]
    pub async fn reserve(
        &self,
        owner: &str,
        event: &Event,
        lang: &str,
        auto: bool,
        authorized: bool,
    ) -> Result<Reservation> {
        self.admit(
            owner,
            event,
            lang,
            if auto { Mode::Prepare } else { Mode::Manual },
            authorized,
        )
        .await
    }
    pub async fn admit(
        &self,
        owner: &str,
        event: &Event,
        lang: &str,
        mode: Mode<'_>,
        authorized: bool,
    ) -> Result<Reservation> {
        let auto = mode.automatic();
        let key = self.key(event, lang);
        let mut db = self.connect().await?;
        // A completed immutable result needs no financial lock. Recheck
        // misses after locking to serialize against a racing reservation.
        if let Some(row)=db.query_opt(
            "SELECT result FROM attempts WHERE reader=$1 AND fingerprint=$2 AND state='done' ORDER BY id DESC LIMIT 1",
            &[&owner,&key],
        ).await? {
            return cached(&db,owner,event,lang,row).await;
        }
        let tx = db.transaction().await?;
        // Serialize admission per reader, never hold the lock over a model call.
        tx.query_opt("SELECT id FROM readers WHERE id=$1 FOR UPDATE", &[&owner])
            .await?
            .ok_or(Error("session"))?;
        if let Mode::Scheduled(job) = mode {
            job.check(&tx, owner, lang).await?;
        }
        if let Some(row) = tx
            .query_opt(
                "SELECT result,state,started>now()-interval '2 minutes' FROM attempts
             WHERE reader=$1 AND fingerprint=$2 AND
               ($3 OR state='done' OR (state='pending' AND started>now()-interval '2 minutes'))
             ORDER BY (state='done') DESC,id DESC LIMIT 1",
                &[&owner, &key, &auto],
            )
            .await?
        {
            match (row.get::<_, &str>(1), row.get::<_, bool>(2)) {
                ("done", _) => {
                    tx.commit().await?;
                    return cached(&db, owner, event, lang, row).await;
                }
                ("pending", true) => return Err(Error("busy")),
                _ => return Err(Error("previous_attempt")),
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
        let b = usage(tx.query_one(USAGE, &[&owner]).await?, self.reader_ceiling);
        if b.spent >= b.limit || (auto && b.prepared >= b.limit * b.automatic / 100) {
            return Err(Error("exhausted"));
        }
        let scheduled = matches!(mode, Mode::Scheduled(_));
        if scheduled && tx.query_one("SELECT COUNT(*)>=3 FROM attempts WHERE reader=$1 AND scheduled AND started>=current_date",&[&owner]).await?.get::<_,bool>(0) {
            return Err(Error("exhausted"));
        }
        if let Some(caps) = self.spending {
            caps.reserve(&tx, auto).await?;
        }
        if scheduled && self.draining.load(std::sync::atomic::Ordering::Acquire) {
            return Err(Error("unavailable"));
        }
        // Fail closed if waiting for either lock crossed UTC midnight.
        // Dropping the transaction also rolls back the installation reservation.
        let id = tx
            .query_opt(
                "INSERT INTO attempts(reader,fingerprint,automatic,started,scheduled)
            SELECT $1,$2,$3,now(),$4 WHERE clock_timestamp()::date=current_date
              AND (NOT $4 OR EXISTS (SELECT 1 FROM schedules WHERE reader=$1
                AND hour_utc=extract(hour from clock_timestamp()) AND retry_after>clock_timestamp()))
              RETURNING id",
                &[&owner, &key, &auto, &scheduled],
            )
            .await?
            .ok_or(Error("unavailable"))?
            .get(0);
        tx.commit().await?;
        Ok(Reservation::New(id))
    }
    pub async fn finish(&self, id: i64, result: Option<&Vec<Claim>>) -> Result<()> {
        let state = if result.is_some() { "done" } else { "failed" };
        let payload = result.map(|v| serde_json::json!(v));
        // An answer is already paid for, so outlast a database restart. Keep
        // the last try within the time that a shutdown waits for requests.
        let start = std::time::Instant::now();
        let mut pauses = match result {
            Some(_) => &[100, 500, 1000, 2000, 4000][..],
            None => &[100],
        }
        .iter()
        .map(|ms| std::time::Duration::from_millis(*ms));
        let mut retry = false;
        loop {
            let write = async {
                let db = self.connect().await?;
                let affected = db.execute(
                    "UPDATE attempts SET state=$2,result=$3 WHERE id=$1 AND state='pending'",
                    &[&id,&state,&payload],
                ).await?;
                // A disconnect after commit can leave an ambiguous outcome.
                if affected == 1 || (retry && db.query_opt(
                    "SELECT 1 FROM attempts WHERE id=$1 AND state=$2 AND result IS NOT DISTINCT FROM $3",
                    &[&id,&state,&payload],
                ).await?.is_some()) {
                    Ok(())
                } else { Err(Error("conflict")) }
            }.await;
            if !matches!(write, Err(Error("database" | "unavailable"))) {
                return write;
            }
            match pauses.next() {
                Some(pause) if start.elapsed() + pause + WAIT < DRAIN => {
                    tokio::time::sleep(pause).await;
                    retry = true;
                }
                _ => return write,
            }
        }
    }
}

/// Run every retention step and name those that failed. One unreadable
/// profile must not keep old attempts and articles.
async fn expire(db: &Client) -> Vec<&'static str> {
    let mut failed = vec![];
    for (name, statement) in [
        (
            "reading places",
            "WITH expired AS (
                SELECT reader, (extract(epoch from now())-86400*COALESCE((profile->>'retention')::int,7))*1000 AS cutoff
                FROM accounts WHERE jsonb_typeof(profile->'places')='object' AND EXISTS (
                    SELECT FROM jsonb_each(profile->'places') p
                    WHERE (p.value->>'at')::bigint < (extract(epoch from now())-86400*COALESCE((profile->>'retention')::int,7))*1000
                ) LIMIT 1000 FOR UPDATE SKIP LOCKED)
            UPDATE accounts AS a SET revision=revision+1, profile=jsonb_set(profile,'{places}',COALESCE((
                SELECT jsonb_object_agg(key,value) FROM jsonb_each(profile->'places')
                WHERE (value->>'at')::bigint>=cutoff),'{}'))
            FROM expired AS e WHERE a.reader=e.reader",
        ),
        (
            "library",
            "WITH expired AS (SELECT reader, ((extract(epoch from now())-86400*COALESCE((profile->>'retention')::int,7))*1000)::bigint AS cutoff
        FROM accounts WHERE profile ? '_library' AND EXISTS (SELECT 1 FROM jsonb_array_elements(COALESCE(profile#>'{_library,history}','[]') || COALESCE(profile#>'{_library,articles}','[]')) AS x WHERE (x->>'at')::bigint < (extract(epoch from now())-86400*COALESCE((profile->>'retention')::int,7))*1000)
        LIMIT 1000 FOR UPDATE SKIP LOCKED)
        UPDATE accounts AS a SET profile=jsonb_set(profile,'{_library}',jsonb_build_object(
        'history',COALESCE((SELECT jsonb_agg(x) FROM jsonb_array_elements(profile#>'{_library,history}') x WHERE (x->>'at')::bigint >= cutoff),'[]'),
        'articles',COALESCE((SELECT jsonb_agg(x) FROM jsonb_array_elements(profile#>'{_library,articles}') x WHERE (x->>'at')::bigint >= cutoff),'[]')))
        FROM expired AS e WHERE a.reader=e.reader",
        ),
        (
            "attempts",
            "DELETE FROM attempts WHERE id IN (SELECT id FROM attempts WHERE started < now()-interval '7 days' ORDER BY started LIMIT 1000 FOR UPDATE SKIP LOCKED)",
        ),
        (
            "articles",
            "DELETE FROM articles WHERE id IN (SELECT id FROM articles WHERE seen_at < now()-interval '7 days' ORDER BY seen_at LIMIT 1000 FOR UPDATE SKIP LOCKED)",
        ),
    ] {
        // Bound each transaction and each pass even with continuous writes.
        for _ in 0..32 {
            match db.execute(statement, &[]).await {
                Ok(1000..) => {}
                Ok(_) => break,
                Err(error) => {
                    eprintln!("Retention step failed for {name}: {}", failure(&error));
                    failed.push(name);
                    break;
                }
            }
        }
    }
    failed
}

/// Replace the posts of the accounts that answered. An account that could not
/// be polled keeps its posts for the hour in which they are still shown.
async fn clear_leads(
    tx: &tokio_postgres::Transaction<'_>,
    polled: &[String],
) -> std::result::Result<u64, tokio_postgres::Error> {
    tx.execute(
        "DELETE FROM articles WHERE data->>'social'='true'
         AND (data->>'outlet'=ANY($1) OR seen_at<=now()-interval '1 hour')",
        &[&polled],
    )
    .await
}

async fn cached(
    db: &Client,
    owner: &str,
    event: &Event,
    lang: &str,
    row: tokio_postgres::Row,
) -> Result<Reservation> {
    let claims = row
        .get::<_, Option<Value>>(0)
        .and_then(|v| decode(v).ok())
        .ok_or(Error("previous_attempt"))?;
    if crate::LANGUAGES.contains(&lang) && !citations_present(event, &claims) {
        return Err(Error("previous_attempt"));
    }
    let record = db
        .execute(
            "INSERT INTO cache_usage AS c(reader) VALUES ($1) ON CONFLICT(reader)
         DO UPDATE SET hits=CASE WHEN c.day=current_date THEN c.hits+1 ELSE 1 END,day=current_date
         WHERE c.day<=current_date",
            &[&owner],
        )
        .await;
    if record.is_err() {
        eprintln!("Cache hit telemetry unavailable");
    }
    Ok(Reservation::Cached(claims))
}

fn citations_present(event: &Event, claims: &[Claim]) -> bool {
    !claims.is_empty()
        && claims.iter().all(|claim| {
            !claim.text.trim().is_empty()
                && !claim.sources.is_empty()
                && claim.passages.iter().all(|p| {
                    claim.sources.contains(&p.source)
                        && event.sources.iter().any(|s| {
                            s.id == p.source
                                && (crate::answers::anchored(&s.title, &p.text)
                                    || crate::answers::anchored(
                                        s.editorial_end.map_or(s.text.as_str(), |end| {
                                            s.text.get(..end).unwrap_or_default()
                                        }),
                                        &p.text,
                                    ))
                        })
                })
                && claim
                    .sources
                    .iter()
                    .all(|id| event.sources.iter().any(|source| &source.id == id))
        })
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
        CREATE TEMP TABLE publication (LIKE riscontro_live.publication INCLUDING ALL);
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

    #[tokio::test]
    async fn full_pool_waits_for_a_slot_until_the_deadline() {
        // Nothing listens on this port. A refused connection therefore proves
        // that the request was given a slot.
        let db = Database::new("postgres://127.0.0.1:1/none".into(), String::new());
        let all = || db.slots.clone().acquire_many_owned(SLOTS as u32);
        let held = all().await.unwrap();
        let (waited, ()) = tokio::join!(db.connect(), async {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            drop(held);
        });
        assert!(matches!(waited, Err(Error("database"))));
        let _held = all().await.unwrap();
        let start = std::time::Instant::now();
        assert!(matches!(db.connect().await, Err(Error("unavailable"))));
        assert!(start.elapsed() >= WAIT);
    }

    #[tokio::test]
    async fn connection_failures_are_named() {
        let refused = tokio_postgres::connect("postgres://127.0.0.1:1/none", NoTls)
            .await
            .err()
            .unwrap();
        assert_eq!(
            failure(&refused),
            "error connecting to server (ConnectionRefused)"
        );
    }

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
        db.hydrate(&db.connect().await.unwrap(), &owner, &mut list, "it")
            .await
            .unwrap();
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
        db.hydrate(&db.connect().await.unwrap(), &owner, &mut list, "it")
            .await
            .unwrap();
        assert_eq!(json!(list[0].claims), original);
        let Reservation::Cached(claims) =
            db.reserve(&owner, &event, "it", true, false).await.unwrap()
        else {
            panic!()
        };
        assert_eq!(json!(claims), original);
        for malformed in [
            json!([{"old":true}]),
            json!([{"kind":"agreement","text":"old","sources":["missing"]}]),
        ] {
            client
                .execute(insert, &[&owner, &current, &malformed])
                .await
                .unwrap();
            db.hydrate(&db.connect().await.unwrap(), &owner, &mut list, "it")
                .await
                .unwrap();
            assert!(list[0].claims.is_empty());
            assert!(!list[0].sources.is_empty());
        }
        db.reader_ceiling = 1;
        assert_eq!(db.budget(&owner, None).await.unwrap().limit, 1);
        assert!(matches!(
            db.reserve(&owner, &events[0], "it", false, true).await,
            Err(Error("exhausted"))
        ));
        client
            .execute("DELETE FROM readers WHERE id=$1", &[&owner])
            .await
            .unwrap();
    }

    #[tokio::test]
    #[ignore = "requires local Riscontro database with initialized schema"]
    async fn ledger_keeps_a_paid_answer_through_a_restart() {
        let url = std::env::var("DATABASE_URL").expect("set DATABASE_URL");
        let db = Database::new(url.clone(), "test".into());
        let owner = Uuid::new_v4().to_string();
        let event = ingest::events("it").remove(0);
        let mut list = vec![event.clone()];
        db.hydrate(&db.connect().await.unwrap(), &owner, &mut list, "it")
            .await
            .unwrap();
        let Reservation::New(id) = db.reserve(&owner, &event, "it", false, true).await.unwrap()
        else {
            panic!()
        };
        // Refuse connections for a while, then forward them to the database.
        let mut address = reqwest::Url::parse(&url).unwrap();
        let target = format!(
            "{}:{}",
            address.host_str().unwrap(),
            address.port().unwrap_or(5432)
        );
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let door = free.local_addr().unwrap();
        drop(free);
        address.set_host(Some("127.0.0.1")).unwrap();
        address.set_port(Some(door.port())).unwrap();
        let restart = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let listener = tokio::net::TcpListener::bind(door).await.unwrap();
            loop {
                let (mut from, _) = listener.accept().await.unwrap();
                let mut to = tokio::net::TcpStream::connect(&target).await.unwrap();
                tokio::spawn(async move {
                    let _ = tokio::io::copy_bidirectional(&mut from, &mut to).await;
                });
            }
        });
        let restarting = Database::new(address.into(), "test".into());
        restarting.finish(id, Some(&event.claims)).await.unwrap();
        restart.abort();
        let Reservation::Cached(claims) =
            db.reserve(&owner, &event, "it", false, true).await.unwrap()
        else {
            panic!()
        };
        assert_eq!(json!(claims), json!(event.claims));
        let client = db.connect().await.unwrap();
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
            db.hydrate(
                &db.connect().await.unwrap(),
                owner,
                &mut events.clone(),
                "it",
            )
            .await
            .unwrap();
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
        db.hydrate(&db.connect().await.unwrap(), &a, &mut hydrated, "it")
            .await
            .unwrap();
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
        // A free refusal is recomputed, never persisted as a failed paid attempt.
        // Keep the story and source IDs stable through an editorial update.
        let mut updated = Event {
            id: "current".into(),
            sources: vec![crate::types::Source {
                id: "locale".into(),
                lang: "it".into(),
                outlet: "locale".into(),
                origin: "locale".into(),
                title: "Riapre il ponte di Ravenna".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        for _ in 0..2 {
            assert!(crate::answers::insufficient(&updated, &[]));
            assert_eq!(db.budget(&b, None).await.unwrap().spent, 0);
        }
        updated.sources[0].text="Durante i sei mesi di lavori i tecnici hanno sostituito tre pilastri lesionati dalla piena del fiume. Da lunedì i camion potranno attraversare il ponte soltanto nelle ore notturne, mentre per le biciclette rimarrà aperta una corsia separata.".into();
        assert!(!crate::answers::insufficient(&updated, &[]));
        let Reservation::New(paid) = db
            .reserve(&b, &updated, "article-it", false, true)
            .await
            .unwrap()
        else {
            panic!()
        };
        let article = vec![Claim {
            text: "Riapre il ponte di Ravenna".into(),
            sources: vec!["locale".into()],
            ..Default::default()
        }];
        db.finish(paid, Some(&article)).await.unwrap();
        assert!(matches!(
            db.reserve(&b, &updated, "article-it", false, true).await,
            Ok(Reservation::Cached(_))
        ));
        assert_eq!(db.budget(&b, None).await.unwrap().spent, 1);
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
        let error = client
            .query_one("SELECT 'private text'::int", &[])
            .await
            .unwrap_err();
        assert_eq!(failure(&error), "SQLSTATE 22P02");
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

#[test]
fn withdrawn_span_invalidates_cached_comparison() {
    let mut e = Event {
        sources: vec![Source {
            id: "a".into(),
            text: "Original published quote".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let rows = [Claim {
        text: "Reading".into(),
        sources: vec!["a".into()],
        passages: vec![crate::types::CitedPassage {
            source: "a".into(),
            text: "Original published quote".into(),
            translation: None,
            translation_withheld: false,
        }],
        ..Default::default()
    }];
    assert!(citations_present(&e, &rows));
    e.sources[0].editorial_end = Some(0);
    assert!(!citations_present(&e, &rows));
    e.sources[0].editorial_end = None;
    e.sources[0].text.clear();
    assert!(!citations_present(&e, &rows));
}

async fn social_page(
    db: &Client,
    outlets: &[String],
    after: Option<&str>,
) -> Result<(Vec<Value>, Option<String>)> {
    let rows=db.query("WITH pool AS (
        SELECT id,data,row_number() OVER (PARTITION BY data->>'outlet' ORDER BY data->>'published_at' DESC,id) AS turn
        FROM articles WHERE data->>'social'='true' AND seen_at>now()-interval '1 hour' AND data->>'outlet'=ANY($1)
    ), ordered AS (
        SELECT id,data,row_number() OVER (ORDER BY turn,data->>'published_at' DESC,id) AS pos FROM pool
    ) SELECT id,data FROM ordered WHERE $2::text IS NULL OR pos>COALESCE((SELECT pos FROM ordered WHERE id=$2),0)
      ORDER BY pos LIMIT 61",&[&outlets,&after]).await?;
    let next = (rows.len() > 60).then(|| rows[59].get(0));
    Ok((
        rows.into_iter().take(60).map(|row| row.get(1)).collect(),
        next,
    ))
}

#[tokio::test]
#[ignore = "requires initialized disposable catalogue database"]
async fn refresh_cache_lead_rounds() {
    let db = cache_test_db().await;
    db.batch_execute("BEGIN; CREATE TEMP TABLE articles (LIKE riscontro_live.articles INCLUDING ALL); INSERT INTO articles(id,data)
        SELECT 'post-'||i,jsonb_build_object('id','post-'||i,'social',true,'outlet',CASE WHEN i<80 THEN 'desk-a' ELSE 'desk-b' END)
        FROM generate_series(1,85)i").await.unwrap();
    let outlets = ["desk-a".into(), "desk-b".into()];
    let (a, cursor) = social_page(&db, &outlets, None).await.unwrap();
    assert_eq!(a.len(), 60);
    assert_ne!(a[0]["outlet"], a[1]["outlet"]);
    // A refresh can remove the last loaded post. Start again, never stop.
    let (again, _) = social_page(&db, &outlets, Some("removed")).await.unwrap();
    assert_eq!(again, a);
    let (b, last) = social_page(&db, &outlets, cursor.as_deref()).await.unwrap();
    assert_eq!(b.len(), 25);
    assert!(last.is_none() && b.iter().all(|v| !a.contains(v)));
    assert_eq!(
        social_page(&db, &outlets[1..], None).await.unwrap().0.len(),
        6
    );
    db.batch_execute("ROLLBACK").await.unwrap();
}

#[tokio::test]
#[ignore = "requires initialized disposable catalogue database"]
async fn refresh_cache_leads_outlive_a_failed_poll() {
    let mut db = cache_test_db().await;
    db.batch_execute(
        "CREATE TEMP TABLE articles (LIKE riscontro_live.articles INCLUDING ALL);
        INSERT INTO articles(id,data,seen_at)
        SELECT id,jsonb_build_object('id',id,'social',social,'outlet',outlet),now()-age
        FROM (VALUES ('answered',true,'desk-a',interval '5 minutes'),
            ('missed',true,'desk-b','30 minutes'),('expired',true,'desk-b','61 minutes'),
            ('news',false,'desk-a','2 hours')) v(id,social,outlet,age)",
    )
    .await
    .unwrap();
    let tx = db.transaction().await.unwrap();
    clear_leads(&tx, &["desk-a".into()]).await.unwrap();
    let left = tx.query("SELECT id FROM articles ORDER BY id", &[]).await;
    let left: Vec<String> = left.unwrap().iter().map(|row| row.get(0)).collect();
    assert_eq!(left, ["missed", "news"]);
}

#[tokio::test]
#[ignore = "requires initialized disposable catalogue database"]
async fn refresh_cache_retention_continues_after_a_fault() {
    let db = cache_test_db().await;
    db.batch_execute(
        r#"CREATE TEMP TABLE accounts (LIKE riscontro_live.accounts INCLUDING DEFAULTS);
        CREATE TEMP TABLE attempts (LIKE riscontro_live.attempts INCLUDING DEFAULTS);
        CREATE TEMP TABLE articles (LIKE riscontro_live.articles INCLUDING ALL);
        INSERT INTO accounts(reader,display_name,profile) VALUES ('r','Reader','{"places":{"a":{"at":"unknown"}}}');
        INSERT INTO attempts(id,reader,started,automatic,fingerprint) VALUES
            (1,'r',now()-interval '8 days',false,'old'),(2,'r',now(),false,'new');
        INSERT INTO articles(id,data,seen_at) VALUES ('old','{}',now()-interval '8 days')"#,
    )
    .await
    .unwrap();
    assert_eq!(expire(&db).await, ["reading places"]);
    let left = db.query("SELECT id FROM attempts", &[]).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].get::<_, i64>(0), 2);
    assert!(
        db.query("SELECT 1 FROM articles", &[])
            .await
            .unwrap()
            .is_empty()
    );
}
