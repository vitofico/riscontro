const LANGUAGES: [&str; 5] = ["it", "es", "en", "fr", "de"];
mod access;
mod accounts;
mod oidc;
mod password;
use access::Reader;
mod answers;
mod briefing;
mod catalogue;
mod edition_delta;
mod editor;
mod editorial;
mod embeddings;
mod episodes;
mod ingest;
mod library;
mod live;
mod markets;
mod model;
mod native;
mod research;
mod scheduler;
mod social;
mod spending;
mod store;
mod survey;
mod translation;
mod types;
mod verification;
mod watch;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use futures::{StreamExt, stream::FuturesUnordered};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use std::{
    env,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use store::{Database, Limits, Mode};
use tower_http::{
    CompressionLevel,
    compression::{Compression, CompressionLayer},
    services::ServeDir,
};
use types::{Claim, Event};

#[derive(Clone)]
struct App {
    db: Database,
    managed: Option<Arc<String>>,
    connection: Option<Arc<(String, String)>>,
}

#[derive(Debug)]
struct Error(&'static str);
type Result<T> = std::result::Result<T, Error>;
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match self.0 {
            "forbidden" => StatusCode::FORBIDDEN,
            "database" | "unavailable" | "model_rate_limited" => StatusCode::SERVICE_UNAVAILABLE,
            "model" | "unsupported_response" => StatusCode::BAD_GATEWAY,
            "missing" => StatusCode::NOT_FOUND,
            "exhausted" | "rate_limited" => StatusCode::TOO_MANY_REQUESTS,
            "busy" | "stale" | "taken" | "identity_changed" | "conflict" => StatusCode::CONFLICT,
            "token" | "session" | "credentials" => StatusCode::UNAUTHORIZED,
            _ => StatusCode::BAD_REQUEST,
        };
        let mut response = (status, Json(json!({"error":self.0}))).into_response();
        if self.0 == "model_rate_limited" {
            response.headers_mut().insert(
                axum::http::header::RETRY_AFTER,
                axum::http::HeaderValue::from_static("60"),
            );
        }
        response
    }
}
impl From<tokio_postgres::Error> for Error {
    fn from(err: tokio_postgres::Error) -> Self {
        eprintln!("Database operation failed: {}", store::failure(&err));
        Self("database")
    }
}

#[derive(Deserialize)]
struct Preparation {
    lang: String,
    token: Option<String>,
    ids: Option<Vec<String>>,
    versions: Option<std::collections::BTreeMap<String, i32>>,
}
#[derive(Deserialize)]
struct Synthesis {
    lang: String,
    token: Option<String>,
    version: i32,
}
#[derive(Deserialize)]
struct Question {
    #[serde(default)]
    progress: Option<uuid::Uuid>,
    #[serde(flatten)]
    selection: Synthesis,
    question: String,
    #[serde(default)]
    reading: answers::Reading,
}
#[test]
fn reading_request_keeps_selection_and_legacy_question_keys() {
    let mut body = json!({"question":"Why?", "lang":"en","version":2});
    let legacy: Question = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(legacy.reading.task(), "ask");
    assert_eq!(legacy.reading.identity("Why?").unwrap(), "Why?");
    body["reading"] = json!({"article":{"style":"analysis","depth":"flash"}});
    let article: Question = serde_json::from_value(body).unwrap();
    assert_eq!(article.selection.version, 2);
    assert_eq!(article.reading.task(), "article-v7");
}

fn normalized_question(question: &str) -> Result<&str> {
    let q = question.trim();
    if q.is_empty() || q.chars().count() > 1000 {
        Err(Error("invalid"))
    } else {
        Ok(q)
    }
}

enum Payer<'a> {
    Managed(&'a str),
    Reader(&'a str),
    Missing,
}
impl<'a> Payer<'a> {
    fn resolve(managed: Option<&'a str>, personal: Option<&'a str>) -> Result<Self> {
        match (managed, personal.filter(|s| !s.trim().is_empty())) {
            (Some(_), Some(_)) => Err(Error("payer_conflict")),
            (Some(token), None) => Ok(Self::Managed(token)),
            (None, Some(token)) => Ok(Self::Reader(token)),
            (None, None) => Ok(Self::Missing),
        }
    }
    fn token(self) -> Option<&'a str> {
        match self {
            Self::Managed(t) | Self::Reader(t) => Some(t),
            Self::Missing => None,
        }
    }
}

#[test]
fn explicit_payer_and_question_policy() {
    assert!(matches!(
        Payer::resolve(Some("m"), Some("r")),
        Err(Error("payer_conflict"))
    ));
    assert!(matches!(
        Payer::resolve(Some("m"), Some(" ")),
        Ok(Payer::Managed("m"))
    ));
    assert!(matches!(
        Payer::resolve(None, Some("r")),
        Ok(Payer::Reader("r"))
    ));
    assert!(matches!(Payer::resolve(None, None), Ok(Payer::Missing)));
    assert_eq!(normalized_question("  who? ").unwrap(), "who?");
    assert!(normalized_question(&"x".repeat(1001)).is_err());
    assert!(normalized_question(" ").is_err());
}

#[derive(Serialize)]
struct InferenceResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    receipt: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    sections: Vec<answers::Section>,
    #[serde(skip_serializing_if = "Option::is_none")]
    coverage: Option<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    insufficient: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    source_reading: Vec<translation::ReadingItem>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    reading_fallback: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    background: Vec<types::Source>,
    claims: Vec<Claim>,
    version: i32,
    budget: store::Budget,
}

#[derive(Deserialize)]
struct Language {
    lang: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EditionResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    editorial: Option<editorial::Edition>,
    coverage: Value,
    sources: Option<catalogue::Selection>,
    usage: Value,
    default_countries: Vec<String>,
    events: Vec<Event>,
    budget: store::Budget,
    route: Option<String>,
    live: bool,
    managed: bool,
    social: Vec<Value>,
    social_next: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skipped: Vec<Value>,
    schedule: Option<Value>,
}

