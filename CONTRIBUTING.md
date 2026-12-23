# Contributing to Deskclock

Thanks for taking the time to help. This guide covers how to set up, what a good change looks
like and how to get it merged.

## Ground rules

- Be kind and constructive — see the [Code of Conduct](CODE_OF_CONDUCT.md).
- For anything bigger than a small fix, open an issue first so we can agree on the approach.
- Report security problems privately — see [SECURITY.md](SECURITY.md).

## Set up

Follow [Run locally for development](docs/HOW-TO.md#run-locally-for-development). You need Rust
stable (1.88+), Node.js 22 and PostgreSQL 16 with a role that can create databases (the
integration tests create one database per test).

## Where things go

| Change | Put it in |
| --- | --- |
| A business rule (calendar, SLA, state machine, validation) | `api/src/domain` — pure functions with unit tests next to them |
| A use case that reads or writes data | `api/src/services` — one transaction per write |
| An endpoint | `api/src/http` (thin handler + `#[utoipa::path]`) and `api/src/openapi.rs` |
| A schema change | a **new** migration pair in `api/migrations` |
| A screen or component | `web/src/pages`, `web/src/components`; shared logic in `web/src/lib` |

## Before you open a pull request

```bash
# API
cd api
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- openapi > ../docs/openapi.yaml   # if the API changed

# Web
cd ../web
npm run lint && npm run format:check && npm run typecheck && npm test && npm run build
```

Run the end-to-end suite (`e2e/`) if you touched a user flow. Update the docs and diagrams when
behaviour or architecture changes, and add an entry under **Unreleased** in
[CHANGELOG.md](CHANGELOG.md).

## Commit messages

We use [Conventional Commits](https://www.conventionalcommits.org/):

```text
feat(tickets): pause the first-response clock on weekends for low priority
fix(web): keep the search box value after switching queues
docs(adr): record the choice of per-policy calendars
```

Common types: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`.
Use `!` or a `BREAKING CHANGE:` footer for incompatible API changes.

## Pull requests

- Keep them focused; one logical change per PR.
- Describe what and why, and how you tested it (the PR template has a checklist).
- CI must pass: formatting, lints, unit, integration and end-to-end tests, and both Docker builds.
- A maintainer will review; please respond to comments or say if you'd like someone to take over.

## Style

- Rust: `rustfmt` settings in `api/rustfmt.toml`; Clippy clean with `-D warnings`; errors go
  through `AppError`; never build SQL by string concatenation — use bound parameters.
- TypeScript: strict mode, ESLint and Prettier; server state in TanStack Query, URL state in the
  query string; accessible labels on every control.
- Write user-facing text in plain, specific language ("Reply overdue 2h", not "SLA violation").
