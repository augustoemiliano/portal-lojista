//! HTTP API of the Portal do Lojista: the routes of the `portal` tag of
//! `docs/api/openapi.yaml` (session, sign-up, password reset and the merchant portal).
//!
//! Every amount, date and cost comes from `core/domain`; this crate only loads, stores,
//! authorises and formats.

pub mod clock;
pub mod config;
pub mod error;
mod input;
mod model;
mod routes;
pub mod security;
pub mod seed;
mod session;

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;

use crate::clock::Clock;
use crate::config::Config;
use crate::error::ApiError;
use crate::security::RateLimiter;

/// Shared by every request.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub clock: Clock,
    pub limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(db: PgPool, config: Config) -> Self {
        let clock = Clock::new(config.today);
        Self {
            db,
            config: Arc::new(config),
            clock,
            limiter: Arc::new(RateLimiter::default()),
        }
    }
}

/// Errors produced outside the handlers (timeout, unknown method) come without a body;
/// give them the contract's problem shape.
async fn problem_for_bare_errors(res: Response) -> Response {
    if res.headers().contains_key(header::CONTENT_TYPE) {
        return res;
    }
    match res.status() {
        StatusCode::SERVICE_UNAVAILABLE => ApiError::Unavailable.into_response(),
        StatusCode::METHOD_NOT_ALLOWED => ApiError::MethodNotAllowed.into_response(),
        _ => res,
    }
}

/// The whole API with its hardening layers.
pub fn app(state: AppState) -> Router {
    routes::router()
        .with_state(state)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            std::time::Duration::from_secs(15),
        ))
        .layer(axum::middleware::map_response(problem_for_bare_errors))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bare_503_gets_the_problem_shape_and_retry_after() {
        let res = problem_for_bare_errors(StatusCode::SERVICE_UNAVAILABLE.into_response()).await;
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            res.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/problem+json"
        );
        assert!(res.headers().contains_key(header::RETRY_AFTER));
        let ok = problem_for_bare_errors(StatusCode::NO_CONTENT.into_response()).await;
        assert!(!ok.headers().contains_key(header::CONTENT_TYPE));
    }
}
