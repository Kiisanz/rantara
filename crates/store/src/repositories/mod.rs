mod api_clients;
mod commodity_profiles;
mod market_prices;
mod network;
mod prices;
mod raw_payloads;
mod route_conditions;
mod simulations;

use rustnx::data::DbContext;
use sqlx::PgPool;

use crate::StoreError;

pub use api_clients::{ApiClient, ApiClientCredential, ApiClientRepository};
pub use commodity_profiles::CommodityProfileRepository;
pub use market_prices::{
    DailyAggregate, LatestMarketPrice, LevelSummary, MarketPriceFilter, MarketPriceRepository,
    NodePrice, SourceFreshness, StoredMarketPrice, UpsertOutcome,
};
pub use network::{
    CorridorGeometry, CorridorRoute, CorridorSummary, NetworkRepository, NodePoint, NodeRecord,
    RouteSegment, SegmentGeometry, SegmentNearby,
};
pub use prices::{PriceFilter, PriceRecord, PriceRepository};
pub use raw_payloads::RawPayloadRepository;
pub use route_conditions::{
    ForecastHour, MarketHours, RouteConditionsRepository, SegmentForecast, SegmentMidpoint,
    WeatherSeries,
};
pub use simulations::SimulationRepository;

/// Raw PostgreSQL pool behind a `DbContext`, for PostGIS queries the query builder cannot express.
fn postgres(db: &DbContext) -> Result<&PgPool, StoreError> {
    db.pool()
        .as_postgres()
        .ok_or(StoreError::UnsupportedBackend)
}