impl App {
    async fn edition(&self, owner: &str, lang: &str) -> Result<EditionResponse> {
        let client = self.db.connect().await?;
        let (mut events, sources) = self.db.selected_on(&client, owner, lang).await?;
        // Posts have a time limit, which does not stop their query. On a shared
        // connection it would hold up the others.
        let (budget, social, usage, schedule) = tokio::join!(
            self.db.hydrate(&client, owner, &mut events, lang),
            tokio::time::timeout(
                Duration::from_secs(2),
                self.db.leads(sources.as_ref(), None)
            ),
            self.db.usage_stats(&client, owner),
            self.db.scheduled(&client, owner),
        );
        drop(client);
        let social = social.ok().and_then(Result::ok);
        let budget = budget?;
        let (mut leads, social_next) = social.unwrap_or_default();
        let mut originals = editor::Originals::default();
        if self.db.live {
            originals = editor::Originals::capture(&events);
            tokio::join!(
                translation::present(&mut events, lang),
                translation::present_leads(&mut leads, lang)
            );
            translation::retain_readable(&mut events, lang);
        }
        editor::present(&self.db, &mut events, lang, &originals).await;
        social::relate(&mut leads, &events);
        Ok(EditionResponse {
            editorial: self
                .db
                .live
                .then(|| editorial::prepare(&mut events, lang, chrono::Utc::now().date_naive())),
            coverage: briefing::coverage(&events),
            sources,
            usage: usage?,
            default_countries: briefing::defaults(),
            events,
            budget,
            route: self.connection.as_ref().map(|c| c.1.clone()),
            live: self.db.live,
            managed: self.managed.is_some(),
            social: leads,
            social_next,
            skipped: Vec::new(),
            schedule: schedule?,
        })
    }

    async fn check_revision(
        &self,
        owner: &str,
        lang: &str,
        event: &Event,
        related: Option<&[Event]>,
    ) -> Result<()> {
        if !self.db.live {
            return Ok(());
        }
        let current = self.db.for_reader(owner, lang).await?;
        let fresh = current
            .iter()
            .find(|e| e.id == event.id && e.version == event.version)
            .ok_or(Error("stale"))?;
        if let Some(context) = related {
            let selected = episodes::context(fresh, &current);
            let revisions = selected.iter().map(|e| (&e.id, e.version));
            if !revisions.eq(context.iter().map(|e| (&e.id, e.version))) {
                return Err(Error("stale"));
            }
        }
        Ok(())
    }
    fn payer<'a>(&'a self, personal: Option<&'a str>) -> Result<Payer<'a>> {
        Payer::resolve(self.managed.as_ref().map(|t| t.as_str()), personal)
    }
    async fn infer(
        &self,
        owner: &str,
        event: &Event,
        key: &str,
        mode: Mode<'_>,
        authorized: bool,
        dispatch: impl Future<Output = std::result::Result<Vec<Claim>, String>>,
    ) -> Result<Vec<Claim>> {
        let attempt = match self.db.admit(owner, event, key, mode, authorized).await? {
            store::Reservation::Cached(claims) => return Ok(claims),
            store::Reservation::New(id) => id,
        };
        let start = std::time::Instant::now();
        let result = dispatch.await;
        if let Err(reason) = &result {
            eprintln!(
                "AI request failed mode={} reason={reason} after={}ms",
                mode.label(),
                start.elapsed().as_millis()
            );
        }
        self.db.finish(attempt, result.as_ref().ok()).await?;
        result.map_err(|reason| {
            Error(match reason.as_str() {
                "model_unauthorized" => "token",
                "model_rate_limited" => "model_rate_limited",
                "invalid_evidence" => "invalid_evidence",
                "invalid_response" => "unsupported_response",
                _ => "model",
            })
        })
    }
    /// Sets `answered` when the model answers now. A stored answer does not.
    async fn generate(
        &self,
        owner: &str,
        event: &Event,
        lang: &str,
        personal: Option<&str>,
        mode: Mode<'_>,
        answered: &AtomicBool,
    ) -> Result<Vec<Claim>> {
        if mode.automatic() && self.db.live && !answers::can_use(event) {
            return Ok(vec![]);
        }
        let token = self.payer(personal)?.token();
        if self.db.live && self.connection.is_none() {
            return Err(Error("token"));
        }
        let connection = self
            .connection
            .as_ref()
            .zip(token)
            .map(|(c, t)| (c.0.as_str(), c.1.as_str(), t));
        if event.claims.is_empty() {
            answers::preflight(event, &[])?;
        }
        self.infer(
            owner,
            event,
            lang,
            mode,
            self.connection.is_none() || connection.is_some(),
            async {
                let claims = model::compare(event, lang, connection).await?;
                answered.store(true, Ordering::Relaxed);
                Ok(claims)
            },
        )
        .await
    }
    async fn deliver(
        &self,
        owner: &str,
        lang: &str,
        event: &Event,
        related: Option<&[Event]>,
        claims: Vec<Claim>,
    ) -> Result<Json<InferenceResponse>> {
        let budget = self.db.budget(owner, None).await?;
        if related.is_some() && event.id.starts_with("research-") {
            research::resolve(owner, lang, &event.id).ok_or(Error("stale"))?;
        } else {
            self.check_revision(owner, lang, event, related).await?;
        }
        Ok(Json(InferenceResponse {
            receipt: None,
            sections: vec![],
            coverage: None,
            insufficient: false,
            source_reading: vec![],
            reading_fallback: false,
            background: vec![],
            claims,
            version: event.version,
            budget,
        }))
    }
}

#[derive(Deserialize)]
struct Continuation {
    lang: String,
    after: String,
}

async fn more_leads(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Query(query): Query<Continuation>,
) -> Result<Json<Value>> {
    if !LANGUAGES.contains(&query.lang.as_str())
        || query.after.is_empty()
        || query.after.len() > 512
    {
        return Err(Error("invalid"));
    }
    let (mut events, sources) = app.db.selected(&owner, &query.lang).await?;
    let (mut posts, next) = app.db.leads(sources.as_ref(), Some(&query.after)).await?;
    tokio::join!(
        translation::present(&mut events, &query.lang),
        translation::present_leads(&mut posts, &query.lang)
    );
    translation::retain_readable(&mut events, &query.lang);
    social::relate(&mut posts, &events);
    Ok(Json(serde_json::json!({"social":posts,"socialNext":next})))
}

