# Architecture

This document explains how Deskclock is put together and why. It follows the
[C4 model](https://c4model.com/) from the outside in, then walks through the key flows.
Decisions with real alternatives are recorded as [ADRs](adr/README.md).

- [Goals and constraints](#goals-and-constraints)
- [C4 level 1: system context](#c4-level-1-system-context)
- [C4 level 2: containers](#c4-level-2-containers)
- [C4 level 3: API components](#c4-level-3-api-components)
- [Frontend structure](#frontend-structure)
- [The SLA engine](#the-sla-engine)
- [Ticket state machine](#ticket-state-machine)
- [Key flows](#key-flows)
- [Data flow](#data-flow)
- [Cross-cutting concerns](#cross-cutting-concerns)
- [Deployment](#deployment)
- [Known limitations](#known-limitations)

## Goals and constraints

| Goal | What it means in practice |
| --- | --- |
| **Deadlines a team can trust** | SLA clocks count only business hours in the workspace's time zone, skip holidays, survive daylight-saving changes and stop while the team is waiting on the customer. The maths is pure Rust with exhaustive unit tests. |
| **Queues that are cheap to filter** | "Breached" and "at risk" must be plain SQL `WHERE` clauses, so the deadline and the at-risk instant are cached on each ticket and recomputed whenever an input changes. |
| **Small-team simplicity** | One workspace, one calendar, two roles (agent, admin), three containers. No queues, caches or background workers beyond one in-process loop. |
| **Honest history** | Every change to a ticket writes a timeline event in the same transaction; SLA outcomes (met/missed, minutes used) are recorded when a target completes and never rewritten. |
| **Safe defaults** | Hashed opaque sessions in an HttpOnly cookie, a CSRF header on every write, Argon2id passwords, parameterised SQL only, CHECK constraints for every invariant the database can hold. |

## C4 level 1: system context

```mermaid
flowchart TB
    customer["<b>Customer</b><br/><i>[Person]</i><br/>Asks for help through the<br/>public request form"]
    agent["<b>Agent</b><br/><i>[Person]</i><br/>Answers and resolves tickets"]
    admin["<b>Admin</b><br/><i>[Person]</i><br/>Sets business hours, holidays,<br/>SLA targets and the team"]
    deskclock["<b>Deskclock</b><br/><i>[Software system]</i><br/>Help desk that tracks first-response and<br/>resolution SLA clocks in business hours"]
    mail["<b>Team mailbox / phone</b><br/><i>[External, not integrated]</i><br/>Agents log those requests by hand"]

    customer -- "Submits requests<br/>[HTTPS]" --> deskclock
    agent -- "Works queues and tickets<br/>[HTTPS]" --> deskclock
    admin -- "Configures the workspace<br/>[HTTPS]" --> deskclock
    mail -. "copied in by agents" .-> agent

    classDef person fill:#3433b8,stroke:#2a2994,color:#fff
    classDef system fill:#4b4ad6,stroke:#2a2994,color:#fff
    classDef external fill:#e7e5e4,stroke:#a8a29e,color:#1c1917
    class customer,agent,admin person
    class deskclock system
    class mail external
```

Customers reach Deskclock through the public request form; the team works everything else.
Email and phone are **not** integrated: agents log those requests as tickets (channel `email`
or `phone`) and record customer replies with "Log customer message". See
[known limitations](#known-limitations).

## C4 level 2: containers

```mermaid
flowchart TB
    user["<b>Agent, admin or customer</b><br/><i>[Person]</i>"]

    subgraph boundary["Deskclock"]
        direction TB
        web["<b>Web app</b><br/><i>[Container: React 19, TypeScript, Vite, TanStack Query]</i><br/>Queues, conversations, SLA clocks, reports, settings,<br/>public request form. Served as static files by nginx."]
        api["<b>API</b><br/><i>[Container: Rust, axum 0.8, sqlx 0.9]</i><br/>JSON REST under /api/v1, sessions, state machine,<br/>SLA engine, OpenAPI document, auto-close job"]
        db[("<b>Database</b><br/><i>[Container: PostgreSQL 16]</i><br/>Users, sessions, customers, tickets, messages,<br/>events, pauses, calendar, policies")]
    end

    user -- "Uses<br/>[HTTPS]" --> web
    web -- "fetch /api/v1/*, cookie + X-Deskclock-CSRF<br/>[JSON over HTTPS, same origin]" --> api
    api -- "Reads and writes<br/>[SQL, sqlx pool]" --> db

    classDef person fill:#3433b8,stroke:#2a2994,color:#fff
    classDef container fill:#4b4ad6,stroke:#2a2994,color:#fff
    classDef store fill:#2a2994,stroke:#16191d,color:#fff
    class user person
    class web,api container
    class db store
    style boundary fill:#f6f5f1,stroke:#646a73,stroke-dasharray: 5 5
```

| Container | Technology | Responsibility |
| --- | --- | --- |
| Web app | React 19, TypeScript 6, Vite 8, React Router 8, TanStack Query 5, Tailwind CSS 4 | All screens; talks to the API with `fetch` on the same origin. |
| API | Rust 2024 edition, axum 0.8, sqlx 0.9 (PostgreSQL, runtime queries), utoipa 6, argon2, chrono-tz | REST endpoints, sessions, authorisation, the state machine, the SLA engine, migrations, seed data, OpenAPI export and the auto-close job. |
| Database | PostgreSQL 16 | Source of truth, with CHECK constraints, partial indexes and a partial unique index for "one open pause per ticket". |

The web app and API share an origin (nginx in Docker, Vite's proxy in development), so the
session cookie is first-party and no CORS is configured — see
[ADR 0003](adr/0003-opaque-session-cookie-with-csrf-header.md).

## C4 level 3: API components

```mermaid
flowchart TB
    web["<b>Web app</b>"]
    db[("PostgreSQL")]

    subgraph apibox["API (Rust crate deskclock-api)"]
        direction TB
        router["<b>http</b><br/>Router, CSRF guard, request ids,<br/>thin handlers + OpenAPI annotations"]
        authc["<b>auth</b><br/>Argon2id hashing, session tokens,<br/>CurrentUser extractor"]
        services["<b>services</b><br/>tickets · customers · users · settings<br/>· canned · reports<br/>(transactions + SQL)"]
        domain["<b>domain</b> (pure, unit-tested)<br/>calendar · sla · status · validation"]
        jobs["<b>jobs</b><br/>auto-close loop"]
        openapi["<b>openapi</b><br/>utoipa document"]
    end

    web --> router
    router --> authc
    router --> services
    router -. "serves" .-> openapi
    authc --> db
    services --> domain
    services --> db
    jobs --> services

    classDef comp fill:#4b4ad6,stroke:#2a2994,color:#fff
    classDef pure fill:#dedeff,stroke:#3433b8,color:#16191d
    class router,authc,services,jobs,openapi comp
    class domain pure
    style apibox fill:#f6f5f1,stroke:#646a73,stroke-dasharray: 5 5
```

| Module | Path | Notes |
| --- | --- | --- |
| `http` | [`api/src/http`](../api/src/http) | Router, the CSRF middleware, request-id layers and one thin handler per endpoint. Handlers parse input, call one service function, and shape the response. Each carries a `#[utoipa::path]` annotation. |
| `auth` | [`api/src/auth.rs`](../api/src/auth.rs) | Argon2id hashing (with a dummy verification for unknown emails), token generation and hashing, cookie helpers and the `CurrentUser` extractor. |
| `services` | [`api/src/services`](../api/src/services) | Use cases. Each write runs in one transaction: lock the ticket, apply domain rules, write rows and events, refresh the SLA cache. |
| `domain` | [`api/src/domain`](../api/src/domain) | Pure rules with no I/O: `calendar` (business windows in UTC), `sla` (deadlines, elapsed time, clock state), `status` (the state machine) and `validation`. |
| `jobs` | [`api/src/jobs.rs`](../api/src/jobs.rs) | A `tokio` interval that closes tickets resolved longer than the auto-close period. |
| `openapi` | [`api/src/openapi.rs`](../api/src/openapi.rs) | The OpenAPI document; `deskclock-api openapi` prints it and a test fails if `docs/openapi.yaml` is stale. |
| `seed` | [`api/src/seed.rs`](../api/src/seed.rs) | Demo workspace built through the service layer with explicit timestamps. |

## Frontend structure

```text
web/src
├── api/          client.ts (fetch + CSRF header + ApiError), types.ts, hooks.ts (TanStack Query)
├── components/   Layout (sidebar / bottom tab bar), RequireAuth, TicketList, badges, ui primitives, icons
├── lib/          format.ts, sla.ts (clock wording), views.ts (queue tabs), errors.ts, queryClient.ts
├── pages/        Login, PublicRequest, Dashboard, Tickets, TicketDetail, NewTicket,
│                 Customers, CustomerDetail, Reports, Settings, NotFound
└── test/         setup, fetch router mock, fixtures
```

- **Server state lives in TanStack Query**; there is no client-side store. Mutations write the
  returned `TicketDetail` straight into the cache and invalidate queues and the dashboard.
- **URL is the state for queues**: `/tickets?view=breached&q=…&sort=…&page=…`, so every view is
  linkable and the back button works.
- **Queues and the ticket page refetch every minute**, so states move from on track to at risk to
  breached without a reload.
- **Forms that edit server data** are re-mounted with a `key` when the data changes rather than
  copying props into state in an effect.

## The SLA engine

Each ticket has two clocks, **first response** and **resolution**, with targets from the SLA
policy for its priority. A policy is either business-hours-only (the default) or 24/7.

1. `calendar::BusinessCalendar` turns the weekly schedule, time zone and holidays into a stream
   of open **windows in UTC**. Ambiguous local times (clocks going back) take the earlier
   instant; non-existent ones (clocks going forward) move to the next valid minute.
2. `sla::deadline(calendar, start, target, pauses)` walks those windows, subtracts the ticket's
   pause intervals and returns the instant the target is used up — or `None` if an open pause
   stops the clock first.
3. `sla::schedule` computes both the deadline and the **at-risk instant** (the moment only the
   workspace's at-risk share of the target is left).
4. The service caches both instants on the ticket. `sla::state(cached, now)` then derives
   `on_track`, `at_risk`, `breached`, `paused`, `met` or `missed` without any calendar maths.
5. When a target completes (first public reply; resolution), `sla::complete` records whether it
   breached and how many running minutes it used.

Recomputation happens on every ticket write and, for all unclosed tickets, whenever business
hours, holidays, policies, the time zone or the at-risk threshold change. See
[ADR 0002](adr/0002-cache-sla-deadlines-on-tickets.md).

Two rules are worth knowing:

- **Resolving counts as responding.** If a ticket is resolved without a public reply, the first
  response completes at the same moment.
- **The resolution clock runs only in `new` and `open`.** `pending` and `resolved` each record a
  pause; reopening ends it. Time spent resolved therefore never counts if the customer comes back.

## Ticket state machine

```mermaid
stateDiagram-v2
    direction LR
    [*] --> New : request form, phone or email
    New --> Open : first public reply
    New --> Pending : reply and set pending
    New --> Resolved : resolve
    Open --> Pending : waiting on customer
    Pending --> Open : customer replies
    Open --> Resolved : resolve
    Pending --> Resolved : resolve
    Resolved --> Open : customer replies or reopen
    Resolved --> Closed : close, or auto-close after N days
    Closed --> [*]

    note left of Pending
        The resolution clock runs only in New and Open.
        Pending and Resolved record a pause, so
        time spent waiting on the customer never counts.
    end note
```

The transition table lives in [`domain/status.rs`](../api/src/domain/status.rs) and is tested
exhaustively (every pair of states). Messages apply automatic rules:

| Message | Effect |
| --- | --- |
| Public reply | Completes the first response; assigns an unassigned ticket to the author; opens a `new` ticket unless the agent chose another status. |
| Internal note | Changes nothing unless the agent chose a status. |
| Customer message | Reopens `pending` and `resolved` tickets. |
| Anything on `closed` | Rejected with `409 invalid_transition`. |

## Key flows

### Sign in

```mermaid
sequenceDiagram
    autonumber
    actor A as Agent
    participant W as Web app
    participant API as API (axum)
    participant DB as PostgreSQL

    W->>API: GET /auth/session
    API-->>W: 200 {"user": null}
    A->>W: email + password
    W->>API: POST /auth/login (X-Deskclock-CSRF: 1)
    API->>DB: SELECT user by lower-case email
    alt unknown email
        API->>API: verify against a dummy hash (same cost)
        API-->>W: 422 "email or password is incorrect"
    else wrong password or deactivated
        API-->>W: 422 "email or password is incorrect"
    else valid
        API->>API: 32 random bytes → token, SHA-256 → hash
        API->>DB: INSERT session (token_hash, expires_at = now() + TTL)
        API-->>W: 200 user + Set-Cookie deskclock_session (HttpOnly, SameSite=Lax)
    end
    W->>API: GET /dashboard (cookie)
    API->>DB: sessions ⋈ users WHERE token_hash = sha256(cookie) AND not expired AND active
    API-->>W: 200 dashboard
```

### Reply and wait on the customer (core flow)

```mermaid
sequenceDiagram
    autonumber
    actor A as Agent
    participant W as Web app
    participant H as Handler
    participant S as tickets service
    participant D as domain (status + sla)
    participant DB as PostgreSQL

    A->>W: Reply "Could you send a photo?" and set Pending
    W->>H: POST /tickets/1028/messages {kind: reply, status: pending}
    H->>S: add_message(actor, 1028, input, now)
    S->>DB: load calendar, holidays, policies (SlaContext)
    S->>DB: BEGIN, SELECT ticket FOR UPDATE
    S->>D: status_after_message(new, Reply, Some(pending))
    D-->>S: Ok(Some(pending))
    S->>DB: INSERT ticket_messages (public, agent)
    S->>D: complete(calendar, created_at, now, 120 min)
    D-->>S: breached = false, minutes = 35
    S->>DB: UPDATE first_responded_at, first_response_breached, minutes
    S->>DB: assign to replying agent + event "assigned"
    S->>DB: INSERT ticket_pauses (pending, started_at = now)
    S->>DB: UPDATE status = pending + event "status_changed"
    S->>D: schedule(calendar, created_at, 960 min, 25%, pauses)
    D-->>S: (None, None): clock stopped by the open pause
    S->>DB: UPDATE resolution_due_at = NULL, resolution_at_risk_at = NULL
    S->>DB: COMMIT
    H->>S: get(1028)
    S-->>H: detail (clocks: first response met, resolution paused)
    H-->>W: 201 TicketDetail
    W-->>A: Clock card shows "Paused"
```

## Data flow

Level 0 shows Deskclock as one process between its three kinds of user:

```mermaid
flowchart LR
    customer(["Customer"])
    agent(["Agent"])
    admin(["Admin"])
    system(("0<br/>Deskclock<br/>help desk"))

    customer -- "request: name, email, subject, message" --> system
    system -- "ticket number" --> customer
    agent -- "replies, notes, status changes, assignments" --> system
    system -- "queues, SLA clocks, conversations, reports" --> agent
    admin -- "business hours, holidays, SLA policies, team" --> system
    system -- "compliance reports, team list" --> admin
```

Level 1 opens it up into its main processes and data stores:

```mermaid
flowchart LR
    customer(["Customer"])
    agent(["Agent / Admin"])

    p1(("1<br/>Authenticate"))
    p2(("2<br/>Take in<br/>requests"))
    p3(("3<br/>Work tickets<br/>state machine"))
    p5(("5<br/>Configure<br/>calendar and<br/>policies"))
    p6(("6<br/>Report"))
    p4(("4<br/>Compute<br/>SLA clocks"))
    p7(("7<br/>Auto-close<br/>job"))

    d1[("D1 users, sessions")]
    d2[("D2 customers")]
    d3[("D3 tickets, messages,<br/>events, pauses")]
    d4[("D4 settings, hours,<br/>holidays, policies")]

    customer <-- "request form / ticket number" --> p2
    agent <-- "credentials / session cookie" --> p1
    agent -- "reply, note, status, assign" --> p3
    agent -- "hours, holidays, targets" --> p5
    agent <-- "period / dashboard, compliance" --> p6

    p1 <--> d1
    p2 -- "find or create" --> d2
    p2 -- "new ticket" --> p4
    p3 -- "ticket changed" --> p4
    p5 -- "recompute unclosed" --> p4
    p5 --> d4
    d4 -- "calendar, targets" --> p4
    p4 -- "ticket with due and at-risk instants" --> d3
    d3 -- "tickets and outcomes" --> p6
    p7 -- "resolved past N days: close" --> p3
```

## Cross-cutting concerns

| Concern | Approach |
| --- | --- |
| **Authentication** | Opaque 256-bit tokens, SHA-256 stored, HttpOnly `SameSite=Lax` cookie (`Secure` with `COOKIE_SECURE=true`), 14-day default lifetime. Deactivating a user, an admin password reset, or changing your own password ends sessions. |
| **CSRF** | Every non-GET request must carry `X-Deskclock-CSRF`. Browsers can't add that header cross-site without a CORS preflight, which the API never grants. |
| **Authorisation** | Checked in handlers (`require_admin`) and services (assignment rules, canned-response ownership, last-admin guard). Agents can take unassigned tickets and hand over their own; admins can reassign anything. |
| **Validation** | `FieldErrors` collects every problem and returns `422` with a `fields` map; the database repeats the important rules as CHECK constraints. |
| **Errors** | One envelope everywhere: `{"error": {"code", "message", "fields?"}}`. Server errors are logged with the request id and return a generic message. |
| **Concurrency** | Writes lock the ticket row (`FOR UPDATE`); admin role changes take an advisory lock so two demotions can't both pass the last-admin check. |
| **Time** | All timestamps are `timestamptz` in UTC; the API takes "now" from an injectable clock so integration tests can assert exact deadlines. |
| **Observability** | `tracing` with `RUST_LOG`, a `tower-http` trace layer and `x-request-id` propagation; `GET /api/v1/health` checks the database. |
| **API contract** | Generated OpenAPI 3.1 at `/api/v1/openapi.json`, committed as [`openapi.yaml`](openapi.yaml) and checked in CI. |

## Deployment

```mermaid
flowchart LR
    browser["Browser<br/>(desktop or phone)"]

    subgraph host["Docker host · docker compose"]
        direction LR
        subgraph webc["web container · nginx:1.29-alpine"]
            nginx["nginx :80<br/>static React build<br/>CSP + security headers<br/>/api/ → proxy"]
        end
        subgraph apic["api container · debian:trixie-slim"]
            bin["deskclock-api serve :8080<br/>runs migrations on start<br/>auto-close every 10 min"]
        end
        subgraph dbc["db container · postgres:16-alpine"]
            pg[("PostgreSQL :5432<br/>volume db-data")]
        end
    end

    browser -- "HTTP(S) :8080 → :80" --> nginx
    nginx -- "http://api:8080" --> bin
    bin -- "postgres://db:5432" --> pg

    classDef box fill:#4b4ad6,stroke:#2a2994,color:#fff
    class nginx,bin box
    class pg box
    style host fill:#f6f5f1,stroke:#646a73
    style webc fill:#efefff,stroke:#3433b8
    style apic fill:#efefff,stroke:#3433b8
    style dbc fill:#efefff,stroke:#3433b8
```

`docker compose up --build` builds the API (multi-stage Rust build onto Debian slim, non-root
user) and the web app (Node build onto nginx with a strict Content-Security-Policy). The API
runs pending migrations when it starts. For a public deployment put a TLS-terminating proxy in
front, set `COOKIE_SECURE=true` and change the database password — see
[HOW-TO](HOW-TO.md#deploy-behind-https).

## Known limitations

- **No email or chat integration.** Tickets from email and phone are logged by hand, and replies
  aren't sent to the customer — Deskclock tracks the work and the clocks, your mailbox delivers
  the words. This is the most obvious next step (see the roadmap in the README).
- **One workspace, one calendar.** Teams in several time zones or with per-customer contracts
  would need calendars per policy or per customer.
- **No rate limiting** on sign-in or the public form; put the app behind a proxy that limits
  requests if it's exposed to the internet.
- **Business-time "minutes left" is computed on the ticket page only.** Lists show wall-clock
  distance to the deadline ("due in 9h"), which can overstate the urgency overnight.
- **Reports are computed on request** with SQL aggregates, which is fine for thousands of
  tickets but not millions.
- **The auto-close job runs in every API process.** With several replicas it is still correct
  (closing is idempotent under the row lock) but does redundant work.
