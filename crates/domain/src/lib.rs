//! Core domain value types for Rantara (open schema layer, Apache-2.0).
//!
//! Types here are pure data plus validation: no I/O, no database, no clock.

mod chain_level;
mod commodity;
mod error;
mod grade;
mod location_level;
mod lot;
mod market_price;
mod network;
mod price;
mod storage;

pub use chain_level::ChainLevel;
pub use commodity::{CommodityCode, CommodityProfile};
pub use error::DomainError;
pub use grade::Grade;
pub use location_level::LocationLevel;
pub use lot::Lot;
pub use market_price::{MarketPrice, PriceLocation};
pub use network::{Node, NodeType, RoadClass, Segment};
pub use price::{PriceObservation, Provenance};
pub use storage::Storage;