async fn edition(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Query(query): Query<Language>,
    headers: axum::http::HeaderMap,
) -> Result<Response> {
    use axum::http::header;
    use sha2::{Digest, Sha256};
    let value = app.edition(&owner, &query.lang).await?;
    let bytes = serde_json::to_vec(&value).map_err(|_| Error("database"))?;
    let mut hash = Sha256::new();
    hash.update(owner.as_bytes());
    hash.update(query.lang.as_bytes());
    hash.update(&bytes);
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let tag = format!("\"{digest}\"");
    let unchanged = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(',')
                .any(|item| item.trim().trim_start_matches("W/") == tag)
        });
    let bytes = if headers.get("x-riscontro-delta").is_some_and(|v| v == "1") {
        let base = headers
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok());
        edition_delta::encode(&owner, &query.lang, &tag, base, value, bytes)?
    } else {
        bytes
    };
    let mut res = if unchanged {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        // Compression hides the length that Android needs for its progress bar.
        let size = bytes.len().to_string();
        (
            [
                (header::CONTENT_TYPE, "application/json"),
                (
                    header::HeaderName::from_static("x-riscontro-size"),
                    size.as_str(),
                ),
            ],
            bytes,
        )
            .into_response()
    };
    res.headers_mut()
        .insert(header::ETAG, tag.parse().expect("hex etag"));
    res.headers_mut().insert(
        header::VARY,
        "Cookie, X-Riscontro-Session, X-Riscontro-Delta, If-None-Match"
            .parse()
            .unwrap(),
    );
    Ok(res)
}
// A phone that sleeps drops its request. Finish work that may already be paid
// for, so that the next request finds the stored result.
async fn detached<T: Send + 'static>(
    work: impl Future<Output = Result<T>> + Send + 'static,
) -> Result<T> {
    tokio::spawn(work).await.map_err(|_| Error("unavailable"))?
}

async fn synthesize(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Path(id): Path<String>,
    Json(req): Json<Synthesis>,
) -> Result<Json<InferenceResponse>> {
    detached(comparison(app, owner, id, req)).await
}

async fn comparison(
    app: App,
    owner: String,
    id: String,
    req: Synthesis,
) -> Result<Json<InferenceResponse>> {
    let event = app
        .db
        .for_reader(&owner, &req.lang)
        .await?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or(Error("missing"))?;
    if req.version != event.version {
        return Err(Error("stale"));
    }
    let claims = app
        .generate(
            &owner,
            &event,
            &req.lang,
            req.token.as_deref(),
            Mode::Manual,
            &Default::default(),
        )
        .await?;
    app.deliver(&owner, &req.lang, &event, None, claims).await
}
// Validate the full selection before the first reservation. A stale
// preview must not charge the reader for a different edition.
fn preparation_targets<'a>(
    events: &'a [Event],
    req: &Preparation,
    live: bool,
) -> Result<Vec<&'a Event>> {
    let Some(ids) = &req.ids else {
        if req.versions.is_some() {
            return Err(Error("invalid"));
        }
        let now = chrono::Utc::now();
        let mut stories = std::collections::BTreeSet::new();
        return Ok(events
            .iter()
            .filter(|e| !live || (e.recent_comparison(now) && answers::can_use(e)))
            .filter(|e| e.episode.as_ref().is_none_or(|p| stories.insert(&p.key)))
            .take(3)
            .collect());
    };
    if ids.len() > 5
        || ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len()
        || req
            .versions
            .as_ref()
            .is_some_and(|versions| versions.len() != ids.len())
    {
        return Err(Error("invalid"));
    }
    ids.iter()
        .map(|id| {
            let event = events.iter().find(|e| e.id == *id).ok_or(Error("stale"))?;
            if req
                .versions
                .as_ref()
                .is_some_and(|versions| versions.get(id) != Some(&event.version))
            {
                return Err(Error("stale"));
            }
            Ok(event)
        })
        .collect()
}

#[test]
fn preparation_checks_every_selection_before_spending() {
    let events = ingest::events("it");
    let mut req: Preparation =
        serde_json::from_value(json!({"lang":"it","ids":[events[2].id,events[0].id]})).unwrap();
    let select = |req: &Preparation| preparation_targets(&events, req, false);
    let mut versions = std::collections::BTreeMap::new();
    for e in select(&req).unwrap() {
        versions.insert(e.id.clone(), e.version);
    }
    req.versions = Some(versions);
    assert_eq!(select(&req).unwrap()[0].id, events[2].id);
    req.versions
        .as_mut()
        .unwrap()
        .insert(events[0].id.clone(), events[0].version.wrapping_add(1));
    assert!(matches!(select(&req), Err(Error("stale"))));
    req.versions = None;
    req.ids = Some(vec![events[0].id.clone(), "gone".into()]);
    assert!(matches!(select(&req), Err(Error("stale"))));
    req.ids = Some(vec![events[0].id.clone(); 2]);
    assert!(matches!(select(&req), Err(Error("invalid"))));
    req.ids = Some(events.iter().take(6).map(|e| e.id.clone()).collect());
    assert!(matches!(select(&req), Err(Error("invalid"))));
    req.ids = None;
    assert_eq!(select(&req).unwrap().len(), 3);
}

async fn prepare(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Json(req): Json<Preparation>,
) -> Result<Json<EditionResponse>> {
    detached(prepare_stories(app, owner, req)).await
}

