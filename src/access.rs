//! Browser boundary. Public assets and sign-in endpoints do not depend on a
//! session. All private routes resolve the account from an opaque cookie.
use crate::{Error, Result, oidc::Provider, password, store::Database};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Extension, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, net::SocketAddr, sync::Arc};
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

mod federated;
mod mobile;
mod profile;

// The previous single-owner middleware used this reader for all owner data.
const OWNER: &str = "00000000-0000-4000-8000-000000000001";
const SESSION: &str = "riscontro-session";
const BINDING: &str = "riscontro-login";

#[derive(Clone)]
pub struct Access(Arc<Config>);
struct Config {
    db: Database,
    origin: String,
    secure: bool,
    local: bool,
    signup: bool,
    oidc: Option<Provider>,
    dummy_hash: String,
}

#[derive(Clone)]
pub struct Reader(pub String);
#[derive(Clone)]
struct User {
    id: String,
    session: String,
    name: String,
    username: Option<String>,
    linked: bool,
}

pub(crate) fn flag(name: &str, default: bool) -> std::result::Result<bool, String> {
    match env::var(name).as_deref() {
        Ok("true") => Ok(true),
        Ok("false") => Ok(false),
        Err(env::VarError::NotPresent) => Ok(default),
        _ => Err(format!("{name} must be true or false")),
    }
}

fn origin(raw: &str) -> std::result::Result<String, String> {
    let url = reqwest::Url::parse(raw).map_err(|_| "Invalid PUBLIC_ORIGIN")?;
    let exact = url.origin().ascii_serialization();
    let local = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    if !(url.scheme() == "https" || (local && url.scheme() == "http"))
        || (raw != exact && raw != format!("{exact}/"))
    {
        return Err("PUBLIC_ORIGIN must be an HTTPS origin or loopback HTTP".into());
    }
    Ok(exact)
}

