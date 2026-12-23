---
status: accepted
date: 2026-12-24
---

# sqlx runtime queries, hand-written SQL migrations, text enums with CHECK

## Context and problem statement

How should the API talk to PostgreSQL, define its schema and represent enumerations such as
ticket status and priority?

## Considered options

- Data access: **sqlx with runtime-checked queries** (`query_as` + `FromRow`); sqlx compile-time
  macros (`query!`) with an offline `.sqlx` cache; an ORM (SeaORM, Diesel).
- Migrations: **plain SQL files run by `sqlx::migrate!`**; ORM-generated migrations.
- Enums: **`text` columns with CHECK constraints**; native PostgreSQL `ENUM` types.

## Decision outcome

- **Runtime queries.** The build doesn't need a database or a generated cache, so `cargo build`,
  Docker builds and Dependabot PRs just work. Query mistakes are caught by the integration
  tests, which exercise every query against a real database. In sqlx 0.9 dynamic SQL must be
  audited, so shared `SELECT` lists are `macro_rules!` literals joined with `concat!`, and the
  only dynamic query (ticket filters) uses `QueryBuilder` with bound parameters.
- **Hand-written SQL migrations** (reversible `.up.sql`/`.down.sql` pairs) embedded in the
  binary. Every invariant gets a named CHECK constraint; partial indexes serve the queues; a
  partial unique index guarantees at most one open pause per ticket.
- **Text enums with CHECK.** Rust enums map to them with `#[sqlx(type_name = "text")]`. Adding a
  value is a one-line constraint change, with no `ALTER TYPE … ADD VALUE` transaction caveats.

### Consequences

- Good: fast, dependency-free builds; schema reads like documentation.
- Good: the database enforces the same rules as the domain code.
- Bad: a typo in SQL is found by tests rather than the compiler. The integration suite runs in
  CI on every push.
- Bad: no automatic schema-drift detection between Rust structs and tables beyond those tests.
