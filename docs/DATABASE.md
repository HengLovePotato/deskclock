# Database

PostgreSQL 16. The schema is created by the SQL migrations in
[`api/migrations`](../api/migrations), embedded in the API binary with `sqlx::migrate!` and
applied by `deskclock-api migrate` (and automatically by `deskclock-api serve`).

## Entity-relationship diagram

```mermaid
erDiagram
    users ||--o{ sessions : "signs in with"
    users |o--o{ tickets : "is assigned"
    users |o--o{ ticket_messages : "writes (agents)"
    users |o--o{ ticket_events : "acts in"
    users |o--o{ canned_responses : "authors"
    customers ||--o{ tickets : raises
    tickets ||--|{ ticket_messages : contains
    tickets ||--o{ ticket_events : "has timeline"
    tickets ||--o{ ticket_pauses : "clock stopped during"
    sla_policies ||--o{ tickets : "targets (by priority)"

    users {
        uuid id PK
        text email UK "lower-case"
        text name
        text password_hash "argon2id"
        text role "admin | agent"
        boolean active
    }
    sessions {
        uuid id PK
        uuid user_id FK
        bytea token_hash UK "SHA-256"
        timestamptz expires_at
    }
    customers {
        uuid id PK
        text name
        text email UK
        text company
        text notes
    }
    tickets {
        bigint id PK "starts at 1001"
        text subject
        text status "new | open | pending | resolved | closed"
        text priority "low | normal | high | urgent"
        text channel "web | email | phone"
        uuid customer_id FK
        uuid assignee_id FK
        timestamptz first_response_due_at "cached"
        timestamptz first_responded_at
        boolean first_response_breached
        timestamptz resolution_due_at "cached, null while paused"
        timestamptz resolved_at
        boolean resolution_breached
        timestamptz closed_at
    }
    ticket_messages {
        uuid id PK
        bigint ticket_id FK
        text author_type "agent | customer"
        uuid author_user_id FK
        boolean internal
        text body
        bigint seq "tie-breaker"
    }
    ticket_events {
        uuid id PK
        bigint ticket_id FK
        uuid actor_user_id FK
        text kind
        text from_value
        text to_value
    }
    ticket_pauses {
        uuid id PK
        bigint ticket_id FK
        text reason "pending | resolved"
        timestamptz started_at
        timestamptz ended_at "null = still paused"
    }
    sla_policies {
        text priority PK
        int first_response_minutes
        int resolution_minutes
        boolean business_hours_only
    }
    canned_responses {
        uuid id PK
        text title UK "case-insensitive"
        text body
        uuid created_by FK
    }
    workspace_settings {
        smallint id PK "always 1"
        text name
        text timezone "IANA"
        smallint at_risk_percent
        smallint auto_close_days
    }
    business_hours {
        smallint weekday PK "0 = Monday"
        time opens_at
        time closes_at
    }
    holidays {
        uuid id PK
        date day UK
        text name
    }
```

## Tables

| Table | Purpose | Key columns |
| --- | --- | --- |
| `users` | Team members who sign in. | `email` (unique, lower-case), `password_hash` (Argon2id PHC string), `role` (`admin`/`agent`), `active` |
| `sessions` | Server-side sessions. | `token_hash` (SHA-256 of the cookie value, unique), `expires_at` |
| `workspace_settings` | Exactly one row (`id = 1`). | `name`, `timezone` (IANA), `at_risk_percent` (5–90), `auto_close_days` (1–90) |
| `business_hours` | One opening window per weekday; a missing weekday is closed. | `weekday` (0 = Monday … 6 = Sunday, primary key), `opens_at`, `closes_at` |
| `holidays` | Whole days when business-hours clocks stop. | `day` (unique), `name` |
| `sla_policies` | One row per priority. | `first_response_minutes`, `resolution_minutes`, `business_hours_only` |
| `customers` | People who raise tickets. | `email` (unique, lower-case), `company`, `notes` |
| `tickets` | The work. Numbers start at 1001. | `status`, `priority`, `channel`, `customer_id`, `assignee_id`, the **SLA cache** and **SLA outcomes** below |
| `ticket_messages` | The conversation. | `author_type` (`agent`/`customer`), `author_user_id`, `internal`, `body`, `seq` |
| `ticket_pauses` | Periods when the resolution clock is stopped. | `reason` (`pending`/`resolved`), `started_at`, `ended_at` (null while paused) |
| `ticket_events` | Timeline/audit trail. | `kind` (`created`, `status_changed`, `priority_changed`, `assigned`, `subject_changed`), `from_value`, `to_value`, `seq` |
| `canned_responses` | Reusable reply snippets. | `title` (unique, case-insensitive), `body`, `created_by` |

### The SLA columns on `tickets`

