# How-to guides

Task-focused recipes. For first steps, see the [tutorial](TUTORIAL.md).

- [Run everything with Docker](#run-everything-with-docker)
- [Run locally for development](#run-locally-for-development)
- [Run the tests](#run-the-tests)
- [Add a migration](#add-a-migration)
- [Change an endpoint and keep the OpenAPI document in sync](#change-an-endpoint-and-keep-the-openapi-document-in-sync)
- [Re-render the diagrams](#re-render-the-diagrams)
- [Deploy behind HTTPS](#deploy-behind-https)
- [Reset the demo data](#reset-the-demo-data)

## Run everything with Docker

```bash
cp .env.example .env            # optional: change ports and the database password
docker compose up --build -d
docker compose run --rm api seed   # demo data (wipes the database)
```

Open <http://localhost:8080> and sign in as `maya@deskclock.test` / `deskclock-demo`.

## Run locally for development

You need Rust (stable, 1.88 or newer), Node.js 22 and PostgreSQL 16.

```bash
# 1. Database (any PostgreSQL 16 works; the role needs CREATEDB to run the tests)
createuser --createdb --pwprompt deskclock        # password: deskclock
createdb -O deskclock deskclock

# 2. API on :8080
cd api
cp .env.example .env && set -a && . ./.env && set +a
cargo run -- seed          # migrate + demo data
cargo run                  # serve (runs pending migrations first)

# 3. Web app on :5173 (proxies /api to :8080)
cd ../web
npm install
npm run dev
```

## Run the tests

```bash
# API: unit tests + integration tests. Each integration test creates its own
# throw-away database, so DATABASE_URL must point at a role with CREATEDB.
cd api
export DATABASE_URL=postgres://deskclock:deskclock@localhost:5432/deskclock
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# Web: lint, types, unit and component tests
cd ../web
npm run lint && npm run typecheck && npm test

# End to end: needs a freshly seeded API on :8080 and the built web app on :4173
cd ../api && cargo run -- seed && cargo run &
cd ../web && npm run build && npx vite preview --port 4173 &
cd ../e2e && npm install && npx playwright install chromium && npx playwright test
```

The end-to-end suite fails on any browser console error. To use an existing Chrome instead of
Playwright's download, set `PW_CHROME_PATH=/path/to/chrome`.

## Add a migration

1. Create `api/migrations/<UTC yyyymmddhhmmss>_<what>.up.sql` and a matching `.down.sql`.
2. Prefer CHECK constraints for invariants and name them `<table>_<rule>`.
3. Run `cargo run -- migrate`, then `cargo test` (tests apply all migrations to fresh databases).
4. Update [DATABASE.md](DATABASE.md) and `docs/diagrams/erd.mmd`.

Never edit a migration that has been applied anywhere: sqlx checks a checksum per migration.

## Change an endpoint and keep the OpenAPI document in sync

1. Put the logic in `api/src/services/…`, keep the handler in `api/src/http/…` thin.
2. Annotate the handler with `#[utoipa::path(...)]` and add it (and any new schema) to
   `api/src/openapi.rs`.
3. Regenerate the document: `cargo run -- openapi > ../docs/openapi.yaml`.
4. Add an integration test in `api/tests/` and update [API.md](API.md).

## Re-render the diagrams

Install the Mermaid CLI outside the repository and render each source next to itself:

```bash
npm install -g @mermaid-js/mermaid-cli
cd docs/diagrams
for f in *.mmd; do mmdc -i "$f" -o "${f%.mmd}.svg" -b white -t neutral; done
```

The same sources are embedded as ```` ```mermaid ```` blocks in the docs; update both.

## Deploy behind HTTPS

1. Run the compose stack on a host and put a TLS-terminating reverse proxy (Caddy, Traefik,
   nginx, a cloud load balancer) in front of the `web` service.
2. In `docker-compose.yml` set `COOKIE_SECURE: "true"` for the `api` service so the session cookie
   is only sent over HTTPS.
3. Set a strong `POSTGRES_PASSWORD` in `.env` and keep the database port private (the compose
   file doesn't publish it).
4. Set `DEMO_HINT=false` so the sign-in page doesn't show the demo accounts, don't run the seed,
   and create the first admin instead:

   ```bash
   docker compose run --rm -e DESKCLOCK_ADMIN_PASSWORD='a long passphrase' \
     api create-admin you@yourcompany.com "Your Name"
   ```

5. Back up the `db-data` volume (`pg_dump`) on a schedule.
6. Optionally rate-limit `/api/v1/auth/login` and `/api/v1/public/requests` at the proxy.

## Reset the demo data

```bash
cd api && cargo run -- seed               # local
docker compose run --rm api seed          # Docker
```

The seed truncates every table and rebuilds the demo workspace relative to the current time,
so queues always contain breached, at-risk and on-track tickets.
