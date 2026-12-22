//! The ingestor's units of work. Dependencies are resolved from the DI scope.

use std::path::{Path, PathBuf};

use chrono::Utc;
use ingest::{BapanasSource, PihpsSource, PriceSource, SourceMappings, fixtures};
use rustnx::data::DbPool;
use rustnx::hosting::{HostEnvironment, Options, ServiceProvider};
use rustnx::http::HttpClient;
use store::{
    MarketPriceRepository, PriceRepository, RawPayloadRepository, RouteConditionsRepository,
};

use crate::settings::{IngestOptions, SnapshotOptions, WeatherOptions};
use crate::snapshot::{self, Period};

type BoxError = Box<dyn std::error::Error>;

pub async fn migrate(
    scope: &ServiceProvider,
    environment: &HostEnvironment,
) -> Result<(), BoxError> {
    let options = scope.get::<Options<IngestOptions>>()?;
    let dir = resolve(&environment.content_root_path, &options.migrations_dir);
    let pool = (*scope.get::<DbPool>()?).clone();
    let applied = store::run_migrations(pool, &dir).await?;
    if applied.is_empty() {
        println!("migrations: none pending ({})", dir.display());
    } else {
        for id in &applied {
            println!("migrations: applied {id}");
        }
    }
    Ok(())
}

/// Load the embedded sample payloads. Real network connectors will replace this job.
pub async fn ingest_fixtures(
    scope: &ServiceProvider,
    environment: &HostEnvironment,
) -> Result<(), BoxError> {
    let mappings = load_mappings(scope, environment)?;
    let prices = scope.get::<PriceRepository>()?;
    let now = Utc::now();

    let batches: [(&dyn PriceSource, &str); 2] = [
        (&BapanasSource, fixtures::BAPANAS_FARMGATE),
        (&PihpsSource, fixtures::PIHPS_WHOLESALE),
    ];
    for (source, payload) in batches {
        let observations = source.parse(payload, &mappings, now)?;
        let mut written = 0;
        for observation in &observations {
            if prices.insert(observation).await? {
                written += 1;
            }
        }
        println!(
            "ingest: {} parsed {} observation(s), {} new",
            source.name(),
            observations.len(),
            written
        );
    }
    Ok(())
}

/// Record public prices for the configured period. Fails (non-zero exit) when any request
/// failed, after storing everything that succeeded, so a scheduler can alert on it.
pub async fn snapshot(
    scope: &ServiceProvider,
    environment: &HostEnvironment,
) -> Result<(), BoxError> {
    let options = scope.get::<Options<SnapshotOptions>>()?;
    let http = scope.get::<HttpClient>()?;
    let raw_payloads = scope.get::<RawPayloadRepository>()?;
    let market_prices = scope.get::<MarketPriceRepository>()?;
    let mappings = load_mappings(scope, environment)?;

    let period = Period::ending(options.date, options.days);
    println!("snapshot: {} to {}", period.first, period.last);
    let ctx = snapshot::Context {
        http: &http,
        raw_payloads: &raw_payloads,
        market_prices: &market_prices,
        mappings: &mappings,
        options: &options,
    };
    let report = snapshot::run(&ctx, &period).await;
    println!("snapshot: {report}");
    if report.failed_requests > 0 {
        return Err(format!("{} request(s) failed", report.failed_requests).into());
    }
    Ok(())
}

/// Record the temperature forecast along every segment. Fails (non-zero exit) when the forecast
/// could not be fetched, so a scheduler can alert on it.
pub async fn weather(scope: &ServiceProvider) -> Result<(), BoxError> {
    let options = scope.get::<Options<WeatherOptions>>()?;
    let http = scope.get::<HttpClient>()?;
    let repository = scope.get::<RouteConditionsRepository>()?;
    let written = crate::weather::run(&http, &repository, &options).await?;
    println!("weather: {written} hourly value(s) written");
    Ok(())
}

fn load_mappings(
    scope: &ServiceProvider,
    environment: &HostEnvironment,
) -> Result<SourceMappings, BoxError> {
    let options = scope.get::<Options<IngestOptions>>()?;
    Ok(match &options.mappings_path {
        Some(path) => SourceMappings::from_file(resolve(&environment.content_root_path, path))?,
        None => SourceMappings::embedded_default(),
    })
}

fn resolve(root: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}
