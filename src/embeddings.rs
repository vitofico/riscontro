//! Optional shared headline index. Only the operator's configured route and
//! credential can be used, independently of any reader inference sessions.
use crate::types::Source;
use reqwest::{Client, Url};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    env,
    sync::LazyLock,
    time::Duration,
};
use tokio::sync::Mutex;

mod cache;

type Revisions = HashMap<String, [u8; 32]>;
type Vectors = HashMap<String, Vec<f32>>;

// One feed worker per process owns the vector map. Keep revisions separately
// so downstream consumers need only a source ID for cosine scoring.
static REVISIONS: LazyLock<Mutex<Revisions>> = LazyLock::new(Default::default);
static OUTAGE: Mutex<Option<std::time::Instant>> = Mutex::const_new(None);

struct Endpoint {
    url: Url,
    route: String,
    token: String,
    revision: String,
}

impl Endpoint {
    fn configured() -> Option<Self> {
        Self::new(
            &env::var("SVINCOLO_BASE").ok()?,
            env::var("SVINCOLO_EMBEDDINGS").ok()?,
            crate::managed_token().ok()??.to_string(),
            env::var("SVINCOLO_TRUSTED_ORIGIN").ok().as_deref(),
        )
    }
    fn new(base: &str, route: String, token: String, trusted: Option<&str>) -> Option<Self> {
        let url = Url::parse(&format!("{}/embeddings", base.trim_end_matches('/'))).ok()?;
        let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        let allowed = trusted.is_some_and(|origin| origin == url.origin().ascii_serialization());
        if !(url.scheme() == "https" || (url.scheme() == "http" && (local || allowed)))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || route.trim().is_empty()
            || token.trim().is_empty()
        {
            return None;
        }
        Some(Self {
            url,
            route,
            token,
            revision: env::var("SVINCOLO_EMBEDDINGS_REVISION").unwrap_or_default(),
        })
    }
}

pub async fn update(
    db: &tokio_postgres::Client,
    sources: &[Source],
    vectors: &mut HashMap<String, Vec<f32>>,
) {
    let mut revisions = REVISIONS.lock().await;
    let Some(endpoint) = Endpoint::configured() else {
        *OUTAGE.lock().await = None;
        revisions.clear();
        vectors.clear();
        cache::clear(db).await;
        return;
    };
    if endpoint.revision.trim().is_empty() {
        static WARN: std::sync::Once = std::sync::Once::new();
        WARN.call_once(||eprintln!("Set SVINCOLO_EMBEDDINGS_REVISION and change it when retargeting the embedding route to invalidate cached vectors."));
    }
    run(sources, vectors, &mut revisions, &endpoint, Some(db)).await;
}

// A failed or interrupted run has already dropped the vectors of changed
// titles. The others still describe their headline, so grouping keeps them.
async fn run(
    sources: &[Source],
    vectors: &mut Vectors,
    revisions: &mut Revisions,
    endpoint: &Endpoint,
    db: Option<&tokio_postgres::Client>,
) {
    let started = std::time::Instant::now();
    let work = refresh(sources, vectors, revisions, endpoint, db);
    let complete = matches!(
        tokio::time::timeout(Duration::from_secs(90), work).await,
        Ok(Ok(()))
    );
    if !complete {
        let since = *OUTAGE.lock().await.get_or_insert(started);
        eprintln!(
            "Vector outage usable={} missing={} lexical_only={} elapsed_ms={}",
            vectors.len(),
            sources
                .iter()
                .filter(|s| eligible(s) && !vectors.contains_key(&s.id))
                .count(),
            vectors.is_empty(),
            since.elapsed().as_millis()
        );
        return;
    }
    eprintln!(
        "Vector refresh usable={} lexical_only={}",
        vectors.len(),
        vectors.is_empty()
    );
    if !vectors.is_empty()
        && let Some(since) = OUTAGE.lock().await.take()
    {
        eprintln!("Vector recovery outage_ms={}", since.elapsed().as_millis());
    }
}

fn eligible(s: &Source) -> bool {
    !s.social && !s.local_only() && !s.title.trim().is_empty() && s.title.len() <= 8192
}

