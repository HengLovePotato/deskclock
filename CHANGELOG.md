# Changelog

All notable changes to this project are documented here.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-24

### Added

- Tickets with a new → open ⇄ pending → resolved → closed lifecycle enforced by a state machine,
  public replies, internal notes, logged customer messages and a timeline of every change.
- First-response and resolution SLA clocks per priority, counted in business hours (IANA time
  zone, weekly hours, holidays, daylight-saving aware) or 24/7, with at-risk and breached states.
- Automatic pauses while waiting on the customer and while resolved; customer replies reopen.
- Queues for mine, unassigned, at risk, breached, pending, resolved and closed, with search,
  priority filter, soonest-deadline sorting and pagination.
- Public request form; customers with notes and ticket history; canned responses.
- Dashboard and SLA reports by priority and agent, with medians and daily volume.
- Admin settings for the workspace, business hours, holidays, SLA policies and the team, with
  immediate re-timing of every unclosed ticket.
- Auto-close of tickets resolved longer than a configurable number of days.
- Argon2id passwords, hashed revocable sessions, CSRF header guard, last-admin protection.
- `deskclock-api` commands: `serve`, `migrate`, `seed`, `openapi`, `create-admin`.
- OpenAPI 3.1 document generated from the code, served at `/api/v1/openapi.json`.
- Unit, PostgreSQL integration, web component and Playwright end-to-end tests; GitHub Actions CI;
  Docker images and a compose stack; documentation with C4, ERD, DFD, sequence, state and
  deployment diagrams.

[Unreleased]: https://github.com/HengLovePotato/deskclock/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/HengLovePotato/deskclock/releases/tag/v0.1.0
