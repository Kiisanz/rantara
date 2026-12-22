//! Composition root for the ingestor host.

use std::path::PathBuf;

use std::time::Duration;

use rustnx::hosting::{Host, HostApplicationBuilder, Options, OptionsServiceCollectionExt};
use rustnx::http::{HeaderMap, HeaderValue, HttpClient, header};
use store::{DEFAULT_DATABASE_SECTION, StoreServiceCollectionExt};

use crate::settings::{IngestOptions, SnapshotOptions, WeatherOptions};

/// Configuration precedence (last wins): `appsettings.json`,
/// `appsettings.{RUSTNX_ENVIRONMENT}.json`, environment variables (including `.env`), then
/// `--Section:Key=value` arguments.
pub fn build(config_args: Vec<String>) -> Result<Host, Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let mut builder = HostApplicationBuilder::with_settings(|settings| {
        settings.args = config_args;
        settings.content_root_path = Some(content_root());
    });
    builder.services.add_store(DEFAULT_DATABASE_SECTION);
    builder
        .services
        .add_options::<IngestOptions>()
        .bind_configuration("Ingest");
    builder
        .services
        .add_options::<SnapshotOptions>()
        .bind_configuration("Snapshot")
        .validate(SnapshotOptions::validate);
    builder
        .services
        .add_options::<WeatherOptions>()
        .bind_configuration("Weather")
        .validate(WeatherOptions::validate);

    // Outbound client for public sources: generic user agent, no trace headers to third parties.
    builder.services.add_singleton(|ctx| {
        let options = ctx.get::<Options<SnapshotOptions>>()?;
        let mut headers = HeaderMap::new();
        // Validated as printable ASCII by `SnapshotOptions::validate`.
        let user_agent = HeaderValue::from_str(options.user_agent.trim())
            .unwrap_or_else(|_| HeaderValue::from_static("rantara-snapshot/0.1"));
        headers.insert(header::USER_AGENT, user_agent);
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));
        Ok(HttpClient::builder()
            .timeout(Duration::from_secs(options.timeout_secs))
            .default_headers(headers)
            .propagate_trace_context(false)
            .build())
    });
    Ok(builder.build()?)
}

/// See `apps/api/src/startup.rs`: `RANTARA_CONTENT_ROOT`, else the working directory when it
/// holds `appsettings.json`, else (debug builds) this crate's directory.
fn content_root() -> PathBuf {
    if let Ok(root) = std::env::var("RANTARA_CONTENT_ROOT") {
        return PathBuf::from(root);
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cfg!(debug_assertions) && !cwd.join("appsettings.json").exists() {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    }
    cwd
}
