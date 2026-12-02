//! `GET /v1/receivables`: installments by due day, plus the anticipation credits of the day.
//!
//! Without a filter, anticipated installments are left out of their original day: their
//! money already landed as the anticipation credit on `credited_on`, so it is not counted
//! twice. `status=anticipated` returns only the anticipation credits.

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::State;
use domain::Cents;
use domain::sale::InstallmentStatus;
use domain::schedule::{DayStatus, day_status, receivables};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Duration};

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::input::{Check, Params, format_date, parse_date};
use crate::model::{self, InstallmentFilter, InstallmentRow};
use crate::session::Merchant;

const MAX_WINDOW_DAYS: i64 = 31;

pub struct AnticipationCredit {
    pub id: String,
    pub credited_on: Date,
    pub installment_count: i32,
    pub face_value: i64,
    pub cost: i64,
    pub net: i64,
}

pub struct Day {
    pub date: Date,
    pub status: DayStatus,
    pub total_net: Cents,
    pub installments: Vec<InstallmentRow>,
    pub anticipations: Vec<AnticipationCredit>,
}

pub struct Window {
    pub total_net: Cents,
    pub days: Vec<Day>,
}

/// What the filter shows: installments of one status, only anticipations, or both.
#[derive(Clone, Copy)]
pub enum Filter {
    All,
    Status(InstallmentStatus),
}

pub async fn window(
    db: &PgPool,
    merchant_id: &str,
    from: Date,
    to: Date,
    today: Date,
    filter: Filter,
) -> ApiResult<Window> {
    let rows = model::load_installments(
        db,
        merchant_id,
        InstallmentFilter {
            due_from: Some(from),
            due_to: Some(to),
            ..Default::default()
        },
    )
    .await?;
    let shown: Vec<InstallmentRow> = rows
        .into_iter()
        .filter(|r| match filter {
            Filter::All => r.inst.status != InstallmentStatus::Anticipated,
            Filter::Status(InstallmentStatus::Anticipated) => false,
            Filter::Status(s) => r.inst.status == s,
        })
        .collect();
    let with_credits = matches!(
        filter,
        Filter::All | Filter::Status(InstallmentStatus::Anticipated)
    );
    let credits = if with_credits {
        sqlx::query_as!(
            AnticipationCredit,
            "SELECT id, credited_on, installment_count, face_value, cost, net
             FROM anticipations
             WHERE merchant_id = $1 AND credited_on BETWEEN $2 AND $3
             ORDER BY created_at, id",
            merchant_id,
            from,
            to
        )
        .fetch_all(db)
        .await?
    } else {
        vec![]
    };

    let domain_rows: Vec<_> = shown.iter().map(|r| r.inst.clone()).collect();
    let grouped = receivables(&domain_rows, from, to, today, None)?;
    let by_id: HashMap<_, _> = shown.iter().map(|r| (&r.inst.id, r)).collect();

    let mut days: BTreeMap<Date, Day> = BTreeMap::new();
    for d in grouped.days {
        let installments = d
            .installments
            .iter()
            .filter_map(|i| by_id.get(&i.id).map(|r| (*r).clone()))
            .collect();
        days.insert(
            d.date,
            Day {
                date: d.date,
                status: d.status,
                total_net: d.total_net,
                installments,
                anticipations: vec![],
            },
        );
    }
    for credit in credits {
        let date = credit.credited_on;
        let day = days.entry(date).or_insert_with(|| Day {
            date,
            status: day_status(date, today),
            total_net: Cents::ZERO,
            installments: vec![],
            anticipations: vec![],
        });
        day.total_net = day.total_net.checked_add(Cents::new(credit.net))?;
        day.anticipations.push(credit);
    }
    let days: Vec<Day> = days.into_values().collect();
    let total_net = Cents::sum(days.iter().map(|d| d.total_net))?;
    Ok(Window { total_net, days })
}

pub fn add_days(date: Date, days: i64) -> ApiResult<Date> {
    date.checked_add(Duration::days(days))
        .ok_or_else(|| ApiError::internal("date overflow"))
}

/// Monday and Friday of the week of `today`.
pub fn current_week(today: Date) -> ApiResult<(Date, Date)> {
    let back = 0i64.saturating_sub(i64::from(today.weekday().number_days_from_monday()));
    let monday = add_days(today, back)?;
    Ok((monday, add_days(monday, 4)?))
}

/// Days the previous / next window moves: 7 for each started week of the window, so a
/// Monday-Friday window keeps its weekdays.
fn step_days(from: Date, to: Date) -> i64 {
    let len = i64::from(to.to_julian_day())
        .saturating_sub(i64::from(from.to_julian_day()))
        .saturating_add(1);
    len.saturating_add(6)
        .checked_div(7)
        .unwrap_or(1)
        .saturating_mul(7)
}

