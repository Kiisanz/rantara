//! Application services: validation, business rules and data access behind the endpoints.
//! Endpoints only map HTTP to these; repositories are used here and nowhere above.

mod anomalies;
mod calendar;
mod commodities;
mod feed;
mod market_prices;
mod network;
mod prices;
mod series;
mod simulation;

pub use anomalies::{Anomaly, AnomalyKind, AnomalyService};
pub use calendar::{now_wib, today_wib};
pub use commodities::CommodityService;
pub use feed::{FeedService, PriceMove};
pub use market_prices::MarketPriceService;
pub use network::NetworkService;
pub use prices::PriceService;
pub use simulation::{Leg, LegKind, RoutePlan, SimulationService, TempSource};
