//! Password work is bounded separately from HTTP requests and never runs on
//! the asynchronous executor. The bootstrap password is used only on creation.
use crate::{Error, Result};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use tokio::sync::Semaphore;
use uuid::Uuid;

static WORK: Semaphore = Semaphore::const_new(3);
const WAIT: std::time::Duration = std::time::Duration::from_secs(2);

pub fn username(raw: &str) -> Result<String> {
    let s = raw.trim();
    if !(3..=64).contains(&s.len())
        || !s.as_bytes()[0].is_ascii_alphanumeric()
        || !s
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
    {
        return Err(Error("invalid"));
    }
    Ok(s.to_ascii_lowercase())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    // The sign-in throttles already bound how many requests can wait here.
    let permit = tokio::time::timeout(WAIT, WORK.acquire())
        .await
        .map_err(|_| Error("unavailable"))?
        .map_err(|_| Error("unavailable"))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|_| Error("unavailable"))?
}

pub async fn hash(password: String) -> Result<String> {
    if password.len() > 1024 || password.chars().count() < 12 || password.trim().is_empty() {
        return Err(Error("invalid"));
    }
    blocking(move || {
        let salt =
            SaltString::encode_b64(Uuid::new_v4().as_bytes()).map_err(|_| Error("unavailable"))?;
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|p| p.to_string())
            .map_err(|_| Error("unavailable"))
    })
    .await
}

pub async fn verify(password: String, hash: String) -> Result<()> {
    if password.len() > 1024 {
        return Err(Error("credentials"));
    }
    blocking(move || {
        let parsed = PasswordHash::new(&hash).map_err(|_| Error("credentials"))?;
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .map_err(|_| Error("credentials"))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalize() {
        assert_eq!(username("  Lu.Ca_12-A ").unwrap(), "lu.ca_12-a");
        for bad in ["", "a", "-joe", "new user", "ñame", "x@email.test"] {
            assert!(username(bad).is_err());
        }
    }
    #[tokio::test]
    async fn independently_salted() {
        let p = "A long passphrase".to_string();
        let a = hash(p.clone()).await.unwrap();
        assert_ne!(a, hash(p.clone()).await.unwrap());
        assert!(verify(p, a.clone()).await.is_ok());
        assert!(verify("A wrong password".into(), a).await.is_err());
        assert!(hash("tiny".into()).await.is_err());
    }
    #[tokio::test]
    async fn simultaneous_sign_ins_wait_for_a_free_slot() {
        let p = "A long passphrase".to_string();
        let stored = hash(p.clone()).await.unwrap();
        let check = |p: &str| verify(p.into(), stored.clone());
        let (a, b, c, d) = tokio::join!(check(&p), check(&p), check(&p), check("Not this one"));
        assert!(a.is_ok() && b.is_ok() && c.is_ok());
        assert!(matches!(d, Err(Error("credentials"))));
    }
}
