use crate::{Error, types::Event};
use std::collections::{BTreeMap, BTreeSet};
use tokio_postgres::types::Json;

#[derive(Eq, PartialEq)]
struct Node {
    version: i32,
    sources: BTreeSet<String>,
    neighbors: BTreeSet<String>,
}
type Graph = BTreeMap<String, Node>;

fn graph(events: &[Event]) -> crate::Result<Graph> {
    let mut graph = Graph::new();
    let mut assigned = BTreeSet::new();
    if events.is_empty() {
        return Err(Error("build"));
    }
    for event in events {
        if event.id.is_empty()
            || event.sources.is_empty()
            || event
                .sources
                .iter()
                .any(|s| s.id.is_empty() || !assigned.insert(&s.id))
        {
            return Err(Error("build"));
        }
        let neighbors: BTreeSet<_> = event.timeline.iter().cloned().collect();
        if neighbors.len() != event.timeline.len()
            || neighbors.contains(&event.id)
            || !event.timeline.iter().eq(event.links.iter().map(|l| &l.id))
        {
            return Err(Error("build"));
        }
        let node = Node {
            version: event.version,
            sources: event.sources.iter().map(|s| s.id.clone()).collect(),
            neighbors,
        };
        if graph.insert(event.id.clone(), node).is_some() {
            return Err(Error("build"));
        }
    }
    for (id, node) in &graph {
        if !node.neighbors.iter().all(|other| {
            graph
                .get(other)
                .is_some_and(|peer| peer.neighbors.contains(id))
        }) {
            return Err(Error("build"));
        }
    }
    Ok(graph)
}

use tokio_postgres::Client;

#[derive(Default)]
pub(super) struct LastEdition {
    pub(super) headlines: crate::translation::HeadlineCache,
    pub(super) days: crate::live::DayCache,
    published: Option<([u8; 32], i64)>,
}

// Grouping holds a CPU for a noticeable time. Let page requests continue on
// another thread, even where the runtime has a single worker.
pub(super) fn busy<T>(work: impl FnOnce() -> T) -> T {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::current().runtime_flavor() {
        RuntimeFlavor::CurrentThread => work(),
        _ => tokio::task::block_in_place(work),
    }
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
            .execute(
                "UPDATE publication SET verified_at=clock_timestamp()
                 WHERE basis=$2 AND (SELECT COUNT(*)=$1 AND COUNT(DISTINCT lang)=5 FROM reports)",
                &[&count, &basis.as_slice()],
            )
            .await?;
        Ok(matches == 1)
    }

    pub(super) async fn publish(
        &mut self,
        db: &mut Client,
        basis: [u8; 32],
        edition: impl Fn(&str) -> Vec<Event>,
    ) -> crate::Result<usize> {
        // Keep only one localized view in memory. PostgreSQL readers see
        // the entire old edition until every checked batch has committed.
        let tx = db.transaction().await?;
        let mut baseline = None;
        let mut count = 0;
        for lang in crate::LANGUAGES {
            let events = busy(|| edition(lang));
            let current = graph(&events)?;
            if let Some(first) = baseline.as_ref() {
                if first != &current {
                    return Err(Error("build"));
                }
            } else {
                count = events.len();
                let ids: Vec<_> = current.keys().collect();
                tx.execute(
                    "DELETE FROM reports WHERE NOT (id=ANY($1)) OR lang NOT IN ('it','es','en','fr','de')",
                    &[&ids],
                )
                .await?;
                baseline = Some(current);
            }
            write_batches(&tx, lang, &events).await?;
        }
        tx.execute("INSERT INTO publication(basis) VALUES ($1)
                    ON CONFLICT(singleton) DO UPDATE SET basis=excluded.basis,verified_at=excluded.verified_at",
                    &[&basis.as_slice()]).await?;
        tx.commit().await?;
        self.published = Some((basis, crate::LANGUAGES.len() as i64 * count as i64));
        Ok(count)
    }
}

