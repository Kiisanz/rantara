//! HTTP endpoints. Every business route is registered with `api_*` so it appears in OpenAPI,
//! and lives under the versioned `/api/v1` prefix.

mod anomalies;
mod commodities;
mod feed;
mod market_prices;
mod network;
mod prices;
mod simulations;

use rustnx::auth::AuthRouteGroupExt;
use rustnx::web::{RouteGroup, WebApplication, WebResult};

use crate::access::RATE_LIMIT_POLICY;

pub const API_PREFIX: &str = "/api/v1";

/// A business route group under [`API_PREFIX`]: requires a valid API key and applies the
/// caller's plan rate limit.
pub(crate) fn protected_group<'a>(
    app: &'a mut WebApplication,
    path: &str,
    tag: &str,
) -> RouteGroup<'a> {
    let mut group = app.group(&format!("{API_PREFIX}{path}"));
    group.with_tags([tag]);
    group.require_authorization();
    group.require_rate_limiting_policy(RATE_LIMIT_POLICY);
    group
}

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    anomalies::map(app)?;
    commodities::map(app)?;
    feed::map(app)?;
    market_prices::map(app)?;
    network::map(app)?;
    prices::map(app)?;
    simulations::map(app)?;
    Ok(())
}
