//! Rantara ingestor: applies migrations and loads price observations.
//!
//! Usage: `ingestor [migrate|ingest|snapshot|weather|all|api-key ...] [--Section:Key=value ...]`
//! (default `all`).
//!
//! - `migrate`: apply pending migrations.
//! - `ingest`: load the embedded sample observations used by the simulator.
//! - `snapshot`: record public prices (SP2KP, PIHPS); run it daily, e.g. from a systemd timer.
//!   Backfill with `--Snapshot:Days=30`, or pick the last day with `--Snapshot:Date=2026-12-20`.
//! - `weather`: record the hourly temperature forecast along every segment (Open-Meteo); run it
//!   a few times a day so departures find a fresh forecast.
//! - `all`: `migrate` then `ingest`.
//! - `api-key create <name> [plan] | list | revoke <prefix>`: manage data-API keys.

mod api_keys;
mod command;
mod jobs;
mod settings;
mod snapshot;
mod startup;
mod weather;

use command::Command;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (command, config_args) = command::parse(std::env::args().skip(1))?;
    let host = startup::build(config_args)?;
    let scope = host.services().create_scope();

    if matches!(command, Command::Migrate | Command::All) {
        jobs::migrate(&scope, host.environment()).await?;
    }
    if matches!(command, Command::Ingest | Command::All) {
        jobs::ingest_fixtures(&scope, host.environment()).await?;
    }
    if command == Command::Snapshot {
        jobs::snapshot(&scope, host.environment()).await?;
    }
    if command == Command::Weather {
        jobs::weather(&scope).await?;
    }
    if let Command::ApiKey(api_key) = &command {
        api_keys::run(&scope, api_key).await?;
    }
    Ok(())
}
