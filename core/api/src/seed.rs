//! Demo data from the contract examples (`docs/api/openapi.yaml`, today = 2026-11-25).
//!
//! Sales are priced and split by `domain::sale::Sale::create`, so the seed never computes a
//! fee, a net or a due date itself. Run it on an empty database (`cargo run -p api --bin seed`)
//! and start the API with `PORTAL_TODAY=2026-11-25`.
//!
//! The contract examples are not one consistent book (see the PR notes); the seed matches
//! the week of 23–27 Nov, the "until Friday" simulation, the sale details, the ledger and
//! the rates, and lets the other aggregates follow from the data.

use domain::Cents;
use domain::ledger::{EntryKind, Ledger};
use domain::rates::{Brand, PaymentMethod};
use domain::sale::{InstallmentStatus, NewSale, Sale};
use sqlx::PgPool;
use time::macros::{date, offset};
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};

use crate::model;
use crate::security::hash_password;

/// "Today" of every contract example.
pub const TODAY: Date = date!(2026 - 11 - 25);
pub const DEMO_EMAIL: &str = "carla@ateliecarla.com.br";
pub const DEMO_PASSWORD: &str = "Portal2026";
pub const UNDER_REVIEW_EMAIL: &str = "helena@trigobom.example";
pub const UNDER_REVIEW_PASSWORD: &str = "TrigoBom2026";

type Rates = [i32; 10];

#[rustfmt::skip]
const VERSIONS: [(&str, &str, Date, Rates); 7] = [
    ("rtv_padrao_20260301", "rt_padrao", date!(2026 - 03 - 01), [169, 189, 309, 329, 390, 410, 440, 460, 120, 199]),
    ("rtv_padrao_20260901", "rt_padrao", date!(2026 - 09 - 01), [149, 169, 289, 309, 370, 390, 420, 440, 100, 199]),
    ("rtv_varejo_20260401", "rt_varejo", date!(2026 - 04 - 01), [149, 169, 289, 309, 365, 385, 415, 435, 100, 199]),
    ("rtv_varejo_20261001", "rt_varejo", date!(2026 - 10 - 01), [139, 159, 279, 299, 349, 369, 399, 419, 90, 199]),
    ("rtv_varejo_20270101", "rt_varejo", date!(2027 - 01 - 01), [139, 159, 279, 299, 339, 369, 389, 419, 90, 199]),
    ("rtv_varejo_20270301", "rt_varejo", date!(2027 - 03 - 01), [139, 159, 279, 299, 339, 369, 389, 419, 80, 199]),
    ("rtv_alimentacao_20261110", "rt_alimentacao", date!(2026 - 11 - 10), [129, 149, 269, 289, 360, 380, 410, 430, 80, 199]),
];

