//! Confidential authorization-code flow. The application stores each Start
//! server-side and must atomically consume state bound to the initiating browser
//! before calling finish. The provider never receives application session IDs.
use std::{collections::HashSet, env, time::Duration};

use openidconnect::{
    AdditionalClaims, AuthorizationCode, ClientId, ClientSecret, CsrfToken, HttpRequest,
    HttpResponse, IssuerUrl, Nonce, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
    TokenResponse,
    core::{CoreAuthenticationFlow, CoreJwsSigningAlgorithm, CoreProviderMetadata},
};
use reqwest::Url;
use serde::{Deserialize, Serialize};

const CONFIG: &str = "Invalid OIDC configuration";
const UNAVAILABLE: &str = "Identity provider unavailable";

/// Why a sign-in failed. The label is fixed text and safe to log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Discovery,
    Unreachable,
    Exchange,
    Token,
    NotAdmitted,
}

impl Failure {
    pub fn label(self) -> &'static str {
        match self {
            Self::Discovery => "discovery failed",
            Self::Unreachable => "token endpoint unreachable",
            Self::Exchange => "token exchange refused",
            Self::Token => "token rejected",
            Self::NotAdmitted => "not admitted",
        }
    }
    /// The provider could not answer, so trying later can help.
    pub fn outage(self) -> bool {
        matches!(self, Self::Discovery | Self::Unreachable)
    }
}

pub struct Start {
    pub url: String,
    pub state: String,
    pub nonce: String,
    pub verifier: String,
}

pub struct Identity {
    pub issuer: String,
    pub subject: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Membership {
    #[serde(default)]
    groups: Vec<String>,
}
impl AdditionalClaims for Membership {}

struct Allowlist {
    subjects: HashSet<String>,
    groups: HashSet<String>,
}

impl Allowlist {
    fn new(subjects: &str, groups: &str) -> Result<Self, String> {
        fn values(csv: &str) -> Result<HashSet<String>, String> {
            if csv.trim().is_empty() {
                return Ok(HashSet::new());
            }
            let items: HashSet<_> = csv.split(',').map(|s| s.trim().to_owned()).collect();
            if items.len() > 100 || !items.iter().all(|s| valid_label(s)) {
                return Err(CONFIG.into());
            }
            Ok(items)
        }
        let subjects = values(subjects)?;
        let groups = values(groups)?;
        if subjects.is_empty() && groups.is_empty() {
            return Err("Configure OIDC_ALLOWED_SUBJECTS or OIDC_ALLOWED_GROUPS".into());
        }
        Ok(Self { subjects, groups })
    }

    fn accepts(&self, subject: &str, groups: &[String]) -> bool {
        valid_label(subject)
            && (self.subjects.contains(subject) || groups.iter().any(|g| self.groups.contains(g)))
    }
}

fn valid_label(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 255 && !value.chars().any(char::is_control)
}

fn endpoint(raw: &str, local_http: bool) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| CONFIG)?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || (local_http && local && url.scheme() == "http"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query().is_some()
        || raw.contains('\\')
        || raw.len() > 2048
        || raw.chars().any(char::is_control)
    {
        return Err(CONFIG.into());
    }
    Ok(url)
}

pub struct Provider {
    issuer: IssuerUrl,
    client_id: ClientId,
    secret: ClientSecret,
    redirect: RedirectUrl,
    allow: Allowlist,
    http: reqwest::Client,
}

impl<'a> openidconnect::AsyncHttpClient<'a> for Provider {
    type Error = std::io::Error;
    type Future = futures::future::BoxFuture<'a, std::io::Result<HttpResponse>>;
    fn call(&'a self, request: HttpRequest) -> Self::Future {
        Box::pin(self.transport(request))
    }
}

