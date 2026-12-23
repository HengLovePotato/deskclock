//! Deskclock API library: everything the binary and the integration tests share.

pub mod auth;
pub mod config;
pub mod domain;
pub mod error;
pub mod http;
pub mod jobs;
pub mod openapi;
pub mod seed;
pub mod services;
pub mod state;

pub use http::router;
pub use state::AppState;

/// The SQL migrations in `migrations/`, embedded in the binary.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");
