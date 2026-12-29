use super::*;
use axum::{extract::Query, response::Redirect};

#[derive(Deserialize)]
pub(super) struct Link {
    password: String,
}

#[derive(Deserialize)]
pub(super) struct Start {
    mobile_challenge: Option<String>,
}

// Operators need the cause. Fixed labels cannot carry codes, subjects or URLs.
fn failed(label: &str) {
    eprintln!("Authentik sign-in failed: {label}");
}

fn provider_failure(failure: crate::oidc::Failure) -> Error {
    failed(failure.label());
    Error(if failure.outage() {
        "unavailable"
    } else {
        "denied"
    })
}

// The web client has a message for each of these reasons.
fn failure_page(error: Error) -> Response {
    Redirect::to(match error.0 {
        "expired" => "/?auth_error=expired",
        "taken" => "/?auth_error=linked",
        "rate_limited" => "/?auth_error=rate_limited",
        "unavailable" | "database" => "/?auth_error=unavailable",
        _ => "/?auth_error=denied",
    })
    .into_response()
}

pub(super) async fn start(
    State(a): State<Access>,
    headers: HeaderMap,
    Query(query): Query<Start>,
) -> Response {
    if headers
        .get("sec-fetch-site")
        .is_some_and(|s| s == "cross-site")
    {
        // An external Android intent may be a cross-site navigation. Show a
        // first-party confirmation without starting a flow or setting cookies.
        if let Some(challenge) = query.mobile_challenge.as_deref()
            && mobile::valid(challenge)
            && headers
                .get("sec-fetch-mode")
                .is_some_and(|v| v == "navigate")
            && headers
                .get("sec-fetch-dest")
                .is_some_and(|v| v == "document")
        {
            return mobile::confirm(&headers, challenge);
        }
        return Error("forbidden").into_response();
    }
    if query
        .mobile_challenge
        .as_deref()
        .is_some_and(|s| !mobile::valid(s))
    {
        return Error("invalid").into_response();
    }
    initiate(&a, None, query.mobile_challenge.as_deref())
        .await
        .unwrap_or_else(failure_page)
}

pub(super) async fn link(
    State(a): State<Access>,
    Extension(user): Extension<User>,
    Json(req): Json<Link>,
) -> Result<Response> {
    if user.linked {
        return Err(Error("taken"));
    }
    let db = a.0.db.connect().await?;
    let expected = current_hash(&a, &db, &user, req.password).await?;
    initiate(&a, Some((&user.session, &expected)), None).await
}

async fn initiate(
    a: &Access,
    link: Option<(&str, &str)>,
    challenge: Option<&str>,
) -> Result<Response> {
    let provider = a.0.oidc.as_ref().ok_or(Error("unavailable"))?;
    let db = a.0.db.connect().await?;
    throttle(&db, "oidc", 80).await.inspect_err(|error| {
        if error.0 == "rate_limited" {
            failed("throttled");
        }
    })?;
    let flow = provider
        .begin(link.is_some())
        .await
        .map_err(provider_failure)?;
    let browser = secret();
    let (id, hash) = link.unzip();
    let rows=db.execute("INSERT INTO login_flows(state_hash,browser_hash,nonce,verifier,link_session,password_version,mobile_challenge)
        SELECT $1,$2,$3,$4,$5::text,proof.password_version,$7
        FROM (SELECT 1) AS one LEFT JOIN (
          SELECT password_version FROM accounts JOIN sessions USING(reader)
          WHERE sessions.id=$5 AND expires>now() AND password_hash=$6 AND NOT disabled
        ) AS proof ON true WHERE $5 IS NULL OR proof.password_version IS NOT NULL",
        &[&digest(&flow.state),&digest(&browser),&flow.nonce,&flow.verifier,&id,&hash,&challenge]).await?;
    if rows != 1 {
        return Err(Error("session"));
    }
    let mut res = if link.is_some() {
        Json(json!({"url":flow.url})).into_response()
    } else {
        Redirect::to(&flow.url).into_response()
    };
    a.set(&mut res, BINDING, &browser, 300);
    Ok(res)
}

#[derive(Deserialize)]
pub(super) struct Callback {
    state: Option<String>,
    code: Option<String>,
    error: Option<String>,
}