/// `GET /v1/receivables`.
pub async fn list(
    State(state): State<AppState>,
    merchant: Merchant,
    params: Params,
) -> ApiResult<Json<Value>> {
    let today = state.clock.today();
    let mut check = Check::default();
    let date = |name: &str, check: &mut Check| -> Option<Date> {
        let raw = params.get(name)?;
        let parsed = parse_date(raw);
        if parsed.is_none() {
            check.fail(name, "Use uma data no formato AAAA-MM-DD.");
        }
        parsed
    };
    let from = date("from", &mut check);
    let to = date("to", &mut check);
    match (params.get("from"), params.get("to")) {
        (Some(_), None) => check.fail("to", "Envie também a data final."),
        (None, Some(_)) => check.fail("from", "Envie também a data inicial."),
        _ => {}
    }
    let filter = match params.get("status") {
        None => Filter::All,
        Some(s) => match model::parse_status(s) {
            Some(st) => Filter::Status(st),
            None => {
                check.fail("status", "Use received, expected ou anticipated.");
                Filter::All
            }
        },
    };
    if let (Some(f), Some(t)) = (from, to) {
        let span = i64::from(t.to_julian_day()).checked_sub(i64::from(f.to_julian_day()));
        match span {
            Some(s) if s < 0 => check.fail("to", "A data final vem antes da inicial."),
            Some(s) if s >= MAX_WINDOW_DAYS => {
                check.fail("to", "Escolha um período de até 31 dias.")
            }
            _ => {}
        }
    }
    check.finish()?;
    let (from, to) = match (from, to) {
        (Some(f), Some(t)) => (f, t),
        _ => current_week(today)?,
    };

    let w = window(&state.db, &merchant.merchant_id, from, to, today, filter).await?;
    let around = sqlx::query!(
        r#"SELECT
             (EXISTS (SELECT 1 FROM installments WHERE merchant_id = $1 AND due_date < $2)
              OR EXISTS (SELECT 1 FROM anticipations WHERE merchant_id = $1 AND credited_on < $2)) AS "before!",
             (EXISTS (SELECT 1 FROM installments WHERE merchant_id = $1 AND due_date > $3)
              OR EXISTS (SELECT 1 FROM anticipations WHERE merchant_id = $1 AND credited_on > $3)) AS "after!""#,
        merchant.merchant_id,
        from,
        to
    )
    .fetch_one(&state.db)
    .await?;
    let step = step_days(from, to);
    let shifted = |days: i64| -> ApiResult<(Option<String>, Option<String>)> {
        Ok((
            Some(format_date(add_days(from, days)?)),
            Some(format_date(add_days(to, days)?)),
        ))
    };
    let (previous_from, previous_to) = if around.before {
        shifted(0i64.saturating_sub(step))?
    } else {
        (None, None)
    };
    let (next_from, next_to) = if around.after {
        shifted(step)?
    } else {
        (None, None)
    };

    let days: Vec<Value> = w
        .days
        .iter()
        .map(|d| {
            json!({
                "date": format_date(d.date),
                "status": model::day_status_str(d.status),
                "total_net": d.total_net.get(),
                "installments": d.installments.iter().map(|i| i.json(today)).collect::<Vec<_>>(),
                "anticipations": d.anticipations.iter().map(|a| json!({
                    "anticipation_id": a.id,
                    "installment_count": a.installment_count,
                    "face_value": a.face_value,
                    "cost": a.cost,
                    "net": a.net,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(Json(json!({
        "from": format_date(from),
        "to": format_date(to),
        "total_net": w.total_net.get(),
        "previous_from": previous_from,
        "previous_to": previous_to,
        "next_from": next_from,
        "next_to": next_to,
        "days": days,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn weeks_and_steps() {
        assert_eq!(
            current_week(date!(2026 - 11 - 25)).ok(),
            Some((date!(2026 - 11 - 23), date!(2026 - 11 - 27)))
        );
        assert_eq!(
            current_week(date!(2026 - 11 - 29)).ok(),
            Some((date!(2026 - 11 - 23), date!(2026 - 11 - 27)))
        );
        assert_eq!(step_days(date!(2026 - 11 - 23), date!(2026 - 11 - 27)), 7);
        assert_eq!(step_days(date!(2026 - 11 - 01), date!(2026 - 11 - 30)), 35);
        assert_eq!(step_days(date!(2026 - 11 - 25), date!(2026 - 11 - 25)), 7);
    }
}
