//! `GET /v1/home`: this week (Monday to Friday), today's sales, the month and the
//! "anticipate everything" card.

use axum::Json;
use axum::extract::State;
use domain::anticipation::{Selection, simulate};
use domain::rates::PaymentMethod;
use domain::schedule::DayStatus;
use domain::summary::{change_bp, share_bp};
use domain::{Cents, DomainError};
use serde_json::{Value, json};
use time::Date;

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::input::{format_date, format_instant};
use crate::model::{self, InstallmentFilter};
use crate::routes::receivables::{Filter, add_days, window};
use crate::session::Merchant;

fn sum_of(days: &[&crate::routes::receivables::Day], status: DayStatus) -> ApiResult<Cents> {
    Ok(Cents::sum(
        days.iter()
            .filter(|d| d.status == status)
            .map(|d| d.total_net),
    )?)
}

pub async fn get(State(state): State<AppState>, merchant: Merchant) -> ApiResult<Json<Value>> {
    let today = state.clock.today();
    let db = &state.db;
    let mid = merchant.merchant_id.as_str();

    // ---- week
    let back = 0i64.saturating_sub(i64::from(today.weekday().number_days_from_monday()));
    let monday = add_days(today, back)?;
    let friday = add_days(monday, 4)?;
    let week = window(db, mid, monday, friday, today, Filter::All).await?;
    let all: Vec<_> = week.days.iter().collect();

    let mut kinds = [Cents::ZERO; 5];
    for day in &week.days {
        for i in &day.installments {
            let k = match (i.payment_method, i.inst.installment_count) {
                (PaymentMethod::Credit, 1) => 1,
                (PaymentMethod::Credit, _) => 0,
                (PaymentMethod::Debit, _) => 2,
                (PaymentMethod::Pix, _) => 3,
            };
            if let Some(slot) = kinds.get_mut(k) {
                *slot = slot.checked_add(i.inst.net)?;
            }
        }
        for a in &day.anticipations {
            kinds[4] = kinds[4].checked_add(Cents::new(a.net))?;
        }
    }
    let names = [
        "credit_installments",
        "credit_one_shot",
        "debit",
        "pix",
        "anticipation",
    ];
    let mut by_kind = vec![];
    for (name, total) in names.iter().zip(kinds) {
        if total > Cents::ZERO {
            let share = share_bp(total, week.total_net)?.map_or(0, |b| b.get());
            by_kind.push(json!({ "kind": name, "total_net": total.get(), "share_bp": share }));
        }
    }
    let days: Vec<Value> = week
        .days
        .iter()
        .map(|d| {
            json!({
                "date": format_date(d.date),
                "status": model::day_status_str(d.status),
                "total_net": d.total_net.get(),
                "installment_count": d.installments.len(),
            })
        })
        .collect();

    // ---- sales today and this month
    let yesterday = add_days(today, -1)?;
    let first = today.replace_day(1).map_err(ApiError::internal)?;
    let prev_first = add_days(first, -1)?
        .replace_day(1)
        .map_err(ApiError::internal)?;
    let prev_last_day = time::util::days_in_month(prev_first.month(), prev_first.year());
    let prev_to = prev_first
        .replace_day(today.day().min(prev_last_day))
        .map_err(ApiError::internal)?;

    let s = sqlx::query!(
        r#"SELECT
             count(*) FILTER (WHERE sale_date = $2) AS "today_count!",
             coalesce(sum(gross) FILTER (WHERE sale_date = $2), 0)::bigint AS "today_gross!",
             max(sold_at) FILTER (WHERE sale_date = $2) AS last_sale_at,
             coalesce(sum(gross) FILTER (WHERE sale_date = $3), 0)::bigint AS "yesterday_gross!",
             count(*) FILTER (WHERE sale_date BETWEEN $4 AND $2) AS "month_count!",
             coalesce(sum(gross) FILTER (WHERE sale_date BETWEEN $4 AND $2), 0)::bigint AS "month_gross!",
             coalesce(sum(gross) FILTER (WHERE sale_date BETWEEN $5 AND $6), 0)::bigint AS "prev_gross!"
           FROM sales WHERE merchant_id = $1 AND sale_date BETWEEN $5 AND $2"#,
        mid,
        today,
        yesterday,
        first,
        prev_first,
        prev_to
    )
    .fetch_one(db)
    .await?;
    let daily = sqlx::query!(
        r#"SELECT sale_date, sum(gross)::bigint AS "gross!" FROM sales
           WHERE merchant_id = $1 AND sale_date BETWEEN $2 AND $3 GROUP BY sale_date"#,
        mid,
        first,
        today
    )
    .fetch_all(db)
    .await?;
    let mut daily_gross = vec![];
    let mut day = first;
    while day <= today {
        let gross = daily
            .iter()
            .find(|r| r.sale_date == day)
            .map_or(0, |r| r.gross);
        daily_gross.push(gross);
        day = add_days(day, 1)?;
    }

    // ---- anticipate everything
    let available = anticipation_available(&state, &merchant, today).await?;

    Ok(Json(json!({
        "today": format_date(today),
        "week": {
            "from": format_date(monday),
            "to": format_date(friday),
            "total_net": week.total_net.get(),
            "received_net": sum_of(&all, DayStatus::Received)?.get(),
            "today_net": sum_of(&all, DayStatus::Today)?.get(),
            "upcoming_net": sum_of(&all, DayStatus::Expected)?.get(),
            "days": days,
            "by_kind": by_kind,
        },
        "sales_today": {
            "count": s.today_count,
            "gross": s.today_gross,
            "last_sale_at": s.last_sale_at.map(format_instant),
            "change_vs_yesterday_bp": change_bp(Cents::new(s.today_gross), Cents::new(s.yesterday_gross))?,
        },
        "month": {
            "count": s.month_count,
            "gross": s.month_gross,
            "change_vs_previous_month_bp": change_bp(Cents::new(s.month_gross), Cents::new(s.prev_gross))?,
            "daily_gross": daily_gross,
        },
        "anticipation_available": available,
    })))
}

