//! The dashboard and SLA compliance reports.

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{auth::CurrentUser, domain::Priority, error::AppResult};

use super::{
    settings,
    tickets::{self, SlaFilter, Ticket, TicketFilter, TicketSort, UserRef},
};

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct StatusCounts {
    pub new: i64,
    pub open: i64,
    pub pending: i64,
    pub resolved: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Compliance {
    pub first_response_met: i64,
    pub first_response_total: i64,
    pub resolution_met: i64,
    pub resolution_total: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Dashboard {
    pub counts: StatusCounts,
    /// Unfinished tickets assigned to the signed-in user.
    pub mine: i64,
    pub unassigned: i64,
    pub at_risk: i64,
    pub breached: i64,
    /// Up to five of each, soonest deadline first.
    pub breached_tickets: Vec<Ticket>,
    pub at_risk_tickets: Vec<Ticket>,
    pub my_queue: Vec<Ticket>,
    /// SLA results for targets completed in the last 30 days.
    pub compliance_30d: Compliance,
}

fn active() -> Option<String> {
    Some("new,open,pending".into())
}

async fn compliance_since(pool: &PgPool, since: DateTime<Utc>) -> AppResult<Compliance> {
    Ok(sqlx::query_as(
        "SELECT count(*) FILTER (WHERE first_responded_at >= $1 AND NOT first_response_breached) AS first_response_met,
                count(*) FILTER (WHERE first_responded_at >= $1) AS first_response_total,
                count(*) FILTER (WHERE resolved_at >= $1 AND NOT resolution_breached) AS resolution_met,
                count(*) FILTER (WHERE resolved_at >= $1) AS resolution_total
           FROM tickets",
    )
    .bind(since)
    .fetch_one(pool)
    .await?)
}

pub async fn dashboard(
    pool: &PgPool,
    me: &CurrentUser,
    now: DateTime<Utc>,
) -> AppResult<Dashboard> {
    let counts: StatusCounts = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status = 'new') AS new,
                count(*) FILTER (WHERE status = 'open') AS open,
                count(*) FILTER (WHERE status = 'pending') AS pending,
                count(*) FILTER (WHERE status = 'resolved') AS resolved
           FROM tickets",
    )
    .fetch_one(pool)
    .await?;
    let top = |filter: TicketFilter| TicketFilter {
        per_page: Some(5),
        sort: Some(TicketSort::Due),
        ..filter
    };
    let breached = tickets::list(
        pool,
        me,
        top(TicketFilter {
            sla: Some(SlaFilter::Breached),
            ..Default::default()
        }),
        now,
    )
    .await?;
    let at_risk = tickets::list(
        pool,
        me,
        top(TicketFilter {
            sla: Some(SlaFilter::AtRisk),
            ..Default::default()
        }),
        now,
    )
    .await?;
    let mine = tickets::list(
        pool,
        me,
        top(TicketFilter {
            assignee: Some("me".into()),
            status: active(),
            ..Default::default()
        }),
        now,
    )
    .await?;
    let unassigned = tickets::list(
        pool,
        me,
        TicketFilter {
            assignee: Some("unassigned".into()),
            status: active(),
            per_page: Some(1),
            ..Default::default()
        },
        now,
    )
    .await?;
    Ok(Dashboard {
        counts,
        mine: mine.total,
        unassigned: unassigned.total,
        at_risk: at_risk.total,
        breached: breached.total,
        breached_tickets: breached.items,
        at_risk_tickets: at_risk.items,
        my_queue: mine.items,
        compliance_30d: compliance_since(pool, now - Duration::days(30)).await?,
    })
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReportQuery {
    /// Window in days, 7–365 (default 30).
    pub days: Option<i64>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct ReportSummary {
    pub first_response_met: i64,
    pub first_response_total: i64,
    pub resolution_met: i64,
    pub resolution_total: i64,
    /// Median running minutes to the first reply.
    pub median_first_response_minutes: Option<f64>,
    /// Median running minutes to resolution.
    pub median_resolution_minutes: Option<f64>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct PriorityRow {
    pub priority: Priority,
    pub first_response_met: i64,
    pub first_response_total: i64,
    pub resolution_met: i64,
    pub resolution_total: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AgentRow {
    /// `null` for tickets resolved while unassigned.
    pub agent: Option<UserRef>,
    pub resolved: i64,
    pub resolution_met: i64,
    pub median_resolution_minutes: Option<f64>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct DailyRow {
    /// A date in the workspace time zone.
    pub day: NaiveDate,
    pub created: i64,
    pub resolved: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SlaReport {
    pub days: i64,
    pub timezone: String,
    pub summary: ReportSummary,
    pub by_priority: Vec<PriorityRow>,
    pub by_agent: Vec<AgentRow>,
    pub daily: Vec<DailyRow>,
}

pub async fn sla_report(pool: &PgPool, q: ReportQuery, now: DateTime<Utc>) -> AppResult<SlaReport> {
    let days = q.days.unwrap_or(30).clamp(7, 365);
    let since = now - Duration::days(days);
    let tz = settings::get_settings(pool).await?.timezone;

    let summary: ReportSummary = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE first_responded_at >= $1 AND NOT first_response_breached) AS first_response_met,
                count(*) FILTER (WHERE first_responded_at >= $1) AS first_response_total,
                count(*) FILTER (WHERE resolved_at >= $1 AND NOT resolution_breached) AS resolution_met,
                count(*) FILTER (WHERE resolved_at >= $1) AS resolution_total,
                percentile_cont(0.5) WITHIN GROUP (ORDER BY first_response_business_minutes)
                    FILTER (WHERE first_responded_at >= $1) AS median_first_response_minutes,
                percentile_cont(0.5) WITHIN GROUP (ORDER BY resolution_business_minutes)
                    FILTER (WHERE resolved_at >= $1) AS median_resolution_minutes
           FROM tickets",
    )
    .bind(since)
    .fetch_one(pool)
    .await?;

    let by_priority: Vec<PriorityRow> = sqlx::query_as(
        "SELECT p.priority,
                count(t.id) FILTER (WHERE t.first_responded_at >= $1 AND NOT t.first_response_breached) AS first_response_met,
                count(t.id) FILTER (WHERE t.first_responded_at >= $1) AS first_response_total,
                count(t.id) FILTER (WHERE t.resolved_at >= $1 AND NOT t.resolution_breached) AS resolution_met,
                count(t.id) FILTER (WHERE t.resolved_at >= $1) AS resolution_total
           FROM sla_policies p LEFT JOIN tickets t ON t.priority = p.priority
          GROUP BY p.priority
          ORDER BY array_position(ARRAY['urgent','high','normal','low'], p.priority)",
    )
    .bind(since)
    .fetch_all(pool)
    .await?;

    #[derive(FromRow)]
    struct AgentDbRow {
        id: Option<Uuid>,
        name: Option<String>,
        resolved: i64,
        resolution_met: i64,
        median_resolution_minutes: Option<f64>,
    }
    let agents: Vec<AgentDbRow> = sqlx::query_as(
        "SELECT u.id, u.name, count(*) AS resolved,
                count(*) FILTER (WHERE NOT t.resolution_breached) AS resolution_met,
                percentile_cont(0.5) WITHIN GROUP (ORDER BY t.resolution_business_minutes) AS median_resolution_minutes
           FROM tickets t LEFT JOIN users u ON u.id = t.assignee_id
          WHERE t.resolved_at >= $1
          GROUP BY u.id, u.name
          ORDER BY count(*) DESC, u.name NULLS LAST",
    )
    .bind(since)
    .fetch_all(pool)
    .await?;

    let daily: Vec<DailyRow> = sqlx::query_as(
        "WITH days AS (
             SELECT generate_series(($1 AT TIME ZONE $2)::date - ($3::int - 1),
                                    ($1 AT TIME ZONE $2)::date, interval '1 day')::date AS day
         )
         SELECT d.day,
                (SELECT count(*) FROM tickets t WHERE (t.created_at AT TIME ZONE $2)::date = d.day) AS created,
                (SELECT count(*) FROM tickets t WHERE (t.resolved_at AT TIME ZONE $2)::date = d.day) AS resolved
           FROM days d ORDER BY d.day",
    )
    .bind(now)
    .bind(&tz)
    .bind(days as i32)
    .fetch_all(pool)
    .await?;

    Ok(SlaReport {
        days,
        timezone: tz,
        summary,
        by_priority,
        by_agent: agents
            .into_iter()
            .map(|a| AgentRow {
                agent: a.id.zip(a.name).map(|(id, name)| UserRef { id, name }),
                resolved: a.resolved,
                resolution_met: a.resolution_met,
                median_resolution_minutes: a.median_resolution_minutes,
            })
            .collect(),
        daily,
    })
}
