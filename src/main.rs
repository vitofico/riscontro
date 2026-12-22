mod access;
mod answers;
mod embeddings;
mod ingest;
mod live;
mod model;
mod store;
mod types;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{env, sync::Arc};
use store::{Database, Limits};
use tower_http::services::ServeDir;
use types::{Claim, Event};
use uuid::Uuid;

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
            "database" => StatusCode::SERVICE_UNAVAILABLE,
            "model" => StatusCode::BAD_GATEWAY,
            "missing" => StatusCode::NOT_FOUND,
            "exhausted" => StatusCode::TOO_MANY_REQUESTS,
            "busy" | "stale" => StatusCode::CONFLICT,
            "token" | "session" => StatusCode::UNAUTHORIZED,
            _ => StatusCode::BAD_REQUEST,
        };
        (status, Json(json!({"error":self.0}))).into_response()
    }
}
impl From<tokio_postgres::Error> for Error {
    fn from(err: tokio_postgres::Error) -> Self {
        eprintln!("database: {err}");
        Self("database")
    }
}

fn reader(headers: &HeaderMap) -> Result<String> {
    headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.split(';')
                .find_map(|p| p.trim().strip_prefix("riscontro="))
        })
        .and_then(|s| Uuid::parse_str(s).ok())
        .map(|id| id.to_string())
        .ok_or(Error("session"))
}

#[derive(Deserialize)]
struct Request {
    lang: String,
    token: Option<String>,
    version: Option<i32>,
    ids: Option<Vec<String>>,
    question: Option<String>,
}
#[derive(Deserialize)]
struct Language {
    lang: String,
}

impl App {
    async fn edition(&self, owner: &str, lang: &str) -> Result<Value> {
        let mut events = self.db.events(lang).await?;
        let budget = self.db.hydrate(owner, &mut events, lang).await?;
        let social = self.db.social().await?;
        let pins: Vec<String> = env::var("DEFAULT_COUNTRIES")
            .unwrap_or_default()
            .split(',')
            .filter(|v| matches!(*v, "IT" | "ES" | "EU" | "WORLD"))
            .take(2)
            .map(str::to_string)
            .collect();
        let schedule = self.db.scheduled(owner).await?;
        Ok(
            json!({"defaultCountries":pins,"events":events,"budget":budget,"route":self.connection.as_ref().map(|c|&c.1),"live":self.db.live,"managed":self.managed.is_some(),"social":social,"schedule":schedule}),
        )
    }
    async fn generate(
        &self,
        owner: &str,
        event: &Event,
        req: &Request,
        auto: bool,
    ) -> Result<Vec<Claim>> {
        let token = self
            .managed
            .as_ref()
            .map(|v| v.as_str())
            .or_else(|| req.token.as_deref().filter(|s| !s.trim().is_empty()));
        if self.db.live && self.connection.is_none() {
            return Err(Error("token"));
        }
        let connection = self
            .connection
            .as_ref()
            .zip(token)
            .map(|(c, t)| (c.0.as_str(), c.1.as_str(), t));
        let authorized = self.connection.is_none() || connection.is_some();
        let attempt = match self
            .db
            .reserve(owner, event, &req.lang, auto, authorized)
            .await?
        {
            store::Reservation::Cached(claims) => return Ok(claims),
            store::Reservation::New(id) => id,
        };
        let result = model::compare(event, &req.lang, connection).await;
        self.db.finish(attempt, result.as_ref().ok()).await?;
        result.map_err(|e| {
            if e == "model_unauthorized" {
                Error("token")
            } else {
                Error("model")
            }
        })
    }
}

