//! `GET /v1/ledger` (statement, newest first) and `GET /v1/ledger/export` (CSV, oldest first).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use time::Date;

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::input::{self, Check, Params, format_date, format_date_br, parse_date};
use crate::session::Merchant;

const MAX_EXPORT_DAYS: i64 = 366;

fn date_param(params: &Params, name: &str, check: &mut Check) -> Option<Date> {
    let raw = params.get(name)?;
    let parsed = parse_date(raw);
    if parsed.is_none() {
        check.fail(name, "Use uma data no formato AAAA-MM-DD.");
    }
    parsed
}

fn days_between(from: Date, to: Date) -> Option<i64> {
    i64::from(to.to_julian_day()).checked_sub(i64::from(from.to_julian_day()))
}

/// `GET /v1/ledger`.
pub async fn list(
    State(state): State<AppState>,
    merchant: Merchant,
    params: Params,
) -> ApiResult<Json<Value>> {
    let today = state.clock.today();
    let mut check = Check::default();
    let from = date_param(&params, "from", &mut check)
        .unwrap_or(today.replace_day(1).map_err(ApiError::internal)?);
    let to = date_param(&params, "to", &mut check).unwrap_or(today);
    if days_between(from, to).is_none_or(|d| d < 0) {
        check.fail("to", "A data final vem antes da inicial.");
    }
    let direction = params.get("direction");
    if direction.is_some_and(|d| d != "credit" && d != "debit") {
        check.fail("direction", "Use credit ou debit.");
    }
    let sale_id = params.get("sale_id");
    let limit = input::limit(&params, &mut check);
    let before_seq = input::decode_cursor(&params, &mut check).and_then(|c| {
        let seq = c.parse::<i64>().ok();
        if seq.is_none() {
            check.fail("cursor", "Cursor inválido.");
        }
        seq
    });
    check.finish()?;
    let mid = &merchant.merchant_id;

    let balance = sqlx::query_scalar!(
        "SELECT balance_after FROM ledger_entries WHERE merchant_id = $1 ORDER BY seq DESC LIMIT 1",
        mid
    )
    .fetch_optional(&state.db)
    .await?
    .unwrap_or(0);
    let rows = sqlx::query!(
        r#"SELECT seq, id AS "id!", posted_on, kind, description, detail, amount, balance_after,
                  sale_id, anticipation_id
           FROM ledger_entries
           WHERE merchant_id = $1 AND posted_on BETWEEN $2 AND $3
             AND ($4::text IS NULL OR ($4 = 'credit' AND amount > 0) OR ($4 = 'debit' AND amount < 0))
             AND ($5::text IS NULL OR sale_id = $5)
             AND ($6::bigint IS NULL OR seq < $6)
           ORDER BY seq DESC
           LIMIT $7"#,
        mid,
        from,
        to,
        direction,
        sale_id,
        before_seq,
        limit.saturating_add(1)
    )
    .fetch_all(&state.db)
    .await?;
    let days = sqlx::query!(
        r#"SELECT posted_on, count(*) AS "count!", sum(amount)::bigint AS "total!"
           FROM ledger_entries
           WHERE merchant_id = $1 AND posted_on BETWEEN $2 AND $3
             AND ($4::text IS NULL OR ($4 = 'credit' AND amount > 0) OR ($4 = 'debit' AND amount < 0))
             AND ($5::text IS NULL OR sale_id = $5)
           GROUP BY posted_on ORDER BY posted_on DESC"#,
        mid,
        from,
        to,
        direction,
        sale_id
    )
    .fetch_all(&state.db)
    .await?;

    let page_len = usize::try_from(limit).unwrap_or(20);
    let next_cursor = (rows.len() > page_len)
        .then(|| rows.get(page_len.saturating_sub(1)))
        .flatten()
        .map(|r| input::encode_cursor(&r.seq.to_string()));
    Ok(Json(json!({
        "balance": balance,
        "days": days.iter().map(|d| json!({
            "date": format_date(d.posted_on), "count": d.count, "total": d.total,
        })).collect::<Vec<_>>(),
        "data": rows.iter().take(page_len).map(|r| json!({
            "id": r.id, "posted_on": format_date(r.posted_on), "kind": r.kind,
            "description": r.description, "detail": r.detail, "amount": r.amount,
            "balance_after": r.balance_after, "sale_id": r.sale_id,
            "anticipation_id": r.anticipation_id,
        })).collect::<Vec<_>>(),
        "next_cursor": next_cursor,
    })))
}

