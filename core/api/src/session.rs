//! Session, CSRF and Origin checks as extractors.
//!
//! - [`Authed`]: a valid session (any role). On unsafe methods it also requires
//!   `X-CSRF-Token` equal to the session's token (`403 csrf-failed`).
//! - [`Merchant`]: an [`Authed`] merchant whose merchant is `active`.
//! - [`AllowedOrigin`]: for unauthenticated unsafe routes, `Origin` must be allowlisted.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::Method;
use axum::http::request::Parts;
use time::{Duration, OffsetDateTime};

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::security;

pub const IDLE_TIMEOUT: Duration = Duration::minutes(30);
pub const ABSOLUTE_TIMEOUT: Duration = Duration::hours(12);
pub const REMEMBER_ME_TIMEOUT: Duration = Duration::days(30);

#[derive(Debug, Clone)]
pub struct MerchantRef {
    pub id: String,
    pub store_name: String,
    pub cnpj: String,
    pub status: String,
    pub rate_table_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Authed {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub position: Option<String>,
    pub role: String,
    pub merchant: Option<MerchantRef>,
    pub csrf_token: String,
    pub expires_at: OffsetDateTime,
    /// The raw session id from the cookie (never logged).
    pub token: String,
}

impl FromRequestParts<AppState> for Authed {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        let token = security::read_cookie(&parts.headers, state.config.cookie_name())
            .ok_or(ApiError::Unauthenticated)?;
        let authed = Self::load(state, token).await?;
        let unsafe_method = !matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS);
        if unsafe_method {
            let sent = parts
                .headers
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default();
            if !security::same(sent, &authed.csrf_token) {
                return Err(ApiError::CsrfFailed);
            }
        }
        Ok(authed)
    }
}

impl Authed {
    /// The live session for this raw id: enforces the idle and absolute timeouts and
    /// records the activity.
    pub async fn load(state: &AppState, token: String) -> ApiResult<Self> {
        let row = sqlx::query!(
            r#"SELECT s.user_id, s.csrf_token, s.expires_at, s.last_seen_at,
                      u.role, u.name, u.email, u.position,
                      m.id AS "merchant_id?", m.store_name AS "store_name?", m.cnpj AS "cnpj?",
                      m.status AS "merchant_status?", m.rate_table_id
               FROM sessions s
               JOIN users u ON u.id = s.user_id
               LEFT JOIN merchants m ON m.id = u.merchant_id
               WHERE s.id_hash = sha256(convert_to($1, 'UTF8'))"#,
            token
        )
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::Unauthenticated)?;

        let now = state.clock.now();
        let idle_until = row.last_seen_at.checked_add(IDLE_TIMEOUT);
        if now >= row.expires_at || idle_until.is_none_or(|t| now >= t) {
            sqlx::query!(
                "DELETE FROM sessions WHERE id_hash = sha256(convert_to($1, 'UTF8'))",
                token
            )
            .execute(&state.db)
            .await?;
            return Err(ApiError::Unauthenticated);
        }

        sqlx::query!(
            "UPDATE sessions SET last_seen_at = $2 WHERE id_hash = sha256(convert_to($1, 'UTF8'))",
            token,
            now
        )
        .execute(&state.db)
        .await?;

        let merchant = match (
            row.merchant_id,
            row.store_name,
            row.cnpj,
            row.merchant_status,
        ) {
            (Some(id), Some(store_name), Some(cnpj), Some(status)) => Some(MerchantRef {
                id,
                store_name,
                cnpj,
                status,
                rate_table_id: row.rate_table_id,
            }),
            _ => None,
        };
        Ok(Self {
            user_id: row.user_id,
            name: row.name,
            email: row.email,
            position: row.position,
            role: row.role,
            merchant,
            csrf_token: row.csrf_token,
            expires_at: row.expires_at,
            token,
        })
    }
}

/// A logged-in merchant user whose merchant is active. Every portal query is scoped by
/// `merchant_id`.
#[derive(Debug, Clone)]
pub struct Merchant {
    pub merchant_id: String,
    pub rate_table_id: String,
    pub user_id: String,
}

impl FromRequestParts<AppState> for Merchant {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        let authed = Authed::from_request_parts(parts, state).await?;
        let merchant = match (authed.role.as_str(), authed.merchant) {
            ("merchant", Some(m)) => m,
            _ => return Err(ApiError::Forbidden),
        };
        if merchant.status != "active" {
            return Err(ApiError::MerchantNotActive {
                status: merchant.status,
            });
        }
        let rate_table_id = merchant
            .rate_table_id
            .ok_or_else(|| ApiError::internal("active merchant without rate table"))?;
        Ok(Self {
            merchant_id: merchant.id,
            rate_table_id,
            user_id: authed.user_id,
        })
    }
}

/// Unauthenticated unsafe routes: the `Origin` header must be in `ALLOWED_ORIGINS`.
/// A missing `Origin` is refused too (browsers always send it on POST/PUT).
pub struct AllowedOrigin;

impl FromRequestParts<AppState> for AllowedOrigin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        let origin = parts
            .headers
            .get(axum::http::header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .ok_or(ApiError::CsrfFailed)?;
        if state.config.allowed_origins.iter().any(|o| o == origin) {
            Ok(Self)
        } else {
            Err(ApiError::CsrfFailed)
        }
    }
}

/// The peer address, for rate limits. Not `X-Forwarded-For`: behind a proxy, configure the
/// proxy to rate limit or teach this extractor which proxy to trust.
pub struct ClientIp(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> ApiResult<Self> {
        Ok(Self(
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map_or_else(|| "unknown".to_owned(), |c| c.0.ip().to_string()),
        ))
    }
}