impl Access {
    pub async fn configure(
        db: Database,
        bind: SocketAddr,
        managed: bool,
    ) -> std::result::Result<Self, String> {
        let public =
            origin(&env::var("PUBLIC_ORIGIN").unwrap_or_else(|_| format!("http://{bind}")))?;
        let oidc = Provider::configured(&public)?;
        let bootstrap = env::var("OWNER_PASSWORD").ok();
        let signup = flag("LOCAL_SIGNUP", false)?;
        let local = flag("LOCAL_AUTH", bootstrap.is_some())?;
        let enabled = local || oidc.is_some();
        if !enabled && (!bind.ip().is_loopback() || managed) {
            return Err("Configure local or OIDC login for remote or managed instances".into());
        }
        if signup && (!local || managed) {
            return Err(
                "Public signup needs local authentication without an operator model token".into(),
            );
        }
        if bootstrap.is_some() && !local {
            return Err("Remove OWNER_PASSWORD when disabling local login".into());
        }
        let mut client = db
            .connect()
            .await
            .map_err(|_| "Cannot reach account store")?;
        if let Some(password) = bootstrap {
            bootstrap_owner(&mut client, password.trim())
                .await
                .map_err(|_| "Owner setup failed. Use at least 24 random characters.")?;
        }
        let row=client.query_one("SELECT EXISTS(SELECT 1 FROM accounts), EXISTS(SELECT 1 FROM accounts WHERE password_hash IS NOT NULL AND NOT disabled)",&[]).await.map_err(|_|"Cannot read account store")?;
        if !enabled && row.get::<_, bool>(0) {
            return Err("Accounts exist. Configure authentication before starting.".into());
        }
        if local && !row.get::<_, bool>(1) {
            return Err("Local authentication requires an initial OWNER_PASSWORD".into());
        }
        refresh_policy(&mut client, local, &public)
            .await
            .map_err(|_| "Cannot apply login policy")?;
        let dummy_hash = if local {
            password::hash(secret())
                .await
                .map_err(|_| "Password setup failed")?
        } else {
            String::new()
        };
        Ok(Self(Arc::new(Config {
            db,
            secure: public.starts_with("https://"),
            origin: public,
            local,
            signup,
            oidc,
            dummy_hash,
        })))
    }
    /// Whether readers reach this server over HTTPS.
    pub fn secure(&self) -> bool {
        self.0.secure
    }
    fn enabled(&self) -> bool {
        self.0.local || self.0.oidc.is_some()
    }
    fn issuer(&self) -> &str {
        self.0
            .oidc
            .as_ref()
            .map(Provider::issuer)
            .unwrap_or_default()
    }
    fn key(&self, name: &str) -> String {
        if self.0.secure {
            format!("__Host-{name}")
        } else {
            name.to_string()
        }
    }
    fn set(&self, res: &mut Response, name: &str, value: &str, ttl: u32) {
        let secure = if self.0.secure { "; Secure" } else { "" };
        let cookie = format!(
            "{}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={ttl}{secure}",
            self.key(name)
        );
        res.headers_mut().append(
            header::SET_COOKIE,
            cookie.parse().expect("server-generated cookie"),
        );
    }
    fn view(&self, user: Option<&User>) -> Value {
        let user=user.map(|u|json!({"id":u.id,"session":u.session,"name":u.name,"username":u.username,"linked":u.linked,"hasPassword":u.username.is_some(),"owner":u.id==OWNER}));
        json!({"enabled":self.enabled(),"local":self.0.local,"signup":self.0.signup,"oidc":self.0.oidc.is_some(),"user":user})
    }
    async fn lookup(&self, headers: &HeaderMap) -> Result<Option<User>> {
        let Some(token) = cookie(headers, &self.key(SESSION)) else {
            return Ok(None);
        };
        let db = self.0.db.connect().await?;
        let row = db
            .query_opt(
                "SELECT a.reader,s.id,a.display_name,a.username,
            EXISTS(SELECT 1 FROM identities i WHERE i.reader=a.reader AND i.issuer=$2)
            FROM sessions s JOIN accounts a USING(reader)
            WHERE s.digest=$1 AND s.expires>now() AND NOT a.disabled
            AND ((s.method='local' AND $3) OR (s.method='oidc' AND s.issuer=$2 AND $2<>''))",
                &[&digest(token), &self.issuer(), &self.0.local],
            )
            .await?;
        Ok(row.map(|r| User {
            id: r.get(0),
            session: r.get(1),
            name: r.get(2),
            username: r.get(3),
            linked: r.get(4),
        }))
    }
    pub fn routes(&self, api: Router) -> Router {
        let private = Router::new()
            .route("/auth/password", post(change_password))
            .route("/auth/logout", post(logout))
            .route("/auth/sessions", get(sessions))
            .route("/auth/revoke", post(revoke))
            .route("/auth/link", post(federated::link))
            .route("/api/v1/me/profile", get(profile::read).put(profile::save))
            .layer(DefaultBodyLimit::max(100 * 1024))
            .with_state(self.clone());
        let guarded = private
            .merge(Router::new().nest("/api/v1", api))
            .route_layer(middleware::from_fn_with_state(self.clone(), authorize));
        Router::new()
            .route("/auth/session", get(session))
            .route("/auth/login", post(login))
            .route("/auth/register", post(register))
            .route("/auth/mobile/exchange", post(mobile::exchange))
            .route("/auth/login/oidc", get(federated::start))
            .route("/auth/callback", get(federated::callback))
            .layer(DefaultBodyLimit::max(8192))
            .with_state(self.clone())
            .merge(guarded)
            .layer(middleware::from_fn_with_state(self.clone(), boundary))
    }
}

