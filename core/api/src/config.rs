//! Configuration from environment variables (see `.env.example` at the repository root).

use std::net::SocketAddr;

use time::Date;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    /// `Secure` cookie named `__Host-session`. Off only for plain-HTTP local development,
    /// where the cookie is called `session` (browsers reject `__Host-` without `Secure`).
    pub cookie_secure: bool,
    /// Origins allowed to call the unauthenticated unsafe routes (login, sign-up, reset).
    pub allowed_origins: Vec<String>,
    /// Base URL of the portal, for the password reset link.
    pub portal_url: String,
    /// Fixed "today" (São Paulo) for the demo data. Never set in production.
    pub today: Option<Date>,
    /// There is no e-mail transport yet: when true, the messages that would be e-mailed
    /// (reset links, sign-up notices) are written to the log. Development only.
    pub dev_mail_log: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        let database_url = var("DATABASE_URL").ok_or("DATABASE_URL is required")?;
        let bind_addr = var("BIND_ADDR")
            .unwrap_or_else(|| "127.0.0.1:8080".into())
            .parse()
            .map_err(|_| "BIND_ADDR must be host:port")?;
        let flag = |name: &str, default: bool| -> Result<bool, String> {
            match var(name).as_deref() {
                None => Ok(default),
                Some("true") => Ok(true),
                Some("false") => Ok(false),
                Some(_) => Err(format!("{name} must be true or false")),
            }
        };
        let today = match var("PORTAL_TODAY") {
            None => None,
            Some(s) => Some(crate::input::parse_date(&s).ok_or("PORTAL_TODAY must be YYYY-MM-DD")?),
        };
        Ok(Self {
            database_url,
            bind_addr,
            cookie_secure: flag("COOKIE_SECURE", true)?,
            allowed_origins: var("ALLOWED_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .map(|o| o.trim().trim_end_matches('/').to_owned())
                .filter(|o| !o.is_empty())
                .collect(),
            portal_url: var("PORTAL_URL").unwrap_or_else(|| "http://localhost:5173".into()),
            today,
            dev_mail_log: flag("DEV_MAIL_LOG", false)?,
        })
    }

    /// Settings for tests: secure cookie off, one allowed origin, fixed demo date.
    pub fn for_tests(database_url: String) -> Self {
        Self {
            database_url,
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            cookie_secure: false,
            allowed_origins: vec!["http://localhost:5173".into()],
            portal_url: "http://localhost:5173".into(),
            today: crate::input::parse_date("2026-11-25"),
            dev_mail_log: false,
        }
    }

    pub fn cookie_name(&self) -> &'static str {
        if self.cookie_secure {
            "__Host-session"
        } else {
            "session"
        }
    }
}
