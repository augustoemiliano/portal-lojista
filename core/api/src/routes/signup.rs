//! Portal sign-up in two steps. The draft id is an unguessable bearer token stored hashed.
//! An e-mail already in use behaves exactly like a new one (no account enumeration).

use std::time::Duration as StdDuration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::input::{self, Body, Check, format_instant};
use crate::security;
use crate::session::{AllowedOrigin, ClientIp};

const DRAFT_TTL: Duration = Duration::hours(24);
const HOUR: StdDuration = StdDuration::from_secs(60 * 60);
const VOLUMES: [&str; 4] = [
    "up_to_20k",
    "from_20k_to_50k",
    "from_50k_to_100k",
    "over_100k",
];

#[derive(Deserialize)]
pub struct StartSignup {
    owner_name: Option<String>,
    email: Option<String>,
    password: Option<String>,
}

struct Draft {
    status: String,
    owner_name: String,
    email: String,
    cnpj: Option<String>,
    store_name: Option<String>,
    monthly_card_volume: Option<String>,
    expires_at: OffsetDateTime,
}

fn signup_json(id: &str, d: &Draft) -> Value {
    let store = match (&d.cnpj, &d.store_name, &d.monthly_card_volume) {
        (Some(cnpj), Some(store_name), Some(volume)) => json!({
            "cnpj": cnpj, "store_name": store_name, "monthly_card_volume": volume,
        }),
        _ => Value::Null,
    };
    json!({
        "id": id,
        "status": d.status,
        "owner_name": d.owner_name,
        "email": d.email,
        "store": store,
        "expires_at": (d.status == "pending_store").then(|| format_instant(d.expires_at)),
    })
}

/// `POST /v1/signups`: step 1.
pub async fn start(
    State(state): State<AppState>,
    _origin: AllowedOrigin,
    ClientIp(ip): ClientIp,
    Body(req): Body<StartSignup>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    state.limiter.take(&format!("signup:{ip}"), 10, HOUR)?;
    let mut check = Check::default();
    let owner_name = check
        .required("owner_name", req.owner_name)
        .map(|n| n.trim().to_owned());
    if owner_name
        .as_ref()
        .is_some_and(|n| !(3..=120).contains(&n.chars().count()))
    {
        check.fail("owner_name", "Digite o nome completo (3 a 120 caracteres).");
    }
    let email = check.required("email", req.email);
    let email = email.and_then(|e| {
        let valid = input::email(&e);
        if valid.is_none() {
            check.fail("email", "Digite um e-mail válido.");
        }
        valid
    });
    let password = check.required("password", req.password);
    if let Some(problem) = password.as_deref().and_then(input::password_problem) {
        check.fail("password", problem);
    }
    check.finish()?;
    let (Some(owner_name), Some(email), Some(password)) = (owner_name, email, password) else {
        return Err(ApiError::internal("validated sign-up"));
    };

    let password_hash = security::hash_password(password).await?;
    let id = format!("sgn_{}", security::random_hex(16)?);
    let now = state.clock.now();
    let expires_at = now
        .checked_add(DRAFT_TTL)
        .ok_or_else(|| ApiError::internal("expiry overflow"))?;
    sqlx::query!(
        "INSERT INTO signups (id_hash, status, owner_name, email, password_hash, created_at, expires_at)
         VALUES (sha256(convert_to($1, 'UTF8')), 'pending_store', $2, $3, $4, $5, $6)",
        id,
        owner_name,
        email,
        password_hash,
        now,
        expires_at
    )
    .execute(&state.db)
    .await?;
    let draft = Draft {
        status: "pending_store".into(),
        owner_name,
        email,
        cnpj: None,
        store_name: None,
        monthly_card_volume: None,
        expires_at,
    };
    Ok((StatusCode::CREATED, Json(signup_json(&id, &draft))))
}