// Count unique titles before sending any paid request. Bound both the
// estimated token volume and the item count. An oversized title travels alone.
fn batch_len(items: &[&Source]) -> usize {
    let mut budget = 1024usize;
    for (at, item) in items.iter().take(12).enumerate() {
        let estimate = item.title.len().div_ceil(3);
        if estimate > budget {
            return at.max(1);
        }
        budget -= estimate;
    }
    items.len().min(12)
}

fn plan(items: &mut Vec<&Source>, limit: usize, round: usize, copies: impl Fn(&Source) -> bool) {
    let mut counts = HashMap::new();
    for s in items.iter() {
        *counts.entry(&s.lang).or_insert(0usize) += 1;
    }
    // Less represented languages go first on the first pass. Move the
    // starting title across rounds even if the previous first batch failed.
    items.sort_by_key(|s| (copies(s), counts[&s.lang]));
    if !items.is_empty() {
        let offset = round % items.len();
        items.rotate_left(offset);
    }
    items.truncate(limit);
}

async fn refresh(
    sources: &[Source],
    vectors: &mut Vectors,
    revisions: &mut Revisions,
    endpoint: &Endpoint,
    db: Option<&tokio_postgres::Client>,
) -> Result<(), ()> {
    let mut current = HashMap::new();

    for s in sources {
        if !eligible(s) || current.contains_key(&s.id) {
            continue;
        }
        let revision: [u8; 32] = Sha256::digest(
            serde_json::to_vec(&(
                "headline-v1",
                endpoint.url.as_str(),
                &endpoint.route,
                &endpoint.revision,
                &s.title,
            ))
            .map_err(|_| ())?,
        )
        .into();
        current.insert(s.id.clone(), revision);
    }
    // Invalidate stale data even if the request times out.
    revisions.retain(|id, digest| current.get(id) == Some(digest));
    vectors.retain(|id, _| revisions.contains_key(id));
    if let Some(db) = db
        && cache::restore(db, revisions, vectors, &current)
            .await
            .is_err()
    {
        eprintln!("Could not restore cached headline vectors.");
    }
    // Deduplicate identical headlines across publishers, preserving the
    // original report IDs for downstream provenance and matching.
    let mut by_key = HashMap::<[u8; 32], Vec<&String>>::new();
    let mut pending = Vec::new();
    for s in sources {
        if s.social || s.local_only() || vectors.contains_key(&s.id) {
            continue;
        }
        let Some(key) = current.get(&s.id) else {
            continue;
        };
        let ids = by_key.entry(*key).or_default();
        if ids.is_empty() {
            pending.push(s);
        }
        ids.push(&s.id);
    }
    let pending_ids: usize = by_key.values().map(Vec::len).sum();
    let distinct = pending.len();
    let (limit, round) = if db.is_some() {
        static ROUND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let limit = env::var("SVINCOLO_EMBEDDINGS_MAX_TITLES")
            .map(|v| v.parse::<usize>().unwrap_or(0))
            .unwrap_or(usize::MAX);
        (
            limit,
            ROUND.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        )
    } else {
        (usize::MAX, 0)
    };
    plan(&mut pending, limit, round, |s| {
        by_key[&current[&s.id]].len() > 1
    });
    eprintln!(
        "Vector refresh distinct={distinct} duplicate_savings={} deferred={}",
        pending_ids - distinct,
        distinct - pending.len()
    );
    if pending.is_empty() {
        return Ok(());
    }
    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| ())?;
    let mut queue = VecDeque::new();
    let mut rest = pending.as_slice();
    while !rest.is_empty() {
        let (batch, tail) = rest.split_at(batch_len(rest));
        queue.push_back(batch);
        rest = tail;
    }
    let mut rejected = 0;
    while let Some(batch) = queue.pop_front() {
        let embeddings = match request(&client, endpoint, batch).await {
            Ok(embeddings) => embeddings,
            Err(Failure::Rejected) => {
                rejected += 1;
                // Repeated refusals without a single vector point to the
                // route or model, not to one title.
                if vectors.is_empty() && rejected > 12 {
                    return Err(());
                }
                if batch.len() > 1 {
                    queue.extend(batch.chunks(1));
                }
                continue;
            }
            Err(Failure::Unavailable) => return Err(()),
        };
        if vectors
            .values()
            .next()
            .is_some_and(|v| v.len() != embeddings[0].len())
        {
            // A reconfigured alias may point at a different embedding model.
            vectors.clear();
            revisions.clear();
            if let Some(db) = db {
                cache::clear(db).await;
            }
            return Err(());
        }
        for (source, embedding) in batch.iter().zip(&embeddings) {
            let key = current[&source.id];
            for id in &by_key[&key] {
                revisions.insert((*id).clone(), key);
                vectors.insert((*id).clone(), embedding.clone());
            }
        }
        if let Some(db) = db {
            let rows = batch
                .iter()
                .zip(&embeddings)
                .map(|(s, v)| (current[&s.id], v.as_slice()))
                .collect();
            if cache::persist(db, rows).await.is_err() {
                eprintln!("Could not save headline vectors.");
            }
        }
    }
    if rejected > 0 {
        eprintln!("Vector requests rejected={rejected}");
    }
    Ok(())
}

