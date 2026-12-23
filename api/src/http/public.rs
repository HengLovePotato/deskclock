//! Unauthenticated endpoints: health, the OpenAPI document and the public request form.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::extract::Json;
use crate::{
    domain::Channel,
    error::{AppError, AppResult, ErrorBody},
    services::{settings, tickets},
    state::AppState,
};

#[derive(Serialize, ToSchema)]
pub struct Health {
    pub status: &'static str,
    pub database: &'static str,
}

/// Liveness and database connectivity.
#[utoipa::path(get, path = "/api/v1/health", tag = "meta",
    responses((status = 200, body = Health), (status = 503, body = Health)))]
pub async fn health(State(state): State<AppState>) -> (StatusCode, Json<Health>) {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (
            StatusCode::OK,
            Json(Health {
                status: "ok",
                database: "ok",
            }),
        ),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(Health {
                status: "degraded",
                database: "unreachable",
            }),
        ),
    }
}

#[derive(Serialize, ToSchema)]
pub struct PublicWorkspace {
    pub name: String,
    /// Whether the request form is accepting tickets.
    pub intake_enabled: bool,
}

/// The workspace name shown on the public request form.
#[utoipa::path(get, path = "/api/v1/public/workspace", tag = "public",
    responses((status = 200, body = PublicWorkspace)))]
pub async fn workspace(State(state): State<AppState>) -> AppResult<Json<PublicWorkspace>> {
    let s = settings::get_settings(&state.pool).await?;
    Ok(Json(PublicWorkspace {
        name: s.name,
        intake_enabled: state.config.public_intake,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct PublicRequest {
    pub name: String,
    pub email: String,
    pub subject: String,
    pub message: String,
}

#[derive(Serialize, ToSchema)]
pub struct PublicReceipt {
    /// The ticket number to quote in follow-ups.
    pub ticket_id: i64,
}

/// Submit a support request without an account (the public form).
#[utoipa::path(post, path = "/api/v1/public/requests", tag = "public", request_body = PublicRequest,
    responses((status = 201, body = PublicReceipt), (status = 404, description = "Intake disabled", body = ErrorBody),
              (status = 422, body = ErrorBody)))]
pub async fn submit(
    State(state): State<AppState>,
    Json(input): Json<PublicRequest>,
) -> AppResult<(StatusCode, Json<PublicReceipt>)> {
    if !state.config.public_intake {
        return Err(AppError::NotFound("Request form"));
    }
    let mut errors = crate::domain::validation::FieldErrors::new();
    errors.text("name", &input.name, 1, 120);
    errors.email("email", &input.email);
    errors.text("subject", &input.subject, 3, 200);
    errors.text("message", &input.message, 1, 20_000);
    errors.finish()?;
    let id = tickets::create(
        &state.pool,
        None,
        tickets::NewTicket {
            customer_id: None,
            customer_email: Some(input.email),
            customer_name: Some(input.name),
            subject: input.subject,
            message: input.message,
            priority: None,
            channel: Some(Channel::Web),
            assignee_id: None,
        },
        state.now(),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(PublicReceipt { ticket_id: id })))
}
