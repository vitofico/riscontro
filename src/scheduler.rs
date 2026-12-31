//! Lease a bounded batch for one UTC window. xmin is an optimistic guard
//! for the lifetime of a job only. Never log the account or request.
use crate::{App, Database, Error, Mode, Result};
use futures::StreamExt;
use std::time::Duration;

pub(crate) struct Job {
    reader: String,
    lang: String,
    day: String,
    revision: String,
}

impl Job {
    // The reader is already locked. Lock cancellation and account state
    // through the debit, but never hold locks over a model request.
    pub(crate) async fn check(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        owner: &str,
        lang: &str,
    ) -> Result<()> {
        if owner != self.reader
            || lang != self.lang
            || tx
                .query_opt(
                    "SELECT 1 FROM schedules s JOIN accounts a USING(reader)
             WHERE reader=$1 AND NOT disabled AND s.xmin::text=$2
               AND current_date::text=$3 AND hour_utc=extract(hour from now())
               AND retry_after>clock_timestamp() FOR SHARE OF s,a",
                    &[&owner, &self.revision, &self.day],
                )
                .await?
                .is_none()
        {
            return Err(Error("stale"));
        }
        Ok(())
    }
}

#[derive(Default)]
struct Progress {
    prepared: i32,
    skipped: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Completed,
    Incomplete,
    Blocked,
    Deferred,
    Busy,
    Waiting,
}
impl Outcome {
    fn status(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Incomplete => "incomplete",
            Self::Blocked => "blocked",
            Self::Deferred => "deferred",
            Self::Busy => "busy",
            Self::Waiting => "waiting",
        }
    }
    fn retry(self) -> bool {
        matches!(self, Self::Deferred | Self::Busy | Self::Waiting)
    }
    fn failure(error: Error) -> Self {
        match error.0 {
            "busy" => Self::Busy,
            "exhausted" | "token" | "payer_conflict" => Self::Blocked,
            "invalid" | "previous_attempt" | "invalid_evidence" | "unsupported_response" => {
                Self::Incomplete
            }
            _ => Self::Deferred,
        }
    }
}

impl Database {
    async fn due(&self) -> Result<Vec<Job>> {
        let rows = self.connect().await?.query(
            "WITH batch AS (
               SELECT s.reader FROM schedules s JOIN accounts USING(reader)
               WHERE NOT disabled AND (last_run IS NULL OR last_run<current_date)
                 AND hour_utc=extract(hour from now())
                 AND (retry_after IS NULL OR retry_after<=now() OR attempted_at<current_date)
                 AND (attempted_at IS NULL OR attempted_at<current_date OR attempts_today<3)
               ORDER BY attempted_at NULLS FIRST,reader LIMIT 4 FOR UPDATE OF s SKIP LOCKED
             )
             UPDATE schedules s SET attempted_at=now(),outcome='running',prepared=0,skipped=0,
                attempts_today=CASE WHEN attempted_at>=current_date THEN attempts_today+1 ELSE 1 END,
                retry_after=now()+interval '10 minutes'
             FROM batch WHERE s.reader=batch.reader
             RETURNING s.reader,s.lang,current_date::text,s.xmin::text",
             &[],
        ).await?;
        Ok(rows
            .into_iter()
            .map(|r| Job {
                reader: r.get(0),
                lang: r.get(1),
                day: r.get(2),
                revision: r.get(3),
            })
            .collect())
    }

    async fn still_due(&self, job: &Job) -> Result<bool> {
        Ok(self
            .connect()
            .await?
            .query_opt(
                "SELECT 1 FROM schedules s JOIN accounts USING(reader)
             WHERE reader=$1 AND NOT disabled AND s.xmin::text=$2
               AND current_date::text=$3 AND hour_utc=extract(hour from now())
               AND retry_after>clock_timestamp()",
                &[&job.reader, &job.revision, &job.day],
            )
            .await?
            .is_some())
    }

    async fn record(&self, job: &Job, outcome: Outcome, progress: &Progress) -> Result<bool> {
        let count = self
            .connect()
            .await?
            .execute(
                "UPDATE schedules s SET
               last_run=CASE WHEN $4='completed' THEN $3::text::date ELSE last_run END,
               completed_at=CASE WHEN $4='completed' THEN now() ELSE completed_at END,
               outcome=$4, prepared=$5, skipped=$6,
               retry_after=CASE WHEN $7 AND attempts_today<3 THEN now()+interval '3 minutes'
                                ELSE current_date+interval '1 day' END
             WHERE reader=$1 AND s.xmin::text=$2
               AND EXISTS (SELECT 1 FROM accounts WHERE reader=$1 AND NOT disabled)",
                &[
                    &job.reader,
                    &job.revision,
                    &job.day,
                    &outcome.status(),
                    &progress.prepared,
                    &progress.skipped,
                    &outcome.retry(),
                ],
            )
            .await?;
        Ok(count == 1)
    }
    #[cfg(test)]
    async fn complete(&self, job: &Job) -> Result<bool> {
        self.record(job, Outcome::Completed, &Progress::default())
            .await
    }
}

