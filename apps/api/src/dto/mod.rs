//! Request/response contracts exposed through OpenAPI.

mod anomaly;
mod commodity;
mod departures;
mod feed;
mod market_price;
mod market_quote;
mod network;
mod point_trips;
mod price;
mod simulation;

pub use anomaly::{AnomaliesDto, AnomalyDto, AnomalyQuery};
pub use commodity::CommodityProfileDto;
pub use departures::{
    DepartureCorridorDto, DepartureOptionDto, DepartureSweepRequest, DepartureSweepResponse,
    DepartureWindowDto,
};
pub use feed::{FeedDto, FeedEventDto, FeedQuery, SourceFreshnessDto};
pub use market_price::{
    DailyPriceDto, LatestMarketPriceDto, LevelPriceDto, MarginDto, MarketPriceDto,
    MarketPriceQuery, SpreadDto, SpreadQuery, default_daily_range, parse_date,
};
pub use market_quote::MarketQuoteDto;
pub use network::{CorridorDto, CorridorGeometryDto, NodeDto, SegmentGeometryDto};
pub use point_trips::{
    AccessDto, ExcludedOptionDto, ExclusionKind, OutletDto, PointDto, PointTripRequest,
    SellingResponse, SourceDto, SourcingResponse,
};
pub use price::{LatestPriceQuery, LatestPriceResponse, PriceObservationDto, PricesQuery};
pub use simulation::{
    EvaluationContext, EvaluationDto, PriceBasisDto, PriceIssueDto, SimulateRequest,
    SimulateResponse, SkippedCorridorDto,
};
