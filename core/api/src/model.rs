//! Mapping between the database rows / contract names and the `domain` types.

use domain::anticipation::is_anticipatable;
use domain::ledger::EntryKind;
use domain::rates::{
    Brand, BrandGroup, BrandPair, PaymentMethod, Product, RateSet, RateTable, RateTableVersion,
    Settlement,
};
use domain::sale::{Installment, InstallmentId, InstallmentStatus, SaleStatus};
use domain::schedule::DayStatus;
use domain::{Bp, Cents};
use serde_json::{Value, json};
use time::Date;

use crate::error::{ApiError, ApiResult};
use crate::input::format_date;

fn bad(what: &str, value: &str) -> ApiError {
    ApiError::internal(format!("unknown {what} in database: {value}"))
}

pub fn brand(s: &str) -> ApiResult<Brand> {
    Ok(match s {
        "visa" => Brand::Visa,
        "mastercard" => Brand::Mastercard,
        "elo" => Brand::Elo,
        "hipercard" => Brand::Hipercard,
        "pix" => Brand::Pix,
        _ => return Err(bad("brand", s)),
    })
}

pub fn brand_str(b: Brand) -> &'static str {
    match b {
        Brand::Visa => "visa",
        Brand::Mastercard => "mastercard",
        Brand::Elo => "elo",
        Brand::Hipercard => "hipercard",
        Brand::Pix => "pix",
    }
}

pub fn brand_label(b: Brand) -> &'static str {
    match b {
        Brand::Visa => "Visa",
        Brand::Mastercard => "Mastercard",
        Brand::Elo => "Elo",
        Brand::Hipercard => "Hipercard",
        Brand::Pix => "Pix",
    }
}

pub fn method(s: &str) -> ApiResult<PaymentMethod> {
    parse_method(s).ok_or_else(|| bad("payment method", s))
}

pub fn parse_method(s: &str) -> Option<PaymentMethod> {
    Some(match s {
        "credit" => PaymentMethod::Credit,
        "debit" => PaymentMethod::Debit,
        "pix" => PaymentMethod::Pix,
        _ => return None,
    })
}

pub fn method_str(m: PaymentMethod) -> &'static str {
    match m {
        PaymentMethod::Credit => "credit",
        PaymentMethod::Debit => "debit",
        PaymentMethod::Pix => "pix",
    }
}

pub fn parse_product(s: &str) -> Option<Product> {
    Some(match s {
        "debit" => Product::Debit,
        "credit_one_shot" => Product::CreditOneShot,
        "credit_2_to_6" => Product::Credit2To6,
        "credit_7_to_12" => Product::Credit7To12,
        "pix" => Product::Pix,
        _ => return None,
    })
}

pub fn product(s: &str) -> ApiResult<Product> {
    parse_product(s).ok_or_else(|| bad("product", s))
}

pub fn product_str(p: Product) -> &'static str {
    match p {
        Product::Debit => "debit",
        Product::CreditOneShot => "credit_one_shot",
        Product::Credit2To6 => "credit_2_to_6",
        Product::Credit7To12 => "credit_7_to_12",
        Product::Pix => "pix",
    }
}

pub const PRODUCTS: [Product; 5] = [
    Product::Debit,
    Product::CreditOneShot,
    Product::Credit2To6,
    Product::Credit7To12,
    Product::Pix,
];

pub fn parse_group(s: &str) -> Option<BrandGroup> {
    Some(match s {
        "visa_mastercard" => BrandGroup::VisaMastercard,
        "elo_hipercard" => BrandGroup::EloHipercard,
        _ => return None,
    })
}

pub fn group_str(g: BrandGroup) -> &'static str {
    match g {
        BrandGroup::VisaMastercard => "visa_mastercard",
        BrandGroup::EloHipercard => "elo_hipercard",
    }
}

pub fn settlement_str(s: Settlement) -> &'static str {
    match s {
        Settlement::Instant => "instant",
        Settlement::NextBusinessDay => "next_business_day",
        Settlement::In30Days => "in_30_days",
        Settlement::InstallmentEvery30Days => "installment_every_30_days",
    }
}

pub fn status(s: &str) -> ApiResult<InstallmentStatus> {
    parse_status(s).ok_or_else(|| bad("installment status", s))
}

pub fn parse_status(s: &str) -> Option<InstallmentStatus> {
    Some(match s {
        "expected" => InstallmentStatus::Expected,
        "received" => InstallmentStatus::Received,
        "anticipated" => InstallmentStatus::Anticipated,
        _ => return None,
    })
}

