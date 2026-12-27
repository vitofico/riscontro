//! Aggregate collector health without publishing endpoint URLs or article IDs.
use serde_json::{Value, json};
use tokio_postgres::Client;

pub(crate) async fn record_polls(
    db: &Client,
    polls: &[Value],
) -> Result<(), tokio_postgres::Error> {
    db.execute(
        "WITH batch AS MATERIALIZED (
            SELECT row->>'key' AS key, row->'stats' AS stats, row->'ids' AS ids,
                   (row->>'success')::boolean AS success
            FROM jsonb_array_elements($1::jsonb) AS row
        ), daily AS (
            SELECT *, (now() AT TIME ZONE 'UTC')::date::text AS day,
              jsonb_build_object('polls',1,'usable',success::int,
                'accepted',coalesce((stats->>'accepted')::int,0)) AS totals
            FROM batch
        ), obsolete AS (
            DELETE FROM feed_status WHERE feed_key NOT IN (SELECT key FROM batch)
        )
        INSERT INTO feed_status AS f (feed_key, stats, ids, last_success, snapshot_at)
        SELECT key, stats || jsonb_build_object(
            'day',day,'daily',jsonb_build_object(day,totals),
            'bodyBytesTotal',coalesce((stats->>'receivedBytes')::bigint,0),
            'timeouts',CASE WHEN stats->>'status'='timeout' THEN
              jsonb_build_object(coalesce(nullif(stats->>'phase',''),'queue'),1) ELSE '{}'::jsonb END,
            'avoidedEstimateTotal',0,'unchangedTotal',0,'redundantTotal',0,
            'conditionalTotal',coalesce((stats->>'cache'='hit')::int,0),
            'lastPollOk',CASE WHEN success OR stats->>'status' IN ('empty','stale') THEN now() END,
            'outage',CASE WHEN NOT success THEN now() END,
            'lastPayload', CASE WHEN stats->>'status'='ok' THEN stats->'receivedBytes' END), ids, CASE WHEN success THEN now() END, CASE WHEN success THEN now() END FROM daily
        ON CONFLICT(feed_key) DO UPDATE SET polled=now(),
            last_success=COALESCE(excluded.last_success,f.last_success),
            snapshot_at=CASE WHEN excluded.last_success IS NOT NULL AND (
                f.stats->>'status' NOT IN ('ok','unchanged') OR
                excluded.stats->>'fingerprint' IS DISTINCT FROM f.stats->>'fingerprint'
            ) THEN now() ELSE f.snapshot_at END,
            ids=CASE WHEN excluded.last_success IS NULL THEN f.ids ELSE excluded.ids END,
            stats=excluded.stats || jsonb_build_object(
                'lastPollOk',coalesce(excluded.stats->>'lastPollOk',f.stats->>'lastPollOk'),
                'outage',CASE WHEN excluded.last_success IS NULL THEN coalesce(f.stats->>'outage',excluded.stats->>'outage') END,
                'recoverySeconds',CASE WHEN excluded.last_success IS NOT NULL AND f.stats->>'outage' IS NOT NULL
                  THEN floor(extract(epoch FROM now()-(f.stats->>'outage')::timestamptz)) ELSE (f.stats->>'recoverySeconds')::bigint END,
                'daily',coalesce((SELECT jsonb_object_agg(k,v) FROM jsonb_each(f.stats->'daily') AS h(k,v)
                   WHERE k>=((now() AT TIME ZONE 'UTC')::date-34)::text),'{}'::jsonb) ||
                   jsonb_build_object(excluded.stats->>'day', jsonb_build_object(
                     'polls',1+coalesce((f.stats->'daily'->(excluded.stats->>'day')->>'polls')::int,0),
                     'usable',(excluded.last_success IS NOT NULL)::int+coalesce((f.stats->'daily'->(excluded.stats->>'day')->>'usable')::int,0),
                     'accepted',coalesce((excluded.stats->>'accepted')::int,0)+coalesce((f.stats->'daily'->(excluded.stats->>'day')->>'accepted')::int,0))),
                'timeouts',coalesce(f.stats->'timeouts','{}'::jsonb) ||
                   coalesce((SELECT jsonb_object_agg(k,1+coalesce((f.stats->'timeouts'->>k)::bigint,0))
                     FROM jsonb_object_keys(excluded.stats->'timeouts') AS p(k)),'{}'::jsonb),
                'bodyBytesTotal',coalesce((f.stats->>'bodyBytesTotal')::bigint,0)+(excluded.stats->>'bodyBytesTotal')::bigint,
                'avoidedEstimateTotal',coalesce((f.stats->>'avoidedEstimateTotal')::bigint,0)+
                   CASE WHEN excluded.stats->>'status'='unchanged' THEN coalesce((f.stats->>'lastPayload')::bigint,0) ELSE 0 END,
                'unchangedTotal',coalesce((f.stats->>'unchangedTotal')::bigint,0)+
                   CASE WHEN excluded.stats->>'status'='unchanged' THEN 1 ELSE 0 END,
                'conditionalTotal',coalesce((f.stats->>'conditionalTotal')::bigint,0)+(excluded.stats->>'conditionalTotal')::bigint,
                'redundantTotal',coalesce((f.stats->>'redundantTotal')::bigint,0)+
                   CASE WHEN excluded.stats->>'cache'='hit' AND excluded.stats->>'status'='ok'
                        AND excluded.stats->>'fingerprint'=f.stats->>'fingerprint' THEN 1 ELSE 0 END,
                'retirementReview',excluded.stats->>'status'='gone' AND f.stats->>'status'='gone',
                'lastPayload',CASE WHEN excluded.stats->>'status'='ok' THEN excluded.stats->'receivedBytes' ELSE f.stats->'lastPayload' END,
                'estimatedSaved',CASE WHEN excluded.stats->>'status'='unchanged' THEN f.stats->'lastPayload' END,
                'sameContent',excluded.stats->>'status'='ok' AND excluded.stats->>'fingerprint'=f.stats->>'fingerprint'
            ) || CASE WHEN excluded.stats->>'status'='unchanged' THEN
                jsonb_build_object('capped',f.stats->'capped','overflow',f.stats->'overflow')
                ELSE '{}'::jsonb END || jsonb_build_object('overlap',
                CASE WHEN excluded.last_success IS NOT NULL AND jsonb_array_length(f.ids)>0
                     THEN (SELECT count(*) FROM jsonb_array_elements_text(excluded.ids) AS i(id)
                           WHERE f.ids ? i.id) END)",
        &[&json!(polls)],
    )
    .await?;
    Ok(())
}

