# API reference

The REST API lives under `/api/v1` and speaks JSON. The machine-readable contract is
[`openapi.yaml`](openapi.yaml) (OpenAPI 3.1), generated from the handler annotations and also
served live at `GET /api/v1/openapi.json`. Paste either into any OpenAPI viewer to explore it.

## Conventions

| Topic | Rule |
| --- | --- |
| **Authentication** | `POST /auth/login` sets an HttpOnly cookie, `deskclock_session`. Send it back on every request. |
| **CSRF** | Every `POST`, `PUT`, `PATCH` and `DELETE` must include the header `X-Deskclock-CSRF: 1` (any value), or the API answers `403`. |
| **Timestamps** | RFC 3339 in UTC, e.g. `2026-12-24T09:30:00Z`. Dates (holidays, report days) are `YYYY-MM-DD`. |
| **Ids** | Tickets have numeric ids starting at 1001 (shown as `#1001`); everything else uses UUIDs. |
| **Enums** | Lower-case strings: status `new`, `open`, `pending`, `resolved`, `closed`; priority `low`, `normal`, `high`, `urgent`; channel `web`, `email`, `phone`; role `agent`, `admin`. |
| **Errors** | Always `{"error": {"code": "...", "message": "...", "fields": {...}}}`; `fields` only for `validation_failed`. |

| Status | `code` | When |
| --- | --- | --- |
| 400 | `bad_request` | Malformed JSON, unknown enum value, bad path or query parameter. |
| 401 | `unauthenticated` | No valid session. |
| 403 | `forbidden` | Missing CSRF header, or not allowed (agent doing an admin action, reassigning someone else's ticket, editing another agent's canned response). |
| 404 | `not_found` | Unknown resource or route; the public form when intake is disabled. |
| 409 | `invalid_transition` | A status change the state machine doesn't allow, or any change to a closed ticket. |
| 409 | `conflict` | Deleting a customer with tickets, a duplicate holiday, removing the last active admin. |
| 422 | `validation_failed` | Field errors, e.g. `{"email": "must be a valid email address"}`. |
| 500 | `internal` | Logged with the request id; the message is generic. |

## Endpoints

### Public (no session)

| Method | Path | Description |
| --- | --- | --- |
| GET | `/health` | `{"status": "ok", "database": "ok"}` or `503`. |
| GET | `/openapi.json` | The OpenAPI document. |
| GET | `/public/workspace` | Workspace name and whether the request form is open. |
| POST | `/public/requests` | Submit a request: `name`, `email`, `subject`, `message`. Returns `{"ticket_id": 1042}`. |

### Auth

| Method | Path | Description |
| --- | --- | --- |
| POST | `/auth/login` | `email`, `password` → the user, plus `Set-Cookie`. Wrong credentials → `422` with the same message whether or not the email exists. |
| POST | `/auth/logout` | Deletes the session, clears the cookie. `204`. |
| GET | `/auth/session` | `{"user": {...}}` or `{"user": null}` — always `200`. |
| GET | `/auth/me` | The signed-in user, or `401`. |
| POST | `/auth/password` | `current_password`, `new_password` (≥ 10 characters). Ends your other sessions. `204`. |

### Tickets

| Method | Path | Description |
| --- | --- | --- |
| GET | `/tickets` | Queue query. Parameters: `status` (comma list, `all`; default everything but closed), `priority`, `assignee` (`me`, `unassigned` or a user id), `customer_id`, `sla` (`breached`, `at_risk`), `q` (subject, customer name/email, or `#number`), `sort` (`due` default, `updated`, `created`), `page`, `per_page` (≤ 100). Returns `{items, total, page, per_page}`. |
| POST | `/tickets` | Create on a customer's behalf: `customer_id` **or** `customer_email` (+ optional `customer_name`), `subject`, `message`, optional `priority`, `channel`, `assignee_id` (agents may only assign themselves). `201` with the detail. |
| GET | `/tickets/{id}` | `TicketDetail`: the ticket, `messages`, `events`, `allowed_statuses`, the `policy`, and `minutes_left` (business minutes) for running clocks. |
| PATCH | `/tickets/{id}` | Any of `subject`, `priority`, `assignee_id` (`null` unassigns). Priority changes re-time both clocks. |
| POST | `/tickets/{id}/status` | `{"status": "resolved"}`. Allowed moves: new → open/pending/resolved; open → pending/resolved; pending → open/resolved; resolved → open/closed. |
| POST | `/tickets/{id}/messages` | `kind` (`reply`, `note`, `customer`), `body`, optional `status` to move at the same time (ignored for `customer`). `201` with the detail. |