async fn prepare_stories(
    app: App,
    owner: String,
    req: Preparation,
) -> Result<Json<EditionResponse>> {
    let events = app.db.for_reader(&owner, &req.lang).await?;
    let selected = preparation_targets(&events, &req, app.db.live)?;
    let mut reasons = vec![None; selected.len()];
    let mut waiting = selected.iter().enumerate();
    let answered = AtomicBool::default();
    let mut running = FuturesUnordered::new();
    // Once set, the remaining stories cannot succeed either.
    let mut stopped = None;
    let mut failure = None;
    let mut finished = false;
    loop {
        // Stories run alone until the model answers one. A connection that is
        // down then costs a single call. A stored answer proves nothing.
        while running.len()
            < if answered.load(Ordering::Relaxed) {
                2
            } else {
                1
            }
            && stopped.is_none()
            && failure.is_none()
            && let Some((index, event)) = waiting.next()
        {
            let (app, owner, req, answered) = (&app, &owner, &req, &answered);
            running.push(async move {
                let generated = async {
                    app.check_revision(owner, &req.lang, event, None).await?;
                    app.generate(
                        owner,
                        event,
                        &req.lang,
                        req.token.as_deref(),
                        Mode::Prepare,
                        answered,
                    )
                    .await
                };
                (index, generated.await)
            });
        }
        let Some((index, generated)) = running.next().await else {
            break;
        };
        reasons[index] = Some(match generated {
            Ok(claims) if !claims.is_empty() => {
                finished = true;
                continue;
            }
            Ok(_) | Err(Error("unsupported_response")) => "unsupported",
            Err(Error(reason @ ("busy" | "previous_attempt" | "invalid_evidence" | "stale"))) => {
                reason
            }
            Err(Error("exhausted")) => *stopped.insert("exhausted"),
            // Keep what the reader already paid for.
            Err(Error("token" | "model" | "model_rate_limited")) if finished => {
                *stopped.insert("model")
            }
            // Another story can still be running. Never drop a paid call.
            Err(e) => {
                failure = Some(e);
                continue;
            }
        });
    }
    if let Some(e) = failure {
        return Err(e);
    }
    for (index, _) in waiting {
        reasons[index] = stopped;
    }
    let skipped = selected
        .iter()
        .zip(reasons)
        .filter_map(|(event, reason)| Some(json!({"id":event.id,"reason":reason?})))
        .collect();
    let mut result = app.edition(&owner, &req.lang).await?;
    result.skipped = skipped;
    Ok(Json(result))
}
#[derive(Deserialize)]
struct Schedule {
    lang: String,
    hour: Option<i32>,
}

async fn schedule(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Json(req): Json<Schedule>,
) -> Result<Json<Value>> {
    if req.hour.is_some() && !app.db.scheduling {
        return Err(Error("invalid"));
    }
    let id = owner;
    app.db.schedule(&id, &req.lang, req.hour).await?;
    let committed = req.hour.map(|hour| json!({"lang":req.lang,"hour":hour}));
    Ok(Json(json!({"schedule":committed})))
}

// Infer has already recorded the attempt. Never retry or expose rejected text.
// Deliver still verifies the revision before returning any search results.
fn reading_result(article: bool, result: Result<Vec<Claim>>) -> Result<(Vec<Claim>, bool)> {
    match result {
        Err(Error("unsupported_response")) if article => Ok((vec![], true)),
        other => other.map(|claims| (claims, false)),
    }
}

#[test]
fn only_unverified_article_output_falls_back_to_sources() {
    let rejected = || Err(Error("unsupported_response"));
    let (claims, fallback) = reading_result(true, rejected()).unwrap();
    assert!(fallback && claims.is_empty());
    assert!(!reading_result(true, Ok(vec![])).unwrap().1);
    assert!(reading_result(false, rejected()).is_err());
    for code in [
        "invalid_evidence",
        "session",
        "stale",
        "model",
        "token",
        "exhausted",
        "busy",
        "database",
    ] {
        assert!(matches!(reading_result(true,Err(Error(code))),Err(Error(e)) if e==code));
    }
}

async fn ask(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Path(id): Path<String>,
    Json(input): Json<Question>,
) -> Result<Json<InferenceResponse>> {
    detached(reading(app, owner, id, input, Mode::Manual)).await
}

async fn prepare_article(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Path(id): Path<String>,
    Json(input): Json<Question>,
) -> Result<Json<InferenceResponse>> {
    if id.starts_with("research-")
        || input.progress.is_some()
        || !input.reading.standard_web_article()
    {
        return Err(Error("invalid"));
    }
    detached(reading(app, owner, id, input, Mode::Prepare)).await
}