async fn write_batches(
    tx: &tokio_postgres::Transaction<'_>,
    lang: &str,
    events: &[Event],
) -> Result<(), tokio_postgres::Error> {
    for (index, chunk) in events.chunks(64).enumerate() {
        tx.execute(
                    "INSERT INTO reports AS r(lang,id,position,evidence)
                     SELECT $1,item->>'id',($2::integer+ord-1)::integer,item
                     FROM jsonb_array_elements($3) WITH ORDINALITY AS batch(item,ord)
                     ON CONFLICT(lang,id) DO UPDATE SET position=excluded.position,evidence=excluded.evidence
                     WHERE (r.position,r.evidence) IS DISTINCT FROM (excluded.position,excluded.evidence)",
                    &[&lang,&((index*64) as i32),&Json(chunk)],
                ).await?;
    }
    Ok(())
}

// A legacy database has no successful-publication clock. Carry a complete
// and consistent three-language graph for at most one hour, without adding
// any lifetime to its most recent matching piece of evidence.
pub(super) async fn adopt_legacy(
    tx: &tokio_postgres::Transaction<'_>,
) -> Result<(), tokio_postgres::Error> {
    let mut baseline = None;
    let mut original = Vec::new();
    for lang in ["it", "es", "en"] {
        let rows = tx
            .query(
                "SELECT id,evidence FROM reports WHERE lang=$1 ORDER BY position,id",
                &[&lang],
            )
            .await?;
        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            let Ok(Json(event)) = row.try_get::<_, Json<Event>>(1) else {
                return Ok(());
            };
            if event.id != row.get::<_, &str>(0) {
                return Ok(());
            }
            events.push(event);
        }
        let Ok(current) = graph(&events) else {
            return Ok(());
        };
        if let Some(first) = baseline.as_ref() {
            if first != &current {
                return Ok(());
            }
        } else {
            original = events;
            baseline = Some(current);
        }
    }
    let adopted = tx
        .execute(
            "INSERT INTO publication(basis,verified_at)
         SELECT $1,LEAST(now()-interval '23 hours',max(a.seen_at))
         FROM reports r CROSS JOIN LATERAL jsonb_array_elements(r.evidence->'sources') s
         JOIN articles a ON a.id=s->>'id' AND a.data->>'title'=s->>'title'
         WHERE r.lang='it' AND a.data->>'social'='false'
         HAVING max(a.seen_at)>now()-interval '24 hours'
         ON CONFLICT DO NOTHING",
            &[&[0u8; 32].as_slice()],
        )
        .await?;
    if adopted == 1 {
        for lang in ["fr", "de"] {
            for event in &mut original {
                crate::live::reclassify(event, lang);
            }
            write_batches(tx, lang, &original).await?;
        }
    }
    Ok(())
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

    #[test]
    fn rejects_dangling_links_and_duplicate_membership() {
        let mut event = crate::ingest::events("it").remove(0);
        event.timeline.clear();
        event.links.clear();
        assert!(graph(std::slice::from_ref(&event)).is_ok());
        let mut other = event.clone();
        other.id = "other".into();
        assert!(graph(&[event.clone(), other]).is_err());
        event.timeline.push("missing".into());
        event.links.push(crate::types::Link {
            source: String::new(),
            id: "missing".into(),
            kind: "related".into(),
            reason: String::new(),
        });
        assert!(graph(&[event]).is_err());
    }
    #[tokio::test]
    #[ignore = "requires the CI restart drill schema"]
    async fn publication_restart_drill() {
        let url = std::env::var("RISCONTRO_DRILL_URL").unwrap();
        let mut db = crate::store::Database::new(url, "test".into())
            .connect()
            .await
            .unwrap();
        db.batch_execute("SET search_path TO publication_drill")
            .await
            .unwrap();
        let edition = |id: &str| {
            let mut event = crate::ingest::events("it").remove(0);
            event.id = id.into();
            event.timeline.clear();
            event.links.clear();
            vec![event]
        };
        let mut state = LastEdition::default();
        if std::env::var("DRILL_PHASE").unwrap() == "interrupt" {
            state
                .publish(&mut db, [1; 32], |_| edition("prior"))
                .await
                .unwrap();
            db.batch_execute(
                "CREATE FUNCTION pause_commit() RETURNS trigger LANGUAGE plpgsql AS $$
                BEGIN PERFORM pg_sleep(60); RETURN NEW; END $$;
                CREATE TRIGGER pause_commit BEFORE UPDATE ON publication
                FOR EACH ROW EXECUTE FUNCTION pause_commit()",
            )
            .await
            .unwrap();
            let seed = edition("next").remove(0);
            let refreshed = |_: &str| {
                (0..500)
                    .map(|i| {
                        let mut event = seed.clone();
                        event.id = format!("next-{i}");
                        for source in &mut event.sources {
                            source.id = format!("{i}-{}", source.id);
                        }
                        event
                    })
                    .collect()
            };
            assert!(state.publish(&mut db, [2; 32], refreshed).await.is_err());
            assert!(db.simple_query("SELECT 1").await.is_err());
            assert_eq!(state.published, Some(([1; 32], 5)));
        } else {
            db.batch_execute("DROP TRIGGER pause_commit ON publication")
                .await
                .unwrap();
            state
                .publish(&mut db, [2; 32], |_| edition("next"))
                .await
                .unwrap();
            assert!(state.unchanged(&db, [2; 32]).await.unwrap());
        }
    }

    #[tokio::test]
    #[ignore = "requires initialized disposable catalogue database"]
    async fn refresh_cache_atomic_publication() {
        let mut db = crate::store::cache_test_db().await;
        let edition = |id: &str| {
            let mut event = crate::ingest::events("it").remove(0);
            event.id = id.into();
            event.timeline.clear();
            event.links.clear();
            vec![event]
        };
        let mut state = LastEdition::default();
        assert!(!state.unchanged(&db, [1; 32]).await.unwrap());
        state
            .publish(&mut db, [1; 32], |_| edition("one"))
            .await
            .unwrap();
        assert!(state.unchanged(&db, [1; 32]).await.unwrap());
        assert!(!state.unchanged(&db, [2; 32]).await.unwrap());
        let invalid = |lang: &str| {
            let mut events = edition("two");
            if lang == "en" {
                events[0].version += 1;
            }
            events
        };
        assert!(state.publish(&mut db, [2; 32], invalid).await.is_err());
        assert_eq!(
            db.query_one("SELECT COUNT(*) FROM reports WHERE id='one'", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            5
        );
        assert!(state.unchanged(&db, [1; 32]).await.unwrap());
        state
            .publish(&mut db, [2; 32], |_| edition("two"))
            .await
            .unwrap();
        assert!(state.unchanged(&db, [2; 32]).await.unwrap());
        assert_eq!(
            db.query_one("SELECT COUNT(*) FROM reports WHERE id='one'", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0
        );
        db.execute("UPDATE publication SET basis=$1", &[&[3u8; 32].as_slice()])
            .await
            .unwrap();
        assert!(!state.unchanged(&db, [2; 32]).await.unwrap());
        db.execute("UPDATE publication SET basis=$1", &[&[2u8; 32].as_slice()])
            .await
            .unwrap();
        let tx = db.transaction().await.unwrap();
        tx.batch_execute(
            "DELETE FROM reports WHERE lang IN ('fr','de');DELETE FROM publication;
            CREATE TEMP TABLE articles (LIKE riscontro_live.articles INCLUDING ALL);
            INSERT INTO articles(id,data,seen_at)
              SELECT evidence->'sources'->0->>'id',evidence->'sources'->0,now()-interval '25 hours'
              FROM reports WHERE lang='it'",
        )
        .await
        .unwrap();
        adopt_legacy(&tx).await.unwrap();
        assert_eq!(
            tx.query_one("SELECT COUNT(*) FROM publication", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0
        );
        tx.execute("UPDATE articles SET seen_at=now()", &[])
            .await
            .unwrap();
        adopt_legacy(&tx).await.unwrap();
        assert_eq!(
            tx.query_one("SELECT COUNT(DISTINCT lang) FROM reports", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            5
        );
        assert!(
            tx.query_one(
                "SELECT verified_at<=now()-interval '23 hours' FROM publication",
                &[]
            )
            .await
            .unwrap()
            .get::<_, bool>(0)
        );
        tx.rollback().await.unwrap();
        db.execute("DELETE FROM reports WHERE lang='es'", &[])
            .await
            .unwrap();
        assert!(!state.unchanged(&db, [2; 32]).await.unwrap());
    }
}