async fn process(app: &App, job: &Job, progress: &mut Progress) -> Result<Outcome> {
    if app.db.draining.load(std::sync::atomic::Ordering::Acquire) {
        return Ok(Outcome::Deferred);
    }
    let events = app.db.scheduled_stories(&job.reader, &job.lang).await?;
    if events.is_empty() {
        return Ok(Outcome::Waiting);
    }
    let mut outcome = Outcome::Completed;
    for event in events.iter().take(3) {
        if app.db.draining.load(std::sync::atomic::Ordering::Acquire)
            || !app.db.still_due(job).await?
        {
            return Err(Error("stale"));
        }
        app.check_revision(&job.reader, &job.lang, event, None)
            .await?;
        match app
            .generate(
                &job.reader,
                event,
                &job.lang,
                None,
                Mode::Scheduled(job),
                &Default::default(),
            )
            .await
        {
            Ok(_) => progress.prepared += 1,
            Err(error) => {
                progress.skipped += 1;
                match Outcome::failure(error) {
                    Outcome::Busy => outcome = Outcome::Busy,
                    Outcome::Incomplete if outcome == Outcome::Busy => (),
                    Outcome::Incomplete => outcome = Outcome::Incomplete,
                    failure => return Ok(failure),
                }
            }
        }
    }
    Ok(outcome)
}

async fn handle(app: &App, job: Job) {
    let mut progress = Progress::default();
    let outcome = process(app, &job, &mut progress)
        .await
        .unwrap_or_else(Outcome::failure);
    // Retrying completion is safe because the revision changes on success.
    if app.db.record(&job, outcome, &progress).await.is_err() {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if app.db.record(&job, outcome, &progress).await.is_err() {
            eprintln!("Managed schedule result write failed");
        }
    }
}

