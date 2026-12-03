//! Passwords, random tokens, cookies and the login rate limiter.
//!
//! Tokens (session ids, reset tokens, sign-up ids) are random from the OS (via the
//! `getrandom` that `argon2` already uses) and are stored only as SHA-256, computed by
//! Postgres (`sha256(convert_to($1, 'UTF8'))`). They are never logged.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use argon2::{Argon2, password_hash};
use axum::http::HeaderMap;

use crate::error::{ApiError, ApiResult};

/// `n` random bytes (n ≤ 32), hex encoded.
pub fn random_hex(n: usize) -> ApiResult<String> {
    let a = password_hash::try_generate_salt().map_err(|_| ApiError::internal("rng"))?;
    let b = password_hash::try_generate_salt().map_err(|_| ApiError::internal("rng"))?;
    Ok(a.iter()
        .chain(b.iter())
        .take(n)
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// 256-bit opaque token (session ids, reset tokens, CSRF tokens).
pub fn token() -> ApiResult<String> {
    random_hex(32)
}

/// Opaque id with a prefix, e.g. `sim_3f9a…` (96 random bits).
pub fn new_id(prefix: &str) -> ApiResult<String> {
    Ok(format!("{prefix}_{}", random_hex(12)?))
}

/// Constant-time comparison (CSRF token).
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Argon2id with the crate defaults (m = 19 MiB, t = 2, p = 1), off the async runtime.
pub async fn hash_password(password: String) -> ApiResult<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|h| h.to_string())
            .map_err(|_| ApiError::internal("argon2 hash"))
    })
    .await
    .map_err(|_| ApiError::internal("argon2 task"))?
}

/// Verifies a password against a stored PHC string. With `None` (unknown user) it checks
/// against a dummy hash so the answer takes the same time and is always false.
pub async fn verify_password(password: String, stored: Option<String>) -> ApiResult<bool> {
    tokio::task::spawn_blocking(move || {
        let known = stored.is_some();
        let hash = match stored {
            Some(h) => h,
            None => dummy_hash()?.to_owned(),
        };
        let parsed = PasswordHash::new(&hash).map_err(|_| ApiError::internal("stored hash"))?;
        let ok = Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
        Ok(known && ok)
    })
    .await
    .map_err(|_| ApiError::internal("argon2 task"))?
}

fn dummy_hash() -> ApiResult<&'static str> {
    static DUMMY: OnceLock<String> = OnceLock::new();
    if let Some(h) = DUMMY.get() {
        return Ok(h);
    }
    let h = Argon2::default()
        .hash_password(random_hex(16)?.as_bytes())
        .map_err(|_| ApiError::internal("argon2 dummy"))?
        .to_string();
    Ok(DUMMY.get_or_init(|| h))
}

/// `Set-Cookie` for a new session. `max_age` only for "keep me signed in".
pub fn session_cookie(name: &str, value: &str, secure: bool, max_age: Option<i64>) -> String {
    let mut c = format!("{name}={value}; HttpOnly; SameSite=Lax; Path=/");
    if let Some(age) = max_age {
        c.push_str(&format!("; Max-Age={age}"));
    }
    if secure {
        c.push_str("; Secure");
    }
    c
}

pub fn clear_cookie(name: &str, secure: bool) -> String {
    let mut c = format!("{name}=; Max-Age=0; HttpOnly; SameSite=Lax; Path=/");
    if secure {
        c.push_str("; Secure");
    }
    c
}

/// The value of cookie `name`, if sent.
pub fn read_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
        .filter(|v| !v.is_empty() && v.len() <= 128)
}

/// Fixed-window counters in memory, per key. One API instance only: counters reset on
/// restart and are not shared between replicas (move them to Postgres or Redis before
/// scaling out).
#[derive(Default)]
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, (u32, Instant)>>,
}

impl RateLimiter {
    const MAX_KEYS: usize = 50_000;

    /// `Some(retry_after_seconds)` when `key` already used `max` hits in this window.
    pub fn blocked(&self, key: &str, max: u32, window: Duration) -> Option<u64> {
        let buckets = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let (count, start) = buckets.get(key)?;
        let elapsed = start.elapsed();
        (*count >= max && elapsed < window).then(|| window.saturating_sub(elapsed).as_secs().max(1))
    }

    /// Counts one hit for `key`.
    pub fn hit(&self, key: &str, window: Duration) {
        let mut buckets = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if buckets.len() >= Self::MAX_KEYS {
            buckets.retain(|_, (_, start)| start.elapsed() < window);
        }
        let entry = buckets.entry(key.to_owned()).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= window {
            *entry = (0, Instant::now());
        }
        entry.0 = entry.0.saturating_add(1);
    }

    /// Checks and counts in one step; `Err` is the `429`.
    pub fn take(&self, key: &str, max: u32, window: Duration) -> ApiResult<()> {
        if let Some(retry_after) = self.blocked(key, max, window) {
            return Err(ApiError::TooManyRequests { retry_after });
        }
        self.hit(key, window);
        Ok(())
    }

    pub fn clear(&self, key: &str) {
        let mut buckets = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        buckets.remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn tokens_are_random_hex() {
        let a = token().unwrap();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, token().unwrap());
        assert!(new_id("sim").unwrap().starts_with("sim_"));
    }

    #[test]
    fn constant_time_compare() {
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd"));
        assert!(!same("abc", "ab"));
    }

    #[test]
    fn cookies() {
        let mut h = HeaderMap::new();
        h.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_static("a=1; session=xyz; b=2"),
        );
        assert_eq!(read_cookie(&h, "session").as_deref(), Some("xyz"));
        assert_eq!(read_cookie(&h, "__Host-session"), None);
        assert_eq!(
            session_cookie("__Host-session", "v", true, None),
            "__Host-session=v; HttpOnly; SameSite=Lax; Path=/; Secure"
        );
        assert!(clear_cookie("session", false).contains("Max-Age=0"));
    }

    #[test]
    fn limiter_blocks_after_max_and_clears() {
        let l = RateLimiter::default();
        let w = Duration::from_secs(60);
        for _ in 0..3 {
            assert!(l.take("k", 3, w).is_ok());
        }
        assert!(matches!(
            l.take("k", 3, w),
            Err(ApiError::TooManyRequests { .. })
        ));
        assert!(l.blocked("other", 3, w).is_none());
        l.clear("k");
        assert!(l.take("k", 3, w).is_ok());
    }

    #[tokio::test]
    async fn argon2id_round_trip() {
        let h = hash_password("Portal2026".into()).await.unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(
            verify_password("Portal2026".into(), Some(h.clone()))
                .await
                .unwrap()
        );
        assert!(!verify_password("portal2026".into(), Some(h)).await.unwrap());
        assert!(!verify_password("Portal2026".into(), None).await.unwrap());
    }
}
