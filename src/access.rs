//! Optional single-owner protection. Only serve behind TLS outside loopback.
use axum::{
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

#[derive(Clone)]
pub struct Access(pub Option<[u8; 32]>);
impl Access {
    pub fn from_password(password: Option<String>) -> Self {
        Self(password.map(|p| {
            assert!(
                p.trim().len() >= 24,
                "Use a random owner password of 24+ characters"
            );
            let value = format!("Basic {}", STANDARD.encode(format!("owner:{}", p.trim())));
            Sha256::digest(value.as_bytes()).into()
        }))
    }
}

pub async fn protect(State(access): State<Access>, mut req: Request, next: Next) -> Response {
    if let Some(expected) = access.0 {
        let presented = req.headers_mut().remove(header::AUTHORIZATION);
        let digest: [u8; 32] =
            Sha256::digest(presented.as_ref().map(|h| h.as_bytes()).unwrap_or_default()).into();
        if !bool::from(expected.ct_eq(&digest)) {
            return (
                StatusCode::UNAUTHORIZED,
                [(header::WWW_AUTHENTICATE, "Basic realm=\"Riscontro\"")],
                "Sign in to Riscontro",
            )
                .into_response();
        }
        // The authenticated owner has one ledger across all devices.
        req.headers_mut().insert(
            header::COOKIE,
            "riscontro=00000000-0000-4000-8000-000000000001"
                .parse()
                .unwrap(),
        );
    }
    if req.method() != axum::http::Method::GET
        && req
            .headers()
            .get("sec-fetch-site")
            .is_some_and(|s| s == "cross-site")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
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
    res
}