// A single replica owns this schema. A change to issuer, admission rules or
// origin requires fresh SSO verification, even across a process restart.
async fn refresh_policy(client: &mut Client, local: bool, public: &str) -> Result<()> {
    let rules = [
        "OIDC_ISSUER",
        "OIDC_CLIENT_ID",
        "OIDC_ALLOWED_SUBJECTS",
        "OIDC_ALLOWED_GROUPS",
    ]
    .map(|k| env::var(k).ok());
    let fingerprint = digest(&json!([public, local, rules]).to_string());
    let tx = client.transaction().await?;
    let changed=tx.execute("INSERT INTO login_policy AS p(fingerprint) VALUES($1)
        ON CONFLICT(singleton) DO UPDATE SET fingerprint=excluded.fingerprint WHERE p.fingerprint<>excluded.fingerprint",&[&fingerprint]).await?;
    if changed == 1 {
        tx.batch_execute(
            "DELETE FROM mobile_grants; DELETE FROM login_flows; DELETE FROM sessions",
        )
        .await?;
        // A disabled login method must not leave unattended SSO spending active.
        tx.execute(
            "DELETE FROM schedules WHERE reader IN (
          SELECT reader FROM accounts WHERE password_hash IS NULL OR NOT $1)",
            &[&local],
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn bootstrap_owner(db: &mut Client, raw: &str) -> Result<()> {
    if raw.len() < 24 {
        return Err(Error("invalid"));
    }
    if db
        .query_opt("SELECT 1 FROM accounts WHERE reader=$1", &[&OWNER])
        .await?
        .is_some()
    {
        return Ok(());
    }
    let hash = password::hash(raw.to_owned()).await?;
    let tx = db.transaction().await?;
    tx.execute(
        "INSERT INTO readers(id) VALUES ($1) ON CONFLICT DO NOTHING",
        &[&OWNER],
    )
    .await?;
    tx.execute("INSERT INTO accounts(reader,username,display_name,password_hash) VALUES ($1,'owner','Owner',$2) ON CONFLICT(reader) DO NOTHING",&[&OWNER,&hash]).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn security_headers(State(secure): State<bool>, req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        (
            "content-security-policy",
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
    ] {
        res.headers_mut().insert(name, value.parse().unwrap());
    }
    if secure {
        res.headers_mut().insert(
            header::STRICT_TRANSPORT_SECURITY,
            header::HeaderValue::from_static("max-age=31536000"),
        );
    }
    res
}

async fn boundary(State(access): State<Access>, req: Request, next: Next) -> Response {
    let write = !matches!(
        *req.method(),
        axum::http::Method::GET | axum::http::Method::HEAD
    );
    let cross_site = req
        .headers()
        .get("sec-fetch-site")
        .is_some_and(|s| s == "cross-site");
    let wrong_origin = req
        .headers()
        .get(header::ORIGIN)
        .is_none_or(|o| o != access.0.origin.as_str());
    let mut res = if write && (cross_site || (access.enabled() && wrong_origin)) {
        Error("forbidden").into_response()
    } else {
        next.run(req).await
    };
    res.headers_mut()
        .insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    res
}

async fn authorize(State(access): State<Access>, mut req: Request, next: Next) -> Result<Response> {
    if access.enabled() {
        let user = access
            .lookup(req.headers())
            .await?
            .ok_or(Error("session"))?;
        if req
            .headers()
            .get("x-riscontro-session")
            .is_none_or(|v| v != user.session.as_str())
        {
            return Err(Error("identity_changed"));
        }
        req.extensions_mut().insert(Reader(user.id.clone()));
        req.extensions_mut().insert(user);
        return Ok(next.run(req).await);
    }
    // Guest identities cannot reach an authenticated reader, even if a caller
    // knows the old fixed owner ID or presents a stale application cookie.
    let path = req
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map_or_else(|| req.uri().path(), |uri| uri.0.path());
    if !path.starts_with("/api/v1/") || path.ends_with("/me/profile") {
        return Err(Error("session"));
    }
    let old = cookie(req.headers(), "riscontro").and_then(|v| Uuid::parse_str(v).ok());
    let id = old.unwrap_or_else(Uuid::new_v4);
    req.extensions_mut().insert(Reader(format!("guest-{id}")));
    let mut response = next.run(req).await;
    if old.is_none() {
        response.headers_mut().append(
            header::SET_COOKIE,
            format!("riscontro={id}; HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000")
                .parse()
                .unwrap(),
        );
    }
    Ok(response)
}

fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|part| part.trim().split_once('='))
        .filter_map(|(k, v)| (k == name && !v.is_empty()).then_some(v));
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

fn secret() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
fn digest(s: &str) -> Vec<u8> {
    Sha256::digest(s.as_bytes()).to_vec()
}

async fn session(State(access): State<Access>, headers: HeaderMap) -> Result<Json<Value>> {
    let user = if access.enabled() {
        access.lookup(&headers).await?
    } else {
        None
    };
    Ok(Json(access.view(user.as_ref())))
}

// Limit before password hashing or provider discovery. Counters survive restarts.
async fn throttle(client: &Client, key: &str, max: i32) -> Result<()> {
    let count:i32=client.query_one("INSERT INTO login_limits AS l(key,attempts,expires) VALUES($1,1,now()+interval '5 minutes')
    ON CONFLICT(key) DO UPDATE SET attempts=CASE WHEN l.expires<=now() THEN 1 ELSE l.attempts+1 END,
    expires=CASE WHEN l.expires<=now() THEN excluded.expires ELSE l.expires END RETURNING attempts",&[&key]).await?.get(0);
    if count > max {
        return Err(Error("rate_limited"));
    }
    Ok(())
}

async fn issue(
    tx: &Transaction<'_>,
    access: &Access,
    id: &str,
    method: &str,
    headers: &HeaderMap,
) -> Result<(User, String)> {
    let token = secret();
    let session = Uuid::new_v4().to_string();
    let row=tx.query_opt("SELECT display_name,username,EXISTS(SELECT 1 FROM identities WHERE reader=$1 AND issuer=$2)
        FROM accounts WHERE reader=$1 AND NOT disabled FOR UPDATE",&[&id,&access.issuer()]).await?.ok_or(Error("credentials"))?;
    if let Some(previous) = cookie(headers, &access.key(SESSION)) {
        tx.execute("DELETE FROM sessions WHERE digest=$1", &[&digest(previous)])
            .await?;
    }
    let issuer = (method == "oidc").then_some(access.issuer());
    tx.execute(
        "INSERT INTO sessions(reader,id,digest,method,issuer) VALUES($1,$2,$3,$4,$5)",
        &[&id, &session, &digest(&token), &method, &issuer],
    )
    .await?;
    let user = User {
        id: id.to_owned(),
        name: row.get(0),
        username: row.get(1),
        linked: row.get(2),
        session,
    };
    Ok((user, token))
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}
async fn login(
    State(a): State<Access>,
    h: HeaderMap,
    Json(c): Json<Credentials>,
) -> Result<Response> {
    local_login(a, h, c, false).await
}
async fn register(
    State(a): State<Access>,
    h: HeaderMap,
    Json(c): Json<Credentials>,
) -> Result<Response> {
    local_login(a, h, c, true).await
}

async fn local_login(a: Access, h: HeaderMap, c: Credentials, register: bool) -> Result<Response> {
    if !a.0.local || (register && !a.0.signup) {
        return Err(Error("forbidden"));
    }
    let username = password::username(&c.username)?;
    let mut db = a.0.db.connect().await?;
    throttle(&db, "local", 100).await?;
    let bucket = format!("name:{username}");
    throttle(&db, &bucket, 12).await?;
    let id;
    let tx;
    if register {
        if username == "owner" {
            return Err(Error("taken"));
        }
        let hash = password::hash(c.password).await?;
        id = Uuid::new_v4().to_string();
        tx = db.transaction().await?;
        tx.execute("INSERT INTO readers(id) VALUES ($1)", &[&id])
            .await?;
        if tx.execute("INSERT INTO accounts(reader,username,display_name,password_hash) VALUES ($1,$2,$2,$3) ON CONFLICT DO NOTHING",&[&id,&username,&hash]).await?==0{return Err(Error("taken"))}
    } else {
        let row = db
            .query_opt(
                "SELECT reader,password_hash FROM accounts WHERE username=$1 AND NOT disabled",
                &[&username],
            )
            .await?;
        let hash: String = row
            .as_ref()
            .map(|r| r.get(1))
            .unwrap_or_else(|| a.0.dummy_hash.clone());
        password::verify(c.password, hash.clone()).await?;
        id = row.ok_or(Error("credentials"))?.get(0);
        tx = db.transaction().await?;
        // Never mint a session from a password changed during verification.
        tx.query_opt("SELECT 1 FROM accounts WHERE reader=$1 AND password_hash=$2 AND NOT disabled FOR UPDATE",&[&id,&hash]).await?.ok_or(Error("credentials"))?;
    }
    let (user, token) = issue(&tx, &a, &id, "local", &h).await?;
    tx.execute("DELETE FROM login_limits WHERE key=$1", &[&bucket])
        .await?;
    tx.commit().await?;
    let mut response = Json(a.view(Some(&user))).into_response();
    a.set(&mut response, SESSION, &token, 2592000);
    a.set(&mut response, BINDING, "", 0);
    Ok(response)
}

async fn current_hash(a: &Access, db: &Client, user: &User, raw: String) -> Result<String> {
    if !a.0.local || user.username.is_none() {
        return Err(Error("forbidden"));
    }
    throttle(db, &format!("verify:{}", user.id), 10).await?;
    let hash:String=db.query_opt("SELECT password_hash FROM accounts WHERE reader=$1 AND NOT disabled AND password_hash IS NOT NULL",&[&user.id]).await?.ok_or(Error("credentials"))?.get(0);
    password::verify(raw, hash.clone()).await?;
    Ok(hash)
}

#[derive(Deserialize)]
struct Change {
    current: String,
    password: String,
}
async fn change_password(
    State(a): State<Access>,
    Extension(user): Extension<User>,
    Json(change): Json<Change>,
) -> Result<StatusCode> {
    let mut db = a.0.db.connect().await?;
    let old = current_hash(&a, &db, &user, change.current).await?;
    let hash = password::hash(change.password).await?;
    let tx = db.transaction().await?;
    let updated=tx.execute("UPDATE accounts SET password_hash=$2,password_version=password_version+1 WHERE reader=$1 AND password_hash=$3 AND NOT disabled
      AND EXISTS(SELECT 1 FROM sessions WHERE id=$4 AND reader=$1 AND expires>now())",&[&user.id,&hash,&old,&user.session]).await?;
    if updated != 1 {
        return Err(Error("session"));
    }
    tx.execute("DELETE FROM mobile_grants WHERE reader=$1", &[&user.id])
        .await?;
    tx.execute(
        "DELETE FROM sessions WHERE reader=$1 AND id<>$2",
        &[&user.id, &user.session],
    )
    .await?;
    tx.execute(
        "DELETE FROM login_flows WHERE link_session=$1",
        &[&user.session],
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn sessions(
    State(a): State<Access>,
    Extension(user): Extension<User>,
) -> Result<Json<Value>> {
    let db = a.0.db.connect().await?;
    let rows=db.query("SELECT id,method,to_char(created,'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),to_char(expires,'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
     FROM sessions WHERE reader=$1 AND expires>now() ORDER BY created DESC",&[&user.id]).await?;
    let items:Vec<_>=rows.iter().map(|r|json!({"id":r.get::<_,String>(0),"method":r.get::<_,String>(1),"created":r.get::<_,String>(2),"expires":r.get::<_,String>(3)})).collect();
    Ok(Json(json!({"sessions":items})))
}
async fn remove(a: &Access, user: &User, id: &str) -> Result<Response> {
    let db = a.0.db.connect().await?;
    db.execute(
        "DELETE FROM sessions WHERE reader=$1 AND id=$2",
        &[&user.id, &id],
    )
    .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    if id == user.session {
        a.set(&mut response, SESSION, "", 0);
        a.set(&mut response, BINDING, "", 0);
    }
    Ok(response)
}
#[derive(Deserialize)]
struct Revoke {
    id: String,
}
async fn revoke(
    State(a): State<Access>,
    Extension(user): Extension<User>,
    Json(req): Json<Revoke>,
) -> Result<Response> {
    remove(&a, &user, &req.id).await
}
async fn logout(State(a): State<Access>, Extension(user): Extension<User>) -> Result<Response> {
    remove(&a, &user, &user.session).await
}

pub async fn maintain(db: Database) {
    let mut failing = BTreeMap::new();
    loop {
        match db.connect().await {
            Ok(client) => {
                report(&mut failing, "connection", None);
                expire(&client, &mut failing).await;
            }
            Err(Error(reason)) => report(&mut failing, "connection", Some(reason.into())),
        }
        tokio::time::sleep(std::time::Duration::from_secs(300)).await;
    }
}

// Clean each table on its own, so a fault in one does not keep the others full.
async fn expire(client: &Client, failing: &mut BTreeMap<&'static str, String>) {
    for table in ["sessions", "login_flows", "mobile_grants", "login_limits"] {
        let fault = client
            .execute(&format!("DELETE FROM {table} WHERE expires<=now()"), &[])
            .await
            .err()
            .map(|e| e.code().map_or("connection", |c| c.code()).to_owned());
        report(failing, table, fault);
    }
}

// Log a fault when it starts, changes or ends, not on every pass.
fn report(failing: &mut BTreeMap<&'static str, String>, step: &'static str, fault: Option<String>) {
    let previous = failing.remove(step);
    match (&previous, &fault) {
        (a, b) if a == b => (),
        (_, Some(reason)) => eprintln!("Sign-in cleanup failed for {step}: {reason}"),
        (_, None) => eprintln!("Sign-in cleanup works again for {step}"),
    }
    if let Some(reason) = fault {
        failing.insert(step, reason);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn https_installations_require_https_from_then_on() {
        for (secure, expected) in [(true, Some("max-age=31536000")), (false, None)] {
            let app = Router::new()
                .route("/", get(|| async { "ok" }))
                .layer(middleware::from_fn_with_state(secure, security_headers));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/", listener.local_addr().unwrap());
            let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            let response = reqwest::get(url).await.unwrap();
            server.abort();
            let header = response.headers().get("strict-transport-security");
            assert_eq!(header.map(|v| v.to_str().unwrap()), expected);
            assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        }
    }
    #[tokio::test]
    #[ignore = "requires initialized disposable catalogue database"]
    async fn refresh_cache_sign_in_cleanup_continues_after_a_fault() {
        // A missing table stands for any fault that affects one of them.
        let db = crate::store::cache_test_db().await;
        for table in ["sessions", "mobile_grants", "login_limits"] {
            db.batch_execute(&format!(
                "CREATE TEMP TABLE {table} (LIKE riscontro_live.{table} INCLUDING DEFAULTS)"
            ))
            .await
            .unwrap();
        }
        db.batch_execute(
            "INSERT INTO sessions(id,digest,reader,method,expires) VALUES
              ('old','a','r','local',now()-interval '1 day'),('new','b','r','local',now()+interval '1 day')",
        )
        .await
        .unwrap();
        let mut failing = BTreeMap::new();
        expire(&db, &mut failing).await;
        assert_eq!(failing, BTreeMap::from([("login_flows", "42P01".into())]));
        let left = db.query("SELECT id FROM sessions", &[]).await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].get::<_, String>(0), "new");
    }
    #[test]
    fn production_uses_one_origin() {
        assert_eq!(
            origin("https://example.org/").unwrap(),
            "https://example.org"
        );
        assert!(origin("http://127.0.0.1:3917").is_ok());
        for raw in [
            "http://example.org",
            "https://example.org/path",
            "https://user@example.org",
            "https://example.org/?x=1",
        ] {
            assert!(origin(raw).is_err());
        }
    }
    #[test]
    fn ambiguous_cookies_fail_closed() {
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            "x=y; riscontro-session=first".parse().unwrap(),
        );
        assert_eq!(cookie(&h, SESSION), Some("first"));
        h.append(header::COOKIE, "riscontro-session=second".parse().unwrap());
        assert_eq!(cookie(&h, SESSION), None);
    }
}