pub(super) async fn status(db: &Client, reader: &str) -> Result<Value, tokio_postgres::Error> {
    Ok(db
        .query_one(
            "SELECT coalesce(jsonb_agg(jsonb_build_object(
            'endpoint',feed_key, 'outlet',stats->'outlet', 'lang',stats->'lang',
            'social',stats->'social', 'primary',stats->'primary',
            'status',CASE WHEN stats->>'status'='unchanged' THEN 'ok' ELSE stats->>'status' END,
            'today',stats->'today','accepted',stats->'accepted','capped',stats->'capped',
            'snapshotAt',snapshot_at,'lastUsable',CASE WHEN stats->>'outage' IS NOT NULL THEN last_success END,
            'lastPollOk',CASE WHEN stats->>'status' IN ('empty','stale') THEN stats->'lastPollOk' END,
            'outage',stats->'outage','recoverySeconds',stats->'recoverySeconds',
            'lastSuccess',CASE WHEN stats->>'status' NOT IN ('ok','unchanged') THEN last_success END)
            ORDER BY stats->>'outlet',stats->>'lang',feed_key), '[]'::jsonb)
         FROM feed_status WHERE NOT EXISTS (
            SELECT 1 FROM readers WHERE id=$1 AND (stats->>'outlet')=ANY(muted)
         )",
            &[&reader],
        )
        .await?
        .get(0))
}

