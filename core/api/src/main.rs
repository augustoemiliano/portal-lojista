//! Runs the API: `cargo run -p api` with the variables of `.env.example`.

use std::net::SocketAddr;

use api::config::Config;
use api::{AppState, app};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_env()?;
    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(std::time::Duration::from_secs(3))
        .connect(&config.database_url)
        .await
        .map_err(|e| format!("database: {e}"))?;
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .map_err(|e| format!("migrations: {e}"))?;
    if config.today.is_some() {
        eprintln!("warning: PORTAL_TODAY is set; \"today\" is fixed for the demo data");
    }
    if !config.cookie_secure {
        eprintln!("warning: COOKIE_SECURE=false; use only on http://localhost");
    }
    let addr = config.bind_addr;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {addr}: {e}"))?;
    eprintln!("api listening on http://{addr}");
    axum::serve(
        listener,
        app(AppState::new(db, config)).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
    .map_err(|e| format!("server: {e}"))
}