enum Failure {
    // The provider refused this input. Other titles can still succeed.
    Rejected,
    Unavailable,
}

async fn request(
    client: &Client,
    endpoint: &Endpoint,
    batch: &[&Source],
) -> Result<Vec<Vec<f32>>, Failure> {
    let started = std::time::Instant::now();
    let input: Vec<_> = batch.iter().map(|s| &s.title).collect();
    let mut response = client
        .post(endpoint.url.clone())
        .bearer_auth(&endpoint.token)
        .header("x-svincolo-no-retry", "true")
        .json(&serde_json::json!({"model":endpoint.route,"input":input,"encoding_format":"float"}))
        .send()
        .await
        .map_err(|_| Failure::Unavailable)?;
    match response.status().as_u16() {
        200 => {}
        400 | 413 | 422 => return Err(Failure::Rejected),
        _ => return Err(Failure::Unavailable),
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Unavailable)? {
        if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
            return Err(Failure::Unavailable);
        }
        bytes.extend_from_slice(&chunk);
    }
    let embeddings = decode(&bytes, batch.len()).map_err(|_| Failure::Unavailable)?;
    eprintln!(
        "Vector request titles={} bytes={} elapsed_ms={}",
        batch.len(),
        bytes.len(),
        started.elapsed().as_millis()
    );
    Ok(embeddings)
}

#[derive(Deserialize)]
struct Output {
    data: Vec<Row>,
}
#[derive(Deserialize)]
struct Row {
    index: usize,
    embedding: Vec<f32>,
}

