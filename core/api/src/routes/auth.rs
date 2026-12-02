//! Login, logout, current user, password change and password reset.

use std::time::Duration as StdDuration;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::input::{self, Body, Check, format_instant};
use crate::security::{self, verify_password};
use crate::session::{ABSOLUTE_TIMEOUT, AllowedOrigin, Authed, ClientIp, REMEMBER_ME_TIMEOUT};

const LOGIN_WINDOW: StdDuration = StdDuration::from_secs(15 * 60);
/// Failed logins per e-mail + IP, and per IP across e-mails, in the window.
const LOGIN_MAX_PER_ACCOUNT_IP: u32 = 5;
const LOGIN_MAX_PER_IP: u32 = 30;
const RESET_TTL: Duration = Duration::minutes(30);

#[derive(Deserialize)]
pub struct LoginRequest {
    email: Option<String>,
    password: Option<String>,
    remember_me: Option<bool>,
}

fn me_json(a: &Authed) -> Value {
    json!({
        "user": { "id": a.user_id, "name": a.name, "email": a.email, "position": a.position },
        "role": a.role,
        "merchant": a.merchant.as_ref().map(|m| json!({
            "id": m.id, "store_name": m.store_name, "cnpj": m.cnpj, "status": m.status,
        })),
        "csrf_token": a.csrf_token,
        "session_expires_at": format_instant(a.expires_at),
    })
}

fn with_cookie(mut res: Response, cookie: &str) -> ApiResult<Response> {
    let value = HeaderValue::from_str(cookie).map_err(ApiError::internal)?;
    res.headers_mut().append(header::SET_COOKIE, value);
    Ok(res)
}

/// Creates a session row and returns the raw id (for the cookie) and its CSRF token.
async fn create_session(
    tx: &mut sqlx::PgConnection,
    user_id: &str,
    remember_me: bool,
    now: OffsetDateTime,
) -> ApiResult<(String, String, OffsetDateTime)> {
    let token = security::token()?;
    let csrf = security::token()?;
    let ttl = if remember_me {
        REMEMBER_ME_TIMEOUT
    } else {
        ABSOLUTE_TIMEOUT
    };
    let expires_at = now
        .checked_add(ttl)
        .ok_or_else(|| ApiError::internal("expiry overflow"))?;
    sqlx::query!(
        "INSERT INTO sessions (id_hash, user_id, csrf_token, remember_me, created_at, last_seen_at, expires_at)
         VALUES (sha256(convert_to($1, 'UTF8')), $2, $3, $4, $5, $5, $6)",
        token,
        user_id,
        csrf,
        remember_me,
        now,
        expires_at
    )
    .execute(&mut *tx)
    .await?;
    Ok((token, csrf, expires_at))
}

fn cookie_max_age(remember_me: bool) -> Option<i64> {
    remember_me.then(|| REMEMBER_ME_TIMEOUT.whole_seconds())
}