async fn edition(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<Language>,
) -> Result<Response> {
    let session = reader(&headers);
    let owner = session
        .as_ref()
        .cloned()
        .unwrap_or_else(|_| Uuid::new_v4().to_string());
    let mut response = Json(app.edition(&owner, &query.lang).await?).into_response();
    if session.is_err() {
        response.headers_mut().insert(
            header::SET_COOKIE,
            format!("riscontro={owner}; HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000")
                .parse()
                .unwrap(),
        );
    }
    Ok(response)
}
async fn synthesize(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<Request>,
) -> Result<Json<Value>> {
    let owner = reader(&headers)?;
    let event = app
        .db
        .events(&req.lang)
        .await?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or(Error("missing"))?;
    if req.version != Some(event.version) {
        return Err(Error("stale"));
    }
    let claims = app.generate(&owner, &event, &req, false).await?;
    Ok(Json(
        json!({"claims":claims,"budget":app.db.budget(&owner,None).await?}),
    ))
}
async fn prepare(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<Request>,
) -> Result<Json<Value>> {
    let owner = reader(&headers)?;
    let events = app.db.events(&req.lang).await?;
    let selected: Vec<_> = match &req.ids {
        Some(ids) => ids
            .iter()
            .take(5)
            .filter_map(|id| events.iter().find(|e| e.id == *id))
            .collect(),
        None => events.iter().take(3).collect(),
    };
    for event in selected {
        match app.generate(&owner, event, &req, true).await {
            Ok(_) | Err(Error("busy")) => (),
            Err(Error("exhausted")) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(Json(app.edition(&owner, &req.lang).await?))
}
#[derive(Deserialize)]
struct Schedule {
    lang: String,
    hour: Option<i32>,
}

async fn schedule(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<Schedule>,
) -> Result<Json<Value>> {
    if app.managed.is_none() {
        return Err(Error("invalid"));
    }
    let id = reader(&headers)?;
    app.db.schedule(&id, &req.lang, req.hour).await?;
    Ok(Json(json!({"schedule":app.db.scheduled(&id).await?})))
}

async fn ask(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<Request>,
) -> Result<Json<Value>> {
    let owner = reader(&headers)?;
    let question = req
        .question
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty() && q.chars().count() <= 1000)
        .ok_or(Error("invalid"))?;
    let events = app.db.events(&req.lang).await?;
    let event = events.iter().find(|e| e.id == id).ok_or(Error("missing"))?;
    if req.version != Some(event.version) {
        return Err(Error("stale"));
    }
    let related: Vec<_> = events
        .iter()
        .filter(|e| event.timeline.contains(&e.id))
        .take(8)
        .cloned()
        .collect();
    let token = app
        .managed
        .as_ref()
        .map(|t| t.as_str())
        .or(req.token.as_deref())
        .filter(|t| !t.trim().is_empty())
        .ok_or(Error("token"))?;
    let c = app.connection.as_ref().ok_or(Error("token"))?;
    // Only the hash of the question enters the ledger. Related versions also invalidate answers.
    let key = serde_json::to_string(&("ask", &req.lang, question, &related))
        .map_err(|_| Error("invalid"))?;
    let claims = match app.db.reserve(&owner, event, &key, false, true).await? {
        store::Reservation::Cached(claims) => claims,
        store::Reservation::New(attempt) => {
            let result =
                answers::ask(event, &related, &req.lang, question, (&c.0, &c.1, token)).await;
            app.db.finish(attempt, result.as_ref().ok()).await?;
            result.map_err(|e| {
                if e == "model_unauthorized" {
                    Error("token")
                } else {
                    Error("model")
                }
            })?
        }
    };
    Ok(Json(
        json!({"claims":claims,"budget":app.db.budget(&owner,None).await?}),
    ))
}

async fn budget(
    State(app): State<App>,
    headers: HeaderMap,
    Json(limits): Json<Limits>,
) -> Result<Json<store::Budget>> {
    Ok(Json(app.db.budget(&reader(&headers)?, Some(limits)).await?))
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let connection = match (env::var("SVINCOLO_BASE"), env::var("SVINCOLO_ROUTE")) {
        (Ok(base), Ok(route)) if !base.is_empty() && !route.is_empty() => {
            Some(Arc::new((base, route)))
        }
        (Err(_), Err(_)) => None,
        _ => return Err("Set both SVINCOLO_BASE and SVINCOLO_ROUTE or neither".into()),
    };
    let access = access::Access::from_password(env::var("OWNER_PASSWORD").ok());
    let bind: std::net::SocketAddr = env::var("BIND")
        .unwrap_or_else(|_| "127.0.0.1:3917".into())
        .parse()?;
    if !bind.ip().is_loopback() && access.0.is_none() {
        return Err("Non-loopback listeners require OWNER_PASSWORD".into());
    }
    let managed = env::var("SVINCOLO_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(Arc::new);
    if managed.is_some() && (connection.is_none() || access.0.is_none()) {
        return Err("Managed inference requires OWNER_PASSWORD and a route".into());
    }
    let mut db = Database::new(
        env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://riscontro:local-demo@127.0.0.1:53917/riscontro".into()),
        format!("v1:{connection:?}"),
    );
    db.live = match env::var("RISCONTRO_MODE").as_deref().unwrap_or("demo") {
        "live" => true,
        "demo" => false,
        _ => return Err("Expected RISCONTRO_MODE live or demo".into()),
    };
    db.load()
        .await
        .map_err(|_| "Unable to initialize catalogue. Is PostgreSQL running?")?;
    let app = App {
        db,
        connection,
        managed,
    };
    let listener = tokio::net::TcpListener::bind(bind).await?;
    if app.db.live {
        let feeds = app.db.clone();
        tokio::spawn(async move {
            let mut vectors = std::collections::HashMap::new();
            loop {
                let delay = if feeds.refresh(&mut vectors).await.is_ok() {
                    1800
                } else {
                    eprintln!("Unable to refresh feeds, retaining last edition");
                    300
                };
                tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
            }
        });
    }
    if app.managed.is_some() {
        let worker = app.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                if let Ok(due) = worker.db.due().await {
                    for (id, lang) in due {
                        let req = Request {
                            lang,
                            token: None,
                            version: None,
                            question: None,
                            ids: None,
                        };
                        if let Ok(events) = worker.db.events(&req.lang).await {
                            let mut completed = !events.is_empty();
                            for event in events.iter().take(3) {
                                if let Err(Error("model" | "token" | "database")) =
                                    worker.generate(&id, event, &req, true).await
                                {
                                    completed = false;
                                    break;
                                }
                            }
                            if completed {
                                let _ = worker.db.complete(&id).await;
                            }
                        }
                    }
                }
            }
        });
    }
    let health = app.db.clone();
    let (ready_tx, ready) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        loop {
            let state =
                tokio::time::timeout(std::time::Duration::from_secs(5), health.ready()).await;
            if ready_tx.send(matches!(state, Ok(Ok(true)))).is_err() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    });
    let api = Router::new()
        .route("/me/schedule", put(schedule))
        .route("/events/{id}/ask", post(ask))
        .route("/edition", get(edition))
        .route("/prepare", post(prepare))
        .route("/me/budget", put(budget))
        .route("/events/{id}/syntheses", post(synthesize))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(axum::middleware::map_response(
            |mut r: Response| async move {
                r.headers_mut()
                    .insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
                r
            },
        ))
        .with_state(app);
    let router = Router::new()
        .nest("/api/v1", api)
        .fallback_service(ServeDir::new("web/dist"))
        .layer(axum::middleware::from_fn_with_state(
            access,
            access::protect,
        ))
        .route("/healthz", get(|| async { "ok" }))
        .route(
            "/readyz",
            get(move || async move {
                if *ready.borrow() {
                    StatusCode::OK
                } else {
                    StatusCode::SERVICE_UNAVAILABLE
                }
            }),
        );
    println!("Riscontro listening on {bind}");
    axum::serve(listener, router).await?;
    Ok(())
}