fn decode(bytes: &[u8], count: usize) -> Result<Vec<Vec<f32>>, ()> {
    let Output { mut data } = serde_json::from_slice(bytes).map_err(|_| ())?;
    if data.len() != count || count == 0 {
        return Err(());
    }
    data.sort_unstable_by_key(|r| r.index);
    let dimensions = data[0].embedding.len();
    if !(1..=16384).contains(&dimensions) {
        return Err(());
    }
    data.into_iter()
        .enumerate()
        .map(|(i, row)| {
            if row.index != i || row.embedding.len() != dimensions {
                return Err(());
            }
            let norm = row
                .embedding
                .iter()
                .map(|x| f64::from(*x).powi(2))
                .sum::<f64>()
                .sqrt();
            if !norm.is_finite() || norm == 0.0 {
                return Err(());
            }
            Ok(row
                .embedding
                .into_iter()
                .map(|x| (f64::from(x) / norm) as f32)
                .collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, http::HeaderMap, routing::post};
    use serde_json::{Value, json};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn exact_origin_and_credential_required() {
        let valid = |base: &str| {
            Endpoint::new(
                base,
                "vector".into(),
                "secret".into(),
                Some("http://router:9900"),
            )
            .is_some()
        };
        assert!(valid("http://router:9900/v1"));
        assert!(valid("https://example.test/v1"));
        for base in [
            "http://router:9901",
            "http://router.example:9900",
            "https://user@example.test",
            "https://example.test/?q=x",
        ] {
            assert!(!valid(base));
        }
        assert!(Endpoint::new("https://example.test", "route".into(), "".into(), None).is_none());
    }

    #[test]
    fn rejects_invalid_batches() {
        for values in [
            json!([{"index":0,"embedding":[0.0]}]),
            json!([{"index":1,"embedding":[1.0]}]),
            json!([{"index":0,"embedding":[1.0]},{"index":0,"embedding":[1.0]}]),
            json!([{"index":0,"embedding":[1.0]},{"index":1,"embedding":[1.0,2.0]}]),
        ] {
            let count = values.as_array().unwrap().len();
            assert!(decode(json!({"data":values}).to_string().as_bytes(), count).is_err());
        }
    }

    #[tokio::test]
    async fn batches_normalizes_and_revises() {
        let total = Arc::new(AtomicUsize::new(0));
        let sent = total.clone();
        let app = Router::new().route(
            "/v1/embeddings",
            post(move |headers: HeaderMap, Json(body): Json<Value>| {
                let sent = sent.clone();
                async move {
                    assert_eq!(headers["authorization"], "Bearer operator");
                    assert_eq!(body["model"], "local-vector");
                    let len = body["input"].as_array().unwrap().len();
                    assert!(len <= 12);
                    sent.fetch_add(len, Ordering::SeqCst);
                    let data: Vec<_> = (0..len)
                        .rev()
                        .map(|index| json!({"index":index,"embedding":[3,4]}))
                        .collect();
                    Json(json!({"data":data}))
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut endpoint = Endpoint::new(
            &format!("http://{}/v1", listener.local_addr().unwrap()),
            "local-vector".into(),
            "operator".into(),
            None,
        )
        .unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let mut sources: Vec<_> = crate::ingest::events("it")
            .into_iter()
            .flat_map(|e| e.sources)
            .take(14)
            .collect();
        sources[13].social = true;
        let mut personal = sources[0].clone();
        personal.id = "local-only".into();
        personal.title = "Local headline, never send".into();
        personal.local_only = true;
        sources.push(personal);
        let mut vectors = Vectors::new();
        let mut revisions = Revisions::new();
        for _ in 0..2 {
            refresh(&sources, &mut vectors, &mut revisions, &endpoint, None)
                .await
                .unwrap();
        }
        let unique = |items: &[Source]| {
            items
                .iter()
                .filter(|s| !s.social && !s.local_only())
                .map(|s| &s.title)
                .collect::<std::collections::HashSet<_>>()
                .len()
        };
        let initial = unique(&sources);
        assert_eq!(total.load(Ordering::SeqCst), initial);
        assert_eq!(vectors.len(), 13);
        assert!(!vectors.contains_key("local-only"));
        assert_eq!(vectors[&sources[0].id], vec![0.6, 0.8]);
        sources[0].title.push_str(" edited");
        let removed = sources.remove(2);
        refresh(&sources, &mut vectors, &mut revisions, &endpoint, None)
            .await
            .unwrap();
        assert_eq!(total.load(Ordering::SeqCst), initial + 1);
        assert!(!vectors.contains_key(&removed.id));
        let mut duplicate = sources[0].clone();
        duplicate.id = "syndicated".into();
        sources.push(duplicate);
        endpoint.revision.push('2');
        refresh(&sources, &mut vectors, &mut revisions, &endpoint, None)
            .await
            .unwrap();
        assert_eq!(total.load(Ordering::SeqCst), initial + 1 + unique(&sources));
        assert_eq!(vectors["syndicated"], vectors[&sources[0].id]);
        task.abort();
    }

    // Refuses input containing "bad" and answers 503 to "down".
    async fn moody() -> (Endpoint, tokio::task::JoinHandle<()>) {
        let app = Router::new().route(
            "/v1/embeddings",
            post(|Json(body): Json<Value>| async move {
                let input = body["input"].to_string();
                if input.contains("down") {
                    return Err(axum::http::StatusCode::SERVICE_UNAVAILABLE);
                }
                if input.contains("bad") {
                    return Err(axum::http::StatusCode::BAD_REQUEST);
                }
                let len = body["input"].as_array().unwrap().len();
                let data: Vec<_> = (0..len)
                    .map(|index| json!({"index":index,"embedding":[3,4]}))
                    .collect();
                Ok(Json(json!({"data":data})))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = Endpoint::new(
            &format!("http://{}/v1", listener.local_addr().unwrap()),
            "local-vector".into(),
            "operator".into(),
            None,
        )
        .unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (endpoint, task)
    }

    fn headline(id: usize, title: &str) -> Source {
        Source {
            id: id.to_string(),
            lang: "en".into(),
            title: title.into(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn one_refused_title_leaves_the_others_embedded() {
        let (endpoint, task) = moody().await;
        let mut sources: Vec<_> = (0..30)
            .map(|id| headline(id, &format!("Headline {id}")))
            .collect();
        sources[3].title = "A bad headline".into();
        let (mut vectors, mut revisions) = (Vectors::new(), Revisions::new());
        let result = refresh(&sources, &mut vectors, &mut revisions, &endpoint, None).await;
        assert!(result.is_ok());
        assert_eq!(vectors.len(), 29);
        assert!(!vectors.contains_key("3"));
        // A route that refuses everything is a failure, not thirty bad titles.
        for s in &mut sources {
            s.title.insert_str(0, "bad ");
        }
        let result = refresh(&sources, &mut vectors, &mut revisions, &endpoint, None).await;
        assert!(result.is_err() && vectors.is_empty());
        task.abort();
    }

    #[tokio::test]
    async fn an_outage_keeps_the_vectors_of_unchanged_titles() {
        let (endpoint, task) = moody().await;
        let mut sources = vec![
            headline(0, "The park reopens"),
            headline(1, "A ferry returns"),
        ];
        let (mut vectors, mut revisions) = (Vectors::new(), Revisions::new());
        run(&sources, &mut vectors, &mut revisions, &endpoint, None).await;
        assert_eq!(vectors.len(), 2);
        sources[1].title = "The ferry breaks down".into();
        run(&sources, &mut vectors, &mut revisions, &endpoint, None).await;
        assert_eq!(vectors.keys().collect::<Vec<_>>(), ["0"]);
        assert_eq!(revisions.keys().collect::<Vec<_>>(), ["0"]);
        task.abort();
    }
}

#[test]
fn plans_bounded_batches_and_rotates_languages() {
    let sources: Vec<_> = ["en", "en", "en", "fr"]
        .into_iter()
        .enumerate()
        .map(|(id, lang)| Source {
            id: id.to_string(),
            lang: lang.into(),
            title: "a".repeat(1550),
            ..Default::default()
        })
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    for round in 0..sources.len() {
        let mut batch = sources.iter().collect();
        plan(&mut batch, 2, round, |_| false);
        assert_eq!(batch.len(), 2);
        if round == 0 {
            assert_eq!(batch[0].lang, "fr");
        }
        assert_eq!(batch_len(&batch), 1);
        seen.insert(&batch[0].id);
    }
    assert_eq!(seen.len(), 4);
    let mut batch = sources.iter().collect();
    plan(&mut batch, 1, 0, |s| s.lang == "fr" || s.id == "0");
    assert_eq!(batch[0].id, "1");
}

#[test]
fn offline_batch_costs() {
    let Some(path) = std::env::var_os("RISCONTRO_VECTOR_SAMPLE") else {
        return;
    };
    let raw = std::fs::read(path).unwrap();
    let rows: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let rows = rows["data"].as_array().unwrap();
    let vectors = decode(&raw, rows.len()).expect("Invalid saved batch");
    for n in [1, 2, 4, 8, 12] {
        if n > rows.len() {
            continue;
        }
        let prefix: Vec<_> = rows
            .iter()
            .filter(|v| v["index"].as_u64().unwrap() < n as u64)
            .collect();
        let body = serde_json::to_vec(&serde_json::json!({"data":prefix})).unwrap();
        let mut samples = [0u128; 40];
        for duration in &mut samples {
            let start = std::time::Instant::now();
            let parsed = decode(&body, n).unwrap();
            *duration = start.elapsed().as_micros();
            assert_eq!(parsed, &vectors[..n]);
        }
        samples.sort_unstable();
        println!(
            "batch={n} p95_decode_us={} rows_per_second={}",
            samples[37],
            n as u128 * 1_000_000 / samples[37].max(1)
        );
    }
}
