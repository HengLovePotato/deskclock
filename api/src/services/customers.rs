//! Customers: the people who raise tickets.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    domain::validation::FieldErrors,
    error::{AppError, AppResult, is_foreign_key_violation, is_unique_violation},
};

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Customer {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub company: Option<String>,
    pub notes: String,
    pub created_at: DateTime<Utc>,
    /// Tickets that aren't resolved or closed.
    pub open_tickets: i64,
    pub total_tickets: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CustomerInput {
    pub name: String,
    pub email: String,
    pub company: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CustomerFilter {
    /// Matches name, email or company.
    pub q: Option<String>,
    /// At most 200 (default 100).
    pub limit: Option<i64>,
}

macro_rules! customer_select {
    () => {
        "SELECT c.id, c.name, c.email, c.company, c.notes, c.created_at,
        count(t.id) FILTER (WHERE t.status IN ('new', 'open', 'pending')) AS open_tickets,
        count(t.id) AS total_tickets
   FROM customers c LEFT JOIN tickets t ON t.customer_id = c.id"
    };
}

fn validate(
    input: &CustomerInput,
) -> Result<(String, String, Option<String>, String), FieldErrors> {
    let mut errors = FieldErrors::new();
    let name = errors.text("name", &input.name, 1, 120);
    let email = errors.email("email", &input.email);
    let company = errors.optional_text("company", input.company.as_deref(), 120);
    let notes = input.notes.trim().to_owned();
    if notes.chars().count() > 4000 {
        errors.add("notes", "must be at most 4000 characters");
    }
    errors.finish().map(|_| (name, email, company, notes))
}

fn map_unique(e: sqlx::Error) -> AppError {
    if is_unique_violation(&e, "customers_email_key") {
        let mut errors = FieldErrors::new();
        errors.add("email", "another customer already uses this email");
        AppError::Validation(errors)
    } else {
        e.into()
    }
}

pub async fn list(pool: &PgPool, f: CustomerFilter) -> AppResult<Vec<Customer>> {
    let limit = f.limit.unwrap_or(100).clamp(1, 200);
    let pattern =
        f.q.as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(|q| {
                format!(
                    "%{}%",
                    q.replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_")
                )
            });
    Ok(sqlx::query_as(concat!(
        customer_select!(),
        "
          WHERE $1::text IS NULL OR c.name ILIKE $1 OR c.email ILIKE $1 OR c.company ILIKE $1
          GROUP BY c.id ORDER BY lower(c.name), c.id LIMIT $2"
    ))
    .bind(pattern)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

pub async fn get(pool: &PgPool, id: Uuid) -> AppResult<Customer> {
    sqlx::query_as(concat!(
        customer_select!(),
        " WHERE c.id = $1 GROUP BY c.id"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("Customer"))
}

pub async fn create(pool: &PgPool, input: CustomerInput) -> AppResult<Customer> {
    let (name, email, company, notes) = validate(&input)?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO customers (name, email, company, notes) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(name)
    .bind(email)
    .bind(company)
    .bind(notes)
    .fetch_one(pool)
    .await
    .map_err(map_unique)?;
    get(pool, id).await
}

pub async fn update(pool: &PgPool, id: Uuid, input: CustomerInput) -> AppResult<Customer> {
    let (name, email, company, notes) = validate(&input)?;
    let updated = sqlx::query(
        "UPDATE customers SET name = $2, email = $3, company = $4, notes = $5, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(email)
    .bind(company)
    .bind(notes)
    .execute(pool)
    .await
    .map_err(map_unique)?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound("Customer"));
    }
    get(pool, id).await
}

/// Deletes a customer with no tickets. Customers with history are kept.
pub async fn delete(pool: &PgPool, id: Uuid) -> AppResult<()> {
    let result = sqlx::query("DELETE FROM customers WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await;
    match result {
        Ok(r) if r.rows_affected() == 0 => Err(AppError::NotFound("Customer")),
        Ok(_) => Ok(()),
        Err(e) if is_foreign_key_violation(&e) => Err(AppError::Conflict(
            "This customer has tickets, so they can't be deleted".into(),
        )),
        Err(e) => Err(e.into()),
    }
}

pub async fn ensure_exists(conn: &mut PgConnection, id: Uuid) -> AppResult<Uuid> {
    let found: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM customers WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    match found {
        Some((id,)) => Ok(id),
        None => {
            let mut errors = FieldErrors::new();
            errors.add("customer_id", "no such customer");
            Err(errors.into())
        }
    }
}

/// Finds a customer by email, creating one when it's new. An existing customer's name is kept.
pub async fn find_or_create(
    conn: &mut PgConnection,
    email: &str,
    name: Option<&str>,
) -> AppResult<Uuid> {
    let mut errors = FieldErrors::new();
    let email = errors.email("customer_email", email);
    let name = match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => errors.text("customer_name", n, 1, 120),
        // Fall back to the part before the @ so a quick phone ticket still has a name.
        None => email.split('@').next().unwrap_or("Customer").to_owned(),
    };
    errors.finish()?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO customers (name, email) VALUES ($1, $2)
         ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email
         RETURNING id",
    )
    .bind(name)
    .bind(email)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}