use crate::types::Source;
use std::collections::{HashMap, HashSet};
use tokio_postgres::Transaction;

// Preserve the URL identity on a slug edit only for an unambiguous,
// endpoint-scoped GUID. Never collapse two different URLs in the same poll.
fn reconcile_ids(rows: &mut [Source], existing: Vec<(String, String, String)>) {
    let mut by_guid = HashMap::new();
    let mut by_url = HashMap::new();
    for (id, guid, url) in existing {
        by_url.insert(url, id.clone());
        if !guid.is_empty() {
            by_guid
                .entry(guid)
                .and_modify(|v| *v = None)
                .or_insert(Some(id));
        }
    }
    let mut counts = HashMap::new();
    for row in rows.iter() {
        *counts.entry(row.guid.clone()).or_insert(0) += 1;
    }
    let present_ids: HashSet<_> = rows.iter().filter_map(|s| by_url.get(&s.url)).collect();
    // A publisher may resurface an old slug while also sending its
    // replacement. Keep the existing URL's identity and disambiguate reuse.
    let mut reserved: HashSet<_> = by_url.values().cloned().collect();
    for row in rows {
        if let Some(id) = by_url.get(&row.url) {
            row.id.clone_from(id);
        } else if counts.get(&row.guid) == Some(&1)
            && let Some(Some(id)) = by_guid.get(&row.guid)
            && !present_ids.contains(id)
        {
            row.id.clone_from(id);
        } else if !reserved.insert(row.id.clone()) {
            use sha2::{Digest, Sha256};
            row.id = Sha256::digest(format!("reused:{}", row.url))[..12]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
        }
    }
}

pub(crate) async fn save_articles(
    tx: &Transaction<'_>,
    rows: &mut [Source],
) -> Result<(), tokio_postgres::Error> {
    let existing = tx
        .query(
            "SELECT id,COALESCE(data->>'guid',''),data->>'url' FROM articles
         WHERE data->>'social'='false' AND data->>'url' IS NOT NULL",
            &[],
        )
        .await?
        .into_iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    reconcile_ids(rows, existing);
    // Compare canonical UTC instants before upsert. Emit only the internal
    // article identifier and the two reported times, never the headline.
    for change in tx
        .query(
            "SELECT a.id,a.data->>'published_at',b->>'published_at'
        FROM articles a JOIN jsonb_array_elements($1::jsonb) b ON a.id=b->>'id'
        WHERE b->>'published_at'<>'' AND b->>'published_at'<a.data->>'published_at'",
            &[&json!(rows)],
        )
        .await?
    {
        eprintln!(
            "Earlier publication id={:?} previous={:?} observed={:?}",
            change.get::<_, String>(0),
            change.get::<_, String>(1),
            change.get::<_, String>(2)
        );
    }
    tx.execute(
        "WITH batch AS MATERIALIZED (
            SELECT DISTINCT ON (s->>'id') s->>'id' AS id, s AS data
            FROM jsonb_array_elements($1::jsonb) AS s
            ORDER BY s->>'id', s->>'published_at' DESC NULLS LAST, s DESC
         ), history AS (
            INSERT INTO headline_history(article_id,title,replaced_at)
            SELECT a.id, a.data->>'title', greatest(clock_timestamp(),
                (SELECT max(h.replaced_at)+interval '1 microsecond' FROM headline_history h WHERE h.article_id=a.id))
            FROM articles a JOIN batch b USING(id)
            WHERE b.data->>'title' <> a.data->>'title'
            AND (a.data->>'title_fingerprint' IS NULL OR a.data->>'title_fingerprint' IS DISTINCT FROM b.data->>'title_fingerprint')
         )
         INSERT INTO articles AS a(id,data,first_seen,changed_at)
         SELECT id,data,now(),now() FROM batch
         ON CONFLICT(id) DO UPDATE SET data=excluded.data || CASE
            WHEN a.data->>'title' IS DISTINCT FROM excluded.data->>'title'
              AND a.data->>'title_fingerprint' IS NOT NULL AND excluded.data->>'title_fingerprint' IS NOT NULL
              AND a.data->>'title_fingerprint' <> excluded.data->>'title_fingerprint'
            THEN jsonb_build_object('change_window',jsonb_build_array(a.seen_at,now()))
            WHEN a.data ? 'change_window' THEN jsonb_build_object('change_window',a.data->'change_window')
            ELSE '{}'::jsonb END,seen_at=now(),
            first_seen=COALESCE(a.first_seen,now()),
            changed_at=CASE WHEN (a.data->>'title',a.data->>'text') IS DISTINCT FROM
                               (excluded.data->>'title',excluded.data->>'text')
                            THEN now() ELSE a.changed_at END",
        &[&json!(rows)],
    )
    .await?;
    tx.execute(
        "DELETE FROM headline_history WHERE ctid IN (
            SELECT row_id FROM (SELECT ctid AS row_id,replaced_at,row_number() OVER
            (PARTITION BY article_id ORDER BY replaced_at DESC) AS position FROM headline_history) ranked
            WHERE position>64 OR replaced_at<now()-interval '7 days')",
        &[],
    )
    .await?;
    Ok(())
}

