//! Access control for the data API: API keys (rustnx `ApiKeyHandler`) and per-plan rate limits
//! (rustnx token-bucket limiters).
//!
//! Business routes opt in through [`crate::endpoints`]' protected groups; health, metrics and
//! the OpenAPI document stay public.

mod authenticator;
mod options;
mod plan_limiter;

use std::sync::Arc;

use rustnx::auth::{
    API_KEY_SCHEME, ApiKeyHandler, ApiKeyOptions, AuthServiceCollectionExt, AuthWebApplicationExt,
};
use rustnx::data::DbPool;
use rustnx::hosting::{DiError, Options, OptionsServiceCollectionExt};
use rustnx::web::{RateLimitPolicy, WebApplication, WebApplicationBuilder};

pub use authenticator::ApiKeyAuthenticator;
pub use options::{ApiAccessOptions, PlanLimits};
use plan_limiter::{PlanRateLimiter, partition_key};

/// Configuration section.
pub const SECTION: &str = "ApiAccess";
/// Rate-limit policy applied to protected route groups.
pub const RATE_LIMIT_POLICY: &str = "api-plan";
/// Header carrying the key.
pub const API_KEY_HEADER: &str = "X-Api-Key";
/// Claim holding the client's plan.
pub const PLAN_CLAIM: &str = "plan";

type BoxError = Box<dyn std::error::Error>;

/// Register authentication, authorization and the plan rate limiter.
pub fn add_api_access(builder: &mut WebApplicationBuilder) -> Result<(), BoxError> {
    // The limiter is built with the application, before the container exists, so its limits
    // are read from configuration here; the same section is bound as options for the rest.
    let access = builder.configuration().bind::<ApiAccessOptions>(SECTION)?;
    access.validate()?;

    builder
        .services()
        .add_options::<ApiAccessOptions>()
        .bind_configuration(SECTION)
        .validate(ApiAccessOptions::validate)
        .validate_on_start();

    builder.services().add_singleton(|ctx| {
        let pool = (*ctx.get::<DbPool>()?).clone();
        let options = ctx.get::<Options<ApiAccessOptions>>()?;
        Ok(ApiKeyAuthenticator::new(pool, &options))
    });

    builder.services().add_authentication().add_scheme_factory(
        |ctx| {
            let authenticator: Arc<ApiKeyAuthenticator> = ctx.get::<ApiKeyAuthenticator>()?;
            let mut options = ApiKeyOptions::default();
            options
                .with_header(API_KEY_HEADER)
                .with_validator(move |key| {
                    let authenticator = Arc::clone(&authenticator);
                    async move { authenticator.validate(&key).await }
                });
            ApiKeyHandler::new(options).map_err(DiError::Configuration)
        },
        true,
    );
    builder.services().add_authorization();

    builder.add_rate_limiter(|options| {
        options.add_policy(
            RATE_LIMIT_POLICY,
            RateLimitPolicy::new(PlanRateLimiter::new(&access)).with_partition_key(partition_key),
        );
    });
    Ok(())
}

/// Middleware order: identify the caller, then rate-limit (so anonymous and invalid-key
/// requests are limited per IP too), then enforce authorization.
pub fn use_api_access(app: &mut WebApplication) {
    app.use_authentication();
    app.use_rate_limiter();
    app.use_authorization();
}

/// OpenAPI security scheme for the key header.
pub fn openapi_security_scheme() -> (String, serde_json::Value) {
    (
        API_KEY_SCHEME.to_string(),
        serde_json::json!({ "type": "apiKey", "in": "header", "name": API_KEY_HEADER }),
    )
}
