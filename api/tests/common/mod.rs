//! Shared helpers for the integration tests: a router over a fresh database
//! (one per test, created by `#[sqlx::test]`), a fixed clock and JSON requests.
#![allow(dead_code)]

use std::sync::OnceLock;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chrono::{DateTime, Duration, Utc};
use deskclock_api::{AppState, auth, config::Config, router, state::Clock};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub const PASSWORD: &str = "test-password-123";

/// Tuesday 22 December 2026, 10:00 UTC — inside the default Mon–Fri 09:00–17:00 UTC calendar.
pub fn start_time() -> DateTime<Utc> {
    "2026-12-22T10:00:00Z".parse().unwrap()
}

fn password_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| auth::hash_password(PASSWORD).unwrap())
}

pub struct TestApp {
    pub pool: PgPool,
    pub clock: Clock,
    router: Router,
}

pub struct Response {
    pub status: StatusCode,
    pub body: Value,
    pub set_cookie: Option<String>,
}

impl TestApp {
    pub async fn new(pool: PgPool) -> Self {
        Self::with_config(pool, Config::for_tests()).await
    }

    pub async fn with_config(pool: PgPool, config: Config) -> Self {
        let clock = Clock::fixed(start_time());
        let mut state = AppState::new(pool.clone(), config);
        state.clock = clock.clone();
        Self {
            pool,
            clock,
            router: router(state),
        }
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    pub fn advance(&self, by: Duration) {
        self.clock.advance(by);
    }

    pub async fn request(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> Response {
        let mut builder = Request::builder().method(method.clone()).uri(path);
        if method != Method::GET {
            builder = builder.header("x-deskclock-csrf", "1");
        }
        if let Some(c) = cookie {
            builder = builder.header(header::COOKIE, c);
        }
        let req = match body {
            Some(b) => builder
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        self.send(req).await
    }

    pub async fn send(&self, req: Request<Body>) -> Response {
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let set_cookie = res
            .headers()
            .get(header::SET_COOKIE)
            .map(|v| v.to_str().unwrap().to_owned());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        Response {
            status,
            body,
            set_cookie,
        }
    }

    pub async fn get(&self, path: &str, cookie: &str) -> Response {
        self.request(Method::GET, path, Some(cookie), None).await
    }

    pub async fn post(&self, path: &str, cookie: &str, body: Value) -> Response {
        self.request(Method::POST, path, Some(cookie), Some(body))
            .await
    }

    pub async fn patch(&self, path: &str, cookie: &str, body: Value) -> Response {
        self.request(Method::PATCH, path, Some(cookie), Some(body))
            .await
    }

    pub async fn put(&self, path: &str, cookie: &str, body: Value) -> Response {
        self.request(Method::PUT, path, Some(cookie), Some(body))
            .await
    }

    pub async fn delete(&self, path: &str, cookie: &str) -> Response {
        self.request(Method::DELETE, path, Some(cookie), None).await
    }

    /// Inserts a team member and returns their id.
    pub async fn insert_user(&self, email: &str, name: &str, role: &str) -> String {
        let (id,): (uuid::Uuid,) = sqlx::query_as(
            "INSERT INTO users (email, name, password_hash, role) VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(email)
        .bind(name)
        .bind(password_hash())
        .bind(role)
        .fetch_one(&self.pool)
        .await
        .unwrap();
        id.to_string()
    }

    /// Signs in and returns the `Cookie` header value.
    pub async fn login(&self, email: &str) -> String {
        let res = self
            .request(
                Method::POST,
                "/api/v1/auth/login",
                None,
                Some(json!({"email": email, "password": PASSWORD})),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "login failed: {}", res.body);
        let cookie = res.set_cookie.expect("login sets a cookie");
        cookie.split(';').next().unwrap().to_owned()
    }

    /// Creates a user and signs them in: (id, cookie).
    pub async fn sign_up(&self, email: &str, name: &str, role: &str) -> (String, String) {
        let id = self.insert_user(email, name, role).await;
        let cookie = self.login(email).await;
        (id, cookie)
    }

    pub async fn admin(&self) -> (String, String) {
        self.sign_up("admin@example.com", "Ada Admin", "admin")
            .await
    }

    pub async fn agent(&self, name: &str) -> (String, String) {
        let email = format!("{}@example.com", name.to_lowercase().replace(' ', "."));
        self.sign_up(&email, name, "agent").await
    }

    /// Creates a ticket through the API on a customer's behalf and returns its number.
    pub async fn ticket(&self, cookie: &str, priority: &str) -> i64 {
        let res = self
            .post(
                "/api/v1/tickets",
                cookie,
                json!({
                    "customer_email": "casey@example.org",
                    "customer_name": "Casey Customer",
                    "subject": "Order arrived damaged",
                    "message": "The box was crushed and two bags split.",
                    "priority": priority,
                    "channel": "email"
                }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        res.body["ticket"]["id"].as_i64().unwrap()
    }

    pub async fn detail(&self, cookie: &str, id: i64) -> Value {
        let res = self.get(&format!("/api/v1/tickets/{id}"), cookie).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
        res.body
    }
}

pub fn ts(v: &Value) -> DateTime<Utc> {
    v.as_str()
        .unwrap_or_else(|| panic!("expected a timestamp, got {v}"))
        .parse()
        .unwrap()
}

pub fn utc(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}
