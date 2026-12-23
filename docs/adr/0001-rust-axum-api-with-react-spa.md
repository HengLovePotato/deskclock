---
status: accepted
date: 2026-12-24
---

# Rust (axum + sqlx) API with a React single-page app

## Context and problem statement

Deskclock needs a backend that is trustworthy about time: SLA clocks have to handle time zones,
daylight-saving changes, holidays and pause intervals exactly, and the queues must stay fast. The
team building it also wanted a stack not used in its other recent projects (FastAPI, Django,
NestJS, Next.js, SvelteKit and React Router were already taken), with a React or HTMX frontend
and PostgreSQL.

## Decision drivers

- Correctness of date/time and state-machine logic, ideally enforced by the type system.
- A small, fast, single-binary service that is easy to containerise.
- First-class PostgreSQL support with real integration tests.
- A frontend with several interactive screens (queues, conversation, settings forms).
- The build had to be verifiable in an environment where the Go module proxy and checksum
  database were not reachable, while crates.io was.

## Considered options

1. **Rust: axum + sqlx + utoipa**, React SPA
2. Go: chi + sqlc + goose, React SPA
3. Java Spring Boot + JPA + Flyway, React SPA
4. Laravel (PHP) with HTMX

## Decision outcome

Chosen option: **Rust with axum and sqlx, plus a React 19 single-page app**, because enums with
exhaustive `match` make the ticket state machine and clock states impossible to forget a case in,
`chrono-tz` gives correct IANA time-zone handling, `#[sqlx::test]` gives every integration test
its own database, and the result ships as one small binary. Go (option 2) was the closest
alternative; it couldn't be built and verified here because module checksums couldn't be fetched,
and we didn't want to turn checksum verification off.

### Consequences

- Good: the domain layer is pure Rust with 49 unit tests and no mocks.
- Good: one binary does `serve`, `migrate`, `seed`, `openapi` and `create-admin`.
- Good: utoipa generates the OpenAPI document from the handlers, so the contract can't drift.
- Bad: longer compile times than Go; CI caches the target directory.
- Bad: contributors need some Rust; the web app is the more approachable half.
- Neutral: a SPA means a separate build and an nginx container, but keeps the API pure JSON.