/// (id, sale date, time, brand, method, installments, gross).
type SaleRow = (&'static str, Date, (u8, u8), Brand, PaymentMethod, u32, i64);

#[rustfmt::skip]
const SALES: [SaleRow; 29] = {
    use Brand::{Elo, Hipercard, Mastercard, Visa};
    use PaymentMethod::{Credit, Debit};
    [
        // Contract `SaleOldTable12x`.
        ("sal_20260530_553200", date!(2026 - 05 - 30), (15, 0), Mastercard, Credit, 12, 553200),
        // Week of 23–27 Nov (`ReceivablesWeek`).
        ("sal_20260626_153000", date!(2026 - 06 - 26), (12, 0), Mastercard, Credit, 6, 153000),
        ("sal_20260728_242100", date!(2026 - 07 - 28), (12, 0), Visa, Credit, 6, 242100),
        ("sal_20260826_329000", date!(2026 - 08 - 26), (12, 0), Mastercard, Credit, 10, 329000),
        ("sal_20260829_126000", date!(2026 - 08 - 29), (12, 0), Visa, Credit, 3, 126000),
        ("sal_20260924_128400", date!(2026 - 09 - 24), (12, 0), Visa, Credit, 3, 128400),
        ("sal_20260926_216600", date!(2026 - 09 - 26), (12, 0), Mastercard, Credit, 4, 216600),
        ("sal_20260927_81000", date!(2026 - 09 - 27), (12, 0), Elo, Credit, 2, 81000),
        ("sal_20260928_318000", date!(2026 - 09 - 28), (12, 0), Mastercard, Credit, 5, 318000),
        ("sal_20261024_59900", date!(2026 - 10 - 24), (12, 0), Mastercard, Credit, 2, 59900),
        ("sal_20261025_44280", date!(2026 - 10 - 25), (12, 0), Visa, Credit, 1, 44280),
        ("sal_20261026_85800", date!(2026 - 10 - 26), (12, 0), Elo, Credit, 3, 85800),
        ("sal_20261027_99680", date!(2026 - 10 - 27), (12, 0), Visa, Credit, 1, 99680),
        ("sal_20261027_52520", date!(2026 - 10 - 27), (12, 0), Mastercard, Credit, 1, 52520),
        ("sal_20261028_35010", date!(2026 - 10 - 28), (12, 0), Visa, Credit, 1, 35010),
        ("sal_20261028_93600", date!(2026 - 10 - 28), (12, 0), Hipercard, Credit, 2, 93600),
        ("sal_20261120_17760", date!(2026 - 11 - 20), (12, 0), Elo, Debit, 1, 17760),
        ("sal_20261123_23760", date!(2026 - 11 - 23), (12, 0), Visa, Debit, 1, 23760),
        ("sal_20261124_23350", date!(2026 - 11 - 24), (12, 0), Visa, Debit, 1, 23350),
        // Installments due 30/11 to 04/12, so the `AnticipatableInstallments` day totals match.
        ("sal_20261003_100000", date!(2026 - 10 - 03), (12, 0), Visa, Credit, 2, 100000),
        ("sal_20261031_51488", date!(2026 - 10 - 31), (12, 0), Visa, Credit, 1, 51488),
        ("sal_20261031_40328", date!(2026 - 10 - 31), (12, 0), Elo, Credit, 1, 40328),
        ("sal_20261101_27651", date!(2026 - 11 - 01), (12, 0), Visa, Credit, 1, 27651),
        ("sal_20261103_34708", date!(2026 - 11 - 03), (12, 0), Visa, Credit, 1, 34708),
        ("sal_20261104_30893", date!(2026 - 11 - 04), (12, 0), Visa, Credit, 1, 30893),
        ("sal_20261104_23837", date!(2026 - 11 - 04), (12, 0), Mastercard, Credit, 1, 23837),
        // Today's credit sales (`SalesToday`, `SaleToday3x`). The pix and debit sales of the
        // example are left out: they would land on 25/11 and 26/11 and change the week.
        ("sal_20261125_0921", date!(2026 - 11 - 25), (9, 21), Visa, Credit, 6, 86410),
        ("sal_20261125_1005", date!(2026 - 11 - 25), (10, 5), Elo, Credit, 1, 31000),
        ("sal_20261125_1432", date!(2026 - 11 - 25), (14, 32), Visa, Credit, 3, 42000),
    ]
};

/// Settlements posted to the ledger, in the order of the `Ledger` example (led_0001..0011).
const SETTLED: [&str; 11] = [
    "ins_20260924_128400_2",
    "ins_20261024_59900_1",
    "ins_20261120_17760_1",
    "ins_20260626_153000_5",
    "ins_20261123_23760_1",
    "ins_20260826_329000_3",
    "ins_20261025_44280_1",
    "ins_20260926_216600_2",
    "ins_20260728_242100_4",
    "ins_20261026_85800_1",
    "ins_20261124_23350_1",
];

fn at(day: Date, (h, m): (u8, u8)) -> Result<OffsetDateTime, String> {
    let time = Time::from_hms(h, m, 0).map_err(|e| e.to_string())?;
    Ok(PrimitiveDateTime::new(day, time).assume_offset(offset!(-3)))
}

fn installment_id(sale_id: &str, number: u32) -> String {
    format!("ins_{}_{number}", sale_id.trim_start_matches("sal_"))
}

/// Fills an empty database with the demo data.
pub async fn run(db: &PgPool) -> Result<(), String> {
    let e = |err: sqlx::Error| err.to_string();
    let existing: i64 = sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM merchants"#)
        .fetch_one(db)
        .await
        .map_err(e)?;
    if existing > 0 {
        return Err(
            "the database already has data; seed only an empty one (docker compose down -v)".into(),
        );
    }
    let mut tx = db.begin().await.map_err(e)?;

    for (id, name, default) in [
        ("rt_padrao", "Padrão", true),
        ("rt_varejo", "Varejo parcelado", false),
        ("rt_alimentacao", "Alimentação", false),
    ] {
        sqlx::query!(
            "INSERT INTO rate_tables (id, name, is_default) VALUES ($1, $2, $3)",
            id,
            name,
            default
        )
        .execute(&mut *tx)
        .await
        .map_err(e)?;
    }
    for (id, table, from, r) in VERSIONS {
        sqlx::query!(
            "INSERT INTO rate_table_versions (id, rate_table_id, effective_from, debit_vm, debit_eh,
                 credit_one_shot_vm, credit_one_shot_eh, credit_2_to_6_vm, credit_2_to_6_eh,
                 credit_7_to_12_vm, credit_7_to_12_eh, pix, anticipation_monthly)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            id, table, from, r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[8], r[9]
        )
        .execute(&mut *tx)
        .await
        .map_err(e)?;
    }

    sqlx::query!(
        "INSERT INTO merchants (id, store_name, legal_name, cnpj, address, city, status, signed_up_on,
             monthly_card_volume, rate_table_id, bank_name, bank_branch, bank_account, bank_holder)
         VALUES ('mer_03', 'Ateliê Carla', 'Carla Mendes Confecções Ltda.', '12345678000195',
                 'Rua das Acácias, 214, Centro, Belo Horizonte, MG', 'Belo Horizonte, MG', 'active',
                 '2026-03-14', 'from_20k_to_50k', 'rt_padrao', 'Banco Exemplo S.A. (000)', '0001',
                 '3051842-7', 'Carla Mendes Confecções Ltda.'),
                ('mer_01', 'Padaria Trigo Bom', 'Trigo Bom Panificação Ltda.', '45987321000160',
                 NULL, 'Contagem, MG', 'under_review', '2026-11-24', 'up_to_20k', 'rt_padrao',
                 NULL, NULL, NULL, NULL)"
    )
    .execute(&mut *tx)
    .await
    .map_err(e)?;
    let carla = hash_password(DEMO_PASSWORD.into())
        .await
        .map_err(|_| "hash")?;
    let helena = hash_password(UNDER_REVIEW_PASSWORD.into())
        .await
        .map_err(|_| "hash")?;
    sqlx::query!(
        "INSERT INTO users (id, role, merchant_id, name, email, password_hash, password_changed_at)
         VALUES ('usr_carla', 'merchant', 'mer_03', 'Carla Mendes', $1, $2, '2026-09-02T10:15:00-03:00'),
                ('usr_helena', 'merchant', 'mer_01', 'Helena Duarte', $3, $4, '2026-11-24T09:00:00-03:00')",
        DEMO_EMAIL,
        carla,
        UNDER_REVIEW_EMAIL,
        helena
    )
    .execute(&mut *tx)
    .await
    .map_err(e)?;

    let padrao = model::load_rate_table(&mut *tx, "rt_padrao")
        .await
        .map_err(|_| "load rt_padrao")?
        .table;
    let mut installments = vec![];
    for (id, day, time, brand, method, count, gross) in SALES {
        let sale = Sale::create(
            NewSale {
                id: id.into(),
                sale_date: day,
                brand,
                payment_method: method,
                installment_count: count,
                gross: Cents::new(gross),
            },
            &padrao,
        )
        .map_err(|err| format!("{id}: {err}"))?;
        let as_i32 = |n: u32| i32::try_from(n).map_err(|err| err.to_string());
        sqlx::query!(
            "INSERT INTO sales (id, merchant_id, sold_at, sale_date, brand, payment_method, product,
                 installment_count, gross, fee_bp, fee, net, rate_table_version_id)
             VALUES ($1, 'mer_03', $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
            sale.id,
            at(day, time)?,
            sale.sale_date,
            model::brand_str(sale.brand),
            model::method_str(sale.payment_method),
            model::product_str(sale.product),
            as_i32(sale.installment_count)?,
            sale.gross.get(),
            as_i32(sale.fee_bp.get())?,
            sale.fee.get(),
            sale.net.get(),
            sale.rate_table_version_id
        )
        .execute(&mut *tx)
        .await
        .map_err(e)?;
        for mut inst in sale.installments {
            if inst.due_date <= TODAY {
                inst.receive().map_err(|err| err.to_string())?;
            }
            let iid = installment_id(id, inst.id.number);
            sqlx::query!(
                "INSERT INTO installments (id, sale_id, merchant_id, number, installment_count,
                     due_date, status, gross, fee, net)
                 VALUES ($1, $2, 'mer_03', $3, $4, $5, $6, $7, $8, $9)",
                iid,
                id,
                as_i32(inst.id.number)?,
                as_i32(inst.installment_count)?,
                inst.due_date,
                model::status_str(inst.status),
                inst.gross.get(),
                inst.fee.get(),
                inst.net.get()
            )
            .execute(&mut *tx)
            .await
            .map_err(e)?;
            installments.push((iid, brand, method, sale.sale_date, inst));
        }
    }

    let mut ledger = Ledger::new();
    for iid in SETTLED {
        let (_, brand, method, sale_date, inst) = installments
            .iter()
            .find(|(i, ..)| i == iid)
            .ok_or_else(|| format!("{iid} not seeded"))?;
        if inst.status != InstallmentStatus::Received {
            return Err(format!("{iid} is not received"));
        }
        ledger
            .post(inst.due_date, EntryKind::InstallmentSettlement, inst.net)
            .map_err(|err| format!("{iid}: {err}"))?;
        let entry = ledger.entries().last().ok_or("ledger")?;
        let (description, detail) = model::settlement_texts(
            *brand,
            *method,
            inst.id.number,
            inst.installment_count,
            *sale_date,
        );
        sqlx::query!(
            "INSERT INTO ledger_entries (merchant_id, posted_on, kind, description, detail, amount,
                 balance_after, sale_id, installment_id)
             VALUES ('mer_03', $1, 'installment_settlement', $2, $3, $4, $5, $6, $7)",
            entry.posted_on,
            description,
            detail,
            entry.amount.get(),
            entry.balance_after.get(),
            inst.id.sale_id,
            iid
        )
        .execute(&mut *tx)
        .await
        .map_err(e)?;
    }

    // `AnticipationHistory`: totals only (the example has no installments for them).
    sqlx::query!(
        "INSERT INTO anticipations (id, merchant_id, created_at, credited_on, installment_count,
             face_value, cost, net, monthly_rate_bp, status)
         VALUES ('ant_20261112_01', 'mer_03', '2026-11-12T10:20:00-03:00', '2026-11-12', 3, 124000, 987, 123013, 199, 'simulated'),
                ('ant_20261028_01', 'mer_03', '2026-10-28T16:05:00-03:00', '2026-10-28', 5, 231550, 2304, 229246, 199, 'simulated')"
    )
    .execute(&mut *tx)
    .await
    .map_err(e)?;

    tx.commit().await.map_err(e)?;
    Ok(())
}
