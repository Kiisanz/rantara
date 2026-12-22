use chrono::{DateTime, NaiveDate, Utc};
use domain::{ChainLevel, LocationLevel, MarketPrice, PriceLocation};
use sqlx::Row;
use sqlx::postgres::PgRow;

use crate::StoreError;
use crate::entities::MarketPriceRow;

/// A stored price with its bookkeeping.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredMarketPrice {
    pub price: MarketPrice,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub revisions: i32,
}

/// The newest price of one series, with how long the value has been repeated.
#[derive(Debug, Clone, PartialEq)]
pub struct LatestMarketPrice {
    pub stored: StoredMarketPrice,
    /// First day of the current run of identical values. A run much longer than the source's
    /// reporting cycle suggests the value is being carried forward rather than re-observed.
    pub unchanged_since: NaiveDate,
}

/// Prices of all matching series on one day.
#[derive(Debug, Clone, PartialEq)]
pub struct DailyAggregate {
    pub observed_on: NaiveDate,
    pub avg: f64,
    pub min: f64,
    pub max: f64,
    pub locations: i64,
}

/// Prices of one chain level on its most recent reporting day, averaged over the locations of
/// one granularity.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelSummary {
    pub chain_level: ChainLevel,
    /// Granularity averaged: regencies when available, else the province figure.
    pub location_level: LocationLevel,
    pub observed_on: NaiveDate,
    pub avg: f64,
    pub min: f64,
    pub max: f64,
    pub locations: i64,
}

impl TryFrom<MarketPriceRow> for StoredMarketPrice {
    type Error = StoreError;

    fn try_from(row: MarketPriceRow) -> Result<Self, Self::Error> {
        Ok(Self {
            first_seen_at: row.first_seen_at,
            last_seen_at: row.last_seen_at,
            revisions: row.revisions,
            price: MarketPrice::try_from(row)?,
        })
    }
}

/// Columns read by [`stored_from_row`] (raw `latest` query).
pub(super) const COLUMNS: &str = "source, location_level, location_ref, location_name, \
    region_code, province, market_type, commodity, variant, source_label, chain_level, price, \
    unit, observed_on, first_seen_at, last_seen_at, revisions";

pub(super) fn stored_from_row(row: &PgRow) -> Result<StoredMarketPrice, StoreError> {
    Ok(StoredMarketPrice {
        price: MarketPrice {
            source: row.try_get("source")?,
            location: PriceLocation {
                level: row.try_get::<String, _>("location_level")?.parse()?,
                source_ref: row.try_get("location_ref")?,
                name: row.try_get("location_name")?,
                region_code: row.try_get("region_code")?,
                province: row.try_get("province")?,
                market_type: row.try_get("market_type")?,
            },
            commodity: row.try_get::<String, _>("commodity")?.parse()?,
            variant: row.try_get("variant")?,
            source_label: row.try_get("source_label")?,
            chain_level: row.try_get::<String, _>("chain_level")?.parse()?,
            price: row.try_get("price")?,
            unit: row.try_get("unit")?,
            observed_on: row.try_get("observed_on")?,
        },
        first_seen_at: row.try_get("first_seen_at")?,
        last_seen_at: row.try_get("last_seen_at")?,
        revisions: row.try_get("revisions")?,
    })
}
