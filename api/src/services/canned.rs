//! Canned responses: reusable reply snippets any agent can insert.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    domain::validation::FieldErrors,
    error::{AppError, AppResult, is_unique_violation},
};

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct CannedResponse {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CannedInput {
    pub title: String,
    pub body: String,
}

macro_rules! select {
    () => {
        "SELECT r.id, r.title, r.body, r.created_by, u.name AS created_by_name, r.updated_at
   FROM canned_responses r LEFT JOIN users u ON u.id = r.created_by"
    };
}

fn validate(input: &CannedInput) -> Result<(String, String), FieldErrors> {
    let mut errors = FieldErrors::new();
    let title = errors.text("title", &input.title, 1, 100);
    let body = errors.text("body", &input.body, 1, 5000);
    errors.finish().map(|_| (title, body))
}

fn map_unique(e: sqlx::Error) -> AppError {
    if is_unique_violation(&e, "canned_responses_title_key") {
        let mut errors = FieldErrors::new();
        errors.add("title", "a canned response with this title already exists");
        AppError::Validation(errors)
    } else {
        e.into()
    }
}

pub async fn list(pool: &PgPool) -> AppResult<Vec<CannedResponse>> {
    Ok(
        sqlx::query_as(concat!(select!(), " ORDER BY lower(r.title)"))
            .fetch_all(pool)
            .await?,
    )
}

async fn get(pool: &PgPool, id: Uuid) -> AppResult<CannedResponse> {
    sqlx::query_as(concat!(select!(), " WHERE r.id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(AppError::NotFound("Canned response"))
}

pub async fn create(
    pool: &PgPool,
    me: &CurrentUser,
    input: CannedInput,
) -> AppResult<CannedResponse> {
    let (title, body) = validate(&input)?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO canned_responses (title, body, created_by) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(title)
    .bind(body)
    .bind(me.id)
    .fetch_one(pool)
    .await
    .map_err(map_unique)?;
    get(pool, id).await
}

/// Only the author or an admin may change or delete a canned response.
async fn check_owner(pool: &PgPool, me: &CurrentUser, id: Uuid) -> AppResult<()> {
    let row = get(pool, id).await?;
    if me.is_admin() || row.created_by == Some(me.id) {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "Only the author or an admin can change this canned response".into(),
        ))
    }
}

pub async fn update(
    pool: &PgPool,
    me: &CurrentUser,
    id: Uuid,
    input: CannedInput,
) -> AppResult<CannedResponse> {
    let (title, body) = validate(&input)?;
    check_owner(pool, me, id).await?;
    sqlx::query(
        "UPDATE canned_responses SET title = $2, body = $3, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(title)
    .bind(body)
    .execute(pool)
    .await
    .map_err(map_unique)?;
    get(pool, id).await
}

pub async fn delete(pool: &PgPool, me: &CurrentUser, id: Uuid) -> AppResult<()> {
    check_owner(pool, me, id).await?;
    sqlx::query("DELETE FROM canned_responses WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