pub(crate) async fn recent_articles(
    tx: &Transaction<'_>,
) -> Result<Vec<Value>, tokio_postgres::Error> {
    // At saturation protect the 28 most recent items per outlet and language,
    // then fill remaining space by age. Return deterministic catalogue order.
    let rows = tx.query(
        "WITH eligible AS (
           SELECT id,data,row_number() OVER (
              PARTITION BY data->>'outlet',data->>'lang'
              ORDER BY data->>'date' DESC,data->>'published_at' DESC NULLS LAST,id
           ) AS position FROM articles
           WHERE data->>'social'='false' AND data->>'date' BETWEEN
              ((now() AT TIME ZONE 'UTC')::date-14)::text AND ((now() AT TIME ZONE 'UTC')::date)::text
         ), chosen AS (
           SELECT id,data FROM eligible ORDER BY (position<=28) DESC,
              data->>'date' DESC,data->>'published_at' DESC NULLS LAST,id LIMIT 1800
         )
         SELECT data FROM chosen ORDER BY data->>'date' DESC,id", &[]).await?;
    if rows.len() == 1800 {
        eprintln!(
            "Catalogue filled 1800 slots. Protected the newest 28 entries per outlet and language."
        );
    }
    Ok(rows.into_iter().map(|r| r.get(0)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, guid: &str) -> Source {
        Source {
            id: id.into(),
            url: id.into(),
            guid: guid.into(),
            ..Default::default()
        }
    }

    #[test]
    fn stable_slug_changes_and_ambiguous_guids() {
        let old = || vec![("id1".to_string(), "guid".to_string(), "old".to_string())];
        let mut rows = vec![row("new", "guid"), row("second", "")];
        reconcile_ids(&mut rows, old());
        assert_eq!(rows[0].id, "id1");
        assert_eq!(rows[1].id, "second");
        let mut rows = vec![row("new", "guid"), row("other", "guid")];
        reconcile_ids(&mut rows, old());
        assert_eq!(rows[0].id, "new");
        assert_eq!(rows[1].id, "other");
        let mut rows = vec![row("new", "guid"), row("old", "different")];
        reconcile_ids(&mut rows, old());
        assert_eq!(rows[0].id, "new");
        assert_eq!(rows[1].id, "id1");
        let mut rows = vec![row("id1", "reused"), row("old", "guid")];
        reconcile_ids(&mut rows, old());
        assert_ne!(rows[0].id, rows[1].id);
        assert_eq!(rows[1].id, "id1");
    }
}
