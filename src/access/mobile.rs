//! Browser sign-in returns only a one-use code. The originating app proves
//! possession of its verifier over the server connection before receiving a cookie.
use super::*;

pub(super) fn valid(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn confirm(headers: &HeaderMap, challenge: &str) -> Response {
    // The only request value interpolated into HTML is a validated hex digest.
    let language = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(['-', ',', ';']).next())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (lang, title, note, action) = match language.as_str() {
        "it" => (
            "it",
            "Accedi su Android",
            "Continua solo se hai avviato l’accesso dall’app Riscontro su questo dispositivo.",
            "Continua con Authentik",
        ),
        "es" => (
            "es",
            "Inicia sesión en Android",
            "Continúa solo si has iniciado el acceso desde la aplicación Riscontro en este dispositivo.",
            "Continuar con Authentik",
        ),
        "fr" => (
            "fr",
            "Connexion sur Android",
            "Continuez uniquement si vous avez lancé la connexion depuis l’application Riscontro sur cet appareil.",
            "Continuer avec Authentik",
        ),
        "de" => (
            "de",
            "Auf Android anmelden",
            "Fahren Sie nur fort, wenn Sie die Anmeldung in der Riscontro-App auf diesem Gerät gestartet haben.",
            "Weiter mit Authentik",
        ),
        _ => (
            "en",
            "Sign in on Android",
            "Only continue if you started signing in from the Riscontro app on this device.",
            "Continue with Authentik",
        ),
    };
    axum::response::Html(format!(r#"<!doctype html>
<html lang="{lang}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title} · Riscontro</title>
<style>
:root{{color-scheme:light dark;--paper:#f6f7f3;--ink:#152e38;--sea:#00676a}}
@media(prefers-color-scheme:dark){{:root{{--paper:#10242e;--ink:#edf5f2;--sea:#79dbd3}}}}
body{{margin:0;background:var(--paper);color:var(--ink);font:1.07rem/1.6 system-ui}}
main{{margin:12vh auto;max-width:24rem;padding:1.5rem}}
strong{{color:var(--sea);font:700 1.6rem Georgia,serif}}
h1{{font:700 2.2rem/1.15 Georgia,serif;margin:2.5rem 0 1rem}}
a{{display:block;margin-top:2rem;padding:.9rem;border-radius:.75rem;text-align:center;background:var(--sea);color:var(--paper);font-weight:650;text-decoration:none}}
</style></head>
<body><main><strong>Riscontro</strong><h1>{title}</h1><p>{note}</p>
<a href="/auth/login/oidc?mobile_challenge={challenge}">{action}</a>
</main></body></html>"#)).into_response()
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
