//! Runtime configuration, read once from environment variables.

use std::net::SocketAddr;

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct Config {
    /// PostgreSQL connection string.
    pub database_url: String,
    /// Address the HTTP server listens on.
    pub bind_addr: SocketAddr,
    /// Add `Secure` to the session cookie (turn on behind HTTPS).
    pub cookie_secure: bool,
    /// How long a sign-in lasts, in hours.
    pub session_ttl_hours: i64,
    /// Whether the public "submit a request" form accepts tickets.
    pub public_intake: bool,
    /// How often the background job closes stale resolved tickets, in seconds (0 = never).
    pub auto_close_interval_secs: u64,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?,
            bind_addr: env_or("BIND_ADDR", "0.0.0.0:8080")
                .parse()
                .context("BIND_ADDR must look like 0.0.0.0:8080")?,
            cookie_secure: env_bool("COOKIE_SECURE", false)?,
            session_ttl_hours: env_or("SESSION_TTL_HOURS", "336")
                .parse()
                .context("SESSION_TTL_HOURS must be a whole number of hours")?,
            public_intake: env_bool("PUBLIC_INTAKE_ENABLED", true)?,
            auto_close_interval_secs: env_or("AUTO_CLOSE_INTERVAL_SECS", "600")
                .parse()
                .context("AUTO_CLOSE_INTERVAL_SECS must be a whole number of seconds")?,
        })
    }

    /// Settings used by the integration tests.
    pub fn for_tests() -> Self {
        Self {
            database_url: String::new(),
            bind_addr: "127.0.0.1:0".parse().expect("valid address"),
            cookie_secure: false,
            session_ttl_hours: 24,
            public_intake: true,
            auto_close_interval_secs: 0,
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_owned())
}

fn env_bool(key: &str, default: bool) -> Result<bool> {
    match std::env::var(key) {
        Err(_) => Ok(default),
        Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" | "" => Ok(false),
            other => anyhow::bail!("{key} must be true or false, got {other:?}"),
        },
    }
}