pub fn status_str(s: InstallmentStatus) -> &'static str {
    match s {
        InstallmentStatus::Expected => "expected",
        InstallmentStatus::Received => "received",
        InstallmentStatus::Anticipated => "anticipated",
    }
}

pub fn sale_status_str(s: SaleStatus) -> &'static str {
    match s {
        SaleStatus::Expected => "expected",
        SaleStatus::PartiallyReceived => "partially_received",
        SaleStatus::Received => "received",
        SaleStatus::Anticipated => "anticipated",
    }
}

pub fn day_status_str(s: DayStatus) -> &'static str {
    match s {
        DayStatus::Received => "received",
        DayStatus::Today => "today",
        DayStatus::Expected => "expected",
    }
}

pub fn kind_str(k: EntryKind) -> &'static str {
    match k {
        EntryKind::InstallmentSettlement => "installment_settlement",
        EntryKind::AnticipationCredit => "anticipation_credit",
        EntryKind::AnticipationFee => "anticipation_fee",
    }
}

pub fn kind(s: &str) -> ApiResult<EntryKind> {
    Ok(match s {
        "installment_settlement" => EntryKind::InstallmentSettlement,
        "anticipation_credit" => EntryKind::AnticipationCredit,
        "anticipation_fee" => EntryKind::AnticipationFee,
        _ => return Err(bad("ledger kind", s)),
    })
}

pub fn count(n: i32) -> ApiResult<u32> {
    u32::try_from(n).map_err(|_| ApiError::internal("negative count"))
}

pub fn bp(n: i32) -> ApiResult<Bp> {
    Ok(Bp::new(count(n)?))
}

pub fn bp_i32(b: Bp) -> ApiResult<i32> {
    i32::try_from(b.get()).map_err(|_| ApiError::internal("bp out of range"))
}

// ------------------------------------------------------------------ rate tables

/// A rate table loaded with all its versions, plus its display name.
pub struct LoadedTable {
    pub table: RateTable,
    pub name: String,
}

pub async fn load_rate_table<'c>(
    db: impl sqlx::Acquire<'c, Database = sqlx::Postgres>,
    rate_table_id: &str,
) -> ApiResult<LoadedTable> {
    let mut conn = db.acquire().await?;
    let name = sqlx::query_scalar!("SELECT name FROM rate_tables WHERE id = $1", rate_table_id)
        .fetch_one(&mut *conn)
        .await?;
    let rows = sqlx::query!(
        "SELECT id, effective_from, debit_vm, debit_eh, credit_one_shot_vm, credit_one_shot_eh,
                credit_2_to_6_vm, credit_2_to_6_eh, credit_7_to_12_vm, credit_7_to_12_eh,
                pix, anticipation_monthly
         FROM rate_table_versions WHERE rate_table_id = $1",
        rate_table_id
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut table = RateTable::new(rate_table_id, name.clone());
    for r in rows {
        let pair = |vm, eh| -> ApiResult<BrandPair> {
            Ok(BrandPair {
                visa_mastercard: bp(vm)?,
                elo_hipercard: bp(eh)?,
            })
        };
        table.add_version(RateTableVersion {
            id: r.id,
            effective_from: r.effective_from,
            rates: RateSet {
                debit: pair(r.debit_vm, r.debit_eh)?,
                credit_one_shot: pair(r.credit_one_shot_vm, r.credit_one_shot_eh)?,
                credit_2_to_6: pair(r.credit_2_to_6_vm, r.credit_2_to_6_eh)?,
                credit_7_to_12: pair(r.credit_7_to_12_vm, r.credit_7_to_12_eh)?,
                pix: bp(r.pix)?,
                anticipation_monthly: bp(r.anticipation_monthly)?,
            },
        })?;
    }
    Ok(LoadedTable { table, name })
}

// ------------------------------------------------------------------ installments

/// An installment with the sale data the contract shows next to it.
#[derive(Debug, Clone)]
pub struct InstallmentRow {
    pub id: String,
    pub brand: Brand,
    pub payment_method: PaymentMethod,
    pub sale_date: Date,
    pub sale_gross: Cents,
    pub anticipation_id: Option<String>,
    pub inst: Installment,
}

impl InstallmentRow {
    /// Contract `Installment`.
    pub fn json(&self, today: Date) -> Value {
        let i = &self.inst;
        json!({
            "id": self.id,
            "sale_id": i.id.sale_id,
            "brand": brand_str(self.brand),
            "payment_method": method_str(self.payment_method),
            "number": i.id.number,
            "installment_count": i.installment_count,
            "due_date": format_date(i.due_date),
            "status": status_str(i.status),
            "gross": i.gross.get(),
            "fee": i.fee.get(),
            "net": i.net.get(),
            "sale_date": format_date(self.sale_date),
            "sale_gross": self.sale_gross.get(),
            "anticipatable": is_anticipatable(i, today),
            "anticipation_id": self.anticipation_id,
        })
    }
}

/// Which installments of the merchant to load.
#[derive(Default)]
pub struct InstallmentFilter<'a> {
    pub due_from: Option<Date>,
    pub due_to: Option<Date>,
    pub status: Option<&'a str>,
    pub ids: Option<&'a [String]>,
    pub sale_id: Option<&'a str>,
}

