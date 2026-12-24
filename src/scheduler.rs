//! Single-replica managed preparation. A due row is valid for one UTC
//! window and one revision only. Never log the account or request.
use crate::{App, Database, Error, Request, Result};
use std::time::Duration;

struct Job {
    reader: String,
    lang: String,
    day: String,
    revision: String,
}

impl Database {
    async fn due(&self) -> Result<Vec<Job>> {
        let rows = self
            .connect()
            .await?
            .query(
                "SELECT reader,lang,current_date::text,s.xmin::text
             FROM schedules s JOIN accounts USING(reader)
             WHERE NOT disabled AND (last_run IS NULL OR last_run<current_date)
               AND hour_utc=extract(hour from now()) ORDER BY reader",
                &[],
            )
            .await?;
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

    // xmin is used only as a short-lived optimistic guard within this hour.
    async fn still_due(&self, job: &Job) -> Result<bool> {
        Ok(self
            .connect()
            .await?
            .query_opt(
                "SELECT 1 FROM schedules s JOIN accounts USING(reader)
             WHERE reader=$1 AND NOT disabled AND s.xmin::text=$2
               AND current_date::text=$3 AND hour_utc=extract(hour from now())",
                &[&job.reader, &job.revision, &job.day],
            )
            .await?
            .is_some())
    }

    async fn complete(&self, job: &Job) -> Result<bool> {
        let count = self
            .connect()
            .await?
            .execute(
                "UPDATE schedules s SET last_run=$3::text::date
             WHERE reader=$1 AND s.xmin::text=$2
               AND EXISTS (SELECT 1 FROM accounts WHERE reader=$1 AND NOT disabled)",
                &[&job.reader, &job.revision, &job.day],
            )
            .await?;
        Ok(count == 1)
    }
}

async fn process(app: &App, job: Job) -> Result<()> {
    let events = app.db.scheduled_stories(&job.reader, &job.lang).await?;
    if events.is_empty() {
        return Ok(());
    }
    let req = Request {
        lang: job.lang.clone(),
        token: None,
        version: None,
        question: None,
        ids: None,
        versions: None,
    };
    let mut pending = false;
    for event in events.iter().take(3) {
        if !app.db.still_due(&job).await? {
            return Ok(());
        }
        match app.generate(&job.reader, event, &req, true).await {
            Ok(_) => (),
            // A busy reservation may still be in flight. Never resubmit it.
            Err(Error("busy")) => pending = true,
            Err(Error("previous_attempt" | "invalid_evidence")) => continue,
            Err(Error("exhausted")) => break,
            Err(error) => return Err(error),
        }
    }
    if pending {
        return Err(Error("busy"));
    }
    // Acknowledge the original UTC day, even across midnight. A concurrent
    // edit or cancellation wins. Only retry the write, never the paid work.
    if app.db.complete(&job).await.is_err() {
        tokio::time::sleep(Duration::from_secs(1)).await;
        app.db.complete(&job).await?;
    }
    Ok(())
}

pub async fn run(app: App) {
    let mut scans_failed = 0u64;
    loop {
        match app.db.due().await {
            Ok(jobs) => {
                if scans_failed > 0 {
                    eprintln!("Managed schedule scan recovered");
                }
                scans_failed = 0;
                for job in jobs {
                    if let Err(Error(reason)) = process(&app, job).await {
                        eprintln!("Managed preparation deferred ({reason})");
                    }
                }
            }
            Err(_) => {
                scans_failed = scans_failed.saturating_add(1);
                eprintln!("Managed schedule scan failed ({scans_failed} consecutive)");
            }
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        db.schedule(&reader, "it", None).await.unwrap();
        db.schedule(&reader, "it", Some(hour)).await.unwrap();
        assert!(!db.still_due(&first).await.unwrap());
        assert!(!db.complete(&first).await.unwrap());
        let mut next = current().await;
        client
            .execute(
                "UPDATE accounts SET disabled=true WHERE reader=$1",
                &[&reader],
            )
            .await
            .unwrap();
        assert!(!db.still_due(&next).await.unwrap());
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
