//! Persistence layer: PostGIS-backed repositories registered in the DI container.
//!
//! Hosts call [`StoreServiceCollectionExt::add_store`] once; handlers and services then receive
//! repositories from the container instead of a raw pool passed through parameters.

pub mod api_keys;
mod entities;
mod error;
mod installer;
mod migrations;
mod repositories;

pub use error::StoreError;
pub use installer::{DEFAULT_DATABASE_SECTION, StoreServiceCollectionExt};
pub use migrations::run_migrations;
pub use repositories::{
    ApiClient, ApiClientCredential, ApiClientRepository, CommodityProfileRepository,
    CorridorGeometry, CorridorRoute, CorridorSummary, DailyAggregate, ForecastHour,
    LatestMarketPrice, LevelSummary, MarketHours, MarketPriceFilter, MarketPriceRepository,
    NetworkRepository, NodePoint, NodePrice, NodeRecord, PriceFilter, PriceRecord, PriceRepository,
    RawPayloadRepository, RouteConditionsRepository, RouteSegment, SegmentForecast,
    SegmentGeometry, SegmentMidpoint, SegmentNearby, SimulationRepository, SourceFreshness,
    StoredMarketPrice, UpsertOutcome, WeatherSeries,
};
