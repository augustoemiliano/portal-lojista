//! Session, CSRF, Origin, rate limit, enumeration, password flows and tenancy.
//! Run by `scripts/verify.sh` (needs Docker): `cargo test -- --include-ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use api::seed::{DEMO_EMAIL, DEMO_PASSWORD, UNDER_REVIEW_EMAIL, UNDER_REVIEW_PASSWORD};
use common::{ORIGIN, TestApp};
use serde_json::json;
use sqlx::PgPool;

/// Merchant B with its own user, sale, installment and ledger entry.
async fn second_merchant(db: &PgPool) {
    let hash = api::security::hash_password("Outra2026x".into())
        .await
        .unwrap();
    for sql in [
        "INSERT INTO merchants (id, store_name, legal_name, cnpj, status, signed_up_on, rate_table_id)
         VALUES ('mer_b', 'Loja B', 'Loja B Ltda.', '11222333000181', 'active', '2026-01-10', 'rt_padrao')",
        "INSERT INTO sales (id, merchant_id, sold_at, sale_date, brand, payment_method, product,
             installment_count, gross, fee_bp, fee, net, rate_table_version_id)
         VALUES ('sal_b_1', 'mer_b', '2026-11-20T12:00:00-03:00', '2026-11-20', 'visa', 'credit',
                 'credit_one_shot', 1, 10000, 289, 289, 9711, 'rtv_padrao_20260901')",
        "INSERT INTO installments (id, sale_id, merchant_id, number, installment_count, due_date,
             status, gross, fee, net)
         VALUES ('ins_b_1', 'sal_b_1', 'mer_b', 1, 1, '2026-11-26', 'expected', 10000, 289, 9711)",
    ] {
        sqlx::query(sql).execute(db).await.unwrap();
    }
    sqlx::query(
        "INSERT INTO users (id, role, merchant_id, name, email, password_hash)
         VALUES ('usr_b', 'merchant', 'mer_b', 'Bia', 'bia@lojab.example', $1)",
    )
    .bind(hash)
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn merchant_a_cannot_read_merchant_b(db: PgPool) {
    let app = TestApp::seeded(db).await;
    second_merchant(&app.db).await;

    let mut carla = app.carla().await;
    let other = carla.get("/v1/sales/sal_b_1").await;
    assert_eq!((other.status, other.problem()), (404, "not-found".into()));
    let week = carla
        .get("/v1/receivables?from=2026-11-23&to=2026-11-27")
        .await
        .json();
    assert!(!week.to_string().contains("ins_b_1"));
    assert_eq!(week["total_net"], 762664);
    let picked = carla
        .write(
            "POST",
            "/v1/anticipations/simulations",
            &json!({ "mode": "installments", "installment_ids": ["ins_b_1"] }),
        )
        .await;
    assert_eq!(picked.status, 422);

    let mut bia = app.client();
    assert_eq!(
        bia.login("bia@lojab.example", "Outra2026x").await.status,
        200
    );
    assert_eq!(bia.get("/v1/sales/sal_b_1").await.status, 200);
    assert_eq!(bia.get("/v1/sales/sal_20261125_1432").await.status, 404);
    assert_eq!(bia.get("/v1/ledger").await.json()["balance"], 0);
    let bia_week = bia
        .get("/v1/receivables?from=2026-11-23&to=2026-11-27")
        .await
        .json();
    assert_eq!(bia_week["total_net"], 9711);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn session_cookie_csrf_and_logout(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut anon = app.client();
    let res = anon.get("/v1/home").await;
    assert_eq!((res.status, res.problem()), (401, "unauthenticated".into()));

    let mut c = app.client();
    let login = c.login(DEMO_EMAIL, DEMO_PASSWORD).await;
    let cookie = login.header("set-cookie").unwrap();
    assert!(cookie.starts_with("session="));
    assert!(
        cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax") && cookie.contains("Path=/")
    );
    assert_eq!(login.header("cache-control"), Some("no-store"));
    assert_eq!(login.header("x-content-type-options"), Some("nosniff"));
    // Only a hash of the id is stored.
    let raw = c.cookie.clone().unwrap();
    let stored: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sessions WHERE id_hash = sha256(convert_to($1, 'UTF8'))",
    )
    .bind(&raw)
    .fetch_one(&app.db)
    .await
    .unwrap();
    assert_eq!(stored, 1);

    // Unsafe method without or with a wrong CSRF token.
    let body = json!({ "mode": "until", "until": "2026-11-27" });
    let none = c
        .send("POST", "/v1/anticipations/simulations", &[], Some(&body))
        .await;
    assert_eq!((none.status, none.problem()), (403, "csrf-failed".into()));
    let wrong = c
        .send(
            "POST",
            "/v1/anticipations/simulations",
            &[("X-CSRF-Token", "nope")],
            Some(&body),
        )
        .await;
    assert_eq!(wrong.status, 403);

    // A new login rotates the id and revokes the session it was sent with.
    let old = c.cookie.clone();
    c.login(DEMO_EMAIL, DEMO_PASSWORD).await;
    assert_ne!(c.cookie, old);
    let mut stale = app.client();
    stale.cookie = old;
    assert_eq!(stale.get("/v1/me").await.status, 401);

    let out = c.write("DELETE", "/v1/session", &json!({})).await;
    assert_eq!(out.status, 204);
    assert!(out.header("set-cookie").unwrap().contains("Max-Age=0"));
    assert_eq!(c.cookie, None);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn idle_session_expires(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.carla().await;
    assert_eq!(c.get("/v1/me").await.status, 200);
    sqlx::query("UPDATE sessions SET last_seen_at = last_seen_at - interval '31 minutes'")
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(c.get("/v1/me").await.status, 401);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn public_routes_check_origin(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.client();
    let body = json!({ "email": DEMO_EMAIL, "password": DEMO_PASSWORD });
    for headers in [vec![], vec![("Origin", "https://evil.example")]] {
        let res = c.send("POST", "/v1/session", &headers, Some(&body)).await;
        assert_eq!((res.status, res.problem()), (403, "csrf-failed".into()));
    }
    let reset = c
        .send(
            "POST",
            "/v1/password-resets",
            &[("Origin", "https://evil.example")],
            Some(&json!({ "email": DEMO_EMAIL })),
        )
        .await;
    assert_eq!(reset.status, 403);
    assert_eq!(c.cookie, None);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn login_does_not_enumerate_and_is_rate_limited(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.client();
    let unknown = c.login("ninguem@example.com", "Errada2026").await;
    let wrong = c.login(DEMO_EMAIL, "Errada2026").await;
    assert_eq!((unknown.status, wrong.status), (401, 401));
    assert_eq!(unknown.body, wrong.body);

    let invalid = c
        .public("POST", "/v1/session", &json!({ "email": "x" }))
        .await;
    assert_eq!(invalid.status, 422);
    let fields: Vec<String> = invalid.json()["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["field"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(fields, ["email", "password"]);

    // 5 failures per e-mail + IP in 15 minutes; the 6th attempt is refused even with the
    // right password.
    for _ in 0..4 {
        assert_eq!(c.login(DEMO_EMAIL, "Errada2026").await.status, 401);
    }
    let limited = c.login(DEMO_EMAIL, DEMO_PASSWORD).await;
    assert_eq!(
        (limited.status, limited.problem()),
        (429, "rate-limited".into())
    );
    assert!(limited.header("retry-after").is_some());

    let review = app
        .client()
        .login(UNDER_REVIEW_EMAIL, UNDER_REVIEW_PASSWORD)
        .await;
    assert_eq!(
        (review.status, review.problem()),
        (403, "merchant-not-active".into())
    );
    assert_eq!(review.json()["merchant_status"], "under_review");
    // A wrong password for a merchant under review says nothing about the merchant.
    let review_wrong = app.client().login(UNDER_REVIEW_EMAIL, "Errada2026").await;
    assert_eq!(review_wrong.body, wrong.body);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn password_change_rotates_and_revokes(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut other_device = app.carla().await;
    let mut c = app.carla().await;
    let bad = c
        .write(
            "PUT",
            "/v1/me/password",
            &json!({ "current_password": "Errada2026", "new_password": "Trigo2027x" }),
        )
        .await;
    assert_eq!(bad.status, 422);
    assert_eq!(bad.json()["errors"][0]["field"], "current_password");
    let weak = c
        .write(
            "PUT",
            "/v1/me/password",
            &json!({ "current_password": DEMO_PASSWORD, "new_password": "fraca" }),
        )
        .await;
    assert_eq!(weak.json()["errors"][0]["field"], "new_password");

    let old = c.cookie.clone();
    let ok = c
        .write(
            "PUT",
            "/v1/me/password",
            &json!({ "current_password": DEMO_PASSWORD, "new_password": "Trigo2027x" }),
        )
        .await;
    assert_eq!(ok.status, 204, "{}", ok.body);
    assert_ne!(c.cookie, old);
    assert_eq!(c.get("/v1/me").await.status, 200);
    assert_eq!(other_device.get("/v1/me").await.status, 401);
    assert_eq!(
        app.client().login(DEMO_EMAIL, "Trigo2027x").await.status,
        200
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn password_reset_is_single_use(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut session = app.carla().await;
    let mut c = app.client();
    for email in [DEMO_EMAIL, "ninguem@example.com"] {
        let res = c
            .public("POST", "/v1/password-resets", &json!({ "email": email }))
            .await;
        assert_eq!((res.status, res.body.as_str()), (202, ""));
    }
    let stored: Vec<(Vec<u8>, String)> =
        sqlx::query_as("SELECT token_hash, user_id FROM password_resets")
            .fetch_all(&app.db)
            .await
            .unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].0.len(), 32, "only the SHA-256 is stored");

    // The token is only e-mailed (logged in dev); plant a known one to finish the flow.
    let token = "a".repeat(64);
    sqlx::query("UPDATE password_resets SET token_hash = sha256(convert_to($1, 'UTF8'))")
        .bind(&token)
        .execute(&app.db)
        .await
        .unwrap();
    let body = json!({ "token": token, "new_password": "Trigo2027x" });
    let ok = c
        .public("POST", "/v1/password-resets/confirmation", &body)
        .await;
    assert_eq!(ok.status, 204, "{}", ok.body);
    let again = c
        .public("POST", "/v1/password-resets/confirmation", &body)
        .await;
    assert_eq!(
        (again.status, again.problem()),
        (410, "reset-token-invalid".into())
    );
    assert_eq!(session.get("/v1/me").await.status, 401);
    assert_eq!(
        app.client().login(DEMO_EMAIL, "Trigo2027x").await.status,
        200
    );

    // Expired tokens are refused too.
    sqlx::query(
        "INSERT INTO password_resets (token_hash, user_id, created_at, expires_at)
         VALUES (sha256(convert_to($1, 'UTF8')), 'usr_carla', '2026-01-01T10:00:00-03:00', '2026-01-01T10:30:00-03:00')",
    )
    .bind("b".repeat(64))
    .execute(&app.db)
    .await
    .unwrap();
    let expired = c
        .public(
            "POST",
            "/v1/password-resets/confirmation",
            &json!({ "token": "b".repeat(64), "new_password": "Trigo2027y" }),
        )
        .await;
    assert_eq!(expired.status, 410);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "needs Postgres (DATABASE_URL); scripts/verify.sh runs it"]
async fn signup_creates_a_merchant_under_review(db: PgPool) {
    let app = TestApp::seeded(db).await;
    let mut c = app.client();
    let start = c
        .public(
            "POST",
            "/v1/signups",
            &json!({ "owner_name": "Helena Duarte", "email": "Nova@TrigoBom.example", "password": "TrigoBom2026" }),
        )
        .await;
    assert_eq!(start.status, 201, "{}", start.body);
    let draft = start.json();
    let id = draft["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("sgn_") && id.len() == 36);
    assert_eq!(draft["status"], "pending_store");
    assert_eq!(draft["email"], "nova@trigobom.example");
    assert!(!start.body.contains("TrigoBom2026"));

    let read = c.get(&format!("/v1/signups/{id}")).await.json();
    assert_eq!(read, draft);
    assert_eq!(c.get("/v1/signups/sgn_unknown").await.status, 404);

    let store = |cnpj: &str| json!({ "cnpj": cnpj, "store_name": "Padaria Trigo Bom", "monthly_card_volume": "up_to_20k", "terms_accepted": true });
    let bad = c
        .public(
            "PUT",
            &format!("/v1/signups/{id}/store"),
            &store("45987321000110"),
        )
        .await;
    assert_eq!(bad.json()["errors"][0]["field"], "cnpj");
    let done = c
        .public(
            "PUT",
            &format!("/v1/signups/{id}/store"),
            &store("45987321000160"),
        )
        .await;
    assert_eq!(done.status, 200, "{}", done.body);
    assert_eq!(done.json()["status"], "under_review");
    assert_eq!(done.json()["expires_at"], serde_json::Value::Null);
    let twice = c
        .public(
            "PUT",
            &format!("/v1/signups/{id}/store"),
            &store("45987321000160"),
        )
        .await;
    assert_eq!(twice.status, 404);

    let login = app
        .client()
        .login("nova@trigobom.example", "TrigoBom2026")
        .await;
    assert_eq!(
        (login.status, login.problem()),
        (403, "merchant-not-active".into())
    );

    // An e-mail that already has an account: same answers, nothing created.
    let users_before: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&app.db)
        .await
        .unwrap();
    let dup = c
        .public(
            "POST",
            "/v1/signups",
            &json!({ "owner_name": "Outra Pessoa", "email": DEMO_EMAIL, "password": "Outra2026x" }),
        )
        .await;
    assert_eq!(dup.status, 201);
    let dup_id = dup.json()["id"].as_str().unwrap().to_owned();
    let dup_done = c
        .public(
            "PUT",
            &format!("/v1/signups/{dup_id}/store"),
            &store("11222333000181"),
        )
        .await;
    assert_eq!(dup_done.status, 200);
    assert_eq!(dup_done.json()["status"], "under_review");
    let users_after: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(users_after, users_before);
    assert_eq!(
        app.client().login(DEMO_EMAIL, DEMO_PASSWORD).await.status,
        200
    );
    let _ = ORIGIN;
}