impl Provider {
    pub fn issuer(&self) -> &str {
        self.issuer.as_str()
    }
    pub fn configured(origin: &str) -> Result<Option<Self>, String> {
        fn read(name: &str) -> Result<Option<String>, String> {
            match env::var(name) {
                Ok(value) => Ok(Some(value)),
                Err(env::VarError::NotPresent) => Ok(None),
                Err(_) => Err(CONFIG.into()),
            }
        }
        let issuer = read("OIDC_ISSUER")?;
        let id = read("OIDC_CLIENT_ID")?;
        let secret = read("OIDC_CLIENT_SECRET")?;
        let subjects = read("OIDC_ALLOWED_SUBJECTS")?;
        let groups = read("OIDC_ALLOWED_GROUPS")?;
        if [&issuer, &id, &secret, &subjects, &groups]
            .iter()
            .all(|v| v.is_none())
        {
            return Ok(None);
        }
        let issuer = issuer.ok_or(CONFIG)?;
        let id = id.ok_or(CONFIG)?;
        let secret = secret.ok_or(CONFIG)?;
        if !valid_label(&id)
            || secret.trim().is_empty()
            || secret.len() > 8192
            || secret.chars().any(char::is_control)
        {
            return Err(CONFIG.into());
        }
        let app = endpoint(origin, true)?;
        if app.origin().ascii_serialization() != origin {
            return Err(CONFIG.into());
        }
        endpoint(&issuer, app.scheme() == "http")?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .no_proxy()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|_| CONFIG)?;
        Ok(Some(Self {
            issuer: IssuerUrl::new(issuer).map_err(|_| CONFIG)?,
            client_id: ClientId::new(id),
            secret: ClientSecret::new(secret),
            redirect: RedirectUrl::new(format!("{origin}/auth/callback")).map_err(|_| CONFIG)?,
            allow: Allowlist::new(&subjects.unwrap_or_default(), &groups.unwrap_or_default())?,
            http,
        }))
    }

    fn same_origin(&self, raw: &str) -> bool {
        let issuer = self.issuer.url();
        endpoint(raw, issuer.scheme() == "http").is_ok_and(|url| url.origin() == issuer.origin())
    }

    // Check discovery, JWKS and token requests before dispatch, including URLs
    // supplied indirectly by the provider. No response body or URL is logged.
    async fn transport(&self, request: HttpRequest) -> std::io::Result<HttpResponse> {
        let failure = || std::io::Error::other(UNAVAILABLE);
        let url = request.uri().to_string();
        if !self.same_origin(&url) {
            return Err(failure());
        }
        let (parts, body) = request.into_parts();
        let mut response = self
            .http
            .request(parts.method, url)
            .headers(parts.headers)
            .body(body)
            .send()
            .await
            .map_err(|_| failure())?;
        if response.status().is_client_error() {
            // The provider answered and refused, for example a wrong secret.
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                UNAVAILABLE,
            ));
        }
        if !response.status().is_success() {
            return Err(failure());
        }
        let mut answer = HttpResponse::new(Vec::new());
        *answer.status_mut() = response.status();
        *answer.headers_mut() = response.headers().clone();
        while let Some(chunk) = response.chunk().await.map_err(|_| failure())? {
            if answer.body().len() + chunk.len() > 1024 * 1024 {
                return Err(failure());
            }
            answer.body_mut().extend_from_slice(&chunk);
        }
        Ok(answer)
    }

    async fn client(&self) -> Result<AuthClient, Failure> {
        // Fetch fresh signing keys for the callback, including on key rotation.
        let metadata = CoreProviderMetadata::discover_async(self.issuer.clone(), self)
            .await
            .map_err(|_| Failure::Discovery)?;
        if metadata.issuer() != &self.issuer
            || !self.same_origin(metadata.authorization_endpoint().as_str())
            || !metadata
                .token_endpoint()
                .is_some_and(|url| self.same_origin(url.as_str()))
            || !metadata
                .id_token_signing_alg_values_supported()
                .contains(&CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256)
        {
            return Err(Failure::Discovery);
        }
        Ok(AuthClient::from_provider_metadata(
            metadata,
            self.client_id.clone(),
            Some(self.secret.clone()),
        )
        .set_redirect_uri(self.redirect.clone()))
    }

    pub async fn begin(&self, link: bool) -> Result<Start, Failure> {
        let client = self.client().await?;
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let mut request = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scope(Scope::new("profile".into()))
            .set_pkce_challenge(challenge);
        if link {
            request = request.add_prompt(CoreAuthPrompt::Login);
        }
        let (url, state, nonce) = request.url();
        Ok(Start {
            url: url.to_string(),
            state: state.secret().to_owned(),
            nonce: nonce.secret().to_owned(),
            verifier: verifier.secret().to_owned(),
        })
    }

    pub async fn finish(
        &self,
        code: &str,
        nonce: &str,
        verifier: &str,
    ) -> Result<Identity, Failure> {
        if code.is_empty()
            || code.len() > 8192
            || nonce.is_empty()
            || !(43..=128).contains(&verifier.len())
        {
            return Err(Failure::Token);
        }
        let client = self.client().await?;
        let tokens = client
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .map_err(|_| Failure::Discovery)?
            .set_pkce_verifier(PkceCodeVerifier::new(verifier.to_owned()))
            .request_async(self)
            .await
            .map_err(|error| match error {
                RequestTokenError::Request(e)
                    if e.kind() != std::io::ErrorKind::PermissionDenied =>
                {
                    Failure::Unreachable
                }
                _ => Failure::Exchange,
            })?;
        let token = tokens.id_token().ok_or(Failure::Token)?;
        let verifier = client
            .id_token_verifier()
            .set_allowed_algs([CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256]);
        let claims = token
            .claims(&verifier, &Nonce::new(nonce.to_owned()))
            .map_err(|_| Failure::Token)?;
        let now = chrono::Utc::now().timestamp();
        if claims
            .authorized_party()
            .is_some_and(|party| party != &self.client_id)
            || claims.audiences().len() != 1
            || !(now - 360..=now + 60).contains(&claims.issue_time().timestamp())
        {
            return Err(Failure::Token);
        }
        if let Some(expected) = claims.access_token_hash() {
            let hash = AccessTokenHash::from_token(
                tokens.access_token(),
                token.signing_alg().map_err(|_| Failure::Token)?,
                token.signing_key(&verifier).map_err(|_| Failure::Token)?,
            )
            .map_err(|_| Failure::Token)?;
            if &hash != expected {
                return Err(Failure::Token);
            }
        }
        let subject = claims.subject().as_str();
        if !self
            .allow
            .accepts(subject, &claims.additional_claims().groups)
        {
            return Err(Failure::NotAdmitted);
        }
        // Display labels are never identity or linking keys.
        let name = claims
            .name()
            .and_then(|names| names.get(None))
            .map(|name| name.as_str())
            .or_else(|| claims.preferred_username().map(|name| name.as_str()))
            .filter(|name| valid_label(name))
            .unwrap_or("Riscontro");
        Ok(Identity {
            issuer: self.issuer.as_str().to_owned(),
            subject: subject.to_owned(),
            name: name.to_owned(),
        })
    }
}

