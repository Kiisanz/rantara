use chrono::{DateTime, NaiveDate, Utc};
use domain::{DomainError, MarketPrice, PriceLocation};
use rustnx::data::Entity;

/// Row of `market_prices`. Writes go through `MarketPriceRepository::upsert`, which needs a
/// conditional `ON CONFLICT` on the natural key.
#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "market_prices")]
pub(crate) struct MarketPriceRow {
    #[key]
    pub id: i64,
    pub source: String,
    pub location_level: String,
    pub location_ref: String,
    pub location_name: String,
    pub region_code: Option<String>,
    pub province: Option<String>,
    pub market_type: Option<String>,
    pub commodity: String,
    pub variant: String,
    pub source_label: String,
    pub chain_level: String,
    pub price: f64,
    pub unit: String,
    pub observed_on: NaiveDate,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub revisions: i32,
    pub raw_payload_id: Option<i64>,
}

impl TryFrom<MarketPriceRow> for MarketPrice {
    type Error = DomainError;

    fn try_from(row: MarketPriceRow) -> Result<Self, Self::Error> {
        Ok(Self {
            source: row.source,
            location: PriceLocation {
                level: row.location_level.parse()?,
                source_ref: row.location_ref,
                name: row.location_name,
                region_code: row.region_code,
                province: row.province,
                market_type: row.market_type,
            },
            commodity: row.commodity.parse()?,
            variant: row.variant,
            source_label: row.source_label,
            chain_level: row.chain_level.parse()?,
            price: row.price,
            unit: row.unit,
            observed_on: row.observed_on,
        })
    }
}
