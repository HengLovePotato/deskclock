use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use super::extract::{Json, Path};
use crate::{
    auth::CurrentUser,
    error::{AppResult, ErrorBody},
    services::settings::{self, BusinessHours, Holiday, NewHoliday, SlaPolicy, WorkspaceSettings},
    state::AppState,
};

#[utoipa::path(get, path = "/api/v1/settings", tag = "settings", security(("session" = [])),
    responses((status = 200, body = WorkspaceSettings)))]
pub async fn get(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> AppResult<Json<WorkspaceSettings>> {
    Ok(Json(settings::get_settings(&state.pool).await?))
}

/// Update the workspace name, time zone, at-risk threshold and auto-close period (admins only).
#[utoipa::path(put, path = "/api/v1/settings", tag = "settings", security(("session" = [])), request_body = WorkspaceSettings,
    responses((status = 200, body = WorkspaceSettings), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn put(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<WorkspaceSettings>,
) -> AppResult<Json<WorkspaceSettings>> {
    user.require_admin()?;
    Ok(Json(
        settings::update_settings(&state.pool, input, state.now()).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/settings/business-hours", tag = "settings", security(("session" = [])),
    responses((status = 200, body = BusinessHours)))]
pub async fn get_hours(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> AppResult<Json<BusinessHours>> {
    Ok(Json(settings::get_business_hours(&state.pool).await?))
}

/// Replace the weekly opening hours (admins only). Deadlines of unclosed tickets are recomputed.
#[utoipa::path(put, path = "/api/v1/settings/business-hours", tag = "settings", security(("session" = [])),
    request_body = BusinessHours,
    responses((status = 200, body = BusinessHours), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn put_hours(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<BusinessHours>,
) -> AppResult<Json<BusinessHours>> {
    user.require_admin()?;
    Ok(Json(
        settings::put_business_hours(&state.pool, input, state.now()).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/settings/holidays", tag = "settings", security(("session" = [])),
    responses((status = 200, body = Vec<Holiday>)))]
pub async fn list_holidays(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> AppResult<Json<Vec<Holiday>>> {
    Ok(Json(settings::list_holidays(&state.pool).await?))
}

#[utoipa::path(post, path = "/api/v1/settings/holidays", tag = "settings", security(("session" = [])),
    request_body = NewHoliday,
    responses((status = 201, body = Holiday), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn add_holiday(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<NewHoliday>,
) -> AppResult<(StatusCode, Json<Holiday>)> {
    user.require_admin()?;
    Ok((
        StatusCode::CREATED,
        Json(settings::add_holiday(&state.pool, input, state.now()).await?),
    ))
}

#[utoipa::path(delete, path = "/api/v1/settings/holidays/{id}", tag = "settings", security(("session" = [])),
    params(("id" = Uuid, Path)),
    responses((status = 204, description = "Deleted"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_holiday(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    user.require_admin()?;
    settings::delete_holiday(&state.pool, id, state.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/settings/sla-policies", tag = "settings", security(("session" = [])),
    responses((status = 200, body = Vec<SlaPolicy>)))]
pub async fn list_policies(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> AppResult<Json<Vec<SlaPolicy>>> {
    Ok(Json(settings::list_policies(&state.pool).await?))
}

/// Update SLA targets per priority (admins only). Deadlines of unclosed tickets are recomputed.
#[utoipa::path(put, path = "/api/v1/settings/sla-policies", tag = "settings", security(("session" = [])),
    request_body = Vec<SlaPolicy>,
    responses((status = 200, body = Vec<SlaPolicy>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn put_policies(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<Vec<SlaPolicy>>,
) -> AppResult<Json<Vec<SlaPolicy>>> {
    user.require_admin()?;
    Ok(Json(
        settings::put_policies(&state.pool, input, state.now()).await?,
    ))
}
