use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use super::extract::{Json, Path};
use crate::{
    auth::CurrentUser,
    error::{AppResult, ErrorBody},
    services::users::{self, NewUser, User, UserPatch},
    state::AppState,
};

/// The team (any signed-in member can list it, e.g. to assign tickets).
#[utoipa::path(get, path = "/api/v1/users", tag = "team", security(("session" = [])),
    responses((status = 200, body = Vec<User>)))]
pub async fn list(State(state): State<AppState>, _user: CurrentUser) -> AppResult<Json<Vec<User>>> {
    Ok(Json(users::list(&state.pool).await?))
}

/// Add a team member (admins only).
#[utoipa::path(post, path = "/api/v1/users", tag = "team", security(("session" = [])), request_body = NewUser,
    responses((status = 201, body = User), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<NewUser>,
) -> AppResult<(StatusCode, Json<User>)> {
    user.require_admin()?;
    Ok((
        StatusCode::CREATED,
        Json(users::create(&state.pool, input).await?),
    ))
}

/// Rename, change role, deactivate or reset the password of a team member (admins only).
#[utoipa::path(patch, path = "/api/v1/users/{id}", tag = "team", security(("session" = [])),
    params(("id" = Uuid, Path)), request_body = UserPatch,
    responses((status = 200, body = User), (status = 403, body = ErrorBody),
              (status = 409, description = "Would leave no active admin", body = ErrorBody)))]
pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(patch): Json<UserPatch>,
) -> AppResult<Json<User>> {
    user.require_admin()?;
    Ok(Json(users::update(&state.pool, &user, id, patch).await?))
}
