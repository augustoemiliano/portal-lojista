//! Anticipation: what can be anticipated, simulate (10 minutes), confirm (idempotent) and
//! the history. Prices and status changes come from `domain::anticipation`; the ledger
//! postings from `domain::ledger`.

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use domain::anticipation::{
    self, Selection, SimulatedInstallment, Simulation, days_ahead, is_anticipatable,
};
use domain::ledger::{EntryKind, Ledger, LedgerEntry};
use domain::{Bp, Cents, DomainError};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Date, Duration, OffsetDateTime};

use crate::AppState;
use crate::error::{ApiError, ApiResult, FieldError};
use crate::input::{self, Body, Check, Params, format_date, format_instant, parse_date};
use crate::model::{self, InstallmentFilter};
use crate::security;
use crate::session::Merchant;

const SIMULATION_TTL: Duration = Duration::minutes(10);

/// `GET /v1/anticipations/installments`: every anticipatable installment, ascending by due
/// date; `days` covers the whole set.
pub async fn installments(
    State(state): State<AppState>,
    merchant: Merchant,
    params: Params,
) -> ApiResult<Json<Value>> {
    let mut check = Check::default();
    let limit = input::limit(&params, &mut check);
    let after = input::decode_cursor(&params, &mut check);
    check.finish()?;
    let today = state.clock.today();
    let rows: Vec<_> = model::load_installments(
        &state.db,
        &merchant.merchant_id,
        InstallmentFilter {
            status: Some("expected"),
            ..Default::default()
        },
    )
    .await?
    .into_iter()
    .filter(|r| is_anticipatable(&r.inst, today))
    .collect();

    let mut days: Vec<(Date, usize, Cents)> = vec![];
    for r in &rows {
        match days.last_mut() {
            Some((d, n, total)) if *d == r.inst.due_date => {
                *n = n.saturating_add(1);
                *total = total.checked_add(r.inst.net)?;
            }
            _ => days.push((r.inst.due_date, 1, r.inst.net)),
        }
    }
    let start = match after {
        None => 0,
        Some(id) => rows
            .iter()
            .position(|r| r.id == id)
            .and_then(|p| p.checked_add(1))
            .ok_or_else(|| ApiError::field("cursor", "Cursor inválido."))?,
    };
    let page_len = usize::try_from(limit).unwrap_or(20);
    let page: Vec<_> = rows.iter().skip(start).take(page_len).collect();
    let has_more = rows.len() > start.saturating_add(page_len);
    let next_cursor = has_more
        .then(|| page.last())
        .flatten()
        .map(|r| input::encode_cursor(&r.id));
    Ok(Json(json!({
        "days": days.iter().map(|(d, n, total)| Ok(json!({
            "date": format_date(*d),
            "days_ahead": days_ahead(today, *d)?,
            "installment_count": n,
            "total_net": total.get(),
        }))).collect::<ApiResult<Vec<_>>>()?,
        "data": page.iter().map(|r| r.json(today)).collect::<Vec<_>>(),
        "next_cursor": next_cursor,
    })))
}

#[derive(Deserialize)]
pub struct SimulationRequest {
    mode: Option<String>,
    installment_ids: Option<Vec<String>>,
    dates: Option<Vec<String>>,
    until: Option<String>,
}

fn simulation_json(
    id: &str,
    expires_at: OffsetDateTime,
    sim: &Simulation,
    ids: &HashMap<(String, u32), String>,
) -> Value {
    json!({
        "id": id,
        "expires_at": format_instant(expires_at),
        "monthly_rate_bp": sim.monthly_rate_bp.get(),
        "installment_count": sim.installment_count,
        "face_value": sim.face_value.get(),
        "cost": sim.cost.get(),
        "net": sim.net.get(),
        "days_ahead_min": sim.days_ahead_min,
        "days_ahead_max": sim.days_ahead_max,
        "installments": sim.installments.iter().map(|i| json!({
            "installment_id": ids.get(&(i.installment_id.sale_id.clone(), i.installment_id.number)),
            "due_date": format_date(i.due_date),
            "days_ahead": i.days_ahead,
            "face_value": i.face_value.get(),
            "cost": i.cost.get(),
            "net": i.net.get(),
        })).collect::<Vec<_>>(),
    })
}