/// The merchant's installments, ascending by due date, then sale time and number.
pub async fn load_installments<'e>(
    db: impl sqlx::PgExecutor<'e>,
    merchant_id: &str,
    f: InstallmentFilter<'_>,
) -> ApiResult<Vec<InstallmentRow>> {
    let rows = sqlx::query!(
        r#"SELECT i.id, i.sale_id, i.number, i.installment_count, i.due_date, i.status,
                  i.gross, i.fee, i.net, i.anticipation_id,
                  s.brand, s.payment_method, s.sale_date, s.gross AS sale_gross
           FROM installments i
           JOIN sales s ON s.id = i.sale_id AND s.merchant_id = i.merchant_id
           WHERE i.merchant_id = $1
             AND ($2::date IS NULL OR i.due_date >= $2)
             AND ($3::date IS NULL OR i.due_date <= $3)
             AND ($4::text IS NULL OR i.status = $4)
             AND ($5::text[] IS NULL OR i.id = ANY($5))
             AND ($6::text IS NULL OR i.sale_id = $6)
           ORDER BY i.due_date, s.sold_at, s.id, i.number"#,
        merchant_id,
        f.due_from,
        f.due_to,
        f.status,
        f.ids,
        f.sale_id
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(InstallmentRow {
                id: r.id,
                brand: brand(&r.brand)?,
                payment_method: method(&r.payment_method)?,
                sale_date: r.sale_date,
                sale_gross: Cents::new(r.sale_gross),
                anticipation_id: r.anticipation_id,
                inst: Installment {
                    id: InstallmentId {
                        sale_id: r.sale_id,
                        number: count(r.number)?,
                    },
                    installment_count: count(r.installment_count)?,
                    due_date: r.due_date,
                    status: status(&r.status)?,
                    gross: Cents::new(r.gross),
                    fee: Cents::new(r.fee),
                    net: Cents::new(r.net),
                },
            })
        })
        .collect()
}

/// Ledger texts, as in the contract examples: `Recebimento · Visa crédito`,
/// `Parcela 2 de 3 · venda de 24/09` or `Venda de 20/11`.
pub fn settlement_texts(
    brand: Brand,
    method: PaymentMethod,
    number: u32,
    count: u32,
    sale_date: Date,
) -> (String, String) {
    let kind = match method {
        PaymentMethod::Credit => " crédito",
        PaymentMethod::Debit => " débito",
        PaymentMethod::Pix => "",
    };
    let day = format!("{:02}/{:02}", sale_date.day(), u8::from(sale_date.month()));
    let detail = if count > 1 {
        format!("Parcela {number} de {count} · venda de {day}")
    } else {
        format!("Venda de {day}")
    };
    (
        format!("Recebimento · {}{kind}", brand_label(brand)),
        detail,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn ledger_texts_match_the_contract() {
        assert_eq!(
            settlement_texts(
                Brand::Visa,
                PaymentMethod::Credit,
                2,
                3,
                date!(2026 - 09 - 24)
            ),
            (
                "Recebimento · Visa crédito".to_owned(),
                "Parcela 2 de 3 · venda de 24/09".to_owned()
            )
        );
        assert_eq!(
            settlement_texts(
                Brand::Elo,
                PaymentMethod::Debit,
                1,
                1,
                date!(2026 - 11 - 20)
            )
            .1,
            "Venda de 20/11"
        );
    }

    #[test]
    fn names_round_trip() {
        for p in PRODUCTS {
            assert_eq!(parse_product(product_str(p)), Some(p));
        }
        for s in ["expected", "received", "anticipated"] {
            assert_eq!(parse_status(s).map(status_str), Some(s));
        }
    }
}
