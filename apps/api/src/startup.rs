//! Composition root: configuration sources, DI registrations, and the HTTP pipeline.

use std::net::SocketAddr;
use std::path::PathBuf;

use rustnx::data::{DatabaseHealthCheck, DbPool};
use rustnx::health_checks::{
    HealthCheckRegistration, HealthChecksServiceCollectionExt, HealthChecksWebApplicationExt,
};
use rustnx::hosting::{Configuration, OptionsServiceCollectionExt};
use rustnx::openapi::{
    OpenApiWebApplicationBuilderExt, OpenApiWebApplicationExt, ScalarWebApplicationExt,
};
use rustnx::telemetry::{TelemetryServiceCollectionExt, TelemetryWebApplicationExt};
use rustnx::web::{WebApplication, WebApplicationBuilder};
use store::{DEFAULT_DATABASE_SECTION, StoreServiceCollectionExt};

use crate::access;
use crate::endpoints;
use crate::services::{
    AnomalyService, CommodityService, FeedService, MarketPriceService, NetworkService,
    PriceService, SimulationService,
};
use crate::settings::{ServerOptions, SimulationOptions};

type BoxError = Box<dyn std::error::Error>;

/// Build the application and the address it should listen on.
///
/// Configuration precedence (last wins): `appsettings.json`,
/// `appsettings.{RUSTNX_ENVIRONMENT}.json`, environment variables (`Section__Key`, including
/// those loaded from `.env`), then command-line arguments (`--Section:Key=value`).
pub fn build(
    args: impl IntoIterator<Item = String>,
) -> Result<(WebApplication, SocketAddr), BoxError> {
    // `.env` is optional; real environment variables always take precedence over it.
    let _ = dotenvy::dotenv();

    let args: Vec<String> = args.into_iter().collect();
    let mut builder = WebApplication::builder_with_settings(|settings| {
        settings.args = args;
        settings.content_root_path = Some(content_root());
    });

    let server = builder.configuration().bind::<ServerOptions>("Server")?;
    configure_services(&mut builder);
    access::add_api_access(&mut builder)?;
    let known_networks = server.known_networks.clone();
    builder.configure_forwarded_headers(|options| {
        options.known_networks.extend(known_networks);
    });

    let mut app = builder.try_build()?;
    configure_pipeline(&mut app)?;

    let address = SocketAddr::new(server.host.parse()?, server.port);
    Ok((app, address))
}

fn configure_services(builder: &mut WebApplicationBuilder) {
    let service_name = telemetry_service_name(builder.configuration());

    builder
        .services()
        .add_store(DEFAULT_DATABASE_SECTION)
        .add_telemetry(|options| options.service_name = service_name);

    builder
        .services()
        .add_options::<SimulationOptions>()
        .bind_configuration("Simulation")
        .validate(SimulationOptions::validate)
        .validate_on_start();

    builder
        .services()
        .add_scoped(SimulationService::from_services)
        .add_scoped(AnomalyService::from_services)
        .add_scoped(CommodityService::from_services)
        .add_scoped(FeedService::from_services)
        .add_scoped(MarketPriceService::from_services)
        .add_scoped(NetworkService::from_services)
        .add_scoped(PriceService::from_services);

    builder
        .services()
        .add_health_checks()
        .add_check_factory(|ctx| {
            let pool = (*ctx.get::<DbPool>()?).clone();
            Ok(HealthCheckRegistration::new(
                "database",
                std::sync::Arc::new(DatabaseHealthCheck::new(pool)),
            ))
        });

    let (scheme_name, scheme) = access::openapi_security_scheme();
    builder.add_openapi(|options| {
        options
            .with_title("Rantara API")
            .with_version(env!("CARGO_PKG_VERSION"))
            .with_security_scheme(scheme_name.clone(), scheme)
            .with_default_security_scheme(scheme_name);
        // Only API keys are accepted; drop the JWT scheme rustnx documents by default.
        options.security_schemes.remove("BearerAuth");
    });
}

fn configure_pipeline(app: &mut WebApplication) -> Result<(), BoxError> {
    // First, so logging, telemetry and the per-IP rate limit see the real client address.
    app.use_forwarded_headers();
    app.use_telemetry();
    app.use_http_logging_with(|options| {
        options.include_query = true;
        options.skip_paths = vec![
            "/health".to_string(),
            "/metrics".to_string(),
            "/_rustnx/telemetry".to_string(),
        ];
    });
    access::use_api_access(app);

    app.map_health_checks("/health")?;
    app.map_telemetry("/_rustnx/telemetry")?;
    app.map_metrics("/metrics")?;
    app.map_openapi("/openapi.json")?;
    app.map_scalar_with("/scalar", |options| {
        options.with_openapi_url("/openapi.json");
    })?;

    endpoints::map(app)?;
    Ok(())
}

fn telemetry_service_name(configuration: &Configuration) -> String {
    configuration
        .get_string("Telemetry:ServiceName")
        .unwrap_or_else(|| "rantara-api".to_string())
}

/// Directory holding `appsettings*.json`.
///
/// `RANTARA_CONTENT_ROOT` wins; otherwise the working directory if it has `appsettings.json`
/// (deployed layout); otherwise, in debug builds, this crate's directory so `cargo run -p api`
/// works from the workspace root.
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
