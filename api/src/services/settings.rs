//! Workspace settings, the business calendar, holidays and SLA policies.
//! Any change here re-computes the SLA deadlines of every ticket that isn't closed.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    domain::{
        Priority,
        calendar::{BusinessCalendar, CalendarError, DayHours},
        validation::FieldErrors,
    },
    error::{AppError, AppResult, is_unique_violation},
};

use super::tickets;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct WorkspaceSettings {
    /// Shown on the public request form and in the app header.
    pub name: String,
    /// IANA time zone the business hours are in, e.g. `Asia/Kuala_Lumpur`.
    pub timezone: String,
    /// A running clock turns "at risk" when this share (%) of its target or less is left.
    pub at_risk_percent: i16,
    /// Resolved tickets are closed automatically after this many days.
    pub auto_close_days: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BusinessDay {
    /// 0 = Monday … 6 = Sunday.
    pub weekday: i16,
    /// Opening time as `HH:MM`, or `null` when closed all day.
    pub opens: Option<String>,
    /// Closing time as `HH:MM`, or `null` when closed all day.
    pub closes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BusinessHours {
    /// Always seven entries, Monday first.
    pub days: Vec<BusinessDay>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Holiday {
    pub id: Uuid,
    pub day: NaiveDate,
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewHoliday {
    pub day: NaiveDate,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct SlaPolicy {
    pub priority: Priority,
    /// Minutes until the first public reply is due.
    pub first_response_minutes: i32,
    /// Minutes of running time until the ticket should be resolved.
    pub resolution_minutes: i32,
    /// When false the clock runs 24/7 instead of only in business hours.
    pub business_hours_only: bool,
}

/// Everything needed to compute SLA deadlines, loaded once per operation.
pub struct SlaContext {
    business: BusinessCalendar,
    always: BusinessCalendar,
    policies: HashMap<Priority, SlaPolicy>,
    pub at_risk_percent: i64,
}

impl SlaContext {
    pub fn policy(&self, priority: Priority) -> &SlaPolicy {
        &self.policies[&priority]
    }

    pub fn calendar(&self, priority: Priority) -> &BusinessCalendar {
        if self.policy(priority).business_hours_only {
            &self.business
        } else {
            &self.always
        }
    }
}

fn fmt_time(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

fn parse_time(field: &str, value: &str, errors: &mut FieldErrors) -> Option<NaiveTime> {
    match NaiveTime::parse_from_str(value.trim(), "%H:%M") {
        Ok(t) => Some(t),
        Err(_) => {
            errors.add(field, "must be a time like 09:00");
            None
        }
    }
}

pub async fn get_settings(db: impl PgExecutor<'_>) -> AppResult<WorkspaceSettings> {
    Ok(sqlx::query_as(
        "SELECT name, timezone, at_risk_percent, auto_close_days FROM workspace_settings WHERE id = 1",
    )
    .fetch_one(db)
    .await?)
}

pub async fn update_settings(
    pool: &PgPool,
    input: WorkspaceSettings,
    now: DateTime<Utc>,
) -> AppResult<WorkspaceSettings> {
    let mut errors = FieldErrors::new();
    let name = errors.text("name", &input.name, 1, 80);
    let timezone = input.timezone.trim().to_owned();
    if timezone.parse::<chrono_tz::Tz>().is_err() {
        errors.add(
            "timezone",
            "must be an IANA time zone such as Europe/London",
        );
    }
    errors.range("at_risk_percent", input.at_risk_percent.into(), 5, 90);
    errors.range("auto_close_days", input.auto_close_days.into(), 1, 90);
    errors.finish()?;

    let saved: WorkspaceSettings = sqlx::query_as(
        "UPDATE workspace_settings
            SET name = $1, timezone = $2, at_risk_percent = $3, auto_close_days = $4, updated_at = now()
          WHERE id = 1
      RETURNING name, timezone, at_risk_percent, auto_close_days",
    )
    .bind(name)
    .bind(timezone)
    .bind(input.at_risk_percent)
    .bind(input.auto_close_days)
    .fetch_one(pool)
    .await?;
    tickets::recompute_all_unclosed(pool, now).await?;
    Ok(saved)
}

pub async fn get_business_hours(db: impl PgExecutor<'_>) -> AppResult<BusinessHours> {
    let rows: Vec<(i16, NaiveTime, NaiveTime)> =
        sqlx::query_as("SELECT weekday, opens_at, closes_at FROM business_hours ORDER BY weekday")
            .fetch_all(db)
            .await?;
    let days = (0..7)
        .map(|wd| {
            let row = rows.iter().find(|(d, _, _)| *d == wd);
            BusinessDay {
                weekday: wd,
                opens: row.map(|r| fmt_time(r.1)),
                closes: row.map(|r| fmt_time(r.2)),
            }
        })
        .collect();
    Ok(BusinessHours { days })
}

pub async fn put_business_hours(
    pool: &PgPool,
    input: BusinessHours,
    now: DateTime<Utc>,
) -> AppResult<BusinessHours> {
    let mut errors = FieldErrors::new();
    let mut parsed: Vec<(i16, NaiveTime, NaiveTime)> = Vec::new();
    let mut seen = [false; 7];
    for (i, day) in input.days.iter().enumerate() {
        let field = format!("days[{i}]");
        if !(0..7).contains(&day.weekday) {
            errors.add(&field, "weekday must be 0 (Monday) to 6 (Sunday)");
            continue;
        }
        if std::mem::replace(&mut seen[day.weekday as usize], true) {
            errors.add(&field, "each weekday may appear only once");
            continue;
        }
        match (day.opens.as_deref(), day.closes.as_deref()) {
            (None, None) => {}
            (Some(o), Some(c)) => {
                let opens = parse_time(&format!("{field}.opens"), o, &mut errors);
                let closes = parse_time(&format!("{field}.closes"), c, &mut errors);
                if let (Some(opens), Some(closes)) = (opens, closes) {
                    if closes <= opens {
                        errors.add(&format!("{field}.closes"), "must be after the opening time");
                    } else {
                        parsed.push((day.weekday, opens, closes));
                    }
                }
            }
            _ => errors.add(&field, "give both opening and closing times, or neither"),
        }
    }
    if errors.is_empty() && parsed.is_empty() {
        errors.add("days", "open on at least one day of the week");
    }
    errors.finish()?;

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM business_hours")
        .execute(&mut *tx)
        .await?;
    for (weekday, opens, closes) in &parsed {
        sqlx::query(
            "INSERT INTO business_hours (weekday, opens_at, closes_at) VALUES ($1, $2, $3)",
        )
        .bind(weekday)
        .bind(opens)
        .bind(closes)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    tickets::recompute_all_unclosed(pool, now).await?;
    get_business_hours(pool).await
}

pub async fn list_holidays(db: impl PgExecutor<'_>) -> AppResult<Vec<Holiday>> {
    Ok(
        sqlx::query_as("SELECT id, day, name FROM holidays ORDER BY day")
            .fetch_all(db)
            .await?,
    )
}

pub async fn add_holiday(
    pool: &PgPool,
    input: NewHoliday,
    now: DateTime<Utc>,
) -> AppResult<Holiday> {
    let mut errors = FieldErrors::new();
    let name = errors.text("name", &input.name, 1, 80);
    errors.finish()?;
    let holiday: Holiday =
        sqlx::query_as("INSERT INTO holidays (day, name) VALUES ($1, $2) RETURNING id, day, name")
            .bind(input.day)
            .bind(name)
            .fetch_one(pool)
            .await
            .map_err(|e| {
                if is_unique_violation(&e, "holidays_day_key") {
                    AppError::Conflict("There is already a holiday on that day".into())
                } else {
                    e.into()
                }
            })?;
    tickets::recompute_all_unclosed(pool, now).await?;
    Ok(holiday)
}

pub async fn delete_holiday(pool: &PgPool, id: Uuid, now: DateTime<Utc>) -> AppResult<()> {
    let deleted = sqlx::query("DELETE FROM holidays WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound("Holiday"));
    }
    tickets::recompute_all_unclosed(pool, now).await?;
    Ok(())
}

pub async fn list_policies(db: impl PgExecutor<'_>) -> AppResult<Vec<SlaPolicy>> {
    Ok(sqlx::query_as(
        "SELECT priority, first_response_minutes, resolution_minutes, business_hours_only
           FROM sla_policies
          ORDER BY array_position(ARRAY['urgent','high','normal','low'], priority)",
    )
    .fetch_all(db)
    .await?)
}

pub async fn put_policies(
    pool: &PgPool,
    input: Vec<SlaPolicy>,
    now: DateTime<Utc>,
) -> AppResult<Vec<SlaPolicy>> {
    let mut errors = FieldErrors::new();
    for (i, p) in input.iter().enumerate() {
        let field = format!("[{i}]");
        errors.range(
            &format!("{field}.first_response_minutes"),
            p.first_response_minutes.into(),
            1,
            129_600,
        );
        errors.range(
            &format!("{field}.resolution_minutes"),
            p.resolution_minutes.into(),
            1,
            259_200,
        );
        if p.resolution_minutes < p.first_response_minutes {
            errors.add(
                &format!("{field}.resolution_minutes"),
                "must be at least the first-response target",
            );
        }
        if input[..i].iter().any(|q| q.priority == p.priority) {
            errors.add(
                &format!("{field}.priority"),
                "each priority may appear only once",
            );
        }
    }
    errors.finish()?;

    let mut tx = pool.begin().await?;
    for p in &input {
        sqlx::query(
            "UPDATE sla_policies
                SET first_response_minutes = $2, resolution_minutes = $3, business_hours_only = $4, updated_at = now()
              WHERE priority = $1",
        )
        .bind(p.priority)
        .bind(p.first_response_minutes)
        .bind(p.resolution_minutes)
        .bind(p.business_hours_only)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    tickets::recompute_all_unclosed(pool, now).await?;
    list_policies(pool).await
}

/// Loads the calendar, holidays and policies into an [`SlaContext`].
pub async fn load_sla_context(pool: &PgPool) -> AppResult<SlaContext> {
    let settings = get_settings(pool).await?;
    let hours: Vec<(i16, NaiveTime, NaiveTime)> =
        sqlx::query_as("SELECT weekday, opens_at, closes_at FROM business_hours")
            .fetch_all(pool)
            .await?;
    let holidays: Vec<(NaiveDate,)> = sqlx::query_as("SELECT day FROM holidays")
        .fetch_all(pool)
        .await?;
    let mut days = [None; 7];
    for (wd, opens, closes) in hours {
        days[wd as usize] = Some(DayHours { opens, closes });
    }
    let business =
        match BusinessCalendar::weekly(&settings.timezone, days, holidays.into_iter().map(|h| h.0))
        {
            Ok(cal) => cal,
            // The settings endpoints prevent these, but never let a bad row stop the clocks entirely.
            Err(
                CalendarError::NeverOpen
                | CalendarError::WindowOrder
                | CalendarError::UnknownTimeZone(_),
            ) => {
                tracing::warn!("business calendar is unusable; falling back to 24/7");
                BusinessCalendar::always_open()
            }
        };
    let policies = list_policies(pool)
        .await?
        .into_iter()
        .map(|p| (p.priority, p))
        .collect();
    Ok(SlaContext {
        business,
        always: BusinessCalendar::always_open(),
        policies,
        at_risk_percent: settings.at_risk_percent.into(),
    })
}
