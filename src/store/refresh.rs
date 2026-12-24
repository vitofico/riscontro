use serde_json::Value;
use tokio_postgres::Client;

#[derive(Default)]
pub(super) struct LastEdition {
    pub(super) days: crate::live::DayCache,
    published: Option<([u8; 32], i64)>,
}

// Reset on every process start. This forces a rebuild after a code upgrade,
// even if an earlier version used the same feed and embedding data.
impl LastEdition {
    pub(super) async fn unchanged(
        &self,
        db: &Client,
        basis: [u8; 32],
    ) -> Result<bool, tokio_postgres::Error> {
        let Some((previous, count)) = self.published else {
            return Ok(false);
        };
        if previous != basis {
            return Ok(false);
        }
        let matches = db
            .query_one(
                "SELECT COUNT(*)=$1 AND COUNT(DISTINCT lang)=3 FROM reports",
                &[&count],
            )
            .await?;
        Ok(matches.get(0))
    }

    pub(super) async fn publish(
        &mut self,
        db: &Client,
        basis: [u8; 32],
        events: Vec<Value>,
    ) -> Result<(), tokio_postgres::Error> {
        let count = events.len() as i64;
        // One statement swaps the complete edition. Only write rows that have
        // moved or changed, retaining all other versions and their indexes.
        db.execute(
            "WITH next_edition AS MATERIALIZED (
                SELECT * FROM jsonb_populate_recordset(NULL::reports,$1)
            ), expired AS (
                DELETE FROM reports r WHERE NOT EXISTS (
                    SELECT 1 FROM next_edition n WHERE n.lang=r.lang AND n.id=r.id
                )
            )
            INSERT INTO reports AS r SELECT * FROM next_edition
            ON CONFLICT(lang,id) DO UPDATE SET position=excluded.position,evidence=excluded.evidence
            WHERE (r.position,r.evidence) IS DISTINCT FROM (excluded.position,excluded.evidence)",
            &[&Value::Array(events)],
        )
        .await?;
        self.published = Some((basis, count));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::fingerprint;
    use std::collections::HashMap;
    #[test]
    fn refresh_requires_identical_sources_and_embeddings() {
        let mut sources = crate::ingest::events("it")[0].sources.clone();
        let mut vectors = HashMap::new();
        let initial = fingerprint(&sources, &vectors);
        vectors.insert("removed".into(), vec![1.0, 0.0]);
        assert_eq!(initial, fingerprint(&sources, &vectors));
        vectors.insert(sources[0].id.clone(), vec![1.0, 0.0]);
        let indexed = fingerprint(&sources, &vectors);
        assert_ne!(initial, indexed);
        vectors.insert(sources[0].id.clone(), vec![0.0, 1.0]);
        assert_ne!(indexed, fingerprint(&sources, &vectors));
        sources[0].text.push_str(" correction");
        assert_ne!(initial, fingerprint(&sources, &HashMap::new()));
    }

    #[tokio::test]
    #[ignore = "requires initialized disposable catalogue database"]
    async fn refresh_cache_atomic_publication() {
        let db = crate::store::cache_test_db().await;
        let edition = |id: &str| {
            ["it","en","es"].into_iter().map(|lang|
          serde_json::json!({"lang":lang,"id":id,"position":1,"evidence":{"id":id}})).collect::<Vec<_>>()
        };
        let mut state = LastEdition::default();
        assert!(!state.unchanged(&db, [1; 32]).await.unwrap());
        state.publish(&db, [1; 32], edition("one")).await.unwrap();
        assert!(state.unchanged(&db, [1; 32]).await.unwrap());
        assert!(!state.unchanged(&db, [2; 32]).await.unwrap());
        let mut invalid = edition("two");
        invalid.push(serde_json::json!({"lang":"it"}));
        assert!(state.publish(&db, [2; 32], invalid).await.is_err());
        assert!(state.unchanged(&db, [1; 32]).await.unwrap());
        state.publish(&db, [2; 32], edition("two")).await.unwrap();
        assert!(state.unchanged(&db, [2; 32]).await.unwrap());
        assert_eq!(
            db.query_one("SELECT COUNT(*) FROM reports WHERE id='one'", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0
        );
        db.execute("DELETE FROM reports WHERE lang='es'", &[])
            .await
            .unwrap();
        assert!(!state.unchanged(&db, [2; 32]).await.unwrap());
    }
}
