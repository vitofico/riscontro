//! Optional shared headline index. Only the operator's configured route and
//! credential can be used, independently of any reader inference sessions.
use crate::types::Source;
use reqwest::{Client, Url};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, env, sync::LazyLock, time::Duration};
use tokio::sync::Mutex;

mod cache;

type Revisions = HashMap<String, [u8; 32]>;
type Vectors = HashMap<String, Vec<f32>>;

// One feed worker per process owns the vector map. Keep revisions separately
// so downstream consumers need only a source ID for cosine scoring.
static REVISIONS: LazyLock<Mutex<Revisions>> = LazyLock::new(Default::default);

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
            env::var("SVINCOLO_TOKEN").ok()?,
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
        revisions.clear();
        vectors.clear();
        cache::clear(db).await;
        return;
    };
    if endpoint.revision.trim().is_empty() {
        static WARN: std::sync::Once = std::sync::Once::new();
        WARN.call_once(||eprintln!("Set SVINCOLO_EMBEDDINGS_REVISION and change it when retargeting the embedding route to invalidate cached vectors."));
    }
    let mut staged = vectors.clone();
    let mut next = revisions.clone();
    let work = refresh(sources, &mut staged, &mut next, &endpoint, Some(db));
    if !matches!(
        tokio::time::timeout(Duration::from_secs(90), work).await,
        Ok(Ok(()))
    ) {
        vectors.clear();
        revisions.clear();
        eprintln!("Headline embeddings incomplete. Using lexical matching for this edition.");
    } else {
        *vectors = staged;
        *revisions = next;
    }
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
        if s.social
            || s.local_only()
            || s.title.trim().is_empty()
            || s.title.len() > 8192
            || current.contains_key(&s.id)
        {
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
    for batch in pending.chunks(12) {
        let input: Vec<_> = batch.iter().map(|s| &s.title).collect();
        let mut response=client.post(endpoint.url.clone()).bearer_auth(&endpoint.token)
            .header("x-svincolo-no-retry","true")
            .json(&serde_json::json!({"model":endpoint.route,"input":input,"encoding_format":"float"}))
            .send().await.map_err(|_|())?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| ())? {
            if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
                return Err(());
            }
            bytes.extend_from_slice(&chunk);
        }
        let embeddings = decode(&bytes, batch.len())?;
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
    Ok(())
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
}