async fn reading(
    app: App,
    owner: String,
    id: String,
    input: Question,
    mode: Mode<'_>,
) -> Result<Json<InferenceResponse>> {
    let req = input.selection;
    let question = normalized_question(&input.question)?;
    let identity = input.reading.identity(question)?;
    let events = if id.starts_with("research-") {
        vec![research::resolve(&owner, &req.lang, &id).ok_or(Error("stale"))?]
    } else {
        app.db.for_reader(&owner, &req.lang).await?
    };
    let event = events.iter().find(|e| e.id == id).ok_or(Error("missing"))?;
    if req.version != event.version {
        return Err(Error("stale"));
    }
    let related = episodes::context(event, &events);
    let token = app.payer(req.token.as_deref())?.token();
    let c = app.connection.as_ref().ok_or(Error("token"))?;
    let selected = input.reading.selection(event)?;
    let mut context = if selected.is_some() {
        vec![]
    } else {
        related.clone()
    };
    let event = selected.as_ref().unwrap_or(event);
    answers::preflight(event, &context)?;
    if matches!(mode, Mode::Prepare) && !answers::can_use(event) {
        return Err(Error("invalid_evidence"));
    }
    if app.db.live
        && app.managed.is_some()
        && input.reading.web
        && input.reading.is_article()
        && selected.is_none()
        && let Some(topic) = native::topic(event)
    {
        let (topic, key) = if event.episode.is_some() {
            let topic = native::with_developments(topic, &related);
            (
                topic,
                answers::question_key("native-event-v2", &req.lang, &identity, &related)?,
            )
        } else {
            (
                topic,
                answers::question_key("native-v3", &req.lang, &identity, &[])?,
            )
        };
        let result = app
            .infer(&owner, event, &key, mode, token.is_some(), async {
                let mut claims = native::read(
                    &c.0,
                    token.unwrap_or_default(),
                    &req.lang,
                    &topic,
                    &input.reading,
                    |claims| {
                        input.progress.map(|id| {
                            native::Progress::start(&owner, id, &req.lang, event, &related, claims)
                        })
                    },
                )
                .await?;
                let links = claims
                    .first()
                    .map(|lead| lead.web_sources.clone())
                    .unwrap_or_default();
                verification::attach(&mut claims, event, &links, &req.lang, true).await;
                Ok(claims)
            })
            .await;
        let (mut claims, fallback) = reading_result(true, result)?;
        let single = !fallback && !native::plural(&claims);
        let mixed = !fallback && !single && !native::every_claim_plural(&claims);
        let links = claims
            .first_mut()
            .map(|c| std::mem::take(&mut c.web_sources))
            .unwrap_or_default();
        let mut response = app
            .deliver(&owner, &req.lang, event, Some(&related), claims)
            .await?;
        response.0.reading_fallback = fallback;
        response.0.background = links;
        if mixed {
            response.0.coverage = Some("limited");
        }
        if single {
            response.0.coverage = Some("single");
        }
        if fallback {
            response.0.source_reading =
                translation::source_reading(event.sources.iter(), &req.lang).await;
            response.0.coverage = Some("limited");
        }
        if matches!(mode, Mode::Manual)
            && let Err(error) =
                library::remember(&app.db, &owner, &req.lang, event, &mut response.0).await
        {
            eprintln!("article storage failed: {error:?}");
        }
        return Ok(response);
    }
    if matches!(mode, Mode::Prepare) || input.reading.quick {
        return Err(Error("invalid"));
    }
    // A research article already has its web results. A second search on the
    // first hit changes the subject and defeats an explicit source selection.
    let use_results = input.reading.is_article() && id.starts_with("research-");
    let background = if input.reading.web && app.db.live && !use_results {
        research::search(event, if selected.is_some() { &[] } else { &events }).await
    } else {
        Vec::new()
    };
    if !background.is_empty() {
        context.insert(
            0,
            Event {
                id: "web-background".into(),
                sources: background.clone(),
                ..Default::default()
            },
        );
    }
    answers::preflight(event, &context)?;
    // A weak result is a free source preview, never a ledger reservation.
    if input.reading.is_article() && answers::insufficient(event, &context) {
        let mut response = app
            .deliver(&owner, &req.lang, event, Some(&related), vec![])
            .await?;
        response.0.insufficient = true;
        response.0.coverage = Some("limited");
        response.0.source_reading =
            translation::source_reading(event.sources.iter().chain(&background), &req.lang).await;
        response.0.background = background;
        return Ok(response);
    }
    // Cache identity includes the exact retrieved evidence, never just the search terms.
    let key = answers::question_key(input.reading.task(), &req.lang, &identity, &context)?;
    let claims = app
        .infer(&owner, event, &key, Mode::Manual, token.is_some(), async {
            let mut rows = answers::ask(
                event,
                &context,
                &req.lang,
                question,
                &input.reading,
                (&c.0, &c.1, token.unwrap_or_default()),
            )
            .await?;
            if input.reading.is_article() {
                verification::attach(&mut rows, event, &background, &req.lang, input.reading.web)
                    .await;
            }
            Ok(rows)
        })
        .await;
    let (mut claims, fallback) = reading_result(input.reading.is_article(), claims)?;
    if input.reading.is_article() && !claims.is_empty() {
        translation::citations(&mut claims, event, &context, &req.lang).await;
    }
    let source_reading = if input.reading.is_article() && claims.is_empty() {
        translation::source_reading(event.sources.iter().chain(&background), &req.lang).await
    } else {
        vec![]
    };
    let mut response = app
        .deliver(&owner, &req.lang, event, Some(&related), claims)
        .await?;
    if input.reading.is_article() {
        let (sections, coverage) = answers::assemble(&mut response.0.claims, event, &context);
        response.0.sections = sections;
        response.0.coverage = Some(coverage);
    }
    // Include the exact public reports behind sibling citations, even when
    // a translation is missing from this device's edition.
    let mut background = background;
    if event.episode.is_some() && selected.is_none() {
        let cited = response
            .0
            .claims
            .iter()
            .chain(response.0.sections.iter().flat_map(|s| &s.claims))
            .flat_map(|c| &c.sources)
            .collect::<std::collections::BTreeSet<_>>();
        for s in related.iter().flat_map(|e| &e.sources) {
            if cited.contains(&s.id)
                && research::searchable(s)
                && !background.iter().any(|b| b.id == s.id)
            {
                background.push(s.clone());
            }
        }
    }
    response.0.source_reading = source_reading;
    response.0.reading_fallback = fallback;
    response.0.background = background;
    if input.reading.is_article()
        && selected.is_none()
        && matches!(mode, Mode::Manual)
        && let Err(error) =
            library::remember(&app.db, &owner, &req.lang, event, &mut response.0).await
    {
        eprintln!("article storage failed: {error:?}");
    }
    Ok(response)
}

async fn budget(
    State(app): State<App>,
    Extension(Reader(owner)): Extension<Reader>,
    Json(limits): Json<Limits>,
) -> Result<Json<store::Budget>> {
    Ok(Json(app.db.budget(&owner, Some(limits)).await?))
}

fn database(adapter: String) -> std::result::Result<Database, &'static str> {
    let mut db = Database::new(
        env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://riscontro:local-demo@127.0.0.1:53917/riscontro".into()),
        adapter,
    );
    db.live = match env::var("RISCONTRO_MODE").as_deref().unwrap_or("demo") {
        "live" => true,
        "demo" => false,
        _ => return Err("Expected RISCONTRO_MODE live or demo"),
    };
    Ok(db)
}

/// The public files of the web app. Names under /assets/ contain a digest of
/// their content. Browsers keep those and ask about every other file, so that
/// a new release is picked up at once. The service worker refuses to store
/// files marked no-cache, no-store or private.
fn web_app(dir: &str) -> Router {
    async fn cache(req: axum::extract::Request, next: axum::middleware::Next) -> impl IntoResponse {
        let hashed = req.uri().path().starts_with("/assets/");
        let mut res = next.run(req).await;
        if res.status().is_success() || res.status() == StatusCode::NOT_MODIFIED {
            let value = if hashed {
                "public, max-age=31536000, immutable"
            } else {
                "public, max-age=0, must-revalidate"
            };
            res.headers_mut().insert(
                axum::http::header::CACHE_CONTROL,
                axum::http::HeaderValue::from_static(value),
            );
        }
        res
    }
    Router::new()
        .fallback_service(Compression::new(ServeDir::new(dir)))
        .layer(axum::middleware::from_fn(cache))
}

