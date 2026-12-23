//! `deskclock-api` — the HTTP server plus a few maintenance commands.
//!
//! ```text
//! deskclock-api [serve]   run migrations, then serve the API (default)
//! deskclock-api migrate   apply pending migrations and exit
//! deskclock-api seed      wipe the database and load demo data
//! deskclock-api openapi   print the OpenAPI document as YAML
//! deskclock-api create-admin <email> <name>
//!                         add an admin; the password comes from DESKCLOCK_ADMIN_PASSWORD
//! ```

use anyhow::Context;
use deskclock_api::{
    AppState, MIGRATOR, config::Config, domain::Role, jobs, openapi, router, seed, services::users,
};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::{EnvFilter, fmt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let command = std::env::args().nth(1).unwrap_or_else(|| "serve".into());
    if command == "openapi" {
        print!("{}", openapi::yaml());
        return Ok(());
    }
    if matches!(command.as_str(), "-h" | "--help" | "help") {
        println!("usage: deskclock-api [serve|migrate|seed|openapi|create-admin <email> <name>]");
        return Ok(());
    }

    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info,sqlx=warn")),
        )
        .init();

    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await
        .context("connecting to PostgreSQL")?;

    match command.as_str() {
        "migrate" => {
            MIGRATOR.run(&pool).await.context("running migrations")?;
            tracing::info!("migrations are up to date");
        }
        "seed" => {
            MIGRATOR.run(&pool).await.context("running migrations")?;
            let summary = seed::run(&pool, chrono::Utc::now()).await?;
            println!("{summary}");
        }
        "create-admin" => {
            MIGRATOR.run(&pool).await.context("running migrations")?;
            let mut args = std::env::args().skip(2);
            let (Some(email), Some(name)) = (args.next(), args.next()) else {
                anyhow::bail!("usage: deskclock-api create-admin <email> <name>");
            };
            let password = std::env::var("DESKCLOCK_ADMIN_PASSWORD")
                .context("set DESKCLOCK_ADMIN_PASSWORD to the new admin's password")?;
            let input = users::NewUser {
                email,
                name,
                password,
                role: Role::Admin,
            };
            match users::create(&pool, input).await {
                Ok(user) => println!("Created admin {} <{}>", user.name, user.email),
                Err(deskclock_api::error::AppError::Validation(errors)) => {
                    for (field, message) in errors.into_map() {
                        eprintln!("{field}: {message}");
                    }
                    std::process::exit(2);
                }
                Err(e) => return Err(anyhow::anyhow!("{e}")),
            }
        }
        "serve" => {
            MIGRATOR.run(&pool).await.context("running migrations")?;
            let addr = config.bind_addr;
            let state = AppState::new(pool, config);
            jobs::spawn_auto_close(state.clone());
            let listener = tokio::net::TcpListener::bind(addr)
                .await
                .with_context(|| format!("binding {addr}"))?;
            tracing::info!(%addr, "deskclock API listening");
            axum::serve(listener, router(state))
                .with_graceful_shutdown(shutdown_signal())
                .await?;
        }
        other => anyhow::bail!(
            "unknown command {other:?}; try serve, migrate, seed, openapi or create-admin"
        ),
    }
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}