async fn find_draft(state: &AppState, id: &str) -> ApiResult<Draft> {
    if !id.starts_with("sgn_") || id.len() > 64 {
        return Err(ApiError::NotFound);
    }
    let row = sqlx::query!(
        "SELECT status, owner_name, email, cnpj, store_name, monthly_card_volume, expires_at
         FROM signups WHERE id_hash = sha256(convert_to($1, 'UTF8'))",
        id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    if row.status == "pending_store" && row.expires_at <= state.clock.now() {
        return Err(ApiError::NotFound);
    }
    Ok(Draft {
        status: row.status,
        owner_name: row.owner_name,
        email: row.email,
        cnpj: row.cnpj,
        store_name: row.store_name,
        monthly_card_volume: row.monthly_card_volume,
        expires_at: row.expires_at,
    })
}

/// `GET /v1/signups/{signup_id}`: step-1 data, never the password.
pub async fn get(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    state.limiter.take(&format!("signup-read:{ip}"), 60, HOUR)?;
    let draft = find_draft(&state, &id).await?;
    Ok(Json(signup_json(&id, &draft)))
}

#[derive(Deserialize)]
pub struct CompleteSignup {
    cnpj: Option<String>,
    store_name: Option<String>,
    monthly_card_volume: Option<String>,
    terms_accepted: Option<bool>,
}

/// `PUT /v1/signups/{signup_id}/store`: step 2. Creates the merchant `under_review` with
/// the Default rate table. If the e-mail already has an account nothing is created (the
/// owner would get a notice by e-mail) and the answer is the same.
pub async fn complete(
    State(state): State<AppState>,
    _origin: AllowedOrigin,
    ClientIp(ip): ClientIp,
    Path(id): Path<String>,
    Body(req): Body<CompleteSignup>,
) -> ApiResult<Json<Value>> {
    state.limiter.take(&format!("signup:{ip}"), 10, HOUR)?;
    let mut check = Check::default();
    let cnpj = check.required("cnpj", req.cnpj);
    if cnpj.as_deref().is_some_and(|c| !input::cnpj_is_valid(c)) {
        check.fail("cnpj", "CNPJ inválido. Confira os 14 números.");
    }
    let store_name = check
        .required("store_name", req.store_name)
        .map(|n| n.trim().to_owned());
    if store_name
        .as_ref()
        .is_some_and(|n| !(2..=120).contains(&n.chars().count()))
    {
        check.fail("store_name", "Digite o nome da loja (2 a 120 caracteres).");
    }
    let volume = check.required("monthly_card_volume", req.monthly_card_volume);
    if volume.as_deref().is_some_and(|v| !VOLUMES.contains(&v)) {
        check.fail("monthly_card_volume", "Escolha uma faixa de faturamento.");
    }
    if req.terms_accepted != Some(true) {
        check.fail("terms_accepted", "Aceite os termos para continuar.");
    }
    check.finish()?;
    let (Some(cnpj), Some(store_name), Some(volume)) = (cnpj, store_name, volume) else {
        return Err(ApiError::internal("validated sign-up store"));
    };

    let now = state.clock.now();
    let today = state.clock.today();
    let mut tx = state.db.begin().await?;
    let draft = sqlx::query!(
        "SELECT owner_name, email, password_hash FROM signups
         WHERE id_hash = sha256(convert_to($1, 'UTF8'))
           AND status = 'pending_store' AND expires_at > $2
         FOR UPDATE",
        id,
        now
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    let default_table =
        sqlx::query_scalar!("SELECT id FROM rate_tables WHERE is_default AND archived_at IS NULL")
            .fetch_one(&mut *tx)
            .await?;
    let merchant_id = security::new_id("mer")?;
    sqlx::query!(
        "INSERT INTO merchants (id, store_name, legal_name, cnpj, status, signed_up_on,
                                monthly_card_volume, rate_table_id)
         VALUES ($1, $2, $2, $3, 'under_review', $4, $5, $6)",
        merchant_id,
        store_name,
        cnpj,
        today,
        volume,
        default_table
    )
    .execute(&mut *tx)
    .await?;
    let user = sqlx::query_scalar!(
        "INSERT INTO users (id, role, merchant_id, name, email, password_hash, password_changed_at)
         VALUES ($1, 'merchant', $2, $3, $4, $5, $6)
         ON CONFLICT (email) DO NOTHING
         RETURNING id",
        security::new_id("usr")?,
        merchant_id,
        draft.owner_name,
        draft.email,
        draft.password_hash,
        now
    )
    .fetch_optional(&mut *tx)
    .await?;
    let created = user.is_some();
    if !created {
        // The e-mail already has an account: create nothing, answer the same.
        sqlx::query!("DELETE FROM merchants WHERE id = $1", merchant_id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query!(
        "UPDATE signups SET status = 'under_review', cnpj = $2, store_name = $3,
                monthly_card_volume = $4, merchant_id = $5
         WHERE id_hash = sha256(convert_to($1, 'UTF8'))",
        id,
        cnpj,
        store_name,
        volume,
        created.then_some(&merchant_id)
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    if !created && state.config.dev_mail_log {
        eprintln!("dev-mail: sign-up with an e-mail that already has an account (notice sent)");
    }

    let draft = Draft {
        status: "under_review".into(),
        owner_name: draft.owner_name,
        email: draft.email,
        cnpj: Some(cnpj),
        store_name: Some(store_name),
        monthly_card_volume: Some(volume),
        expires_at: now,
    };
    Ok(Json(signup_json(&id, &draft)))
}