#[tokio::test]
async fn browsers_keep_only_files_named_after_their_content() {
    let dir = env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    for name in ["index.html", "sw.js", "assets/index-abc.js"] {
        std::fs::write(dir.join(name), "content").unwrap();
    }
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let app = web_app(dir.to_str().unwrap());
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let get = |path: &str| {
        reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("{base}{path}"))
    };
    let policy = |res: &reqwest::Response| {
        let value = res.headers().get("cache-control")?;
        Some(value.to_str().unwrap().to_owned())
    };
    let checked = "public, max-age=0, must-revalidate";
    for (path, expected) in [
        ("/", Some(checked)),
        ("/sw.js", Some(checked)),
        (
            "/assets/index-abc.js",
            Some("public, max-age=31536000, immutable"),
        ),
        ("/assets/index-gone.js", None),
    ] {
        let res = get(path).send().await.unwrap();
        assert_eq!(policy(&res).as_deref(), expected, "{path}");
    }
    let page = get("/").send().await.unwrap();
    let again = get("/")
        .header("if-modified-since", &page.headers()["last-modified"])
        .send()
        .await
        .unwrap();
    assert_eq!(again.status(), 304);
    assert_eq!(policy(&again).as_deref(), Some(checked));
    server.abort();
    std::fs::remove_dir_all(dir).unwrap();
}

type ManagedToken = std::result::Result<Option<Arc<String>>, &'static str>;

// Read the file once. A later rotation or remount must not look like a missing
// token to the headline index, which would discard its stored vectors.
fn managed_token() -> ManagedToken {
    static TOKEN: std::sync::LazyLock<ManagedToken> = std::sync::LazyLock::new(read_token);
    TOKEN.clone()
}

fn read_token() -> ManagedToken {
    let direct = env::var("SVINCOLO_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let Some(path) = env::var_os("SVINCOLO_TOKEN_FILE") else {
        return Ok(direct.map(Arc::new));
    };
    if direct.is_some() {
        return Err("Choose SVINCOLO_TOKEN_FILE or SVINCOLO_TOKEN");
    }
    let raw = std::fs::read_to_string(path).map_err(|_| "Cannot read SVINCOLO_TOKEN_FILE")?;
    let token = raw.trim();
    if token.is_empty() || token.chars().any(char::is_control) {
        return Err("Invalid SVINCOLO_TOKEN_FILE contents");
    }
    Ok(Some(Arc::new(token.to_owned())))
}

