use axum::{extract::State, http::StatusCode};

use super::extract::{Json, Path, Query};
use crate::{
    auth::CurrentUser,
    error::{AppResult, ErrorBody},
    services::tickets::{
        self, NewMessage, NewTicket, StatusChange, TicketDetail, TicketFilter, TicketPage,
        TicketPatch,
    },
    state::AppState,
};

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct Created {
    pub id: i64,
}

/// List and filter tickets (the queues).
#[utoipa::path(get, path = "/api/v1/tickets", tag = "tickets", security(("session" = [])), params(TicketFilter),
    responses((status = 200, body = TicketPage), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(filter): Query<TicketFilter>,
) -> AppResult<Json<TicketPage>> {
    Ok(Json(
        tickets::list(&state.pool, &user, filter, state.now()).await?,
    ))
}

/// Create a ticket on a customer's behalf (phone, email).
#[utoipa::path(post, path = "/api/v1/tickets", tag = "tickets", security(("session" = [])), request_body = NewTicket,
    responses((status = 201, body = TicketDetail), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<NewTicket>,
) -> AppResult<(StatusCode, Json<TicketDetail>)> {
    let now = state.now();
    let id = tickets::create(&state.pool, Some(&user), input, now).await?;
    Ok((
        StatusCode::CREATED,
        Json(tickets::get(&state.pool, id, now).await?),
    ))
}

/// A ticket with its conversation, timeline and SLA details.
#[utoipa::path(get, path = "/api/v1/tickets/{id}", tag = "tickets", security(("session" = [])),
    params(("id" = i64, Path, description = "Ticket number")),
    responses((status = 200, body = TicketDetail), (status = 404, body = ErrorBody)))]
pub async fn get(
    State(state): State<AppState>,
    _user: CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Json<TicketDetail>> {
    Ok(Json(tickets::get(&state.pool, id, state.now()).await?))
}

/// Change the subject, priority or assignee.
#[utoipa::path(patch, path = "/api/v1/tickets/{id}", tag = "tickets", security(("session" = [])),
    params(("id" = i64, Path, description = "Ticket number")), request_body = TicketPatch,
    responses((status = 200, body = TicketDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody),
              (status = 422, body = ErrorBody)))]
pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(patch): Json<TicketPatch>,
) -> AppResult<Json<TicketDetail>> {
    let now = state.now();
    tickets::update(&state.pool, &user, id, patch, now).await?;
    Ok(Json(tickets::get(&state.pool, id, now).await?))
}

/// Move the ticket through its lifecycle.
#[utoipa::path(post, path = "/api/v1/tickets/{id}/status", tag = "tickets", security(("session" = [])),
    params(("id" = i64, Path, description = "Ticket number")), request_body = StatusChange,
    responses((status = 200, body = TicketDetail), (status = 409, description = "Transition not allowed", body = ErrorBody)))]
pub async fn change_status(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(input): Json<StatusChange>,
) -> AppResult<Json<TicketDetail>> {
    let now = state.now();
    tickets::change_status(&state.pool, Some(&user), id, input.status, now).await?;
    Ok(Json(tickets::get(&state.pool, id, now).await?))
}

/// Reply to the customer, add an internal note, or log a customer message.
#[utoipa::path(post, path = "/api/v1/tickets/{id}/messages", tag = "tickets", security(("session" = [])),
    params(("id" = i64, Path, description = "Ticket number")), request_body = NewMessage,
    responses((status = 201, body = TicketDetail), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_message(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(input): Json<NewMessage>,
) -> AppResult<(StatusCode, Json<TicketDetail>)> {
    let now = state.now();
    tickets::add_message(&state.pool, &user, id, input, now).await?;
    Ok((
        StatusCode::CREATED,
        Json(tickets::get(&state.pool, id, now).await?),
    ))
}
