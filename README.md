<div align="center">

<img src="web/public/favicon.svg" alt="" width="72" height="72" />

# Deskclock

**A small-team help desk where every ticket carries an SLA clock: first-response and resolution
targets per priority, counted in your business hours, paused while you wait on the customer.**

[![CI](https://github.com/HengLovePotato/deskclock/actions/workflows/ci.yml/badge.svg)](https://github.com/HengLovePotato/deskclock/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-2024_edition-b7410e?logo=rust&logoColor=white)
![axum](https://img.shields.io/badge/axum-0.8-6e4a7e)
![React](https://img.shields.io/badge/React-19-61dafb?logo=react&logoColor=black)
![TypeScript](https://img.shields.io/badge/TypeScript-6-3178c6?logo=typescript&logoColor=white)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-16-4169e1?logo=postgresql&logoColor=white)

</div>

![Deskclock's dashboard: breached and at-risk counts, 30-day first-reply and resolution compliance, queue counts, and lists of breached, at-risk and assigned tickets with SLA badges](docs/screenshots/dashboard.png)

## Why

Small support teams — a shop, a clinic's front desk, an agency, an internal IT desk — promise
customers things like "we reply within two hours" and "we fix urgent issues the same day". A
shared inbox can't tell you which promise is about to break. Full help-desk suites can, but
they're priced and configured for large teams.

Deskclock does one thing well: it keeps an honest clock on every ticket. Targets are set per
priority and measured in **your** business hours — in your time zone, minus weekends and
holidays — and the clock **stops while you're waiting on the customer**, so the queue shows
what's genuinely urgent right now.

## Features

- **Two SLA clocks per ticket** — first response and resolution — with targets per priority.
  Urgent can run 24/7 while the rest follow business hours.
- **Business calendar**: weekly opening hours in an IANA time zone, holidays, correct across
  daylight-saving changes. Change it and every open ticket is re-timed immediately.
- **Pauses that are automatic**: setting a ticket to *pending* (waiting on the customer) or
  *resolved* stops the resolution clock; a customer reply reopens it and the clock resumes.
- **At-risk warnings** when only a configurable share of the target is left (25% by default),
  and **breached** queues for anything past its deadline.
- **A real ticket lifecycle**: new → open ⇄ pending → resolved → closed, enforced by an explicit
  state machine; resolved tickets close automatically after a configurable number of days.
- **Conversation view** with public replies, internal notes, logged customer messages, canned
  responses and a timeline of every status, priority and assignment change.
- **Queues**: mine, unassigned, at risk, breached, pending, resolved, closed — with search by
  subject, customer or `#number`, priority filter and "soonest deadline" sorting.
- **Public request form** for customers, with no account needed.
- **Reports**: first-reply and resolution compliance by priority and by agent, median business
  time to reply and resolve, and daily ticket volume.
- **Team and roles**: agents work tickets; admins manage hours, holidays, policies and the team.
  Agents can take unassigned tickets and hand over their own; only admins reassign others'.
- **Secure by default**: Argon2id passwords, hashed revocable sessions in an HttpOnly cookie, a
  CSRF header on every write, CHECK constraints for every invariant.
- **Responsive**: sidebar on desktop, bottom tab bar and stacked cards on phones.

## Screenshots

| Ticket with SLA clocks | Queue |
| --- | --- |
| ![A ticket conversation with the customer's messages, the agent's reply, timeline entries and an SLA panel showing first response met and resolution on track](docs/screenshots/ticket.png) | ![The tickets queue with tabs for mine, unassigned, at risk and breached, and a table of tickets with status, priority and SLA badges](docs/screenshots/tickets.png) |
| **Reports** | **Settings: business hours** |
| ![Reports page with compliance stat tiles, a created-versus-resolved bar chart per day, and tables by priority and by agent](docs/screenshots/reports.png) | ![Settings page showing the workspace name and time zone and weekly business hours](docs/screenshots/settings.png) |
| **Public request form** | **Sign in** |
| ![The public request form with name, email, subject and message fields](docs/screenshots/request-form.png) | ![The sign-in page with the tagline "Every ticket has a clock"](docs/screenshots/login.png) |

<p align="center">
  <img src="docs/screenshots/mobile-tickets.png" alt="The ticket queue on a phone: stacked ticket cards with SLA badges and a bottom tab bar" width="280" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/mobile-dashboard.png" alt="The dashboard on a phone" width="280" />
</p>

## Tech stack

| Layer | Technology |
| --- | --- |
| API | Rust (2024 edition), [axum](https://github.com/tokio-rs/axum) 0.8, [tokio](https://tokio.rs/), [tower-http](https://github.com/tower-rs/tower-http) |
| Database access | [sqlx](https://github.com/launchbadge/sqlx) 0.9 (runtime queries, embedded SQL migrations, `#[sqlx::test]`) |
| Database | PostgreSQL 16 |
| Time | [chrono](https://github.com/chronotope/chrono) + [chrono-tz](https://github.com/chronotope/chrono-tz) |
| Auth | [argon2](https://github.com/RustCrypto/password-hashes) (Argon2id), SHA-256-hashed opaque session tokens |
| API docs | [utoipa](https://github.com/juhaku/utoipa) 6 → OpenAPI 3.1 |
| Web | React 19, TypeScript 6, Vite 8, React Router 8, TanStack Query 5, Tailwind CSS 4 |
| Tests | `cargo test` (unit + PostgreSQL integration), Vitest 5 + Testing Library, Playwright |
| Quality | rustfmt, Clippy (`-D warnings`), ESLint 10, Prettier |
| Delivery | Docker (multi-stage), docker compose, nginx, GitHub Actions, Dependabot |

## Architecture

```mermaid
flowchart LR
    user["Agent, admin<br/>or customer"] -- HTTPS --> web["Web app<br/>React SPA on nginx"]
    web -- "/api/v1 JSON<br/>cookie + CSRF header" --> api["API<br/>Rust · axum · sqlx"]
    api -- SQL --> db[("PostgreSQL 16")]
    subgraph api_inside["inside the API"]
        direction TB
        http["http handlers"] --> services["services<br/>(transactions)"] --> domain["domain<br/>calendar · sla · status<br/>(pure, unit-tested)"]
    end
    api -.- api_inside
```

The API keeps HTTP handlers thin, puts use cases in a **service layer** (one transaction per
write: lock the ticket, apply rules, write the timeline, refresh the SLA cache) and keeps the
business rules — the business calendar, SLA clock maths and the ticket state machine — in a
**pure domain layer** with no I/O. Each ticket caches its deadlines and at-risk instants, so
"breached" and "at risk" are plain indexed SQL filters.

More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (C4 context, container and component
diagrams, sequence and state diagrams, data flow) and the [decision records](docs/adr/README.md).

## Quick start

### With Docker

```bash
git clone https://github.com/HengLovePotato/deskclock.git
cd deskclock
docker compose up --build -d
docker compose run --rm api seed     # demo data — wipes the database
```

Open <http://localhost:8080>.

### Locally

Requirements: Rust stable (1.88+), Node.js 22, PostgreSQL 16.

```bash
# database
createuser --createdb --pwprompt deskclock      # password: deskclock
createdb -O deskclock deskclock

# API on http://localhost:8080
cd api
cp .env.example .env && set -a && . ./.env && set +a
cargo run -- seed
cargo run

# web app on http://localhost:5173 (in another terminal)
cd web
npm install
npm run dev
```

## Demo accounts

All use the password **`deskclock-demo`**. The seed builds a coffee-subscription shop's support
desk in Kuala Lumpur with three weeks of history and a live queue relative to the moment you run
it, so there are always breached, at-risk and on-track tickets.

| Email | Role | Notes |
| --- | --- | --- |
| `maya@deskclock.test` | Admin | Support lead; can change hours, holidays, policies and the team. |
| `aisyah@deskclock.test` | Agent | |
| `ben@deskclock.test` | Agent | |
| `tom@deskclock.test` | Agent (deactivated) | Can't sign in; shows how history survives. |

## Configuration

API (environment variables; see [`api/.env.example`](api/.env.example)):

| Variable | Default | Description |
| --- | --- | --- |
| `DATABASE_URL` | — (required) | PostgreSQL connection string. Tests need a role with `CREATEDB`. |
| `BIND_ADDR` | `0.0.0.0:8080` | Address the API listens on. |
| `COOKIE_SECURE` | `false` | Add `Secure` to the session cookie. Set `true` behind HTTPS. |
| `SESSION_TTL_HOURS` | `336` | How long a sign-in lasts (14 days). |
| `PUBLIC_INTAKE_ENABLED` | `true` | Whether the public request form accepts tickets. |
| `AUTO_CLOSE_INTERVAL_SECS` | `600` | How often to close stale resolved tickets (`0` disables the job). |
| `RUST_LOG` | `info,tower_http=info,sqlx=warn` | Log filter. |
| `DESKCLOCK_ADMIN_PASSWORD` | — | Only for `create-admin`: the new admin's password. |

Web (build time; see [`web/.env.example`](web/.env.example)):

| Variable | Default | Description |
| --- | --- | --- |
| `VITE_API_PROXY` | `http://localhost:8080` | Where `npm run dev` / `npm run preview` proxy `/api`. |
| `VITE_DEMO_HINT` | unset | `true` shows the demo accounts on the sign-in page. |

Docker compose (see [`.env.example`](.env.example)): `POSTGRES_USER`, `POSTGRES_PASSWORD`,
`POSTGRES_DB`, `WEB_PORT` (default `8080`), `DEMO_HINT` (default `true`).

Workspace settings — name, time zone, at-risk threshold, auto-close days, business hours,
holidays and SLA targets — are edited in the app under **Settings** (admins).

## Scripts

| Where | Command | What it does |
| --- | --- | --- |
| `api/` | `cargo run` / `cargo run -- serve` | Apply migrations, then serve the API. |
| `api/` | `cargo run -- migrate` | Apply pending migrations and exit. |
| `api/` | `cargo run -- seed` | Wipe the database and load the demo workspace. |
| `api/` | `cargo run -- openapi` | Print the OpenAPI document (YAML). |
| `api/` | `cargo run -- create-admin <email> <name>` | Add an admin (password from `DESKCLOCK_ADMIN_PASSWORD`). |
| `api/` | `cargo test` | Unit tests and PostgreSQL integration tests. |
| `api/` | `cargo fmt --check` · `cargo clippy --all-targets -- -D warnings` | Format check and lint. |
| `web/` | `npm run dev` · `npm run build` · `npm run preview` | Dev server, production build, serve the build. |
| `web/` | `npm test` · `npm run lint` · `npm run typecheck` · `npm run format:check` | Tests and checks. |
| `e2e/` | `npx playwright test` | Browser journeys against a running, seeded stack. |

## Project structure

```text
deskclock/
├── api/                      Rust API (crate deskclock-api)
│   ├── migrations/           SQL migrations (.up.sql / .down.sql)
│   ├── src/
│   │   ├── domain/           pure rules: calendar, sla, status, validation
│   │   ├── services/         use cases: tickets, customers, users, settings, canned, reports
│   │   ├── http/             router, CSRF guard, handlers, extractors
│   │   ├── auth.rs           passwords, sessions, CurrentUser
│   │   ├── openapi.rs        OpenAPI document
│   │   ├── seed.rs           demo data
│   │   ├── jobs.rs           auto-close loop
│   │   └── main.rs           CLI: serve, migrate, seed, openapi, create-admin
│   ├── tests/                integration tests (one fresh database per test)
│   └── Dockerfile
├── web/                      React app
│   ├── src/{api,components,lib,pages,test}
│   ├── nginx.conf
│   └── Dockerfile
├── e2e/                      Playwright tests (desktop + mobile)
├── docs/                     architecture, database, API, ADRs, diagrams, screenshots
├── .github/                  CI workflow, Dependabot, issue and PR templates
└── docker-compose.yml
```

## Testing

| Suite | Where | What it covers |
| --- | --- | --- |
| API unit tests (59) | `api/src/**` | Business calendar (DST, holidays, overnight windows), deadlines with pauses, clock states, the full transition table, message rules, validation, password and token handling, assignment rules. |
| API integration tests (38) | `api/tests/` | Every endpoint group against a real PostgreSQL database per test with a fixed clock: exact business-hour deadlines, pauses, reopen, breach/at-risk queues, authorisation, CSRF, sessions, settings re-timing, the seed, and that `docs/openapi.yaml` is current. |
| Web tests (40) | `web/src/**/*.test.ts(x)` | API client, SLA wording, badges, sign-in, public form, queue tabs and search, the reply composer, business-hours form, the report chart, route guard. |
| End-to-end (3) | `e2e/` | Request → pick up → reply and pend → customer reply → resolve; admin breached queue, reassignment, reports, settings; mobile layout. Fails on any browser console error. |

See [Run the tests](docs/HOW-TO.md#run-the-tests).

## Deployment

The compose file is production-shaped: a non-root API container that migrates on start, nginx
serving the built app with a strict Content-Security-Policy and proxying `/api`, and a named
PostgreSQL volume. Put a TLS proxy in front, set `COOKIE_SECURE=true`, use a strong database
password and create your first admin with `create-admin` — step by step in
[Deploy behind HTTPS](docs/HOW-TO.md#deploy-behind-https).

The Docker images are built in CI; they weren't built in the environment this repository was
created in (no Docker daemon there), but everything else — the API, both test suites, the
production web build and the browser journeys — was run and checked.

## Roadmap

- Email in and out: turn messages to a support address into tickets and send replies.
- Calendars per SLA policy or per customer (e.g. a 24/7 contract for one client).
- Breach notifications (email or chat webhook) before a deadline passes.
- Tags, custom fields and saved views.
- Customer portal to follow a request's status.
- Rate limiting on sign-in and the public form.
- CSV export of reports.

## Contributing

Contributions are welcome — please read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[Code of Conduct](CODE_OF_CONDUCT.md). Security issues: see [SECURITY.md](SECURITY.md).
Changes are tracked in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE)