/// `412,16`, `-3,93`, `4113,73` (pt-BR decimal comma, no thousands separator).
pub fn br_amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!(
        "{sign}{},{:02}",
        abs.checked_div(100).unwrap_or(0),
        abs.checked_rem(100).unwrap_or(0)
    )
}

/// A text cell: neutralises formulas (CSV injection) and quotes when needed.
pub fn csv_text(s: &str) -> String {
    let mut cell = s.to_owned();
    if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        cell.insert(0, '\'');
    }
    if cell.contains([';', '"', '\n', '\r']) {
        cell = format!("\"{}\"", cell.replace('"', "\"\""));
    }
    cell
}

/// `GET /v1/ledger/export`.
pub async fn export(
    State(state): State<AppState>,
    merchant: Merchant,
    params: Params,
) -> ApiResult<Response> {
    let mut check = Check::default();
    if params.get("from").is_none() {
        check.fail("from", "Campo obrigatório.");
    }
    if params.get("to").is_none() {
        check.fail("to", "Campo obrigatório.");
    }
    let from = date_param(&params, "from", &mut check);
    let to = date_param(&params, "to", &mut check);
    if let (Some(f), Some(t)) = (from, to) {
        match days_between(f, t) {
            Some(d) if d < 0 => check.fail("to", "A data final vem antes da inicial."),
            Some(d) if d >= MAX_EXPORT_DAYS => {
                check.fail("to", "Exporte no máximo 366 dias por vez.")
            }
            _ => {}
        }
    }
    check.finish()?;
    let (Some(from), Some(to)) = (from, to) else {
        return Err(ApiError::internal("validated export"));
    };

    let rows = sqlx::query!(
        "SELECT posted_on, description, detail, amount, balance_after FROM ledger_entries
         WHERE merchant_id = $1 AND posted_on BETWEEN $2 AND $3 ORDER BY seq",
        merchant.merchant_id,
        from,
        to
    )
    .fetch_all(&state.db)
    .await?;
    // BOM so spreadsheet apps read the file as UTF-8.
    let mut csv = String::from("\u{feff}data;lancamento;detalhe;valor;saldo\n");
    for r in rows {
        csv.push_str(&format!(
            "{};{};{};{};{}\n",
            format_date_br(r.posted_on),
            csv_text(&r.description),
            csv_text(&r.detail),
            br_amount(r.amount),
            br_amount(r.balance_after)
        ));
    }
    let filename = format!(
        "attachment; filename=\"extrato-{}-a-{}.csv\"",
        format_date(from),
        format_date(to)
    );
    let mut res = csv.into_response();
    let headers = res.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&filename).map_err(ApiError::internal)?,
    );
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_in_pt_br() {
        assert_eq!(br_amount(41216), "412,16");
        assert_eq!(br_amount(-393), "-3,93");
        assert_eq!(br_amount(5), "0,05");
        assert_eq!(br_amount(411373), "4113,73");
    }

    #[test]
    fn csv_injection_and_quoting() {
        assert_eq!(
            csv_text("Recebimento · Visa crédito"),
            "Recebimento · Visa crédito"
        );
        assert_eq!(csv_text("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(csv_text("-1"), "'-1");
        assert_eq!(csv_text("a;b"), "\"a;b\"");
    }
}
