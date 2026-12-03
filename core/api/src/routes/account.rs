//! `GET /v1/account`: store, payout bank account (masked), user and rate table. Read only.

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::ApiResult;
use crate::input::{format_date, format_instant};
use crate::model;
use crate::session::Merchant;

/// Only the last 4 characters of the account are ever returned: `•••••42-7`.
pub fn mask_account(account: &str) -> String {
    let chars: Vec<char> = account.chars().collect();
    let keep = chars.len().saturating_sub(4);
    chars
        .iter()
        .enumerate()
        .map(|(i, c)| if i < keep { '•' } else { *c })
        .collect()
}

pub async fn get(State(state): State<AppState>, merchant: Merchant) -> ApiResult<Json<Value>> {
    let row = sqlx::query!(
        "SELECT m.store_name, m.legal_name, m.cnpj, m.address, m.bank_name, m.bank_branch,
                m.bank_account, m.bank_holder, u.name, u.email, u.password_changed_at
         FROM merchants m JOIN users u ON u.merchant_id = m.id
         WHERE m.id = $1 AND u.id = $2",
        merchant.merchant_id,
        merchant.user_id
    )
    .fetch_one(&state.db)
    .await?;
    let table = model::load_rate_table(&state.db, &merchant.rate_table_id).await?;
    let current = table.table.version_at(state.clock.today())?;
    let bank = match (
        row.bank_name,
        row.bank_branch,
        row.bank_account,
        row.bank_holder,
    ) {
        (Some(bank), Some(branch), Some(account), Some(holder)) => json!({
            "bank": bank, "branch": branch, "account_masked": mask_account(&account), "holder": holder,
        }),
        _ => Value::Null,
    };
    Ok(Json(json!({
        "store": {
            "name": row.store_name, "legal_name": row.legal_name, "cnpj": row.cnpj, "address": row.address,
        },
        "bank_account": bank,
        "user": {
            "name": row.name, "email": row.email,
            "password_changed_at": row.password_changed_at.map(format_instant),
        },
        "rate_table": {
            "name": table.name,
            "current_version_effective_from": format_date(current.effective_from),
        },
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_all_but_the_last_four() {
        assert_eq!(mask_account("3051842-7"), "•••••42-7");
        assert_eq!(mask_account("12"), "12");
    }
}
