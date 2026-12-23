---
status: accepted
date: 2026-12-24
---

# Opaque session cookie plus a custom CSRF header

## Context and problem statement

Agents sign in from a browser. The API needs to know who is calling, sessions must be revocable
(deactivating an agent must lock them out immediately), and state-changing requests must be safe
from cross-site request forgery.

## Considered options

1. **Opaque random token in an HttpOnly cookie, hashed in a `sessions` table; a required custom
   header on writes**
2. JWT access token in `localStorage` sent as a bearer header
3. JWT in a cookie with a double-submit CSRF token

## Decision outcome

Chosen option: **1**. The token is 32 random bytes (base64url); the database stores only its
SHA-256, so a database leak doesn't hand out live sessions. The cookie is `HttpOnly`,
`SameSite=Lax`, `Path=/` and `Secure` when `COOKIE_SECURE=true`. Every `POST`/`PUT`/`PATCH`/
`DELETE` must carry `X-Deskclock-CSRF`; a browser won't attach a custom header to a cross-site
request without a CORS preflight, and the API sends no CORS headers, so forged requests fail
with `403`. The web app and API share an origin (nginx, or Vite's proxy), so the cookie is
first-party.

### Consequences

- Good: revocation is a `DELETE` — used on logout, deactivation, admin password reset and when
  you change your own password (other sessions only).
- Good: JavaScript never sees the token, so XSS can't exfiltrate it.
- Good: no token refresh logic in the client.
- Bad: one indexed lookup per request; negligible at this scale.
- Bad: API clients other than the browser must send the CSRF header too (documented in API.md).
- Neutral: `GET /auth/session` answers `200` with `{"user": null}` so the sign-in page can probe
  without the browser logging a `401`.
