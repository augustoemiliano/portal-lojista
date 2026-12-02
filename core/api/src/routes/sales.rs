//! `GET /v1/sales` and `GET /v1/sales/{sale_id}`.

use axum::Json;
use axum::extract::{Path, State};
use domain::Bp;
use domain::Cents;
use domain::sale::{Sale, sale_status};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::input::{self, Check, Params, format_date, format_instant, parse_date};
use crate::model::{self, InstallmentFilter};
use crate::routes::receivables::add_days;
use crate::session::Merchant;

/// Longest explicit period (`from`/`to`).
const MAX_PERIOD_DAYS: i64 = 366;

/// Keyset cursor: `<sold_at unix micros>|<sale id>` of the last row of the page.
fn parse_cursor(raw: &str) -> Option<(OffsetDateTime, String)> {
    let (micros, id) = raw.split_once('|')?;
    let micros: i128 = micros.parse().ok()?;
    let at = OffsetDateTime::from_unix_timestamp_nanos(micros.checked_mul(1000)?).ok()?;
    Some((at, id.to_owned()))
}

fn make_cursor(at: OffsetDateTime, id: &str) -> String {
    let micros = at.unix_timestamp_nanos().checked_div(1000).unwrap_or(0);
    input::encode_cursor(&format!("{micros}|{id}"))
}

