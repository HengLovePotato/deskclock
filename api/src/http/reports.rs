use axum::extract::State;

use super::extract::{Json, Query};
use crate::{
    auth::CurrentUser,
    error::AppResult,
    services::reports::{self, Dashboard, ReportQuery, SlaReport},
    state::AppState,
};

/// Queue counts, the tickets that need attention now, and 30-day SLA compliance.
#[utoipa::path(get, path = "/api/v1/dashboard", tag = "reports", security(("session" = [])),
    responses((status = 200, body = Dashboard)))]
pub async fn dashboard(
    State(state): State<AppState>,
    user: CurrentUser,
) -> AppResult<Json<Dashboard>> {
    Ok(Json(
        reports::dashboard(&state.pool, &user, state.now()).await?,
    ))
}

/// SLA compliance by priority and agent, medians, and daily volume.
#[utoipa::path(get, path = "/api/v1/reports/sla", tag = "reports", security(("session" = [])), params(ReportQuery),
    responses((status = 200, body = SlaReport)))]
pub async fn sla(
    State(state): State<AppState>,
    _user: CurrentUser,
    Query(q): Query<ReportQuery>,
) -> AppResult<Json<SlaReport>> {
    Ok(Json(
        reports::sla_report(&state.pool, q, state.now()).await?,
    ))
}
