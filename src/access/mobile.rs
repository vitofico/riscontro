//! Browser sign-in returns only a one-use code. The originating app proves
//! possession of its verifier over the server connection before receiving a cookie.
use super::*;

pub(super) fn valid(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Exchange {
    code: String,
    verifier: String,
}

pub(super) async fn grant(tx: &Transaction<'_>, id: &str, challenge: &str) -> Result<Response> {
    let code = secret();
    let rows = tx
        .execute(
            "INSERT INTO mobile_grants(code_hash,challenge,reader)
         SELECT $1,$2,reader FROM accounts WHERE reader=$3 AND NOT disabled FOR UPDATE",
            &[&digest(&code), &challenge, &id],
        )
        .await?;
    if rows != 1 {
        return Err(Error("denied"));
    }
    Ok(
        axum::response::Redirect::to(&format!("riscontro://auth/callback?code={code}"))
            .into_response(),
    )
}

pub(super) async fn exchange(
    State(a): State<Access>,
    headers: HeaderMap,
    Json(input): Json<Exchange>,
) -> Result<Response> {
    if a.0.oidc.is_none() || !valid(&input.code) || !valid(&input.verifier) {
        return Err(Error("credentials"));
    }
    let mut db = a.0.db.connect().await?;
    let tx = db.transaction().await?;
    let row = tx
        .query_opt(
            "DELETE FROM mobile_grants WHERE code_hash=$1 AND challenge=encode($2::bytea,'hex')
         AND expires>now() RETURNING reader",
            &[&digest(&input.code), &digest(&input.verifier)],
        )
        .await?
        .ok_or(Error("credentials"))?;
    let id: String = row.get(0);
    let (user, token) = issue(&tx, &a, &id, "oidc", &headers).await?;
    tx.commit().await?;
    let mut response = Json(a.view(Some(&user))).into_response();
    a.set(&mut response, SESSION, &token, 2592000);
    Ok(response)
}
