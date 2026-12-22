use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{ChainLevel, CommodityCode, LocationLevel};

/// Where a published price was observed, identified the way the source identifies it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceLocation {
    pub level: LocationLevel,
    /// The source's own id for the market, regency or province.
    pub source_ref: String,
    pub name: String,
    /// BPS regency/city code (e.g. `3273` for Bandung City) when the source provides it.
    pub region_code: Option<String>,
    pub province: Option<String>,
    /// Kind of market (`traditional`, `wholesale`, `modern`, ...) when known.
    pub market_type: Option<String>,
}

/// One daily price published by a public source for a market or an area average.
///
/// Unlike [`crate::PriceObservation`], the location does not have to be a node of the routing
/// network: this is the raw, wide record that the data API is built on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketPrice {
    pub source: String,
    pub location: PriceLocation,
    pub commodity: CommodityCode,
    /// Canonical variant within the commodity (`curly`, `large`, `red`, `green`, ...).
    pub variant: String,
    /// The label exactly as the source published it.
    pub source_label: String,
    pub chain_level: ChainLevel,
    pub price: f64,
    pub unit: String,
    /// Calendar day in Indonesia's western time zone (WIB) the price refers to.
    pub observed_on: NaiveDate,
}