/// `POST /v1/session`.
pub async fn login(
    State(state): State<AppState>,
    _origin: AllowedOrigin,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    Body(req): Body<LoginRequest>,
) -> ApiResult<Response> {
    let mut check = Check::default();
    let email = check.required("email", req.email.as_deref().map(input::email));
    let email = match email {
        Some(Some(e)) => Some(e),
        Some(None) => {
            check.fail("email", "Digite um e-mail válido.");
            None
        }
        None => None,
    };
    let password = check.required("password", req.password);
    if password.as_ref().is_some_and(|p| p.chars().count() > 128) {
        check.fail("password", "A senha tem no máximo 128 caracteres.");
    }
    check.finish()?;
    let (Some(email), Some(password)) = (email, password) else {
        return Err(ApiError::internal("validated login"));
    };

    let account_key = format!("login:{email}|{ip}");
    let ip_key = format!("login-ip:{ip}");
    for (key, max) in [
        (&account_key, LOGIN_MAX_PER_ACCOUNT_IP),
        (&ip_key, LOGIN_MAX_PER_IP),
    ] {
        if let Some(retry_after) = state.limiter.blocked(key, max, LOGIN_WINDOW) {
            return Err(ApiError::TooManyRequests { retry_after });
        }
    }

    let user = sqlx::query!(
        r#"SELECT u.id, u.role, u.password_hash, m.status AS "merchant_status?"
           FROM users u LEFT JOIN merchants m ON m.id = u.merchant_id
           WHERE u.email = $1"#,
        email
    )
    .fetch_optional(&state.db)
    .await?;
    let stored = user.as_ref().map(|u| u.password_hash.clone());
    if !verify_password(password, stored).await? {
        state.limiter.hit(&account_key, LOGIN_WINDOW);
        state.limiter.hit(&ip_key, LOGIN_WINDOW);
        return Err(ApiError::InvalidCredentials);
    }
    let Some(user) = user else {
        return Err(ApiError::InvalidCredentials);
    };
    state.limiter.clear(&account_key);
    if user.role == "merchant" {
        let status = user.merchant_status.unwrap_or_default();
        if status != "active" {
            return Err(ApiError::MerchantNotActive { status });
        }
    }

    let remember_me = req.remember_me.unwrap_or(false) && user.role == "merchant";
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    // A new id on every login; a session presented with the request is revoked.
    if let Some(old) = security::read_cookie(&headers, state.config.cookie_name()) {
        sqlx::query!(
            "DELETE FROM sessions WHERE id_hash = sha256(convert_to($1, 'UTF8'))",
            old
        )
        .execute(&mut *tx)
        .await?;
    }
    let (token, _, _) = create_session(&mut tx, &user.id, remember_me, now).await?;
    tx.commit().await?;

    let authed = Authed::load(&state, token.clone()).await?;
    let cookie = security::session_cookie(
        state.config.cookie_name(),
        &token,
        state.config.cookie_secure,
        cookie_max_age(remember_me),
    );
    with_cookie(Json(me_json(&authed)).into_response(), &cookie)
}

/// `DELETE /v1/session`.
pub async fn logout(State(state): State<AppState>, authed: Authed) -> ApiResult<Response> {
    sqlx::query!(
        "DELETE FROM sessions WHERE id_hash = sha256(convert_to($1, 'UTF8'))",
        authed.token
    )
    .execute(&state.db)
    .await?;
    let cookie = security::clear_cookie(state.config.cookie_name(), state.config.cookie_secure);
    with_cookie(StatusCode::NO_CONTENT.into_response(), &cookie)
}

/// `GET /v1/me`.
pub async fn me(authed: Authed) -> Json<Value> {
    Json(me_json(&authed))
}

#[derive(Deserialize)]
pub struct ChangePassword {
    current_password: Option<String>,
    new_password: Option<String>,
}

/// `PUT /v1/me/password`: rotates this session and revokes every other one.
pub async fn change_password(
    State(state): State<AppState>,
    authed: Authed,
    Body(req): Body<ChangePassword>,
) -> ApiResult<Response> {
    if authed.role != "merchant" {
        return Err(ApiError::Forbidden);
    }
    let key = format!("password-change:{}", authed.user_id);
    if let Some(retry_after) = state.limiter.blocked(&key, 5, LOGIN_WINDOW) {
        return Err(ApiError::TooManyRequests { retry_after });
    }
    let mut check = Check::default();
    let current = check.required("current_password", req.current_password);
    if current.as_ref().is_some_and(|p| p.chars().count() > 128) {
        check.fail("current_password", "A senha tem no máximo 128 caracteres.");
    }
    let new = check.required("new_password", req.new_password);
    if let Some(problem) = new.as_deref().and_then(input::password_problem) {
        check.fail("new_password", problem);
    }
    check.finish()?;
    let (Some(current), Some(new)) = (current, new) else {
        return Err(ApiError::internal("validated password change"));
    };

    let row = sqlx::query!(
        "SELECT u.password_hash, s.remember_me FROM users u
         JOIN sessions s ON s.user_id = u.id
         WHERE u.id = $1 AND s.id_hash = sha256(convert_to($2, 'UTF8'))",
        authed.user_id,
        authed.token
    )
    .fetch_one(&state.db)
    .await?;
    if !verify_password(current, Some(row.password_hash)).await? {
        state.limiter.hit(&key, LOGIN_WINDOW);
        return Err(ApiError::field(
            "current_password",
            "A senha atual não confere.",
        ));
    }
    let hash = security::hash_password(new).await?;
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "UPDATE users SET password_hash = $2, password_changed_at = $3 WHERE id = $1",
        authed.user_id,
        hash,
        now
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM sessions WHERE user_id = $1", authed.user_id)
        .execute(&mut *tx)
        .await?;
    let (token, _, _) = create_session(&mut tx, &authed.user_id, row.remember_me, now).await?;
    tx.commit().await?;
    state.limiter.clear(&key);

    let cookie = security::session_cookie(
        state.config.cookie_name(),
        &token,
        state.config.cookie_secure,
        cookie_max_age(row.remember_me),
    );
    with_cookie(StatusCode::NO_CONTENT.into_response(), &cookie)
}