fn build_info() -> serde_json::Value {
    use sha2::{Digest, Sha256};
    serde_json::json!({
        "revision": option_env!("RISCONTRO_REVISION").unwrap_or("development"),
        "catalogue_sha256": Sha256::digest(include_bytes!("../sources.json")).iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "schema": 2,
        "package": env!("CARGO_PKG_VERSION")
    })
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    if env::args().nth(1).as_deref() == Some("editorial-replay") {
        return editorial::replay(&env::args().skip(2).collect::<Vec<_>>());
    }
    if env::args().nth(1).as_deref() == Some("--version") {
        println!("{}", build_info());
        return Ok(());
    }
    if env::args().nth(1).as_deref() == Some("feed-review") {
        let path = env::args()
            .nth(2)
            .ok_or("Usage: riscontro feed-review PATH")?;
        live::review::run(&path).await?;
        return Ok(());
    }
    if let Some(command) = env::args().nth(1) {
        if command == "preview-defaults" {
            println!("{}", json!({"defaultCountries":briefing::defaults()}));
            return Ok(());
        }
        let db = database(String::new())?;
        if matches!(command.as_str(), "migrate" | "migrate-check") {
            if env::args().nth(2).is_some() {
                return Err("Unexpected command argument".into());
            }
            db.migrate(command == "migrate").await?;
            println!("Schema revision 3 is compatible");
            return Ok(());
        }
        if env::args().nth(3).is_some() {
            return Err("Unexpected command argument".into());
        }
        return accounts::run(&db, &command, env::args().nth(2)).await;
    }
    let connection = match (env::var("SVINCOLO_BASE"), env::var("SVINCOLO_ROUTE")) {
        (Ok(base), Ok(route)) if !base.is_empty() && !route.is_empty() => {
            Some(Arc::new((base, route)))
        }
        (Err(_), Err(_)) => None,
        _ => return Err("Set both SVINCOLO_BASE and SVINCOLO_ROUTE or neither".into()),
    };

    let bind: std::net::SocketAddr = env::var("BIND")
        .unwrap_or_else(|_| "127.0.0.1:3917".into())
        .parse()?;

    let managed = managed_token()?;
    if env::var_os("SVINCOLO_TOKEN_FILE").is_some() {
        eprintln!("Managed credential loaded from file. Restart after rotation");
    }
    let schedule_enabled = access::flag("SCHEDULE_ENABLED", true)?;
    let _ = briefing::defaults();
    let auto_migrate = access::flag("RISCONTRO_AUTO_MIGRATE", true)?;
    if managed.is_some() && connection.is_none() {
        return Err("Managed inference requires a route".into());
    }
    let mut db = database(format!("v2:{connection:?}"))?;
    if db.live {
        catalogue::configured()
            .as_ref()
            .map_err(|reason| format!("Invalid RISCONTRO_FEEDS_FILE: {reason}"))?;
    }
    db.scheduling = schedule_enabled && managed.is_some();
    db.spending = spending::Ceilings::configured(managed.is_some())?;
    if let Some(raw) = env::var_os("AI_READER_DAY_MAX_CALLS") {
        db.reader_ceiling = raw
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|n| (0..=1000).contains(n))
            .ok_or("AI_READER_DAY_MAX_CALLS must be 0 to 1000")?;
    }
    if managed.is_some() {
        eprintln!(
            "Managed inference: {}",
            spending::Ceilings::status(db.spending)
        );
    }
    let listener = tokio::net::TcpListener::bind(bind).await?;
    let bind = listener.local_addr()?;
    eprintln!(
        "Starting Riscontro with schema {}",
        if db.live {
            "riscontro_live"
        } else {
            "riscontro_demo"
        }
    );
    db.load(auto_migrate).await?;
    let access = access::Access::configure(db.clone(), bind, managed.is_some()).await?;
    let mut workers = tokio::task::JoinSet::new();
    workers.spawn(access::maintain(db.clone()));
    let maintenance = db.clone();
    workers.spawn(async move {
        loop {
            if maintenance.prune().await.is_err() {
                eprintln!("Retention pass failed, retrying in 1 hour");
            }
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });
    let app = App {
        db,
        connection,
        managed,
    };
    if app.db.live && translation::enabled() {
        workers.spawn(translation::warm(app.db.clone()));
    }
    if app.db.live {
        editor::spawn(&mut workers, &app, editor::config());
        let feeds = app.db.clone();
        workers.spawn(async move {
            let mut vectors = std::collections::HashMap::new();
            loop {
                let started=tokio::time::Instant::now();
                let delay = match tokio::time::timeout(Duration::from_secs(900), feeds.refresh(&mut vectors)).await {
                    Ok(Ok(())) => 1800,
                    outcome => {
                        let stage = match outcome {
                            Err(_) => "timeout",
                            Ok(Err(Error("feeds"))) => "fetch",
                            Ok(Err(Error("build"))) => "build",
                            _ => "persistence",
                        };
                        eprintln!("Feed refresh failed at {stage}, retaining last edition and retrying in 300s");
                        300
                    }
                };
                let elapsed=started.elapsed();
                let next=if delay==1800 { Duration::from_secs(1800 + u64::from(uuid::Uuid::new_v4().as_bytes()[0]%61)).saturating_sub(elapsed) }else{ Duration::from_secs(delay) };
                eprintln!("Refresh took {}ms, next attempt in {}s",elapsed.as_millis(),next.as_secs());
                tokio::time::sleep(next).await;
            }
        });
    }
    let mut scheduled = tokio::task::JoinSet::new();
    let (closing, stop_jobs) = tokio::sync::watch::channel(false);
    let draining = app.db.draining.clone();
    if app.db.scheduling {
        scheduled.spawn(scheduler::run(app.clone(), stop_jobs));
    }
    let health = app.db.clone();
    let (ready_tx, ready) = tokio::sync::watch::channel(None);
    workers.spawn(async move {
        // Open a new connection every minute. A server that has none left for
        // its readers must not count as ready.
        let mut probe = None;
        for round in 0u64.. {
            if round.is_multiple_of(12) {
                probe = None;
            }
            let state =
                tokio::time::timeout(std::time::Duration::from_secs(5), health.ready(&mut probe))
                    .await;
            let ok_at = matches!(state, Ok(Ok(true))).then(std::time::Instant::now);
            if ready_tx.send(ok_at).is_err() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    });
    let api = Router::new()
        .route("/me/sources", put(catalogue::update))
        .route("/me/schedule", put(schedule))
        .route("/research", post(research::lookup))
        .route("/events/{id}/ask", post(ask))
        .route("/events/{id}/saved", get(library::saved))
        .route("/events/{id}/changes", post(library::changes))
        .route("/reading-progress/{id}", get(native::progress))
        .route("/reading-preview/{id}", get(native::preview))
        .route("/events/{id}/prepare-article", post(prepare_article))
        .route("/ask", post(survey::ask))
        // Session responses stay uncompressed. An edition is several megabytes
        // of repetitive text, so the fastest level already saves most of it.
        .route(
            "/edition",
            get(edition).layer(CompressionLayer::new().quality(CompressionLevel::Fastest)),
        )
        .route("/leads", get(more_leads))
        .route("/prepare", post(prepare))
        .route("/me/budget", put(budget))
        .route("/events/{id}/syntheses", post(synthesize))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(app);
    let router = access
        .routes(api)
        .fallback_service(web_app("web/dist"))
        .layer(axum::middleware::from_fn_with_state(
            access.secure(),
            access::security_headers,
        ))
        .route(
            "/revision",
            get(|| async { option_env!("RISCONTRO_REVISION").unwrap_or("development") }),
        )
        .route("/version", get(|| async { axum::Json(build_info()) }))
        .route("/healthz", get(|| async { "ok" }))
        .route(
            "/readyz",
            get(move || async move {
                if ready.has_changed().is_ok()
                    && ready
                        .borrow()
                        .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(15))
                {
                    StatusCode::OK
                } else {
                    StatusCode::SERVICE_UNAVAILABLE
                }
            }),
        );
    println!("Riscontro listening on {bind}");
    let (stop, drain) = tokio::sync::oneshot::channel::<()>();
    let serving = axum::serve(listener, router).with_graceful_shutdown(async {
        let _ = drain.await;
    });
    let server = std::future::IntoFuture::into_future(serving);
    tokio::pin!(server);
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let shutdown = async {
        #[cfg(unix)]
        tokio::select! {
            _ = term.recv() => (),
            _ = tokio::signal::ctrl_c() => (),
        }
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    };
    let failed = tokio::select! {
        result = &mut server => return Ok(result?),
        _ = shutdown => false,
        _ = workers.join_next() => true,
        _ = scheduled.join_next(), if !scheduled.is_empty() => true,
    };
    // Closing the readiness sender withdraws readiness. Stop scheduled
    // admission before draining outstanding requests and their transactions.
    draining.store(true, Ordering::Release);
    let _ = closing.send(true);
    workers.abort_all();
    let _ = stop.send(());
    let (http, job) = tokio::time::timeout(store::DRAIN, async {
        tokio::join!(&mut server, scheduled.join_next())
    })
    .await
    .map_err(|_| "Request or scheduled work drain timed out")?;
    http?;
    if let Some(result) = job {
        result?;
    }
    if failed {
        return Err("Essential worker stopped unexpectedly".into());
    }
    Ok(())
}

#[cfg(test)]
mod paid_requests {
    use super::*;
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    // Accept every prepared claim, as a correct model answer does.
    fn approval(body: &Value) -> String {
        let input: Value =
            serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        let count = input["candidates"].as_array().unwrap().len();
        json!({"indices":(0..count).collect::<Vec<_>>()}).to_string()
    }

