//! Tables mapped for the rustnx-data fluent query API (`DbContext::set::<E>()`).
//!
//! Rows marked "read model" leave out columns the mapper cannot represent (PostGIS geometry):
//! they are for queries only; rows with geometry are written by migrations or raw SQL.

mod api_client;
mod commodity_profile;
mod corridor;
mod market_hours;
mod market_price;
mod node;
mod price_observation;
mod segment;
mod segment_weather;
mod simulation;

pub(crate) use api_client::ApiClientRow;
pub(crate) use commodity_profile::CommodityProfileRow;
pub(crate) use corridor::CorridorRow;
pub(crate) use market_hours::MarketHoursRow;
pub(crate) use market_price::MarketPriceRow;
pub(crate) use node::NodeRow;
pub(crate) use price_observation::PriceObservationRow;
pub(crate) use segment::SegmentRow;
pub(crate) use segment_weather::SegmentWeatherRow;
pub(crate) use simulation::SimulationRow;
