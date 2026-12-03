//! `GET /v1/rates` (version in force and the previous one) and `GET /v1/rates/quote`.

use axum::Json;
use axum::extract::State;
use domain::Cents;
use domain::rates::{BrandGroup, BrandPair, Pricing, RateSet, RateTableVersion};
use serde_json::{Value, json};

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::input::{Check, Params, format_date};
use crate::model::{self, LoadedTable, PRODUCTS};
use crate::session::Merchant;

fn pair_json(p: BrandPair) -> Value {
    json!({ "visa_mastercard": p.visa_mastercard.get(), "elo_hipercard": p.elo_hipercard.get() })
}

fn rates_json(r: &RateSet) -> Value {
    json!({
        "debit": pair_json(r.debit),
        "credit_one_shot": pair_json(r.credit_one_shot),
        "credit_2_to_6": pair_json(r.credit_2_to_6),
        "credit_7_to_12": pair_json(r.credit_7_to_12),
        "pix": r.pix.get(),
        "anticipation_monthly": r.anticipation_monthly.get(),
    })
}

/// Net of R$ 100,00 at each rate, so the portal never subtracts.
fn net_per_100(r: &RateSet) -> ApiResult<Value> {
    let hundred = Cents::new(10_000);
    let net = |bp| -> ApiResult<i64> { Ok(Pricing::of(hundred, bp)?.net.get()) };
    let pair = |p: BrandPair| -> ApiResult<Value> {
        Ok(
            json!({ "visa_mastercard": net(p.visa_mastercard)?, "elo_hipercard": net(p.elo_hipercard)? }),
        )
    };
    Ok(json!({
        "debit": pair(r.debit)?,
        "credit_one_shot": pair(r.credit_one_shot)?,
        "credit_2_to_6": pair(r.credit_2_to_6)?,
        "credit_7_to_12": pair(r.credit_7_to_12)?,
        "pix": net(r.pix)?,
    }))
}

/// Every rate that differs from the version right before (contract `RateChange`).
fn changes(prev: Option<&RateSet>, cur: &RateSet) -> Vec<Value> {
    let Some(prev) = prev else { return vec![] };
    let rows = [
        ("debit", prev.debit, cur.debit),
        ("credit_one_shot", prev.credit_one_shot, cur.credit_one_shot),
        ("credit_2_to_6", prev.credit_2_to_6, cur.credit_2_to_6),
        ("credit_7_to_12", prev.credit_7_to_12, cur.credit_7_to_12),
    ];
    let mut out = vec![];
    for (rate, a, b) in rows {
        for group in [BrandGroup::VisaMastercard, BrandGroup::EloHipercard] {
            if a.get(group) != b.get(group) {
                out.push(json!({
                    "rate": rate, "brand_group": model::group_str(group),
                    "from_bp": a.get(group).get(), "to_bp": b.get(group).get(),
                }));
            }
        }
    }
    for (rate, a, b) in [
        ("pix", prev.pix, cur.pix),
        (
            "anticipation_monthly",
            prev.anticipation_monthly,
            cur.anticipation_monthly,
        ),
    ] {
        if a != b {
            out.push(
                json!({ "rate": rate, "brand_group": null, "from_bp": a.get(), "to_bp": b.get() }),
            );
        }
    }
    out
}

/// Contract `RateTableVersion`.
pub fn version_json(t: &LoadedTable, v: &RateTableVersion, status: &str) -> ApiResult<Value> {
    let versions = t.table.versions();
    let prev = versions
        .iter()
        .position(|x| x.id == v.id)
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| versions.get(i));
    Ok(json!({
        "id": v.id,
        "rate_table_id": t.table.id,
        "rate_table_name": t.name,
        "effective_from": format_date(v.effective_from),
        "effective_to": t.table.effective_to(&v.id).map(format_date),
        "status": status,
        "rates": rates_json(&v.rates),
        "net_per_100": net_per_100(&v.rates)?,
        "changes": changes(prev.map(|p| &p.rates), &v.rates),
    }))
}

/// `GET /v1/rates`.
pub async fn mine(State(state): State<AppState>, merchant: Merchant) -> ApiResult<Json<Value>> {
    let today = state.clock.today();
    let t = model::load_rate_table(&state.db, &merchant.rate_table_id).await?;
    let current = t.table.version_at(today)?;
    let versions = t.table.versions();
    let previous = versions
        .iter()
        .position(|v| v.id == current.id)
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| versions.get(i));
    let settlement: serde_json::Map<String, Value> = PRODUCTS
        .iter()
        .map(|p| {
            (
                model::product_str(*p).to_owned(),
                json!(model::settlement_str(p.settlement())),
            )
        })
        .collect();
    Ok(Json(json!({
        "current": version_json(&t, current, "current")?,
        "previous": previous.map(|p| version_json(&t, p, "previous")).transpose()?,
        "settlement": settlement,
    })))
}

/// `GET /v1/rates/quote`: the version in force today. Side-effect free.
pub async fn quote(
    State(state): State<AppState>,
    merchant: Merchant,
    params: Params,
) -> ApiResult<Json<Value>> {
    let mut check = Check::default();
    let amount = check
        .required("amount", params.get("amount"))
        .and_then(|a| {
            let n = a
                .parse::<i64>()
                .ok()
                .filter(|n| (1..=100_000_000).contains(n));
            if n.is_none() {
                check.fail("amount", "Digite um valor entre R$ 0,01 e R$ 1.000.000,00.");
            }
            n
        });
    let product = check
        .required("product", params.get("product"))
        .and_then(|p| {
            let parsed = model::parse_product(p);
            if parsed.is_none() {
                check.fail("product", "Produto inválido.");
            }
            parsed
        });
    let group = params.get("brand_group").and_then(|g| {
        let parsed = model::parse_group(g);
        if parsed.is_none() {
            check.fail("brand_group", "Use visa_mastercard ou elo_hipercard.");
        }
        parsed
    });
    let is_pix = product == Some(domain::rates::Product::Pix);
    if product.is_some() && !is_pix && params.get("brand_group").is_none() {
        check.fail("brand_group", "Escolha a bandeira.");
    }
    check.finish()?;
    let (Some(amount), Some(product)) = (amount, product) else {
        return Err(ApiError::internal("validated quote"));
    };
    let group = if is_pix { None } else { group };

    let t = model::load_rate_table(&state.db, &merchant.rate_table_id).await?;
    let q = t
        .table
        .version_at(state.clock.today())?
        .quote(Cents::new(amount), product, group)?;
    let mut body = json!({
        "gross": q.gross.get(),
        "product": model::product_str(q.product),
        "fee_bp": q.pricing.fee_bp.get(),
        "fee": q.pricing.fee.get(),
        "net": q.pricing.net.get(),
        "settlement": model::settlement_str(q.settlement),
        "rate_table_version_id": q.rate_table_version_id,
    });
    if let (Some(g), Some(obj)) = (group, body.as_object_mut()) {
        obj.insert("brand_group".into(), json!(model::group_str(g)));
    }
    Ok(Json(body))
}
