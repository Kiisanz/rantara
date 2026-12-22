//! Data ingestion connectors for Rantara (open connector layer, Apache-2.0).
//!
//! Each connector turns a raw source payload into canonical [`domain::PriceObservation`]s.
//! Source vocabulary (raw labels to canonical ids) is data, loaded from [`SourceMappings`].

mod content_hash;
mod csv_prices;
mod error;
pub mod fixtures;
mod mappings;
pub mod pihps_grid;
mod source;
mod sources;
pub mod sp2kp;

pub use content_hash::content_hash;
pub use error::IngestError;
pub use mappings::{CommodityMapping, NodeMapping, SourceMappings, VariantMapping};
pub use source::PriceSource;
pub use sources::{BapanasSource, PihpsSource};
