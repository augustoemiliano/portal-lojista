//! The portal against Postgres with the seed: the numbers of the contract examples.
//! Run by `scripts/verify.sh` (needs Docker): `cargo test -- --include-ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::TestApp;
use serde_json::{Value, json};
use sqlx::PgPool;

const PG: &str = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it";

fn day<'a>(week: &'a Value, date: &str) -> &'a Value {
    week["days"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["date"] == date)
        .unwrap_or_else(|| panic!("no day {date}"))
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn me_home_and_receivables_match_the_contract(db: PgPool) {
    let _ = PG;
    let app = TestApp::seeded(db).await;
    let mut c = app.carla().await;

    let me = c.get("/v1/me").await.json();
    assert_eq!(me["user"]["id"], "usr_carla");
    assert_eq!(me["role"], "merchant");
    assert_eq!(
        me["merchant"],
        json!({ "id": "mer_03", "store_name": "Ateliê Carla", "cnpj": "12345678000195", "status": "active" })
    );

    let week = c
        .get("/v1/receivables?from=2026-11-23&to=2026-11-27")
        .await
        .json();
    assert_eq!(week["total_net"], 762664);
    assert_eq!(week["next_from"], "2026-11-30");
    let totals: Vec<(String, i64, usize, String)> = week["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["date"].as_str().unwrap().to_owned(),
                d["total_net"].as_i64().unwrap(),
                d["installments"].as_array().unwrap().len(),
                d["status"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let expected = [
        ("2026-11-23", 112023, 4, "received"),
        ("2026-11-24", 97858, 3, "received"),
        ("2026-11-25", 141410, 4, "today"),
        ("2026-11-26", 230792, 4, "expected"),
        ("2026-11-27", 180581, 4, "expected"),
    ];
    assert_eq!(
        totals,
        expected
            .iter()
            .map(|(d, t, n, s)| (d.to_string(), *t, *n, s.to_string()))
            .collect::<Vec<_>>()
    );
    let elo_debit = day(&week, "2026-11-23")["installments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "ins_20261120_17760_1")
        .unwrap()
        .clone();
    assert_eq!(
        elo_debit,
        json!({ "id": "ins_20261120_17760_1", "sale_id": "sal_20261120_17760", "brand": "elo",
                "payment_method": "debit", "number": 1, "installment_count": 1,
                "due_date": "2026-11-23", "status": "received", "gross": 17760, "fee": 300,
                "net": 17460, "sale_date": "2026-11-20", "sale_gross": 17760,
                "anticipatable": false, "anticipation_id": null })
    );

    let only_expected = c
        .get("/v1/receivables?from=2026-11-23&to=2026-11-27&status=expected")
        .await
        .json();
    assert_eq!(only_expected["total_net"], 230792 + 180581);
    assert_eq!(only_expected["days"].as_array().unwrap().len(), 2);

    let home = c.get("/v1/home").await.json();
    assert_eq!(home["today"], "2026-11-25");
    assert_eq!(
        home["week"]["by_kind"],
        json!([
            { "kind": "credit_installments", "total_net": 473997, "share_bp": 6215 },
            { "kind": "credit_one_shot", "total_net": 224799, "share_bp": 2948 },
            { "kind": "debit", "total_net": 63868, "share_bp": 837 },
        ])
    );
    for (field, value) in [
        ("total_net", 762664),
        ("received_net", 209881),
        ("today_net", 141410),
        ("upcoming_net", 411373),
    ] {
        assert_eq!(home["week"][field], value, "week.{field}");
    }
    assert_eq!(
        home["sales_today"]["last_sale_at"],
        "2026-11-25T14:32:00-03:00"
    );

    let picker = c.get("/v1/anticipations/installments?limit=4").await.json();
    assert_eq!(picker["data"].as_array().unwrap().len(), 4);
    let first_days: Vec<(i64, i64, i64)> = picker["days"].as_array().unwrap()[..7]
        .iter()
        .map(|d| {
            (
                d["days_ahead"].as_i64().unwrap(),
                d["installment_count"].as_i64().unwrap(),
                d["total_net"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        first_days,
        vec![
            (1, 4, 230792),
            (2, 4, 180581),
            (5, 2, 89082),
            (6, 1, 26852),
            (7, 1, 48150),
            (8, 1, 33705),
            (9, 2, 53148)
        ]
    );
    let next = picker["next_cursor"].as_str().unwrap();
    let page2 = c
        .get(&format!(
            "/v1/anticipations/installments?limit=4&cursor={next}"
        ))
        .await
        .json();
    let ids = |v: &Value| -> Vec<String> {
        v["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(ids(&page2).iter().all(|id| !ids(&picker).contains(id)));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn sales_rates_and_account_match_the_contract(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.carla().await;

    let sale = c.get("/v1/sales/sal_20261125_1432").await.json();
    assert_eq!(
        (
            &sale["fee_bp"],
            &sale["fee"],
            &sale["net"],
            &sale["status"],
            &sale["product"]
        ),
        (
            &json!(370),
            &json!(1554),
            &json!(40446),
            &json!("expected"),
            &json!("credit_2_to_6")
        )
    );
    let dues: Vec<&str> = sale["installments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["due_date"].as_str().unwrap())
        .collect();
    // Installment 2 falls on Sunday 2027-01-24 and moves to Monday.
    assert_eq!(dues, ["2026-12-25", "2027-01-25", "2027-02-23"]);

    let old = c.get("/v1/sales/sal_20260530_553200").await.json();
    assert_eq!(old["fee_bp"], 440);
    assert_eq!(old["current_fee_bp"], 420);
    assert_eq!(old["fee_matches_table"], true);
    assert_eq!(old["status"], "partially_received");
    assert_eq!(old["remainder_in_first_installment"], true);
    assert_eq!(
        old["rate_table_version"],
        json!({ "id": "rtv_padrao_20260301", "rate_table_id": "rt_padrao", "rate_table_name": "Padrão",
                "effective_from": "2026-03-01", "effective_to": "2026-08-31" })
    );
    assert_eq!(old["installments"][0]["net"], 44078);
    assert_eq!(old["installments"][5]["due_date"], "2026-11-26");

    let today = c.get("/v1/sales?period=today").await.json();
    assert_eq!(
        today["summary"],
        json!({ "count": 3, "gross": 159410, "net": 153701 })
    );
    let first = c.get("/v1/sales?period=today&limit=2").await.json();
    assert_eq!(first["data"].as_array().unwrap().len(), 2);
    let cursor = first["next_cursor"].as_str().unwrap();
    let rest = c
        .get(&format!("/v1/sales?period=today&limit=2&cursor={cursor}"))
        .await
        .json();
    assert_eq!(rest["data"][0]["id"], "sal_20261125_0921");
    assert_eq!(rest["next_cursor"], Value::Null);
    let found = c.get("/v1/sales?period=this_month&amount=420").await.json();
    assert_eq!(found["data"][0]["id"], "sal_20261125_1432");

    let rates = c.get("/v1/rates").await.json();
    assert_eq!(rates["current"]["id"], "rtv_padrao_20260901");
    assert_eq!(
        rates["current"]["net_per_100"]["credit_2_to_6"]["visa_mastercard"],
        9630
    );
    assert_eq!(rates["current"]["changes"].as_array().unwrap().len(), 9);
    assert_eq!(rates["previous"]["effective_to"], "2026-08-31");
    assert_eq!(rates["settlement"]["debit"], "next_business_day");

    let quote = c
        .get("/v1/rates/quote?amount=50000&product=credit_2_to_6&brand_group=visa_mastercard")
        .await
        .json();
    assert_eq!(
        quote,
        json!({ "gross": 50000, "product": "credit_2_to_6", "brand_group": "visa_mastercard",
                "fee_bp": 370, "fee": 1850, "net": 48150, "settlement": "installment_every_30_days",
                "rate_table_version_id": "rtv_padrao_20260901" })
    );
    let bad = c.get("/v1/rates/quote?amount=0&product=debit").await;
    assert_eq!(bad.status, 422);
    let errors = bad.json();
    let fields: Vec<&str> = errors["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["field"].as_str().unwrap())
        .collect();
    assert_eq!(fields, ["amount", "brand_group"]);

    let account = c.get("/v1/account").await.json();
    assert_eq!(account["bank_account"]["account_masked"], "•••••42-7");
    assert_eq!(
        account["rate_table"],
        json!({ "name": "Padrão", "current_version_effective_from": "2026-09-01" })
    );

    let history = c.get("/v1/anticipations").await.json();
    assert_eq!(history["total_cost"], 3291);
    assert_eq!(history["data"][0]["id"], "ant_20261112_01");
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn simulate_confirm_and_ledger(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.carla().await;

    let before = c.get("/v1/ledger").await.json();
    assert_eq!(before["balance"], 351291);
    assert_eq!(before["data"][0]["id"], "led_0011");
    assert_eq!(before["data"][4]["id"], "led_0007");
    assert_eq!(before["data"][4]["balance_after"], 209881);

    let sim = c
        .write(
            "POST",
            "/v1/anticipations/simulations",
            &json!({ "mode": "until", "until": "2026-11-27" }),
        )
        .await;
    assert_eq!(sim.status, 201, "{}", sim.body);
    let sim = sim.json();
    assert_eq!(
        (
            &sim["installment_count"],
            &sim["face_value"],
            &sim["cost"],
            &sim["net"]
        ),
        (&json!(8), &json!(411373), &json!(393), &json!(410980))
    );
    assert_eq!(
        (&sim["days_ahead_min"], &sim["days_ahead_max"]),
        (&json!(1), &json!(2))
    );

    let by_ids = c
        .write(
            "POST",
            "/v1/anticipations/simulations",
            &json!({ "mode": "installments", "installment_ids": ["ins_20261027_99680_1", "ins_20260928_318000_2"] }),
        )
        .await
        .json();
    assert_eq!(
        (&by_ids["face_value"], &by_ids["cost"]),
        (&json!(96799 + 61246), &json!(64 + 81))
    );
    let received = c
        .write(
            "POST",
            "/v1/anticipations/simulations",
            &json!({ "mode": "installments", "installment_ids": ["ins_20261027_99680_1", "ins_20260924_128400_2"] }),
        )
        .await;
    assert_eq!(received.status, 422);
    assert_eq!(received.json()["errors"][0]["field"], "installment_ids[1]");

    let key = "3f1c9b0e-6a7d-4d2e-9f51-8a2b7c4e1d90";
    let body = json!({ "simulation_id": sim["id"] });
    let csrf = c.csrf.clone().unwrap();
    let headers = [("X-CSRF-Token", csrf.as_str()), ("Idempotency-Key", key)];
    let done = c
        .send("POST", "/v1/anticipations", &headers, Some(&body))
        .await;
    assert_eq!(done.status, 201, "{}", done.body);
    let done = done.json();
    assert_eq!(
        (
            &done["credited_on"],
            &done["installment_count"],
            &done["face_value"],
            &done["cost"],
            &done["net"],
            &done["status"]
        ),
        (
            &json!("2026-11-25"),
            &json!(8),
            &json!(411373),
            &json!(393),
            &json!(410980),
            &json!("simulated")
        )
    );

    // Same key and body: the original result. Same key, other body: 422.
    let replay = c
        .send("POST", "/v1/anticipations", &headers, Some(&body))
        .await;
    assert_eq!(
        (replay.status, replay.json()["id"].clone()),
        (201, done["id"].clone())
    );
    let reused = c
        .send(
            "POST",
            "/v1/anticipations",
            &headers,
            Some(&json!({ "simulation_id": "sim_other" })),
        )
        .await;
    assert_eq!(
        (reused.status, reused.problem()),
        (422, "idempotency-key-reused".into())
    );
    // Another key on the same simulation: the installments are no longer expected.
    let again = c
        .send(
            "POST",
            "/v1/anticipations",
            &[
                ("X-CSRF-Token", csrf.as_str()),
                ("Idempotency-Key", "9b1d2c3e-1111-4222-8333-444455556666"),
            ],
            Some(&body),
        )
        .await;
    assert_eq!(
        (again.status, again.problem()),
        (409, "simulation-stale".into())
    );
    let no_key = c.write("POST", "/v1/anticipations", &body).await;
    assert_eq!(no_key.json()["errors"][0]["field"], "Idempotency-Key");

    let after = c.get("/v1/ledger").await.json();
    assert_eq!(after["balance"], 351291 + 411373 - 393);
    assert_eq!(after["data"][0]["kind"], "anticipation_fee");
    assert_eq!(after["data"][0]["amount"], -393);
    assert_eq!(after["data"][1]["kind"], "anticipation_credit");
    assert_eq!(after["data"][1]["anticipation_id"], done["id"]);
    let debits = c.get("/v1/ledger?direction=debit").await.json();
    assert_eq!(
        debits["days"],
        json!([{ "date": "2026-11-25", "count": 1, "total": -393 }])
    );

    let week = c
        .get("/v1/receivables?from=2026-11-23&to=2026-11-27")
        .await
        .json();
    let today = day(&week, "2026-11-25");
    assert_eq!(today["total_net"], 141410 + 410980);
    assert_eq!(today["anticipations"][0]["net"], 410980);
    assert_eq!(week["days"].as_array().unwrap().len(), 3);
    let anticipated = c
        .get("/v1/receivables?from=2026-11-23&to=2026-11-27&status=anticipated")
        .await
        .json();
    assert_eq!(anticipated["total_net"], 410980);

    let sale = c.get("/v1/sales/sal_20261027_99680").await.json();
    assert_eq!(sale["status"], "anticipated");
    assert_eq!(sale["installments"][0]["anticipation_id"], done["id"]);

    let csv = c
        .get("/v1/ledger/export?from=2026-11-01&to=2026-11-25")
        .await;
    assert_eq!(csv.status, 200);
    assert_eq!(
        csv.header("content-disposition"),
        Some("attachment; filename=\"extrato-2026-11-01-a-2026-11-25.csv\"")
    );
    let lines: Vec<&str> = csv.body.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(
        lines[..4],
        [
            "data;lancamento;detalhe;valor;saldo",
            "23/11/2026;Recebimento · Visa crédito;Parcela 2 de 3 · venda de 24/09;412,16;412,16",
            "23/11/2026;Recebimento · Mastercard crédito;Parcela 1 de 2 · venda de 24/10;288,42;700,58",
            "23/11/2026;Recebimento · Elo débito;Venda de 20/11;174,60;875,18",
        ]
    );
    assert_eq!(
        lines.last().copied(),
        Some("25/11/2026;Custo da antecipação;8 parcelas · 1,99% ao mês;-3,93;7622,71")
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn expired_simulation_is_stale(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.carla().await;
    let sim = c
        .write(
            "POST",
            "/v1/anticipations/simulations",
            &json!({ "mode": "days", "dates": ["2026-11-30"] }),
        )
        .await
        .json();
    assert_eq!(sim["installment_count"], 2);
    sqlx::query("UPDATE simulations SET expires_at = expires_at - interval '11 minutes'")
        .execute(&app.db)
        .await
        .unwrap();
    let csrf = c.csrf.clone().unwrap();
    let res = c
        .send(
            "POST",
            "/v1/anticipations",
            &[
                ("X-CSRF-Token", csrf.as_str()),
                ("Idempotency-Key", "0b7f4b8e-2f4c-4d7e-9c55-3a1d2e3f4a5b"),
            ],
            Some(&json!({ "simulation_id": sim["id"] })),
        )
        .await;
    assert_eq!(
        (res.status, res.problem()),
        (409, "simulation-stale".into())
    );
    let missing = c
        .send(
            "POST",
            "/v1/anticipations",
            &[
                ("X-CSRF-Token", csrf.as_str()),
                ("Idempotency-Key", "1b7f4b8e-2f4c-4d7e-9c55-3a1d2e3f4a5b"),
            ],
            Some(&json!({ "simulation_id": "sim_nope" })),
        )
        .await;
    assert_eq!(missing.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn periods_and_navigation_are_resolved_by_the_api(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.carla().await;

    // Receivables: no window = this week (Mon-Fri); prev/next shift whole weeks.
    let week = c.get("/v1/receivables").await.json();
    assert_eq!(
        (&week["from"], &week["to"]),
        (&json!("2026-11-23"), &json!("2026-11-27"))
    );
    assert_eq!(week["total_net"], 762664);
    assert_eq!(
        (&week["previous_from"], &week["previous_to"]),
        (&json!("2026-11-16"), &json!("2026-11-20"))
    );
    assert_eq!(
        (&week["next_from"], &week["next_to"]),
        (&json!("2026-11-30"), &json!("2026-12-04"))
    );
    let half = c.get("/v1/receivables?from=2026-11-23").await;
    assert_eq!(half.status, 422);
    assert_eq!(half.json()["errors"][0]["field"], "to");
    let last = c
        .get("/v1/receivables?from=2027-06-21&to=2027-06-25")
        .await
        .json();
    assert_eq!(
        (&last["next_from"], &last["next_to"]),
        (&Value::Null, &Value::Null)
    );

    // Sales: the resolved period and today come back; from/to win over period.
    let today = c.get("/v1/sales").await.json();
    assert_eq!(today["today"], "2026-11-25");
    assert_eq!(
        today["period"],
        json!({ "from": "2026-11-25", "to": "2026-11-25" })
    );
    let month = c.get("/v1/sales?period=this_month").await.json();
    assert_eq!(
        month["period"],
        json!({ "from": "2026-11-01", "to": "2026-11-25" })
    );
    let range = c
        .get("/v1/sales?period=today&from=2026-11-20&to=2026-11-24")
        .await
        .json();
    assert_eq!(
        range["period"],
        json!({ "from": "2026-11-20", "to": "2026-11-24" })
    );
    assert_eq!(range["summary"]["count"], 3);
    let dates: Vec<&str> = range["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["date"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2026-11-24", "2026-11-23", "2026-11-20"]);
    for bad in [
        "/v1/sales?from=2026-11-20",
        "/v1/sales?from=2026-11-24&to=2026-11-20",
        "/v1/sales?from=2025-01-01&to=2026-11-25",
        "/v1/sales?from=2026-11-31&to=2026-12-01",
    ] {
        assert_eq!(c.get(bad).await.status, 422, "{bad}");
    }

    // Sale detail: its São Paulo day and whether it is today.
    let sold_today = c.get("/v1/sales/sal_20261125_1432").await.json();
    assert_eq!(
        (&sold_today["sale_date"], &sold_today["is_today"]),
        (&json!("2026-11-25"), &json!(true))
    );
    let old = c.get("/v1/sales/sal_20260530_553200").await.json();
    assert_eq!(
        (&old["sale_date"], &old["is_today"]),
        (&json!("2026-05-30"), &json!(false))
    );
}