#[derive(Deserialize)]
pub struct ResetRequest {
    email: Option<String>,
}

/// `POST /v1/password-resets`: always `202`, whether the e-mail exists or not.
pub async fn request_reset(
    State(state): State<AppState>,
    _origin: AllowedOrigin,
    ClientIp(ip): ClientIp,
    Body(req): Body<ResetRequest>,
) -> ApiResult<StatusCode> {
    state
        .limiter
        .take(&format!("reset-ip:{ip}"), 10, LOGIN_WINDOW)?;
    let mut check = Check::default();
    let email = check.required("email", req.email).and_then(|e| {
        let valid = input::email(&e);
        if valid.is_none() {
            check.fail("email", "Digite um e-mail válido.");
        }
        valid
    });
    check.finish()?;
    let Some(email) = email else {
        return Err(ApiError::internal("validated reset"));
    };
    state
        .limiter
        .take(&format!("reset-email:{email}"), 3, LOGIN_WINDOW)?;

    let user_id = sqlx::query_scalar!("SELECT id FROM users WHERE email = $1", email)
        .fetch_optional(&state.db)
        .await?;
    if let Some(user_id) = user_id {
        let token = security::token()?;
        let now = state.clock.now();
        let expires_at = now
            .checked_add(RESET_TTL)
            .ok_or_else(|| ApiError::internal("expiry overflow"))?;
        let mut tx = state.db.begin().await?;
        // A new request invalidates the previous token.
        sqlx::query!("DELETE FROM password_resets WHERE user_id = $1", user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query!(
            "INSERT INTO password_resets (token_hash, user_id, created_at, expires_at)
             VALUES (sha256(convert_to($1, 'UTF8')), $2, $3, $4)",
            token,
            user_id,
            now,
            expires_at
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if state.config.dev_mail_log {
            // No e-mail transport yet. DEV_MAIL_LOG is for local development only.
            eprintln!(
                "dev-mail: password reset for {user_id}: {}/redefinir-senha#token={token}",
                state.config.portal_url
            );
        }
    }
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
pub struct ResetConfirmation {
    token: Option<String>,
    new_password: Option<String>,
}

/// `POST /v1/password-resets/confirmation`: burns the token and revokes every session.
pub async fn confirm_reset(
    State(state): State<AppState>,
    _origin: AllowedOrigin,
    ClientIp(ip): ClientIp,
    Body(req): Body<ResetConfirmation>,
) -> ApiResult<StatusCode> {
    state
        .limiter
        .take(&format!("reset-confirm:{ip}"), 10, LOGIN_WINDOW)?;
    let mut check = Check::default();
    let token = check.required("token", req.token);
    if token
        .as_ref()
        .is_some_and(|t| !(32..=128).contains(&t.len()))
    {
        check.fail("token", "Link inválido.");
    }
    let new = check.required("new_password", req.new_password);
    if let Some(problem) = new.as_deref().and_then(input::password_problem) {
        check.fail("new_password", problem);
    }
    check.finish()?;
    let (Some(token), Some(new)) = (token, new) else {
        return Err(ApiError::internal("validated reset confirmation"));
    };

    let hash = security::hash_password(new).await?;
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    let user_id = sqlx::query_scalar!(
        "UPDATE password_resets SET used_at = $2
         WHERE token_hash = sha256(convert_to($1, 'UTF8')) AND used_at IS NULL AND expires_at > $2
         RETURNING user_id",
        token,
        now
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::ResetTokenInvalid)?;
    sqlx::query!(
        "UPDATE users SET password_hash = $2, password_changed_at = $3 WHERE id = $1",
        user_id,
        hash,
        now
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM sessions WHERE user_id = $1", user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
