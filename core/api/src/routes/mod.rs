//! Routes of the `portal` tag of `docs/api/openapi.yaml`.

mod account;
mod anticipations;
mod auth;
mod home;
mod ledger;
mod rates;
mod receivables;
mod sales;
mod signup;

use axum::Router;
use axum::routing::{get, post, put};

use crate::AppState;
use crate::error::ApiError;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/session", post(auth::login).delete(auth::logout))
        .route("/v1/me", get(auth::me))
        .route("/v1/me/password", put(auth::change_password))
        .route("/v1/password-resets", post(auth::request_reset))
        .route(
            "/v1/password-resets/confirmation",
            post(auth::confirm_reset),
        )
        .route("/v1/signups", post(signup::start))
        .route("/v1/signups/{signup_id}", get(signup::get))
        .route("/v1/signups/{signup_id}/store", put(signup::complete))
        .route("/v1/home", get(home::get))
        .route("/v1/receivables", get(receivables::list))
        .route("/v1/sales", get(sales::list))
        .route("/v1/sales/{sale_id}", get(sales::detail))
        .route("/v1/ledger", get(ledger::list))
        .route("/v1/ledger/export", get(ledger::export))
        .route("/v1/rates", get(rates::mine))
        .route("/v1/rates/quote", get(rates::quote))
        .route(
            "/v1/anticipations/installments",
            get(anticipations::installments),
        )
        .route(
            "/v1/anticipations/simulations",
            post(anticipations::simulate),
        )
        .route(
            "/v1/anticipations",
            get(anticipations::list).post(anticipations::confirm),
        )
        .route("/v1/account", get(account::get))
        .fallback(|| async { ApiError::NotFound })
}