| Column | Kind | Meaning |
| --- | --- | --- |
| `first_response_due_at`, `first_response_at_risk_at` | cache | When the first reply is due, and when it turns at risk. |
| `resolution_due_at`, `resolution_at_risk_at` | cache | The same for resolution; **null while the clock is paused** before its deadline. |
| `first_responded_at`, `first_response_breached`, `first_response_business_minutes` | outcome | Set together when the first public reply (or resolution) happens. |
| `resolved_at`, `resolution_breached`, `resolution_business_minutes` | outcome | Set together on resolve; cleared together on reopen. |
| `closed_at` | outcome | Set when closed; closed is final. |

The cache is derived data: the service layer recomputes it from `created_at`, the policy, the
calendar and `ticket_pauses` on every write and whenever settings change. Outcomes are facts and
are not recomputed when settings change later.

## Constraints

Every rule the database can hold is a named CHECK constraint, so even a bad manual `UPDATE`
can't break the invariants the code relies on:

| Constraint | Rule |
| --- | --- |
| `users_email_lowercase`, `customers_email_lowercase` | Emails are stored lower-case, which makes the plain unique index case-insensitive. |
| `users_role_check`, `tickets_status_check`, `tickets_priority_check`, `tickets_channel_check`, `ticket_pauses_reason_check`, `ticket_events_kind_check`, `ticket_messages_author_type_check` | Enumerations as `text` + CHECK (see [ADR 0004](adr/0004-sqlx-runtime-queries-and-sql-migrations.md)). |
| `tickets_resolved_at_matches_status` | `resolved_at` is set exactly when the status is `resolved` or `closed`. |
| `tickets_closed_at_matches_status` | `closed_at` is set exactly when the status is `closed`. |
| `tickets_first_response_complete`, `tickets_resolution_complete` | Outcome columns are all null or all set. |
| `tickets_first_response_after_creation`, `tickets_resolved_after_creation` | Outcomes can't predate the ticket. |
| `ticket_messages_notes_are_agents` | Only agents write internal notes. |
| `ticket_messages_customer_has_no_user` | Customer messages have no user author. |
| `ticket_pauses_order` | A pause ends after it starts. |
| `business_hours_window_order` | Closing time is after opening time. |
| `sla_policies_resolution_after_response` | The resolution target is at least the first-response target. |
| `workspace_settings_singleton` | Only `id = 1` exists. |
| `sessions_token_hash_length` | Stored hashes are 32 bytes. |

Foreign keys: deleting a user keeps their history (`ON DELETE SET NULL` on assignee, message
author, event actor and canned-response author; sessions cascade). Customers with tickets can't
be deleted (`ON DELETE RESTRICT`, surfaced as `409`). Deleting a ticket would cascade to its
messages, events and pauses, though the API offers no ticket deletion.

## Indexes

| Index | Serves |
| --- | --- |
| `users_email_key`, `customers_email_key`, `sessions_token_hash_key`, `holidays_day_key` | Unique lookups (sign-in, find-or-create customer, session check). |
| `canned_responses_title_key` on `lower(title)` | Case-insensitive unique titles. |
| `ticket_pauses_one_open_key` (partial, `WHERE ended_at IS NULL`) | **At most one open pause per ticket.** |
| `tickets_status_idx (status, created_at DESC)` | Default queue and status tabs. |
| `tickets_assignee_status_idx` | "Mine" and "Unassigned". |
| `tickets_customer_idx` | A customer's tickets. |
| `tickets_resolution_due_idx` (partial, unresolved) and `tickets_first_response_due_idx` (partial, unanswered) | Breached / at-risk queues and the "soonest deadline" sort. |
| `tickets_resolved_at_idx` (partial) | Reports over resolved tickets. |
| `ticket_messages_ticket_idx`, `ticket_events_ticket_idx` on `(ticket_id, created_at, seq)` | Rendering a ticket's conversation and timeline in order. |

## Migrations

| Version | File | What it does |
| --- | --- | --- |
| 20261224000001 | `users_and_sessions` | Users and sessions. |
| 20261224000002 | `business_calendar_and_sla` | Settings row, Monday–Friday 09:00–17:00 UTC hours, holidays, default SLA policies. |
| 20261224000003 | `customers_and_tickets` | Customers, tickets, messages, pauses, events, canned responses. |
| 20261224000004 | `timeline_sequence` | Adds `seq` identity columns so entries written in one transaction keep their order. |

Each has a matching `.down.sql`. To add one, create a new pair named
`<UTC timestamp>_<description>.up.sql` / `.down.sql` in `api/migrations` — never edit a
migration that has been applied anywhere. sqlx stores a checksum of each applied migration in
`_sqlx_migrations` and refuses to run if a file changed.

Default SLA policies:

| Priority | First response | Resolution | Clock |
| --- | --- | --- | --- |
| Urgent | 60 min | 480 min | 24/7 |
| High | 120 min | 960 min | business hours |
| Normal | 480 min | 2,400 min | business hours |
| Low | 1,440 min | 4,800 min | business hours |