Every ticket carries two clocks:

```json
"first_response": {
  "state": "met",
  "due_at": "2026-12-23T11:00:00Z",
  "at_risk_at": "2026-12-23T10:30:00Z",
  "completed_at": "2026-12-22T15:45:58Z",
  "minutes_used": 0
},
"resolution": {
  "state": "paused",
  "due_at": null,
  "at_risk_at": null,
  "completed_at": null,
  "minutes_used": null
}
```

`state` is one of `on_track`, `at_risk`, `breached`, `paused`, `met`, `missed`.
`minutes_used` counts running time only (business hours for business-hours policies).

### Customers

| Method | Path | Description |
| --- | --- | --- |
| GET | `/customers` | `q` (name, email, company), `limit` (≤ 200). Each has `open_tickets` and `total_tickets`. |
| POST | `/customers` | `name`, `email`, optional `company`, `notes`. |
| GET | `/customers/{id}` | One customer. |
| PATCH | `/customers/{id}` | Replace `name`, `email`, `company`, `notes`. |
| DELETE | `/customers/{id}` | Admins only; `409` if the customer has tickets. |

### Team

| Method | Path | Description |
| --- | --- | --- |
| GET | `/users` | Everyone on the team, with `open_tickets`. |
| POST | `/users` | Admins: `email`, `name`, `password`, `role`. |
| PATCH | `/users/{id}` | Admins: any of `name`, `role`, `active`, `password`. Can't leave the workspace without an active admin, or deactivate yourself. |

### Dashboard and reports

| Method | Path | Description |
| --- | --- | --- |
| GET | `/dashboard` | Status counts, `mine`, `unassigned`, `at_risk`, `breached`, up to five of each list, and 30-day compliance. |
| GET | `/reports/sla` | `days` (7–365, default 30): summary with medians, `by_priority`, `by_agent`, and `daily` created/resolved counts in the workspace time zone. |

### Settings (reads: everyone; writes: admins)

| Method | Path | Description |
| --- | --- | --- |
| GET, PUT | `/settings` | `name`, `timezone` (IANA), `at_risk_percent` (5–90), `auto_close_days` (1–90). |
| GET, PUT | `/settings/business-hours` | `{"days": [{"weekday": 0, "opens": "09:00", "closes": "17:00"}, …]}` — 0 is Monday; `null` times mean closed. At least one day must be open. |
| GET, POST | `/settings/holidays` | `{"day": "2026-12-25", "name": "Christmas Day"}`; one per day. |
| DELETE | `/settings/holidays/{id}` | Remove a holiday. |
| GET, PUT | `/settings/sla-policies` | A list of `{priority, first_response_minutes, resolution_minutes, business_hours_only}`; send only the ones you change. |

Every write to business hours, holidays, policies or settings re-times all unclosed tickets.

### Canned responses

| Method | Path | Description |
| --- | --- | --- |
| GET | `/canned-responses` | All snippets. |
| POST | `/canned-responses` | `title` (unique, case-insensitive), `body`. |
| PATCH, DELETE | `/canned-responses/{id}` | The author or an admin. |

## Example session with curl

```bash
B=http://localhost:8080/api/v1
curl -s -c jar -H 'content-type: application/json' -H 'x-deskclock-csrf: 1' \
  -d '{"email":"maya@deskclock.test","password":"deskclock-demo"}' $B/auth/login
curl -s -b jar "$B/tickets?sla=breached"
curl -s -b jar -H 'content-type: application/json' -H 'x-deskclock-csrf: 1' \
  -d '{"kind":"reply","body":"Looking into it now.","status":"pending"}' $B/tickets/1026/messages
```

(With `docker compose`, the API is behind nginx on `http://localhost:8080/api/v1`; when running
the API directly it listens on `BIND_ADDR`.)

## Regenerating `openapi.yaml`

```bash
cd api
cargo run -- openapi > ../docs/openapi.yaml
```

The integration test `openapi_document_is_served_and_matches_docs` and a CI step both fail if
the committed file is out of date.
