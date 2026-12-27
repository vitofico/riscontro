-- Use the live edition schema. A day without polls is missing, never zero.
BEGIN TRANSACTION READ ONLY;
SELECT feed_key,last_success AS last_usable,stats->>'lastPollOk' AS last_successful_poll,
       stats->>'recoverySeconds' AS last_recovery_seconds FROM feed_status ORDER BY feed_key;
WITH days AS (
    SELECT feed_key, d::date AS day, (v->>'polls')::int AS polls,
        (v->>'accepted')::int AS accepted,(v->>'usable')::int AS usable
    FROM feed_status CROSS JOIN LATERAL jsonb_each(stats->'daily') AS h(d,v)
), totals AS (
    SELECT *, accepted::numeric / nullif(polls,0) AS intake,
        (now() AT TIME ZONE 'UTC')::date-day AS age FROM days
)
SELECT feed_key, max(intake) FILTER (WHERE age=0) AS today_per_poll,
       avg(intake) FILTER (WHERE age BETWEEN 1 AND 7) AS prior_week,
       avg(intake) FILTER (WHERE age IN (7,14,21,28)) AS same_weekday,
       count(*) FILTER (WHERE age IN (7,14,21,28)) AS baseline_days,
       sum(usable)::numeric/nullif(sum(polls),0) AS availability
FROM totals GROUP BY feed_key ORDER BY feed_key;
SELECT coalesce(nullif(stats->>'country',''),'unspecified') AS feed_country,
       count(*) FILTER (WHERE stats->>'outage' IS NOT NULL) AS affected,
       count(DISTINCT stats->>'outlet') FILTER (WHERE stats->>'outage' IS NULL
           AND last_success>now()-interval '1 hour') AS available_outlets,
       min((stats->>'outage')::timestamptz) AS first_failure
FROM feed_status GROUP BY 1 ORDER BY 1;
-- Cumulative per installed feed, excluding HTTP headers. The estimate assumes
-- an unchanged response avoided a body the size of the most recent full one.
SELECT stats->>'outlet' AS publisher,feed_key,stats->>'cache' AS lookup, stats->'timeouts' AS timeouts_by_phase,
       stats->>'cacheWrite' AS persistence,stats->>'nearLimit' AS approaching_limit,
       stats->>'retirementReview' AS review,stats->>'status' AS last_result,
       (stats->>'bodyBytesTotal')::bigint AS received,
       (stats->>'avoidedEstimateTotal')::bigint AS avoided_estimate,
       (stats->>'unchangedTotal')::bigint AS reused,
       (stats->>'redundantTotal')::numeric/nullif((stats->>'conditionalTotal')::bigint,0)
         AS redundant_full_share
FROM feed_status ORDER BY publisher,feed_key;
COMMIT;
