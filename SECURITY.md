# Security policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |

## Reporting a vulnerability

Please **don't** open a public issue. Use GitHub's
[private vulnerability reporting](https://github.com/HengLovePotato/deskclock/security/advisories/new)
and include what you found, how to reproduce it and the impact you expect. You'll get an
acknowledgement within a few days and a fix or mitigation plan as soon as it's understood.
Please give us a reasonable time to release a fix before disclosing it.

## How Deskclock protects data

- **Passwords** are hashed with Argon2id. Unknown emails get the same amount of work as wrong
  passwords, and the same message.
- **Sessions** are 256-bit random tokens in an `HttpOnly`, `SameSite=Lax` cookie (`Secure` when
  `COOKIE_SECURE=true`); only their SHA-256 is stored. Signing out, deactivation, admin password
  resets and password changes revoke sessions.
- **CSRF**: every state-changing request must carry `X-Deskclock-CSRF`, which browsers can't send
  cross-site without a CORS preflight the API never grants.
- **Authorisation** is checked on the server for every admin action and for ticket assignment.
- **SQL** uses bound parameters only; sqlx 0.9 refuses unaudited dynamic SQL at compile time.
- **Browser hardening** (nginx): a strict Content-Security-Policy, `X-Frame-Options: DENY`,
  `nosniff` and `Referrer-Policy: same-origin`.

## Known gaps

- No built-in rate limiting on `/auth/login` or `/public/requests`; add it at your reverse proxy.
- No multi-factor authentication yet.
- The demo seed uses a published password — never run `seed` on a real deployment; use
  `create-admin` instead.