    // Serve one scripted reply per call: "ok" after a delay, "bad" or "down".
    async fn fixture(script: &'static [&'static str], delay: Duration) -> (App, String, Calls) {
        let calls = Calls::default();
        let seen = calls.clone();
        let router = Router::new().route(
            "/v1/chat/completions",
            post(move |Json(body): Json<Value>| async move {
                let n = seen.0.fetch_add(1, Ordering::SeqCst);
                let content = match script[n] {
                    "ok" => {
                        let open = seen.2.fetch_add(1, Ordering::SeqCst) + 1;
                        seen.3.fetch_max(open, Ordering::SeqCst);
                        tokio::time::sleep(delay).await;
                        seen.2.fetch_sub(1, Ordering::SeqCst);
                        approval(&body)
                    }
                    "bad" => "{}".into(),
                    _ => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                };
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":content}}]}))
                    .into_response()
            }),
        );
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", socket.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
        *calls.1.lock().unwrap() = Some(server.abort_handle());
        let db = Database::new(env::var("DATABASE_URL").unwrap(), base.clone());
        let owner = uuid::Uuid::new_v4().to_string();
        db.hydrate(&db.connect().await.unwrap(), &owner, &mut [], "it")
            .await
            .unwrap();
        let limits = Limits {
            limit: 100,
            automatic: 100,
        };
        db.budget(&owner, Some(limits)).await.unwrap();
        let app = App {
            db,
            managed: Some(Arc::new("fixture".into())),
            connection: Some(Arc::new((base, "fixture".into()))),
        };
        (app, owner, calls)
    }

    #[derive(Clone, Default)]
    struct Calls(
        Arc<AtomicUsize>,
        Arc<Mutex<Option<tokio::task::AbortHandle>>>,
        // Open now, and the most at once.
        Arc<AtomicUsize>,
        Arc<AtomicUsize>,
    );

    impl Calls {
        async fn close(&self, app: &App, owner: &str) {
            self.1.lock().unwrap().take().unwrap().abort();
            let client = app.db.connect().await.unwrap();
            client
                .execute("DELETE FROM readers WHERE id=$1", &[&owner])
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    #[ignore = "requires local Riscontro database with initialized schema"]
    async fn ledger_disconnected_reader_finds_the_paid_result() {
        let (app, owner, calls) = fixture(&["ok", "bad"], Duration::from_secs(1)).await;
        let events = app.db.for_reader(&owner, "it").await.unwrap();
        let send = |event: &Event| {
            synthesize(
                State(app.clone()),
                Extension(Reader(owner.clone())),
                Path(event.id.clone()),
                Json(Synthesis {
                    lang: "it".into(),
                    token: None,
                    version: event.version,
                }),
            )
        };
        let dropped = tokio::time::timeout(Duration::from_millis(300), send(&events[0])).await;
        assert!(dropped.is_err());
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let reply = send(&events[0]).await.unwrap().0;
        assert!(!reply.claims.is_empty());
        assert_eq!(reply.budget.spent, 1);
        assert_eq!(calls.0.load(Ordering::SeqCst), 1);
        // A model failure is not the fault of the request.
        let refused = send(&events[1]).await.map(|_| ()).unwrap_err();
        assert_eq!(refused.0, "unsupported_response");
        assert_eq!(refused.into_response().status(), StatusCode::BAD_GATEWAY);
        assert_eq!(
            Error("invalid").into_response().status(),
            StatusCode::BAD_REQUEST
        );
        calls.close(&app, &owner).await;
    }

    #[tokio::test]
    #[ignore = "requires local Riscontro database with initialized schema"]
    async fn ledger_partial_preparation_keeps_finished_stories() {
        let delay = Duration::from_millis(100);
        for (script, stories, limit, ready, reasons, together) in [
            (&["ok", "bad", "ok"][..], 3, 9, 2, &["unsupported"][..], 1),
            // The third story was already under way when the second failed.
            (&["ok", "down", "ok"], 5, 9, 2, &["model"; 3], 1),
            (&["bad", "ok", "ok"], 3, 9, 2, &["unsupported"], 1),
            (&["ok"; 5], 5, 9, 5, &[], 2),
            // The daily limit holds although two stories ask at once.
            (&["ok"; 4], 5, 4, 4, &["exhausted"], 2),
        ] {
            let (app, owner, calls) = fixture(script, delay).await;
            let limits = Limits {
                limit,
                automatic: 100,
            };
            app.db.budget(&owner, Some(limits)).await.unwrap();
            let events = app.db.for_reader(&owner, "it").await.unwrap();
            let ids: Vec<_> = events.iter().take(stories).map(|e| json!(e.id)).collect();
            let request = serde_json::from_value(json!({"lang":"it","ids":ids})).unwrap();
            let reply = prepare(
                State(app.clone()),
                Extension(Reader(owner.clone())),
                Json(request),
            )
            .await
            .unwrap()
            .0;
            let claims = reply.events.iter().filter(|e| !e.claims.is_empty());
            assert_eq!(claims.count(), ready);
            assert_eq!(calls.0.load(Ordering::SeqCst), script.len());
            assert_eq!(reply.budget.spent as usize, script.len());
            assert_eq!(calls.3.load(Ordering::SeqCst), together);
            let skipped: Vec<_> = reply.skipped.iter().map(|s| &s["reason"]).collect();
            assert_eq!(skipped, reasons);
            let places = reply
                .skipped
                .iter()
                .map(|s| ids.iter().position(|id| *id == s["id"]).unwrap());
            assert!(places.is_sorted());
            calls.close(&app, &owner).await;
        }
        // An answer from an earlier request does not show that the model is up.
        let (app, owner, calls) = fixture(&["ok", "down", "down"], Duration::ZERO).await;
        let events = app.db.for_reader(&owner, "it").await.unwrap();
        let ids: Vec<_> = events.iter().take(5).map(|e| json!(e.id)).collect();
        for (ids, spent, skipped) in [(&ids[..1], 1, 0), (&ids[..], 2, 4)] {
            let request = serde_json::from_value(json!({"lang":"it","ids":ids})).unwrap();
            let reply = prepare(
                State(app.clone()),
                Extension(Reader(owner.clone())),
                Json(request),
            )
            .await
            .unwrap()
            .0;
            assert_eq!(calls.0.load(Ordering::SeqCst), spent);
            assert_eq!(reply.skipped.len(), skipped);
            assert!(reply.skipped.iter().all(|s| s["reason"] == "model"));
        }
        calls.close(&app, &owner).await;
        let (app, owner, calls) = fixture(&["down"], Duration::ZERO).await;
        let request = serde_json::from_value(json!({"lang":"it"})).unwrap();
        let failed = prepare(
            State(app.clone()),
            Extension(Reader(owner.clone())),
            Json(request),
        )
        .await;
        assert!(matches!(failed, Err(Error("model"))));
        calls.close(&app, &owner).await;
    }
}