/// `GET /v1/sales`: newest first; `summary` and `days` cover the whole filtered period.
pub async fn list(
    State(state): State<AppState>,
    merchant: Merchant,
    params: Params,
) -> ApiResult<Json<Value>> {
    let today = state.clock.today();
    let mut check = Check::default();
    let (from, to) = match (params.get("from"), params.get("to")) {
        // An explicit period wins over the `period` shortcut.
        (Some(f), Some(t)) => {
            let (f, t) = (parse_date(f), parse_date(t));
            if f.is_none() {
                check.fail("from", "Use uma data no formato AAAA-MM-DD.");
            }
            if t.is_none() {
                check.fail("to", "Use uma data no formato AAAA-MM-DD.");
            }
            let (f, t) = (f.unwrap_or(today), t.unwrap_or(today));
            match i64::from(t.to_julian_day()).checked_sub(i64::from(f.to_julian_day())) {
                Some(d) if d < 0 => check.fail("to", "A data final vem antes da inicial."),
                Some(d) if d >= MAX_PERIOD_DAYS => {
                    check.fail("to", "Escolha um período de até 366 dias.")
                }
                _ => {}
            }
            (f, t)
        }
        (Some(_), None) => {
            check.fail("to", "Envie também a data final.");
            (today, today)
        }
        (None, Some(_)) => {
            check.fail("from", "Envie também a data inicial.");
            (today, today)
        }
        (None, None) => match params.get("period").unwrap_or("today") {
            "today" => (today, today),
            "last_7_days" => (add_days(today, -6)?, today),
            "this_month" => (today.replace_day(1).map_err(ApiError::internal)?, today),
            _ => {
                check.fail("period", "Use today, last_7_days ou this_month.");
                (today, today)
            }
        },
    };
    let method = params.get("payment_method");
    if method.is_some_and(|m| model::parse_method(m).is_none()) {
        check.fail("payment_method", "Use credit, debit ou pix.");
    }
    let amount = params.get("amount");
    if amount
        .is_some_and(|a| a.is_empty() || a.len() > 12 || !a.bytes().all(|b| b.is_ascii_digit()))
    {
        check.fail("amount", "Digite só números (até 12).");
    }
    let limit = input::limit(&params, &mut check);
    let cursor = input::decode_cursor(&params, &mut check).map(|c| {
        let parsed = parse_cursor(&c);
        if parsed.is_none() {
            check.fail("cursor", "Cursor inválido.");
        }
        parsed
    });
    check.finish()?;
    let (after_at, after_id) = match cursor.flatten() {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    let mid = &merchant.merchant_id;

    let rows = sqlx::query!(
        r#"SELECT id, sold_at, brand, payment_method, installment_count, gross, fee_bp, fee, net
           FROM sales
           WHERE merchant_id = $1 AND sale_date BETWEEN $2 AND $3
             AND ($4::text IS NULL OR payment_method = $4)
             AND ($5::text IS NULL OR gross::text LIKE '%' || $5 || '%' OR net::text LIKE '%' || $5 || '%')
             AND ($6::timestamptz IS NULL OR (sold_at, id) < ($6, $7::text))
           ORDER BY sold_at DESC, id DESC
           LIMIT $8"#,
        mid,
        from,
        to,
        method,
        amount,
        after_at,
        after_id,
        limit.saturating_add(1)
    )
    .fetch_all(&state.db)
    .await?;
    let days = sqlx::query!(
        r#"SELECT sale_date, count(*) AS "count!", sum(gross)::bigint AS "gross!", sum(net)::bigint AS "net!"
           FROM sales
           WHERE merchant_id = $1 AND sale_date BETWEEN $2 AND $3
             AND ($4::text IS NULL OR payment_method = $4)
             AND ($5::text IS NULL OR gross::text LIKE '%' || $5 || '%' OR net::text LIKE '%' || $5 || '%')
           GROUP BY sale_date ORDER BY sale_date DESC"#,
        mid,
        from,
        to,
        method,
        amount
    )
    .fetch_all(&state.db)
    .await?;

    let page_len = usize::try_from(limit).unwrap_or(20);
    let next_cursor = (rows.len() > page_len)
        .then(|| rows.get(page_len.saturating_sub(1)))
        .flatten()
        .map(|r| make_cursor(r.sold_at, &r.id));
    let data: Vec<Value> = rows
        .iter()
        .take(page_len)
        .map(|r| {
            json!({
                "id": r.id, "sold_at": format_instant(r.sold_at), "brand": r.brand,
                "payment_method": r.payment_method, "installment_count": r.installment_count,
                "gross": r.gross, "fee_bp": r.fee_bp, "fee": r.fee, "net": r.net,
            })
        })
        .collect();
    let count = days
        .iter()
        .try_fold(0i64, |acc, d| acc.checked_add(d.count));
    let gross = Cents::sum(days.iter().map(|d| Cents::new(d.gross)))?;
    let net = Cents::sum(days.iter().map(|d| Cents::new(d.net)))?;
    Ok(Json(json!({
        "today": format_date(today),
        "period": { "from": format_date(from), "to": format_date(to) },
        "summary": { "count": count, "gross": gross.get(), "net": net.get() },
        "days": days.iter().map(|d| json!({
            "date": format_date(d.sale_date), "count": d.count, "gross": d.gross, "net": d.net,
        })).collect::<Vec<_>>(),
        "data": data,
        "next_cursor": next_cursor,
    })))
}

/// `GET /v1/sales/{sale_id}`. `404` for a sale of another merchant, as for a missing one.
pub async fn detail(
    State(state): State<AppState>,
    merchant: Merchant,
    Path(sale_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let mid = &merchant.merchant_id;
    let s = sqlx::query!(
        r#"SELECT s.id, s.sold_at, s.sale_date, s.brand, s.payment_method, s.product,
                  s.installment_count, s.gross, s.fee_bp, s.fee, s.net, s.rate_table_version_id,
                  v.rate_table_id, v.effective_from, t.name AS rate_table_name,
                  EXISTS (SELECT 1 FROM ledger_entries l WHERE l.sale_id = s.id) AS "has_ledger_entries!"
           FROM sales s
           JOIN rate_table_versions v ON v.id = s.rate_table_version_id
           JOIN rate_tables t ON t.id = v.rate_table_id
           WHERE s.id = $1 AND s.merchant_id = $2"#,
        sale_id,
        mid
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;

    let today = state.clock.today();
    let brand = model::brand(&s.brand)?;
    let product = model::product(&s.product)?;
    let fee_bp = model::bp(s.fee_bp)?;

    let sale_table = model::load_rate_table(&state.db, &s.rate_table_id).await?;
    let version = sale_table
        .table
        .versions()
        .iter()
        .find(|v| v.id == s.rate_table_version_id)
        .ok_or_else(|| ApiError::internal("sale version not in its table"))?;
    let fee_matches_table = version.rates.fee_bp(product, brand.group())? == fee_bp;
    let current = model::load_rate_table(&state.db, &merchant.rate_table_id).await?;
    let current_fee_bp: Bp = current
        .table
        .version_at(today)?
        .rates
        .fee_bp(product, brand.group())?;

    let rows = model::load_installments(
        &state.db,
        mid,
        InstallmentFilter {
            sale_id: Some(&s.id),
            ..Default::default()
        },
    )
    .await?;
    let sale = Sale {
        id: s.id.clone(),
        sale_date: s.sale_date,
        brand,
        payment_method: model::method(&s.payment_method)?,
        product,
        installment_count: model::count(s.installment_count)?,
        gross: Cents::new(s.gross),
        fee_bp,
        fee: Cents::new(s.fee),
        net: Cents::new(s.net),
        rate_table_version_id: s.rate_table_version_id.clone(),
        installments: rows.iter().map(|r| r.inst.clone()).collect(),
    };
    let statuses: Vec<_> = sale.installments.iter().map(|i| i.status).collect();

    Ok(Json(json!({
        "id": s.id,
        "sold_at": format_instant(s.sold_at),
        "sale_date": format_date(s.sale_date),
        "is_today": s.sale_date == today,
        "brand": s.brand,
        "payment_method": s.payment_method,
        "installment_count": s.installment_count,
        "gross": s.gross,
        "fee_bp": s.fee_bp,
        "fee": s.fee,
        "net": s.net,
        "status": model::sale_status_str(sale_status(&statuses)),
        "product": s.product,
        "settlement": model::settlement_str(product.settlement()),
        "fee_matches_table": fee_matches_table,
        "current_fee_bp": current_fee_bp.get(),
        "rate_table_version": {
            "id": s.rate_table_version_id,
            "rate_table_id": s.rate_table_id,
            "rate_table_name": s.rate_table_name,
            "effective_from": format_date(s.effective_from),
            "effective_to": sale_table.table.effective_to(&version.id).map(format_date),
        },
        "remainder_in_first_installment": sale.remainder_in_first_installment(),
        "has_ledger_entries": s.has_ledger_entries,
        "installments": rows.iter().map(|r| json!({
            "id": r.id,
            "number": r.inst.id.number,
            "due_date": format_date(r.inst.due_date),
            "status": model::status_str(r.inst.status),
            "gross": r.inst.gross.get(),
            "fee": r.inst.fee.get(),
            "net": r.inst.net.get(),
            "anticipation_id": r.anticipation_id,
        })).collect::<Vec<_>>(),
    })))
}