pub(super) async fn callback(
    State(a): State<Access>,
    h: HeaderMap,
    Query(query): Query<Callback>,
) -> Response {
    let mut response = complete(&a, h, query).await.unwrap_or_else(failure_page);
    a.set(&mut response, BINDING, "", 0);
    response
}

async fn complete(a: &Access, h: HeaderMap, query: Callback) -> Result<Response> {
    let provider = a.0.oidc.as_ref().ok_or(Error("denied"))?;
    let browser = cookie(&h, &a.key(BINDING)).ok_or(Error("expired"))?;
    let state = query.state.as_deref().ok_or(Error("expired"))?;
    let mut db = a.0.db.connect().await?;
    // Consume on both success and provider error. Never hold a transaction
    // across the network exchange or accept a callback from another browser.
    let row = db
        .query_opt(
            "DELETE FROM login_flows WHERE state_hash=$1 AND browser_hash=$2 AND expires>now()
        RETURNING nonce,verifier,link_session,password_version,mobile_challenge",
            &[&digest(state), &digest(browser)],
        )
        .await?
        .ok_or(Error("expired"))?;
    let challenge: Option<String> = row.get(4);
    let result = finish_flow(a, &h, query, &mut db, provider, row, challenge.as_deref()).await;
    if challenge.is_some() && result.is_err() {
        return Ok(Redirect::to("riscontro://auth/callback?error=denied").into_response());
    }
    result
}

async fn finish_flow(
    a: &Access,
    h: &HeaderMap,
    query: Callback,
    db: &mut Client,
    provider: &Provider,
    row: tokio_postgres::Row,
    challenge: Option<&str>,
) -> Result<Response> {
    if query.error.is_some() {
        failed("refused by the provider");
        return Err(Error("denied"));
    }
    let link: Option<String> = row.get(2);
    let account = provider
        .finish(
            query.code.as_deref().ok_or(Error("denied"))?,
            row.get(0),
            row.get(1),
        )
        .await
        .map_err(provider_failure)?;
    let tx = db.transaction().await?;
    let mut response = Redirect::to("/").into_response();
    if let Some(session) = link {
        let version: i64 = row.get::<_, Option<i64>>(3).ok_or(Error("expired"))?;
        let presented = cookie(h, &a.key(SESSION)).ok_or(Error("expired"))?;
        let row=tx.query_opt("SELECT a.reader FROM accounts a JOIN sessions s USING(reader) WHERE s.id=$1 AND s.digest=$2
            AND s.expires>now() AND NOT a.disabled AND a.password_hash IS NOT NULL AND a.password_version=$3 FOR UPDATE OF a,s",&[&session,&digest(presented),&version]).await?.ok_or(Error("expired"))?;
        let id: String = row.get(0);
        attach(&tx, &account, &id).await?;
    } else {
        let row = tx
            .query_opt(
                "SELECT reader FROM identities WHERE issuer=$1 AND subject=$2",
                &[&account.issuer, &account.subject],
            )
            .await?;
        let id = if let Some(row) = row {
            row.get::<_, String>(0)
        } else {
            // Exact provider identity only. A matching name or email does not
            // authorize attaching a provider to an existing local account.
            let new = Uuid::new_v4().to_string();
            tx.execute("INSERT INTO readers(id) VALUES ($1)", &[&new])
                .await?;
            tx.execute(
                "INSERT INTO accounts(reader,display_name) VALUES($1,$2)",
                &[&new, &account.name],
            )
            .await?;
            attach(&tx, &account, &new).await?;
            new
        };
        if let Some(challenge) = challenge {
            response = mobile::grant(&tx, &id, challenge).await?;
        } else {
            let (_, token) = issue(&tx, a, &id, "oidc", h).await?;
            a.set(&mut response, SESSION, &token, 2592000);
        }
    }
    tx.commit().await?;
    Ok(response)
}

async fn attach(tx: &Transaction<'_>, account: &crate::oidc::Identity, id: &str) -> Result<()> {
    let inserted=tx.execute("INSERT INTO identities(issuer,subject,reader) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        &[&account.issuer,&account.subject,&id]).await?;
    if inserted == 0 {
        return Err(Error("taken"));
    }
    Ok(())
}
