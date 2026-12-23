//! Background work that runs inside the API process.

use std::time::Duration;

use crate::{services::tickets, state::AppState};

/// Periodically closes tickets that have stayed resolved past the auto-close period.
pub fn spawn_auto_close(state: AppState) {
    let every = state.config.auto_close_interval_secs;
    if every == 0 {
        return;
    }
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(every));
        loop {
            tick.tick().await;
            match tickets::close_stale_resolved(&state.pool, state.now()).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(closed = n, "auto-closed resolved tickets"),
                Err(e) => tracing::warn!(error = %e, "auto-close failed"),
            }
        }
    });
}
