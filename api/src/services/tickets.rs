//! Tickets: the state machine, SLA bookkeeping and the queries behind the queues.
//!
//! Every write runs in one transaction that locks the ticket row, applies the
//! domain rules, records the timeline event and refreshes the cached SLA fields.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::{FromRow, PgConnection, PgPool, Postgres, QueryBuilder};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    domain::{
        AuthorType, Channel, Priority,
        sla::{self, CachedClock, ClockState, Pause},
        status::{self, MessageKind, Status},
        validation::FieldErrors,
    },
    error::{AppError, AppResult},
};

use super::{
    customers,
    settings::{self, SlaContext, SlaPolicy},
};

// ---------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CustomerRef {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub company: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserRef {
    pub id: Uuid,
    pub name: String,
}

/// One SLA target (first response or resolution) as it stands now.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SlaClock {
    pub state: ClockState,
    /// When the target is (or was) due; `null` while the clock is paused.
    pub due_at: Option<DateTime<Utc>>,
    /// When the clock turns at risk.
    pub at_risk_at: Option<DateTime<Utc>>,
    /// When the target was completed (first reply sent, or ticket resolved).
    pub completed_at: Option<DateTime<Utc>>,
    /// Running minutes used, once completed.
    pub minutes_used: Option<i32>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Ticket {
    pub id: i64,
    pub subject: String,
    pub status: Status,
    pub priority: Priority,
    pub channel: Channel,
    pub customer: CustomerRef,
    pub assignee: Option<UserRef>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub closed_at: Option<DateTime<Utc>>,
    pub first_response: SlaClock,
    pub resolution: SlaClock,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Message {
    pub id: Uuid,
    pub author_type: AuthorType,
    /// The agent who wrote it (agents only).
    pub author: Option<UserRef>,
    /// Internal notes are visible to the team only.
    pub internal: bool,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TicketEvent {
    pub id: Uuid,
    /// `created`, `status_changed`, `priority_changed`, `assigned` or `subject_changed`.
    pub kind: String,
    pub actor: Option<UserRef>,
    pub from_value: Option<String>,
    pub to_value: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Business minutes left before each running clock is due.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MinutesLeft {
    pub first_response: Option<i64>,
    pub resolution: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TicketDetail {
    pub ticket: Ticket,
    pub messages: Vec<Message>,
    pub events: Vec<TicketEvent>,
    /// Statuses the ticket can be moved to from here.
    pub allowed_statuses: Vec<Status>,
    /// The SLA policy for the ticket's priority.
    pub policy: SlaPolicy,
    pub minutes_left: MinutesLeft,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TicketPage {
    pub items: Vec<Ticket>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SlaFilter {
    /// A running clock is past its deadline.
    Breached,
    /// A running clock is in its at-risk window but not yet breached.
    AtRisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TicketSort {
    /// Soonest SLA deadline first (default).
    #[default]
    Due,
    /// Most recently updated first.
    Updated,
    /// Newest first.
    Created,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TicketFilter {
    /// Comma-separated statuses, e.g. `new,open,pending`. Default: everything but closed.
    pub status: Option<String>,
    pub priority: Option<Priority>,
    /// `me`, `unassigned` or a user id.
    pub assignee: Option<String>,
    pub customer_id: Option<Uuid>,
    #[param(inline)]
    pub sla: Option<SlaFilter>,
    /// Matches the subject, the customer's name or email, or the ticket number.
    pub q: Option<String>,
    #[param(inline)]
    pub sort: Option<TicketSort>,
    /// 1-based page number.
    pub page: Option<i64>,
    /// Page size, 1–100 (default 25).
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewTicket {
    /// An existing customer…
    pub customer_id: Option<Uuid>,
    /// …or a customer looked up (or created) by email.
    pub customer_email: Option<String>,
    pub customer_name: Option<String>,
    pub subject: String,
    /// The customer's message that opens the ticket.
    pub message: String,
    pub priority: Option<Priority>,
    pub channel: Option<Channel>,
    pub assignee_id: Option<Uuid>,
}

/// Distinguishes "field absent" (`None`) from "set to null" (`Some(None)`).
fn double_option<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct TicketPatch {
    pub subject: Option<String>,
    pub priority: Option<Priority>,
    /// A user id to assign, or `null` to unassign. Omit to leave unchanged.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub assignee_id: Option<Option<Uuid>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StatusChange {
    pub status: Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NewMessageKind {
    /// A public reply to the customer.
    Reply,
    /// An internal note for the team.
    Note,
    /// A message from the customer, logged by an agent (e.g. from a phone call).
    Customer,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewMessage {
    pub kind: NewMessageKind,
    pub body: String,
    /// Optionally move the ticket at the same time, e.g. reply and set `pending`.
    pub status: Option<Status>,
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

#[derive(Debug, FromRow)]
struct TicketRow {
    id: i64,
    subject: String,
    status: Status,
    priority: Priority,
    channel: Channel,
    customer_id: Uuid,
    customer_name: String,
    customer_email: String,
    customer_company: Option<String>,
    assignee_id: Option<Uuid>,
    assignee_name: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    first_response_due_at: Option<DateTime<Utc>>,
    first_response_at_risk_at: Option<DateTime<Utc>>,
    first_responded_at: Option<DateTime<Utc>>,
    first_response_breached: Option<bool>,
    first_response_business_minutes: Option<i32>,
    resolution_due_at: Option<DateTime<Utc>>,
    resolution_at_risk_at: Option<DateTime<Utc>>,
    resolved_at: Option<DateTime<Utc>>,
    resolution_breached: Option<bool>,
    resolution_business_minutes: Option<i32>,
    closed_at: Option<DateTime<Utc>>,
}

macro_rules! ticket_select {
    () => {
        "SELECT t.id, t.subject, t.status, t.priority, t.channel,
        t.customer_id, c.name AS customer_name, c.email AS customer_email, c.company AS customer_company,
        t.assignee_id, u.name AS assignee_name, t.created_at, t.updated_at,
        t.first_response_due_at, t.first_response_at_risk_at, t.first_responded_at,
        t.first_response_breached, t.first_response_business_minutes,
        t.resolution_due_at, t.resolution_at_risk_at, t.resolved_at,
        t.resolution_breached, t.resolution_business_minutes, t.closed_at
   FROM tickets t
   JOIN customers c ON c.id = t.customer_id
   LEFT JOIN users u ON u.id = t.assignee_id"
    };
}

impl TicketRow {
    fn first_response_clock(&self) -> CachedClock {
        CachedClock {
            due_at: self.first_response_due_at,
            at_risk_at: self.first_response_at_risk_at,
            completed_at: self.first_responded_at,
            breached: self.first_response_breached,
        }
    }

    fn resolution_clock(&self) -> CachedClock {
        CachedClock {
            due_at: self.resolution_due_at,
            at_risk_at: self.resolution_at_risk_at,
            completed_at: self.resolved_at,
            breached: self.resolution_breached,
        }
    }

    fn into_ticket(self, now: DateTime<Utc>) -> Ticket {
        let fr = self.first_response_clock();
        let res = self.resolution_clock();
        Ticket {
            first_response: SlaClock {
                state: sla::state(&fr, now),
                due_at: fr.due_at,
                at_risk_at: fr.at_risk_at,
                completed_at: fr.completed_at,
                minutes_used: self.first_response_business_minutes,
            },
            resolution: SlaClock {
                state: sla::state(&res, now),
                due_at: res.due_at,
                at_risk_at: res.at_risk_at,
                completed_at: res.completed_at,
                minutes_used: self.resolution_business_minutes,
            },
            id: self.id,
            subject: self.subject,
            status: self.status,
            priority: self.priority,
            channel: self.channel,
            customer: CustomerRef {
                id: self.customer_id,
                name: self.customer_name,
                email: self.customer_email,
                company: self.customer_company,
            },
            assignee: self
                .assignee_id
                .zip(self.assignee_name)
                .map(|(id, name)| UserRef { id, name }),
            created_at: self.created_at,
            updated_at: self.updated_at,
            resolved_at: self.resolved_at,
            closed_at: self.closed_at,
        }
    }
}

/// The columns a write needs, read under `FOR UPDATE`.
#[derive(Debug, FromRow)]
struct Core {
    id: i64,
    subject: String,
    status: Status,
    priority: Priority,
    assignee_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    first_responded_at: Option<DateTime<Utc>>,
    resolved_at: Option<DateTime<Utc>>,
    resolution_breached: Option<bool>,
    resolution_business_minutes: Option<i32>,
    closed_at: Option<DateTime<Utc>>,
}

async fn lock(conn: &mut PgConnection, id: i64) -> AppResult<Core> {
    sqlx::query_as(
        "SELECT id, subject, status, priority, assignee_id, created_at, first_responded_at,
                resolved_at, resolution_breached, resolution_business_minutes, closed_at
           FROM tickets WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(AppError::NotFound("Ticket"))
}

async fn load_pauses(conn: &mut PgConnection, id: i64) -> AppResult<Vec<Pause>> {
    let rows: Vec<(DateTime<Utc>, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT started_at, ended_at FROM ticket_pauses WHERE ticket_id = $1 ORDER BY started_at",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(start, end)| Pause { start, end })
        .collect())
}

async fn insert_event(
    conn: &mut PgConnection,
    ticket_id: i64,
    actor: Option<Uuid>,
    kind: &str,
    from: Option<&str>,
    to: Option<&str>,
    now: DateTime<Utc>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO ticket_events (ticket_id, actor_user_id, kind, from_value, to_value, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(ticket_id)
    .bind(actor)
    .bind(kind)
    .bind(from)
    .bind(to)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// SLA bookkeeping
// ---------------------------------------------------------------------------

/// Refreshes the cached deadlines and at-risk instants of one ticket.
async fn recompute(conn: &mut PgConnection, id: i64, ctx: &SlaContext) -> AppResult<()> {
    let core = lock(conn, id).await?;
    let pauses = load_pauses(conn, id).await?;
    let policy = ctx.policy(core.priority);
    let cal = ctx.calendar(core.priority);

    let (fr_due, fr_warn) = sla::schedule(
        cal,
        core.created_at,
        policy.first_response_minutes.into(),
        ctx.at_risk_percent,
        &[],
    );
    // Once resolved, show the deadline as it stood at resolution: ignore the "resolved" pause.
    let relevant: Vec<Pause> = match core.resolved_at {
        Some(at) => pauses.into_iter().filter(|p| p.start < at).collect(),
        None => pauses,
    };
    let (res_due, res_warn) = sla::schedule(
        cal,
        core.created_at,
        policy.resolution_minutes.into(),
        ctx.at_risk_percent,
        &relevant,
    );
    sqlx::query(
        "UPDATE tickets
            SET first_response_due_at = $2, first_response_at_risk_at = $3,
                resolution_due_at = $4, resolution_at_risk_at = $5
          WHERE id = $1",
    )
    .bind(id)
    .bind(fr_due)
    .bind(fr_warn)
    .bind(res_due)
    .bind(res_warn)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Recomputes every ticket that isn't closed (after the calendar or a policy changes).
pub async fn recompute_all_unclosed(pool: &PgPool, _now: DateTime<Utc>) -> AppResult<u64> {
    let ctx = settings::load_sla_context(pool).await?;
    let ids: Vec<(i64,)> =
        sqlx::query_as("SELECT id FROM tickets WHERE closed_at IS NULL ORDER BY id")
            .fetch_all(pool)
            .await?;
    let mut tx = pool.begin().await?;
    for (id,) in &ids {
        recompute(&mut tx, *id, &ctx).await?;
    }
    tx.commit().await?;
    Ok(ids.len() as u64)
}

async fn finish_first_response(
    conn: &mut PgConnection,
    core: &mut Core,
    now: DateTime<Utc>,
    ctx: &SlaContext,
) -> AppResult<()> {
    if core.first_responded_at.is_some() {
        return Ok(());
    }
    let (breached, minutes) = sla::complete(
        ctx.calendar(core.priority),
        core.created_at,
        now,
        ctx.policy(core.priority).first_response_minutes.into(),
        &[],
    );
    sqlx::query(
        "UPDATE tickets
            SET first_responded_at = $2, first_response_breached = $3, first_response_business_minutes = $4
          WHERE id = $1",
    )
    .bind(core.id)
    .bind(now)
    .bind(breached)
    .bind(minutes as i32)
    .execute(&mut *conn)
    .await?;
    core.first_responded_at = Some(now);
    Ok(())
}

/// Moves a locked ticket to `to`, maintaining pauses, completion fields and the timeline.
async fn apply_status(
    conn: &mut PgConnection,
    core: &mut Core,
    to: Status,
    actor: Option<Uuid>,
    now: DateTime<Utc>,
    ctx: &SlaContext,
) -> AppResult<()> {
    let from = core.status;
    status::check_transition(from, to)?;
    let pauses_before = load_pauses(conn, core.id).await?;

    // Leaving a paused status ends the pause (closing keeps the final pause open: the clock is done).
    if from.pause_reason().is_some() && to != Status::Closed {
        sqlx::query(
            "UPDATE ticket_pauses SET ended_at = $2 WHERE ticket_id = $1 AND ended_at IS NULL",
        )
        .bind(core.id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    }
    if let Some(reason) = to.pause_reason() {
        sqlx::query(
            "INSERT INTO ticket_pauses (ticket_id, reason, started_at) VALUES ($1, $2, $3)",
        )
        .bind(core.id)
        .bind(reason)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    }

    match to {
        Status::Resolved => {
            // Resolving counts as responding if nobody replied publicly first.
            finish_first_response(conn, core, now, ctx).await?;
            let (breached, minutes) = sla::complete(
                ctx.calendar(core.priority),
                core.created_at,
                now,
                ctx.policy(core.priority).resolution_minutes.into(),
                &pauses_before,
            );
            core.resolved_at = Some(now);
            core.resolution_breached = Some(breached);
            core.resolution_business_minutes = Some(minutes as i32);
        }
        Status::Closed => core.closed_at = Some(now),
        Status::New | Status::Open | Status::Pending => {
            core.resolved_at = None;
            core.resolution_breached = None;
            core.resolution_business_minutes = None;
        }
    }
    sqlx::query(
        "UPDATE tickets
            SET status = $2, updated_at = $3, resolved_at = $4, resolution_breached = $5,
                resolution_business_minutes = $6, closed_at = $7
          WHERE id = $1",
    )
    .bind(core.id)
    .bind(to)
    .bind(now)
    .bind(core.resolved_at)
    .bind(core.resolution_breached)
    .bind(core.resolution_business_minutes)
    .bind(core.closed_at)
    .execute(&mut *conn)
    .await?;
    core.status = to;
    insert_event(
        conn,
        core.id,
        actor,
        "status_changed",
        Some(from.as_str()),
        Some(to.as_str()),
        now,
    )
    .await
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

/// SQL predicates over the cached SLA columns; `$now` is bound by the caller.
fn push_breached(qb: &mut QueryBuilder<Postgres>, now: DateTime<Utc>) {
    qb.push("(t.closed_at IS NULL AND (COALESCE(t.first_responded_at IS NULL AND t.first_response_due_at <= ")
        .push_bind(now)
        .push(", false) OR COALESCE(t.resolved_at IS NULL AND t.resolution_due_at <= ")
        .push_bind(now)
        .push(", false)))");
}

fn push_at_risk(qb: &mut QueryBuilder<Postgres>, now: DateTime<Utc>) {
    qb.push("(t.closed_at IS NULL AND (COALESCE(t.first_responded_at IS NULL AND t.first_response_at_risk_at <= ")
        .push_bind(now)
        .push(", false) OR COALESCE(t.resolved_at IS NULL AND t.resolution_at_risk_at <= ")
        .push_bind(now)
        .push(", false)) AND NOT ");
    push_breached(qb, now);
    qb.push(")");
}

fn escape_like(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn push_filters(
    qb: &mut QueryBuilder<Postgres>,
    f: &TicketFilter,
    me: &CurrentUser,
    now: DateTime<Utc>,
) -> AppResult<()> {
    qb.push(" WHERE true");
    let statuses: Vec<Status> = match f.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => Status::ALL
            .iter()
            .copied()
            .filter(|s| *s != Status::Closed)
            .collect(),
        Some("all") => Status::ALL.to_vec(),
        Some(list) => list
            .split(',')
            .map(|s| {
                serde_json::from_value::<Status>(serde_json::Value::String(s.trim().to_owned()))
                    .map_err(|_| AppError::BadRequest(format!("unknown status {s:?}")))
            })
            .collect::<AppResult<_>>()?,
    };
    qb.push(" AND t.status = ANY(")
        .push_bind(
            statuses
                .iter()
                .map(|s| s.as_str().to_owned())
                .collect::<Vec<_>>(),
        )
        .push(")");
    if let Some(p) = f.priority {
        qb.push(" AND t.priority = ").push_bind(p);
    }
    match f.assignee.as_deref() {
        None | Some("") | Some("any") => {}
        Some("me") => {
            qb.push(" AND t.assignee_id = ").push_bind(me.id);
        }
        Some("unassigned") => {
            qb.push(" AND t.assignee_id IS NULL");
        }
        Some(other) => {
            let id: Uuid = other.parse().map_err(|_| {
                AppError::BadRequest("assignee must be me, unassigned or a user id".into())
            })?;
            qb.push(" AND t.assignee_id = ").push_bind(id);
        }
    }
    if let Some(c) = f.customer_id {
        qb.push(" AND t.customer_id = ").push_bind(c);
    }
    match f.sla {
        Some(SlaFilter::Breached) => {
            qb.push(" AND ");
            push_breached(qb, now);
        }
        Some(SlaFilter::AtRisk) => {
            qb.push(" AND ");
            push_at_risk(qb, now);
        }
        None => {}
    }
    if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let pattern = format!("%{}%", escape_like(q));
        let number: Option<i64> = q.trim_start_matches('#').parse().ok();
        qb.push(" AND (t.subject ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR c.name ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR c.email ILIKE ")
            .push_bind(pattern)
            .push(" OR t.id = ")
            .push_bind(number)
            .push(")");
    }
    Ok(())
}

pub async fn list(
    pool: &PgPool,
    me: &CurrentUser,
    f: TicketFilter,
    now: DateTime<Utc>,
) -> AppResult<TicketPage> {
    let per_page = f.per_page.unwrap_or(25).clamp(1, 100);
    let page = f.page.unwrap_or(1).max(1);

    let mut count = QueryBuilder::<Postgres>::new(
        "SELECT count(*) FROM tickets t JOIN customers c ON c.id = t.customer_id",
    );
    push_filters(&mut count, &f, me, now)?;
    let (total,): (i64,) = count.build_query_as().fetch_one(pool).await?;

    let mut qb = QueryBuilder::<Postgres>::new(ticket_select!());
    push_filters(&mut qb, &f, me, now)?;
    qb.push(match f.sort.unwrap_or_default() {
        TicketSort::Due => {
            " ORDER BY LEAST(CASE WHEN t.first_responded_at IS NULL THEN t.first_response_due_at END,
                             CASE WHEN t.resolved_at IS NULL THEN t.resolution_due_at END) ASC NULLS LAST,
                       t.id"
        }
        TicketSort::Updated => " ORDER BY t.updated_at DESC, t.id DESC",
        TicketSort::Created => " ORDER BY t.created_at DESC, t.id DESC",
    });
    qb.push(" LIMIT ")
        .push_bind(per_page)
        .push(" OFFSET ")
        .push_bind((page - 1) * per_page);
    let rows: Vec<TicketRow> = qb.build_query_as().fetch_all(pool).await?;
    Ok(TicketPage {
        items: rows.into_iter().map(|r| r.into_ticket(now)).collect(),
        total,
        page,
        per_page,
    })
}

async fn fetch_row(conn: &mut PgConnection, id: i64) -> AppResult<TicketRow> {
    sqlx::query_as(concat!(ticket_select!(), " WHERE t.id = $1"))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(AppError::NotFound("Ticket"))
}

pub async fn get(pool: &PgPool, id: i64, now: DateTime<Utc>) -> AppResult<TicketDetail> {
    let ctx = settings::load_sla_context(pool).await?;
    let mut conn = pool.acquire().await?;
    let row = fetch_row(&mut conn, id).await?;
    let priority = row.priority;
    let ticket = row.into_ticket(now);

    #[derive(FromRow)]
    struct MessageRow {
        id: Uuid,
        author_type: AuthorType,
        author_user_id: Option<Uuid>,
        author_name: Option<String>,
        internal: bool,
        body: String,
        created_at: DateTime<Utc>,
    }
    let messages: Vec<MessageRow> = sqlx::query_as(
        "SELECT m.id, m.author_type, m.author_user_id, u.name AS author_name, m.internal, m.body, m.created_at
           FROM ticket_messages m LEFT JOIN users u ON u.id = m.author_user_id
          WHERE m.ticket_id = $1 ORDER BY m.created_at, m.seq",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;

    #[derive(FromRow)]
    struct EventRow {
        id: Uuid,
        kind: String,
        actor_user_id: Option<Uuid>,
        actor_name: Option<String>,
        from_value: Option<String>,
        to_value: Option<String>,
        created_at: DateTime<Utc>,
    }
    let events: Vec<EventRow> = sqlx::query_as(
        "SELECT e.id, e.kind, e.actor_user_id, u.name AS actor_name, e.from_value, e.to_value, e.created_at
           FROM ticket_events e LEFT JOIN users u ON u.id = e.actor_user_id
          WHERE e.ticket_id = $1 ORDER BY e.created_at, e.seq",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;

    let cal = ctx.calendar(priority);
    let left = |clock: &SlaClock| -> Option<i64> {
        match (clock.state, clock.due_at) {
            (ClockState::OnTrack | ClockState::AtRisk, Some(due)) => {
                Some(sla::elapsed(cal, now, due, &[]).num_minutes())
            }
            _ => None,
        }
    };
    let minutes_left = MinutesLeft {
        first_response: left(&ticket.first_response),
        resolution: left(&ticket.resolution),
    };

    Ok(TicketDetail {
        allowed_statuses: ticket.status.allowed_next().to_vec(),
        policy: ctx.policy(ticket.priority).clone(),
        minutes_left,
        messages: messages
            .into_iter()
            .map(|m| Message {
                id: m.id,
                author_type: m.author_type,
                author: m
                    .author_user_id
                    .zip(m.author_name)
                    .map(|(id, name)| UserRef { id, name }),
                internal: m.internal,
                body: m.body,
                created_at: m.created_at,
            })
            .collect(),
        events: events
            .into_iter()
            .map(|e| TicketEvent {
                id: e.id,
                kind: e.kind,
                actor: e
                    .actor_user_id
                    .zip(e.actor_name)
                    .map(|(id, name)| UserRef { id, name }),
                from_value: e.from_value,
                to_value: e.to_value,
                created_at: e.created_at,
            })
            .collect(),
        ticket,
    })
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

async fn active_user_name(conn: &mut PgConnection, id: Uuid) -> AppResult<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as("SELECT name FROM users WHERE id = $1 AND active")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    Ok(row.map(|r| r.0))
}

/// Creates a ticket with the customer's opening message. `actor` is `None` for the public form.
pub async fn create(
    pool: &PgPool,
    actor: Option<&CurrentUser>,
    input: NewTicket,
    now: DateTime<Utc>,
) -> AppResult<i64> {
    let mut errors = FieldErrors::new();
    let subject = errors.text("subject", &input.subject, 3, 200);
    let message = errors.text("message", &input.message, 1, 20_000);
    if input.customer_id.is_none()
        && input
            .customer_email
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
    {
        errors.add("customer_email", "choose a customer or enter their email");
    }
    let priority = input.priority.unwrap_or(Priority::Normal);
    let channel = input.channel.unwrap_or(Channel::Web);
    errors.finish()?;

    let ctx = settings::load_sla_context(pool).await?;
    let mut tx = pool.begin().await?;
    let customer_id = match input.customer_id {
        Some(id) => customers::ensure_exists(&mut tx, id).await?,
        None => {
            customers::find_or_create(
                &mut tx,
                input.customer_email.as_deref().unwrap_or_default(),
                input.customer_name.as_deref(),
            )
            .await?
        }
    };
    let assignee = match input.assignee_id {
        None => None,
        Some(id) => {
            let name = active_user_name(&mut tx, id).await?;
            if name.is_none() {
                let mut e = FieldErrors::new();
                e.add("assignee_id", "must be an active team member");
                return Err(e.into());
            }
            if let Some(me) = actor
                && !me.is_admin()
                && id != me.id
            {
                return Err(AppError::Forbidden(
                    "Agents can only assign new tickets to themselves".into(),
                ));
            }
            name.map(|n| (id, n))
        }
    };

    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO tickets (subject, priority, channel, customer_id, assignee_id, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6) RETURNING id",
    )
    .bind(&subject)
    .bind(priority)
    .bind(channel)
    .bind(customer_id)
    .bind(assignee.as_ref().map(|a| a.0))
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO ticket_messages (ticket_id, author_type, body, created_at) VALUES ($1, 'customer', $2, $3)",
    )
    .bind(id)
    .bind(&message)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let actor_id = actor.map(|a| a.id);
    insert_event(
        &mut tx,
        id,
        actor_id,
        "created",
        None,
        Some(channel.as_str()),
        now,
    )
    .await?;
    if let Some((_, name)) = &assignee {
        insert_event(&mut tx, id, actor_id, "assigned", None, Some(name), now).await?;
    }
    recompute(&mut tx, id, &ctx).await?;
    tx.commit().await?;
    Ok(id)
}

/// Whether `actor` may change the assignee of a ticket currently assigned to `current`.
pub fn may_reassign(actor: &CurrentUser, current: Option<Uuid>, next: Option<Uuid>) -> bool {
    if actor.is_admin() {
        return true;
    }
    match current {
        // Anyone can pick up an unassigned ticket, but only for themselves.
        None => next == Some(actor.id),
        // Agents can hand over (or drop) tickets they own.
        Some(owner) => owner == actor.id,
    }
}

pub async fn update(
    pool: &PgPool,
    actor: &CurrentUser,
    id: i64,
    patch: TicketPatch,
    now: DateTime<Utc>,
) -> AppResult<()> {
    let mut errors = FieldErrors::new();
    let subject = patch
        .subject
        .as_deref()
        .map(|s| errors.text("subject", s, 3, 200));
    errors.finish()?;

    let ctx = settings::load_sla_context(pool).await?;
    let mut tx = pool.begin().await?;
    let core = lock(&mut tx, id).await?;
    if core.status == Status::Closed {
        return Err(AppError::Conflict("Closed tickets can't be changed".into()));
    }
    let mut changed = false;

    if let Some(subject) = subject.filter(|s| *s != core.subject) {
        sqlx::query("UPDATE tickets SET subject = $2 WHERE id = $1")
            .bind(id)
            .bind(&subject)
            .execute(&mut *tx)
            .await?;
        insert_event(
            &mut tx,
            id,
            Some(actor.id),
            "subject_changed",
            Some(&core.subject),
            Some(&subject),
            now,
        )
        .await?;
        changed = true;
    }
    if let Some(priority) = patch.priority.filter(|p| *p != core.priority) {
        sqlx::query("UPDATE tickets SET priority = $2 WHERE id = $1")
            .bind(id)
            .bind(priority)
            .execute(&mut *tx)
            .await?;
        insert_event(
            &mut tx,
            id,
            Some(actor.id),
            "priority_changed",
            Some(core.priority.as_str()),
            Some(priority.as_str()),
            now,
        )
        .await?;
        changed = true;
    }
    if let Some(next) = patch.assignee_id.filter(|n| *n != core.assignee_id) {
        if !may_reassign(actor, core.assignee_id, next) {
            return Err(AppError::Forbidden(
                "Agents can take unassigned tickets or hand over their own; ask an admin to reassign this one"
                    .into(),
            ));
        }
        let next_name = match next {
            None => None,
            Some(uid) => match active_user_name(&mut tx, uid).await? {
                Some(name) => Some(name),
                None => {
                    let mut e = FieldErrors::new();
                    e.add("assignee_id", "must be an active team member");
                    return Err(e.into());
                }
            },
        };
        let prev_name = match core.assignee_id {
            Some(uid) => sqlx::query_as::<_, (String,)>("SELECT name FROM users WHERE id = $1")
                .bind(uid)
                .fetch_optional(&mut *tx)
                .await?
                .map(|r| r.0),
            None => None,
        };
        sqlx::query("UPDATE tickets SET assignee_id = $2 WHERE id = $1")
            .bind(id)
            .bind(next)
            .execute(&mut *tx)
            .await?;
        insert_event(
            &mut tx,
            id,
            Some(actor.id),
            "assigned",
            prev_name.as_deref(),
            next_name.as_deref(),
            now,
        )
        .await?;
        changed = true;
    }
    if changed {
        sqlx::query("UPDATE tickets SET updated_at = $2 WHERE id = $1")
            .bind(id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        recompute(&mut tx, id, &ctx).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn change_status(
    pool: &PgPool,
    actor: Option<&CurrentUser>,
    id: i64,
    to: Status,
    now: DateTime<Utc>,
) -> AppResult<()> {
    let ctx = settings::load_sla_context(pool).await?;
    let mut tx = pool.begin().await?;
    let mut core = lock(&mut tx, id).await?;
    if core.status == to {
        return Ok(());
    }
    apply_status(&mut tx, &mut core, to, actor.map(|a| a.id), now, &ctx).await?;
    recompute(&mut tx, id, &ctx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn add_message(
    pool: &PgPool,
    actor: &CurrentUser,
    id: i64,
    input: NewMessage,
    now: DateTime<Utc>,
) -> AppResult<()> {
    let mut errors = FieldErrors::new();
    let body = errors.text("body", &input.body, 1, 20_000);
    errors.finish()?;

    let ctx = settings::load_sla_context(pool).await?;
    let mut tx = pool.begin().await?;
    let mut core = lock(&mut tx, id).await?;
    let kind = match input.kind {
        NewMessageKind::Reply => MessageKind::Reply,
        NewMessageKind::Note => MessageKind::Note,
        NewMessageKind::Customer => MessageKind::Customer,
    };
    let next = status::status_after_message(core.status, kind, input.status)?;

    let (author_type, author_user, internal) = match kind {
        MessageKind::Reply => (AuthorType::Agent, Some(actor.id), false),
        MessageKind::Note => (AuthorType::Agent, Some(actor.id), true),
        MessageKind::Customer => (AuthorType::Customer, None, false),
    };
    sqlx::query(
        "INSERT INTO ticket_messages (ticket_id, author_type, author_user_id, internal, body, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(author_type)
    .bind(author_user)
    .bind(internal)
    .bind(&body)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    if kind == MessageKind::Reply {
        finish_first_response(&mut tx, &mut core, now, &ctx).await?;
        // Replying to an unassigned ticket takes it.
        if core.assignee_id.is_none() {
            sqlx::query("UPDATE tickets SET assignee_id = $2 WHERE id = $1")
                .bind(id)
                .bind(actor.id)
                .execute(&mut *tx)
                .await?;
            insert_event(
                &mut tx,
                id,
                Some(actor.id),
                "assigned",
                None,
                Some(&actor.name),
                now,
            )
            .await?;
            core.assignee_id = Some(actor.id);
        }
    }
    if let Some(to) = next {
        apply_status(&mut tx, &mut core, to, Some(actor.id), now, &ctx).await?;
    }
    sqlx::query("UPDATE tickets SET updated_at = $2 WHERE id = $1")
        .bind(id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    recompute(&mut tx, id, &ctx).await?;
    tx.commit().await?;
    Ok(())
}

/// Closes tickets that have stayed resolved for the workspace's auto-close period.
pub async fn close_stale_resolved(pool: &PgPool, now: DateTime<Utc>) -> AppResult<u64> {
    let settings = settings::get_settings(pool).await?;
    let cutoff = now - Duration::days(settings.auto_close_days.into());
    let ids: Vec<(i64,)> = sqlx::query_as(
        "SELECT id FROM tickets WHERE status = 'resolved' AND resolved_at <= $1 ORDER BY id",
    )
    .bind(cutoff)
    .fetch_all(pool)
    .await?;
    for (id,) in &ids {
        change_status(pool, None, *id, Status::Closed, now).await?;
    }
    Ok(ids.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Role;

    fn user(role: Role) -> CurrentUser {
        CurrentUser {
            id: Uuid::new_v4(),
            email: "x@example.com".into(),
            name: "X".into(),
            role,
        }
    }

    #[test]
    fn agents_can_take_unassigned_tickets_only_for_themselves() {
        let me = user(Role::Agent);
        assert!(may_reassign(&me, None, Some(me.id)));
        assert!(!may_reassign(&me, None, Some(Uuid::new_v4())));
    }

    #[test]
    fn agents_can_hand_over_their_own_tickets() {
        let me = user(Role::Agent);
        assert!(may_reassign(&me, Some(me.id), Some(Uuid::new_v4())));
        assert!(may_reassign(&me, Some(me.id), None));
        assert!(!may_reassign(&me, Some(Uuid::new_v4()), Some(me.id)));
    }

    #[test]
    fn admins_can_reassign_anything() {
        let admin = user(Role::Admin);
        assert!(may_reassign(
            &admin,
            Some(Uuid::new_v4()),
            Some(Uuid::new_v4())
        ));
    }

    #[test]
    fn like_patterns_are_escaped() {
        assert_eq!(escape_like("50%_off\\"), "50\\%\\_off\\\\");
    }

    #[test]
    fn patch_distinguishes_absent_and_null_assignee() {
        let absent: TicketPatch = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.assignee_id, None);
        let null: TicketPatch = serde_json::from_str(r#"{"assignee_id": null}"#).unwrap();
        assert_eq!(null.assignee_id, Some(None));
    }
}
