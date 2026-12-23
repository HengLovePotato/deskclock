use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use super::extract::{Json, Path, Query};
use crate::{
    auth::CurrentUser,
    error::{AppResult, ErrorBody},
    services::customers::{self, Customer, CustomerFilter, CustomerInput},
    state::AppState,
};

/// Search customers.
#[utoipa::path(get, path = "/api/v1/customers", tag = "customers", security(("session" = [])), params(CustomerFilter),
    responses((status = 200, body = Vec<Customer>)))]
pub async fn list(
    State(state): State<AppState>,
    _user: CurrentUser,
    Query(filter): Query<CustomerFilter>,
) -> AppResult<Json<Vec<Customer>>> {
    Ok(Json(customers::list(&state.pool, filter).await?))
}

#[utoipa::path(post, path = "/api/v1/customers", tag = "customers", security(("session" = [])), request_body = CustomerInput,
    responses((status = 201, body = Customer), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(state): State<AppState>,
    _user: CurrentUser,
    Json(input): Json<CustomerInput>,
) -> AppResult<(StatusCode, Json<Customer>)> {
    Ok((
        StatusCode::CREATED,
        Json(customers::create(&state.pool, input).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/customers/{id}", tag = "customers", security(("session" = [])),
    params(("id" = Uuid, Path)), responses((status = 200, body = Customer), (status = 404, body = ErrorBody)))]
pub async fn get(
    State(state): State<AppState>,
    _user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Customer>> {
    Ok(Json(customers::get(&state.pool, id).await?))
}

#[utoipa::path(patch, path = "/api/v1/customers/{id}", tag = "customers", security(("session" = [])),
    params(("id" = Uuid, Path)), request_body = CustomerInput,
    responses((status = 200, body = Customer), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update(
    State(state): State<AppState>,
    _user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(input): Json<CustomerInput>,
) -> AppResult<Json<Customer>> {
    Ok(Json(customers::update(&state.pool, id, input).await?))
}

/// Delete a customer who has no tickets (admins only).
#[utoipa::path(delete, path = "/api/v1/customers/{id}", tag = "customers", security(("session" = [])),
    params(("id" = Uuid, Path)),
    responses((status = 204, description = "Deleted"), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    user.require_admin()?;
    customers::delete(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
