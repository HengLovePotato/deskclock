//! Team members, sign-in and sessions.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{self, CurrentUser},
    domain::{Role, validation::FieldErrors},
    error::{AppError, AppResult, is_unique_violation},
};

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: Role,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    /// Tickets assigned to them that aren't resolved or closed.
    pub open_tickets: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewUser {
    pub email: String,
    pub name: String,
    pub password: String,
    pub role: Role,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UserPatch {
    pub name: Option<String>,
    pub role: Option<Role>,
    pub active: Option<bool>,
    /// Sets a new password (admins resetting a teammate's password).
    pub password: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasswordChange {
    pub current_password: String,
    pub new_password: String,
}

macro_rules! user_select {
    () => {
        "SELECT u.id, u.email, u.name, u.role, u.active, u.created_at,
        count(t.id) FILTER (WHERE t.status IN ('new', 'open', 'pending')) AS open_tickets
   FROM users u LEFT JOIN tickets t ON t.assignee_id = u.id"
    };
}

pub async fn list(pool: &PgPool) -> AppResult<Vec<User>> {
    Ok(sqlx::query_as(concat!(
        user_select!(),
        " GROUP BY u.id ORDER BY u.active DESC, lower(u.name), u.id"
    ))
    .fetch_all(pool)
    .await?)
}

pub async fn get(pool: &PgPool, id: Uuid) -> AppResult<User> {
    sqlx::query_as(concat!(user_select!(), " WHERE u.id = $1 GROUP BY u.id"))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(AppError::NotFound("User"))
}

pub async fn create(pool: &PgPool, input: NewUser) -> AppResult<User> {
    let mut errors = FieldErrors::new();
    let email = errors.email("email", &input.email);
    let name = errors.text("name", &input.name, 1, 100);
    errors.password("password", &input.password);
    errors.finish()?;
    let hash = auth::hash_password(&input.password)?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO users (email, name, password_hash, role) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(email)
    .bind(name)
    .bind(hash)
    .bind(input.role)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if is_unique_violation(&e, "users_email_key") {
            let mut errors = FieldErrors::new();
            errors.add("email", "a team member already uses this email");
            AppError::Validation(errors)
        } else {
            e.into()
        }
    })?;
    get(pool, id).await
}

/// Updates a team member. Refuses changes that would leave no active admin,
/// and signs a deactivated user out everywhere.
pub async fn update(
    pool: &PgPool,
    actor: &CurrentUser,
    id: Uuid,
    patch: UserPatch,
) -> AppResult<User> {
    let mut errors = FieldErrors::new();
    let name = patch
        .name
        .as_deref()
        .map(|n| errors.text("name", n, 1, 100));
    if let Some(p) = &patch.password {
        errors.password("password", p);
    }
    errors.finish()?;

    let mut tx = pool.begin().await?;
    // Serialise admin changes so two concurrent demotions can't both pass the check.
    sqlx::query("SELECT pg_advisory_xact_lock(4207001)")
        .execute(&mut *tx)
        .await?;
    let current: (Role, bool) =
        sqlx::query_as("SELECT role, active FROM users WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::NotFound("User"))?;
    let role = patch.role.unwrap_or(current.0);
    let active = patch.active.unwrap_or(current.1);
    let loses_admin = current.0 == Role::Admin && current.1 && (role != Role::Admin || !active);
    if loses_admin {
        let (others,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM users WHERE role = 'admin' AND active AND id <> $1",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if others == 0 {
            return Err(AppError::Conflict(
                "The workspace needs at least one active admin".into(),
            ));
        }
    }
    if id == actor.id && !active {
        return Err(AppError::Conflict(
            "You can't deactivate your own account".into(),
        ));
    }
    let hash = match &patch.password {
        Some(p) => Some(auth::hash_password(p)?),
        None => None,
    };
    sqlx::query(
        "UPDATE users
            SET name = COALESCE($2, name), role = $3, active = $4,
                password_hash = COALESCE($5, password_hash), updated_at = now()
          WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(role)
    .bind(active)
    .bind(hash.as_deref())
    .execute(&mut *tx)
    .await?;
    if !active || hash.is_some() {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    get(pool, id).await
}

/// Verifies credentials and opens a session. Returns the user and the raw session token.
pub async fn login(
    pool: &PgPool,
    input: LoginRequest,
    ttl_hours: i64,
) -> AppResult<(CurrentUser, String)> {
    let email = input.email.trim().to_lowercase();
    let row: Option<(Uuid, String, String, Role, String, bool)> = sqlx::query_as(
        "SELECT id, email, name, role, password_hash, active FROM users WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(pool)
    .await?;
    let invalid = || {
        AppError::Validation({
            let mut e = FieldErrors::new();
            e.add("email", "email or password is incorrect");
            e
        })
    };
    let Some((id, email, name, role, hash, active)) = row else {
        // Same work as a real check so response times don't reveal which emails exist.
        let _ = auth::verify_password(&input.password, auth::dummy_hash());
        return Err(invalid());
    };
    if !auth::verify_password(&input.password, &hash) || !active {
        return Err(invalid());
    }
    let (token, token_hash) = auth::new_session_token();
    sqlx::query("DELETE FROM sessions WHERE expires_at <= now()")
        .execute(pool)
        .await?;
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at) VALUES ($1, $2, now() + make_interval(hours => $3))",
    )
    .bind(id)
    .bind(token_hash)
    .bind(ttl_hours as i32)
    .execute(pool)
    .await?;
    Ok((
        CurrentUser {
            id,
            email,
            name,
            role,
        },
        token,
    ))
}

pub async fn logout(pool: &PgPool, token: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(auth::hash_token(token))
        .execute(pool)
        .await?;
    Ok(())
}

/// Changes the signed-in user's own password and ends their other sessions.
pub async fn change_password(
    pool: &PgPool,
    me: &CurrentUser,
    current_token: &str,
    input: PasswordChange,
) -> AppResult<()> {
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id = $1")
        .bind(me.id)
        .fetch_one(pool)
        .await?;
    let mut errors = FieldErrors::new();
    if !auth::verify_password(&input.current_password, &hash) {
        errors.add("current_password", "is incorrect");
    }
    errors.password("new_password", &input.new_password);
    errors.finish()?;
    let new_hash = auth::hash_password(&input.new_password)?;
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(me.id)
        .bind(new_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND token_hash <> $2")
        .bind(me.id)
        .bind(auth::hash_token(current_token))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