pub async fn run(app: App, mut stop: tokio::sync::watch::Receiver<bool>) {
    let mut scans_failed = 0u64;
    loop {
        let delay = match app.db.due().await {
            Ok(jobs) => {
                if scans_failed > 0 {
                    eprintln!("Managed schedule scan recovered");
                }
                scans_failed = 0;
                let full = jobs.len() == 4;
                futures::stream::iter(jobs)
                    .for_each_concurrent(2, |job| handle(&app, job))
                    .await;
                if full { 1 } else { 60 }
            }
            Err(_) => {
                scans_failed = scans_failed.saturating_add(1);
                eprintln!("Managed schedule scan failed ({scans_failed} consecutive)");
                60
            }
        };
        tokio::select! {
            _=stop.changed()=>break,
            _=tokio::time::sleep(Duration::from_secs(delay))=>(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduler_outcomes_have_explicit_retry_policy() {
        for reason in ["exhausted", "token", "previous_attempt", "invalid_evidence"] {
            assert!(!Outcome::failure(Error(reason)).retry());
        }
        for reason in ["busy", "unavailable", "database", "unknown"] {
            assert!(Outcome::failure(Error(reason)).retry());
        }
    }
    #[tokio::test]
    #[ignore = "requires local Riscontro database with initialized schema"]
    async fn ledger_schedule_edits_win() {
        let db = Database::new(std::env::var("DATABASE_URL").unwrap(), "test".into());
        let client = db.connect().await.unwrap();
        let reader = uuid::Uuid::new_v4().to_string();
        client
            .execute("INSERT INTO readers(id) VALUES ($1)", &[&reader])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO accounts(reader,display_name) VALUES ($1,'schedule test')",
                &[&reader],
            )
            .await
            .unwrap();
        let hour: i32 = client
            .query_one("SELECT extract(hour from now())::int", &[])
            .await
            .unwrap()
            .get(0);
        for lang in ["fr", "de"] {
            db.schedule(&reader, lang, Some(hour)).await.unwrap();
            let saved = db.scheduled(&client, &reader).await.unwrap().unwrap();
            assert_eq!(saved["lang"], lang);
            assert_eq!(saved["hour"], hour);
            assert_eq!(saved["active"], false);
            let job = db
                .due()
                .await
                .unwrap()
                .into_iter()
                .find(|job| job.reader == reader)
                .unwrap();
            assert_eq!(job.lang, lang);
            assert!(db.still_due(&job).await.unwrap());
            assert!(!db.events(lang).await.unwrap().is_empty());
        }
        db.schedule(&reader, "it", Some(hour)).await.unwrap();
        let current = || async {
            db.due()
                .await
                .unwrap()
                .into_iter()
                .find(|j| j.reader == reader)
                .unwrap()
        };
        let first = current().await;
        assert!(db.still_due(&first).await.unwrap());
        assert!(!db.due().await.unwrap().iter().any(|j| j.reader == reader));
        db.schedule(&reader, "it", None).await.unwrap();
        db.schedule(&reader, "it", Some(hour)).await.unwrap();
        assert!(!db.still_due(&first).await.unwrap());
        assert!(!db.complete(&first).await.unwrap());
        // Cancel after two valid scheduled admissions. A third candidate
        // must fail even if the worker has already loaded the edition.
        let interrupted = current().await;
        let events = crate::ingest::events("it");
        db.budget(
            &reader,
            Some(crate::Limits {
                limit: 18,
                automatic: 100,
            }),
        )
        .await
        .unwrap();
        for story in &events[..2] {
            db.admit(&reader, story, "it", Mode::Scheduled(&interrupted), true)
                .await
                .unwrap();
        }
        let spent = db.budget(&reader, None).await.unwrap().spent;
        assert_eq!(spent, 2);
        db.schedule(&reader, "it", None).await.unwrap();
        assert!(matches!(
            db.admit(
                &reader,
                &events[2],
                "it",
                Mode::Scheduled(&interrupted),
                true
            )
            .await,
            Err(Error("stale"))
        ));
        assert_eq!(db.budget(&reader, None).await.unwrap().spent, spent);
        db.schedule(&reader, "it", Some(hour)).await.unwrap();
        let mut next = current().await;
        client
            .execute(
                "UPDATE accounts SET disabled=true WHERE reader=$1",
                &[&reader],
            )
            .await
            .unwrap();
        assert!(!db.still_due(&next).await.unwrap());
        let candidate = crate::ingest::events("it").remove(3);
        assert!(matches!(
            db.admit(&reader, &candidate, "it", Mode::Scheduled(&next), true)
                .await,
            Err(Error("stale"))
        ));
        assert_eq!(db.budget(&reader, None).await.unwrap().spent, spent);
        assert!(!db.complete(&next).await.unwrap());
        client
            .execute(
                "UPDATE accounts SET disabled=false WHERE reader=$1",
                &[&reader],
            )
            .await
            .unwrap();
        next.day = "2020-01-02".into();
        assert!(!db.still_due(&next).await.unwrap());
        assert!(db.complete(&next).await.unwrap());
        assert!(!db.complete(&next).await.unwrap());
        let stored: String = client
            .query_one(
                "SELECT last_run::text FROM schedules WHERE reader=$1",
                &[&reader],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(stored, next.day);
        client
            .execute("DELETE FROM readers WHERE id=$1", &[&reader])
            .await
            .unwrap();
    }
}
