//! Test harness: the real server on an ephemeral port, a fresh database per test
//! (`#[sqlx::test]`), and a minimal HTTP/1.1 client with a cookie jar (no extra crates).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::net::SocketAddr;

use api::config::Config;
use api::{AppState, app};
use serde_json::Value;
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const ORIGIN: &str = "http://localhost:5173";

pub struct Res {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Res {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The `type` of a problem, without the base URI.
    pub fn problem(&self) -> String {
        self.json()["type"]
            .as_str()
            .unwrap()
            .trim_start_matches("https://portal-lojista.example/problems/")
            .to_owned()
    }
}

pub struct Client {
    addr: SocketAddr,
    pub cookie: Option<String>,
    pub csrf: Option<String>,
}

impl Client {
    pub async fn send(
        &mut self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Res {
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        if !body.is_empty() {
            req.push_str("Content-Type: application/json\r\n");
        }
        if let Some(c) = &self.cookie {
            req.push_str(&format!("Cookie: session={c}\r\n"));
        }
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(&body);
        let mut stream = TcpStream::connect(self.addr).await.unwrap();
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut raw = vec![];
        stream.read_to_end(&mut raw).await.unwrap();
        let text = String::from_utf8(raw).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let mut lines = head.split("\r\n");
        let status = lines
            .next()
            .unwrap()
            .split(' ')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let headers: Vec<(String, String)> = lines
            .filter_map(|l| l.split_once(": "))
            .map(|(k, v)| (k.to_lowercase(), v.to_owned()))
            .collect();
        for (k, v) in &headers {
            if k == "set-cookie" {
                let value = v.split(';').next().unwrap().trim_start_matches("session=");
                self.cookie = (!value.is_empty()).then(|| value.to_owned());
            }
        }
        Res {
            status,
            headers,
            body: body.to_owned(),
        }
    }

    pub async fn get(&mut self, path: &str) -> Res {
        self.send("GET", path, &[], None).await
    }

    /// Unsafe method with the session's CSRF token.
    pub async fn write(&mut self, method: &str, path: &str, body: &Value) -> Res {
        let csrf = self.csrf.clone().unwrap_or_default();
        self.send(method, path, &[("X-CSRF-Token", &csrf)], Some(body))
            .await
    }

    /// Unauthenticated unsafe route, from the allowed origin.
    pub async fn public(&mut self, method: &str, path: &str, body: &Value) -> Res {
        self.send(method, path, &[("Origin", ORIGIN)], Some(body))
            .await
    }

    pub async fn login(&mut self, email: &str, password: &str) -> Res {
        let res = self
            .public(
                "POST",
                "/v1/session",
                &serde_json::json!({ "email": email, "password": password }),
            )
            .await;
        if res.status == 200 {
            self.csrf = res.json()["csrf_token"].as_str().map(str::to_owned);
        }
        res
    }
}

pub struct TestApp {
    pub addr: SocketAddr,
    pub db: PgPool,
}

impl TestApp {
    /// Serves the API on 127.0.0.1:0 with the test settings (fixed today 2026-11-25).
    pub async fn start(db: PgPool) -> Self {
        let state = AppState::new(db.clone(), Config::for_tests(String::new()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(
                listener,
                app(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        Self { addr, db }
    }

    /// Seeds the demo data and starts the API.
    pub async fn seeded(db: PgPool) -> Self {
        api::seed::run(&db).await.unwrap();
        Self::start(db).await
    }

    pub fn client(&self) -> Client {
        Client {
            addr: self.addr,
            cookie: None,
            csrf: None,
        }
    }

    /// A client logged in as the demo merchant (Ateliê Carla).
    pub async fn carla(&self) -> Client {
        let mut c = self.client();
        let res = c
            .login(api::seed::DEMO_EMAIL, api::seed::DEMO_PASSWORD)
            .await;
        assert_eq!(res.status, 200, "{}", res.body);
        c
    }
}