/// Simulation of everything expected at today's monthly rate. Installments so far ahead
/// that the cost would take their whole value are left out of the card.
async fn anticipation_available(
    state: &AppState,
    merchant: &Merchant,
    today: Date,
) -> ApiResult<Value> {
    let table = model::load_rate_table(&state.db, &merchant.rate_table_id).await?;
    let rate = table.table.version_at(today)?.rates.anticipation_monthly;
    let rows = model::load_installments(
        &state.db,
        &merchant.merchant_id,
        InstallmentFilter {
            status: Some("expected"),
            ..Default::default()
        },
    )
    .await?;
    let book: Vec<_> = rows.into_iter().map(|r| r.inst).collect();
    let mut until = Date::MAX;
    let empty = json!({
        "installment_count": 0, "monthly_rate_bp": rate.get(), "face_value": 0,
        "cost": 0, "net": 0, "last_due_date": null,
    });
    loop {
        match simulate(&book, today, rate, &Selection::Until(until)) {
            Ok(sim) => {
                return Ok(json!({
                    "installment_count": sim.installment_count,
                    "monthly_rate_bp": sim.monthly_rate_bp.get(),
                    "face_value": sim.face_value.get(),
                    "cost": sim.cost.get(),
                    "net": sim.net.get(),
                    "last_due_date": sim.installments.last().map(|i| format_date(i.due_date)),
                }));
            }
            Err(DomainError::EmptySelection) => return Ok(empty),
            Err(DomainError::CostNotBelowFaceValue(id)) => {
                let due = book
                    .iter()
                    .find(|i| i.id == id)
                    .map(|i| i.due_date)
                    .ok_or_else(|| ApiError::internal("installment vanished"))?;
                until = add_days(due, -1)?;
            }
            Err(other) => return Err(other.into()),
        }
    }
}