// Specialize the standard client with a signed groups claim. This avoids
// re-decoding token payloads separately from signature verification.
use openidconnect::{
    AccessTokenHash, Client, EmptyExtraTokenFields, EndpointMaybeSet, EndpointNotSet, EndpointSet,
    IdTokenFields, OAuth2TokenResponse, RequestTokenError, StandardErrorResponse,
    StandardTokenResponse,
    core::{
        CoreAuthDisplay, CoreAuthPrompt, CoreErrorResponseType, CoreGenderClaim, CoreJsonWebKey,
        CoreJweContentEncryptionAlgorithm, CoreRevocableToken, CoreRevocationErrorResponse,
        CoreTokenIntrospectionResponse, CoreTokenType,
    },
};
type Fields = IdTokenFields<
    Membership,
    EmptyExtraTokenFields,
    CoreGenderClaim,
    CoreJweContentEncryptionAlgorithm,
    CoreJwsSigningAlgorithm,
>;
type AuthClient = Client<
    Membership,
    CoreAuthDisplay,
    CoreGenderClaim,
    CoreJweContentEncryptionAlgorithm,
    CoreJsonWebKey,
    CoreAuthPrompt,
    StandardErrorResponse<CoreErrorResponseType>,
    StandardTokenResponse<Fields, CoreTokenType>,
    CoreTokenIntrospectionResponse,
    CoreRevocableToken,
    CoreRevocationErrorResponse,
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_subject_or_signed_group_only() {
        let allow = Allowlist::new("alice,bob", "staff, news desk").unwrap();
        assert!(allow.accepts("alice", &[]));
        assert!(allow.accepts("reader", &["news desk".into()]));
        assert!(!allow.accepts("Alice", &["Staff".into()]));
        assert!(!allow.accepts("", &["staff".into()]));
        assert!(Allowlist::new("", "").is_err());
        assert!(Allowlist::new("alice,", "").is_err());
        assert!(serde_json::from_str::<Membership>(r#"{"groups":"staff"}"#).is_err());
    }
    #[test]
    fn endpoint_restrictions() {
        assert!(endpoint("https://sso.example/application/o/news/", false).is_ok());
        assert!(endpoint("http://127.0.0.1:8080/", true).is_ok());
        assert!(endpoint("http://127.0.0.1:8080/", false).is_err());
        for url in [
            "http://sso.example/",
            "https://user@sso.example",
            "https://sso.example?redirect=other",
            "https://sso.example/#fragment",
        ] {
            assert!(endpoint(url, true).is_err());
        }
    }
}
