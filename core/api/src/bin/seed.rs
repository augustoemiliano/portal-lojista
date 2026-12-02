//! Loads the demo data into an empty database: `cargo run -p api --bin seed`.

#[tokio::main]
async fn main() {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("error: DATABASE_URL is required");
        std::process::exit(1);
    };
    let result = async {
        let db = sqlx::PgPool::connect(&url)
            .await
            .map_err(|e| format!("database: {e}"))?;
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .map_err(|e| format!("migrations: {e}"))?;
        api::seed::run(&db).await
    }
    .await;
    match result {
        Ok(()) => println!(
            "seeded: log in as {} / {} (run the API with PORTAL_TODAY={})",
            api::seed::DEMO_EMAIL,
            api::seed::DEMO_PASSWORD,
            api::seed::TODAY
        ),
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}