/// `POST /v1/anticipations/simulations`: creates a simulation valid for 10 minutes.
pub async fn simulate(
    State(state): State<AppState>,
    merchant: Merchant,
    Body(req): Body<SimulationRequest>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let mut check = Check::default();
    let mode = check.required("mode", req.mode);
    let mut ids: Vec<String> = vec![];
    let mut selection = None;
    let field = match mode.as_deref() {
        Some("installments") => {
            match req.installment_ids {
                Some(list) if (1..=500).contains(&list.len()) => {
                    for (i, id) in list.into_iter().enumerate() {
                        if id.is_empty() || id.len() > 64 {
                            check.fail(&format!("installment_ids[{i}]"), "Parcela inválida.");
                        } else if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
                _ => check.fail("installment_ids", "Escolha de 1 a 500 parcelas."),
            }
            "installment_ids"
        }
        Some("days") => {
            match req.dates {
                Some(list) if (1..=60).contains(&list.len()) => {
                    let mut dates = vec![];
                    for (i, d) in list.iter().enumerate() {
                        match parse_date(d) {
                            Some(d) => dates.push(d),
                            None => check.fail(&format!("dates[{i}]"), "Data inválida."),
                        }
                    }
                    selection = Some(Selection::Days(dates));
                }
                _ => check.fail("dates", "Escolha de 1 a 60 dias."),
            }
            "dates"
        }
        Some("until") => {
            match req.until.as_deref().and_then(parse_date) {
                Some(d) => selection = Some(Selection::Until(d)),
                None => check.fail("until", "Use uma data no formato AAAA-MM-DD."),
            }
            "until"
        }
        Some(_) => {
            check.fail("mode", "Use installments, days ou until.");
            "mode"
        }
        None => "mode",
    };
    check.finish()?;

    let today = state.clock.today();
    let mid = &merchant.merchant_id;
    let rows = model::load_installments(
        &state.db,
        mid,
        InstallmentFilter {
            status: Some("expected"),
            ids: (!ids.is_empty()).then_some(ids.as_slice()),
            ..Default::default()
        },
    )
    .await?;
    let by_api_id: HashMap<&str, &model::InstallmentRow> =
        rows.iter().map(|r| (r.id.as_str(), r)).collect();
    let not_anticipatable = |i: usize| {
        ApiError::Validation(vec![FieldError::new(
            format!("installment_ids[{i}]"),
            "Esta parcela não pode ser antecipada.",
        )])
    };
    if !ids.is_empty() {
        let mut picked = vec![];
        for (i, id) in ids.iter().enumerate() {
            let row = by_api_id
                .get(id.as_str())
                .ok_or_else(|| not_anticipatable(i))?;
            picked.push(row.inst.id.clone());
        }
        selection = Some(Selection::Installments(picked));
    }
    let selection = selection.ok_or_else(|| ApiError::internal("validated selection"))?;
    let back: HashMap<(String, u32), String> = rows
        .iter()
        .map(|r| ((r.inst.id.sale_id.clone(), r.inst.id.number), r.id.clone()))
        .collect();

    let table = model::load_rate_table(&state.db, &merchant.rate_table_id).await?;
    let rate = table.table.version_at(today)?.rates.anticipation_monthly;
    let book: Vec<_> = rows.iter().map(|r| r.inst.clone()).collect();
    let sim = match anticipation::simulate(&book, today, rate, &selection) {
        Ok(sim) => sim,
        Err(DomainError::NotAnticipatable(id)) => {
            let api_id = back.get(&(id.sale_id, id.number));
            let i = ids.iter().position(|x| Some(x) == api_id).unwrap_or(0);
            return Err(not_anticipatable(i));
        }
        Err(DomainError::EmptySelection) => {
            return Err(ApiError::field(
                field,
                "Nenhuma parcela a receber nessa seleção pode ser antecipada.",
            ));
        }
        Err(DomainError::CostNotBelowFaceValue(_)) => {
            return Err(ApiError::field(
                field,
                "O custo levaria o valor inteiro de alguma parcela. Escolha parcelas mais próximas.",
            ));
        }
        Err(other) => return Err(other.into()),
    };

    let id = security::new_id("sim")?;
    let now = state.clock.now();
    let expires_at = now
        .checked_add(SIMULATION_TTL)
        .ok_or_else(|| ApiError::internal("expiry overflow"))?;
    let mut tx = state.db.begin().await?;
    // Expired simulations are simply discarded.
    sqlx::query!(
        "DELETE FROM simulations WHERE merchant_id = $1 AND expires_at < $2",
        mid,
        now
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO simulations (id, merchant_id, created_at, expires_at, today, monthly_rate_bp)
         VALUES ($1, $2, $3, $4, $5, $6)",
        id,
        mid,
        now,
        expires_at,
        today,
        model::bp_i32(rate)?
    )
    .execute(&mut *tx)
    .await?;
    for item in &sim.installments {
        let installment_id = back
            .get(&(
                item.installment_id.sale_id.clone(),
                item.installment_id.number,
            ))
            .ok_or_else(|| ApiError::internal("simulated installment without id"))?;
        sqlx::query!(
            "INSERT INTO simulation_items (simulation_id, installment_id, due_date, days_ahead, face_value, cost, net)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            id,
            installment_id,
            item.due_date,
            i32::try_from(item.days_ahead).map_err(ApiError::internal)?,
            item.face_value.get(),
            item.cost.get(),
            item.net.get()
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(simulation_json(&id, expires_at, &sim, &back)),
    ))
}

#[derive(Deserialize)]
pub struct ConfirmRequest {
    simulation_id: Option<String>,
}

struct AnticipationRow {
    id: String,
    created_at: OffsetDateTime,
    credited_on: Date,
    installment_count: i32,
    face_value: i64,
    cost: i64,
    net: i64,
    monthly_rate_bp: i32,
    status: String,
}

fn anticipation_json(a: &AnticipationRow) -> Value {
    json!({
        "id": a.id,
        "created_at": format_instant(a.created_at),
        "credited_on": format_date(a.credited_on),
        "installment_count": a.installment_count,
        "face_value": a.face_value,
        "cost": a.cost,
        "net": a.net,
        "monthly_rate_bp": a.monthly_rate_bp,
        "status": a.status,
    })
}

fn stale() -> ApiError {
    ApiError::Conflict {
        kind: "simulation-stale",
        title: "A simulação não vale mais",
        detail: Some(
            "Algumas parcelas mudaram desde a simulação. Simule de novo para ver o custo atualizado.",
        ),
    }
}

/// `1,99%`.
fn percent(bp: Bp) -> String {
    let v = bp.get();
    format!(
        "{},{:02}%",
        v.checked_div(100).unwrap_or(0),
        v.checked_rem(100).unwrap_or(0)
    )
}

/// `POST /v1/anticipations`: confirms a simulation. All installments are anticipated and the
/// ledger is posted in one transaction, under a lock on the merchant row.
pub async fn confirm(
    State(state): State<AppState>,
    merchant: Merchant,
    headers: HeaderMap,
    Body(req): Body<ConfirmRequest>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let mut check = Check::default();
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| uuid::Uuid::parse_str(v).ok());
    if key.is_none() {
        check.fail(
            "Idempotency-Key",
            "Envie um UUID no cabeçalho Idempotency-Key.",
        );
    }
    let simulation_id = check.required("simulation_id", req.simulation_id);
    if simulation_id.as_ref().is_some_and(|s| s.len() > 64) {
        check.fail("simulation_id", "Simulação inválida.");
    }
    check.finish()?;
    let (Some(key), Some(simulation_id)) = (key, simulation_id) else {
        return Err(ApiError::internal("validated confirmation"));
    };
    let mid = &merchant.merchant_id;
    let now = state.clock.now();
    let today = state.clock.today();

    let mut tx = state.db.begin().await?;
    sqlx::query!("SELECT id FROM merchants WHERE id = $1 FOR UPDATE", mid)
        .fetch_one(&mut *tx)
        .await?;

    // Idempotency: same key and same body returns the original result.
    let previous = sqlx::query!(
        r#"SELECT id, created_at, credited_on, installment_count, face_value, cost, net,
                  monthly_rate_bp, status, simulation_id AS "simulation_id!"
           FROM anticipations WHERE merchant_id = $1 AND idempotency_key = $2"#,
        mid,
        key
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(p) = previous {
        if p.simulation_id != simulation_id {
            return Err(ApiError::Unprocessable {
                kind: "idempotency-key-reused",
                title: "Esta chave já foi usada em outra confirmação",
                errors: vec![FieldError::new(
                    "Idempotency-Key",
                    "Gere uma chave nova para uma nova confirmação.",
                )],
            });
        }
        let row = AnticipationRow {
            id: p.id,
            created_at: p.created_at,
            credited_on: p.credited_on,
            installment_count: p.installment_count,
            face_value: p.face_value,
            cost: p.cost,
            net: p.net,
            monthly_rate_bp: p.monthly_rate_bp,
            status: p.status,
        };
        return Ok((StatusCode::CREATED, Json(anticipation_json(&row))));
    }

    let sim = sqlx::query!(
        "SELECT expires_at, today, monthly_rate_bp FROM simulations WHERE id = $1 AND merchant_id = $2",
        simulation_id,
        mid
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if sim.expires_at <= now || sim.today != today {
        return Err(stale());
    }
    let items = sqlx::query!(
        "SELECT installment_id, due_date, days_ahead, face_value, cost, net
         FROM simulation_items WHERE simulation_id = $1 ORDER BY due_date, installment_id",
        simulation_id
    )
    .fetch_all(&mut *tx)
    .await?;
    let item_ids: Vec<String> = items.iter().map(|i| i.installment_id.clone()).collect();
    let rows = model::load_installments(
        &mut *tx,
        mid,
        InstallmentFilter {
            ids: Some(&item_ids),
            ..Default::default()
        },
    )
    .await?;
    let by_id: HashMap<&str, &model::InstallmentRow> =
        rows.iter().map(|r| (r.id.as_str(), r)).collect();

    let mut simulated = vec![];
    for i in &items {
        let row = by_id.get(i.installment_id.as_str()).ok_or_else(stale)?;
        simulated.push(SimulatedInstallment {
            installment_id: row.inst.id.clone(),
            due_date: i.due_date,
            days_ahead: i64::from(i.days_ahead),
            face_value: Cents::new(i.face_value),
            cost: Cents::new(i.cost),
            net: Cents::new(i.net),
        });
    }
    let simulation = Simulation {
        today: sim.today,
        monthly_rate_bp: model::bp(sim.monthly_rate_bp)?,
        installment_count: simulated.len(),
        face_value: Cents::sum(simulated.iter().map(|s| s.face_value))?,
        cost: Cents::sum(simulated.iter().map(|s| s.cost))?,
        net: Cents::sum(simulated.iter().map(|s| s.net))?,
        days_ahead_min: simulated.iter().map(|s| s.days_ahead).min().unwrap_or(0),
        days_ahead_max: simulated.iter().map(|s| s.days_ahead).max().unwrap_or(0),
        installments: simulated,
    };
    let mut book: Vec<_> = rows.iter().map(|r| r.inst.clone()).collect();
    let done = match anticipation::confirm(&mut book, &simulation) {
        Ok(done) => done,
        Err(DomainError::SimulationStale(_)) => return Err(stale()),
        Err(other) => return Err(other.into()),
    };

    let count = i32::try_from(done.installment_count).map_err(ApiError::internal)?;
    let row = AnticipationRow {
        id: security::new_id("ant")?,
        created_at: now,
        credited_on: done.credited_on,
        installment_count: count,
        face_value: done.face_value.get(),
        cost: done.cost.get(),
        net: done.net.get(),
        monthly_rate_bp: model::bp_i32(done.monthly_rate_bp)?,
        status: "simulated".into(),
    };
    sqlx::query!(
        "INSERT INTO anticipations (id, merchant_id, created_at, credited_on, installment_count,
             face_value, cost, net, monthly_rate_bp, status, idempotency_key, simulation_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        row.id,
        mid,
        row.created_at,
        row.credited_on,
        row.installment_count,
        row.face_value,
        row.cost,
        row.net,
        row.monthly_rate_bp,
        row.status,
        key,
        simulation_id
    )
    .execute(&mut *tx)
    .await?;
    let updated = sqlx::query!(
        "UPDATE installments SET status = 'anticipated', anticipation_id = $3
         WHERE merchant_id = $1 AND id = ANY($2) AND status = 'expected'",
        mid,
        &item_ids,
        row.id
    )
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() != u64::try_from(item_ids.len()).map_err(ApiError::internal)? {
        return Err(stale());
    }

    // Ledger: credit of the face value and the cost as a fee, after the last entry.
    let last = sqlx::query!(
        "SELECT posted_on, kind, amount, balance_after FROM ledger_entries
         WHERE merchant_id = $1 ORDER BY seq DESC LIMIT 1",
        mid
    )
    .fetch_optional(&mut *tx)
    .await?;
    let mut ledger = match last {
        Some(l) => Ledger::resume(LedgerEntry {
            posted_on: l.posted_on,
            kind: model::kind(&l.kind)?,
            amount: Cents::new(l.amount),
            balance_after: Cents::new(l.balance_after),
        }),
        None => Ledger::new(),
    };
    let skip = ledger.entries().len();
    ledger.post_anticipation(&done)?;
    let plural = if count == 1 { "parcela" } else { "parcelas" };
    for entry in ledger.entries().iter().skip(skip) {
        let (description, detail) = match entry.kind {
            EntryKind::AnticipationFee => (
                "Custo da antecipação".to_owned(),
                format!(
                    "{count} {plural} · {} ao mês",
                    percent(done.monthly_rate_bp)
                ),
            ),
            _ => (
                "Antecipação de recebíveis".to_owned(),
                format!("{count} {plural}"),
            ),
        };
        sqlx::query!(
            "INSERT INTO ledger_entries (merchant_id, posted_on, kind, description, detail, amount,
                 balance_after, anticipation_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            mid,
            entry.posted_on,
            model::kind_str(entry.kind),
            description,
            detail,
            entry.amount.get(),
            entry.balance_after.get(),
            row.id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(anticipation_json(&row))))
}

/// `GET /v1/anticipations`: newest first; `total_cost` covers every anticipation.
pub async fn list(
    State(state): State<AppState>,
    merchant: Merchant,
    params: Params,
) -> ApiResult<Json<Value>> {
    let mut check = Check::default();
    let limit = input::limit(&params, &mut check);
    let cursor = input::decode_cursor(&params, &mut check);
    let after = cursor.and_then(|c| {
        let parsed = c.split_once('|').and_then(|(micros, id)| {
            let nanos = micros.parse::<i128>().ok()?.checked_mul(1000)?;
            Some((
                OffsetDateTime::from_unix_timestamp_nanos(nanos).ok()?,
                id.to_owned(),
            ))
        });
        if parsed.is_none() {
            check.fail("cursor", "Cursor inválido.");
        }
        parsed
    });
    check.finish()?;
    let (after_at, after_id) = after.map_or((None, None), |(a, i)| (Some(a), Some(i)));
    let mid = &merchant.merchant_id;
    let total_cost = sqlx::query_scalar!(
        r#"SELECT coalesce(sum(cost), 0)::bigint AS "total!" FROM anticipations WHERE merchant_id = $1"#,
        mid
    )
    .fetch_one(&state.db)
    .await?;
    let rows = sqlx::query_as!(
        AnticipationRow,
        "SELECT id, created_at, credited_on, installment_count, face_value, cost, net,
                monthly_rate_bp, status
         FROM anticipations
         WHERE merchant_id = $1 AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3::text))
         ORDER BY created_at DESC, id DESC
         LIMIT $4",
        mid,
        after_at,
        after_id,
        limit.saturating_add(1)
    )
    .fetch_all(&state.db)
    .await?;
    let page_len = usize::try_from(limit).unwrap_or(20);
    let next_cursor = (rows.len() > page_len)
        .then(|| rows.get(page_len.saturating_sub(1)))
        .flatten()
        .map(|r| {
            let micros = r
                .created_at
                .unix_timestamp_nanos()
                .checked_div(1000)
                .unwrap_or(0);
            input::encode_cursor(&format!("{micros}|{}", r.id))
        });
    Ok(Json(json!({
        "total_cost": total_cost,
        "data": rows.iter().take(page_len).map(anticipation_json).collect::<Vec<_>>(),
        "next_cursor": next_cursor,
    })))
}
