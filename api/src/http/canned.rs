use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use super::extract::{Json, Path};
use crate::{
    auth::CurrentUser,
    error::{AppResult, ErrorBody},
    services::canned::{self, CannedInput, CannedResponse},
    state::AppState,
};

#[utoipa::path(get, path = "/api/v1/canned-responses", tag = "canned responses", security(("session" = [])),
    responses((status = 200, body = Vec<CannedResponse>)))]
pub async fn list(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> AppResult<Json<Vec<CannedResponse>>> {
    Ok(Json(canned::list(&state.pool).await?))
}

#[utoipa::path(post, path = "/api/v1/canned-responses", tag = "canned responses", security(("session" = [])),
    request_body = CannedInput, responses((status = 201, body = CannedResponse), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<CannedInput>,
) -> AppResult<(StatusCode, Json<CannedResponse>)> {
    Ok((
        StatusCode::CREATED,
        Json(canned::create(&state.pool, &user, input).await?),
    ))
}

/// Edit a canned response (its author or an admin).
#[utoipa::path(patch, path = "/api/v1/canned-responses/{id}", tag = "canned responses", security(("session" = [])),
    params(("id" = Uuid, Path)), request_body = CannedInput,
    responses((status = 200, body = CannedResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(input): Json<CannedInput>,
) -> AppResult<Json<CannedResponse>> {
    Ok(Json(canned::update(&state.pool, &user, id, input).await?))
}

/// Delete a canned response (its author or an admin).
#[utoipa::path(delete, path = "/api/v1/canned-responses/{id}", tag = "canned responses", security(("session" = [])),
    params(("id" = Uuid, Path)),
    responses((status = 204, description = "Deleted"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    canned::delete(&state.pool, &user, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
