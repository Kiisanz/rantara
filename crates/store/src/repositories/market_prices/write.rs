use chrono::{DateTime, Utc};
use domain::MarketPrice;
use sqlx::Row;

use super::MarketPriceRepository;
use crate::StoreError;
use crate::repositories::postgres;

/// What [`MarketPriceRepository::upsert`] did with a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsertOutcome {
    Inserted,
    /// The source published a different value for a day already stored.
    Revised,
    Unchanged,
}

impl MarketPriceRepository {
    /// Insert a price, or update it when the source revised the value for that day.
    pub async fn upsert(
        &self,
        price: &MarketPrice,
        raw_payload_id: Option<i64>,
        seen_at: DateTime<Utc>,
    ) -> Result<UpsertOutcome, StoreError> {
        // `xmax = 0` is true only for a freshly inserted row.
        let row = sqlx::query(
            "INSERT INTO market_prices \
                (source, location_level, location_ref, location_name, region_code, province, \
                 market_type, commodity, variant, source_label, chain_level, price, unit, \
                 observed_on, first_seen_at, last_seen_at, raw_payload_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $15, $16) \
             ON CONFLICT (source, location_level, location_ref, market_type, commodity, variant, \
                          chain_level, observed_on) \
             DO UPDATE SET \
                price = EXCLUDED.price, \
                location_name = EXCLUDED.location_name, \
                last_seen_at = EXCLUDED.last_seen_at, \
                raw_payload_id = EXCLUDED.raw_payload_id, \
                revisions = market_prices.revisions + 1 \
             WHERE market_prices.price IS DISTINCT FROM EXCLUDED.price \
             RETURNING (xmax = 0) AS inserted",
        )
        .bind(&price.source)
        .bind(price.location.level.as_str())
        .bind(&price.location.source_ref)
        .bind(&price.location.name)
        .bind(&price.location.region_code)
        .bind(&price.location.province)
        .bind(&price.location.market_type)
        .bind(price.commodity.as_str())
        .bind(&price.variant)
        .bind(&price.source_label)
        .bind(price.chain_level.as_str())
        .bind(price.price)
        .bind(&price.unit)
        .bind(price.observed_on)
        .bind(seen_at)
        .bind(raw_payload_id)
        .fetch_optional(postgres(&self.db)?)
        .await?;

        Ok(match row {
            None => UpsertOutcome::Unchanged,
            Some(row) if row.try_get::<bool, _>("inserted")? => UpsertOutcome::Inserted,
            Some(_) => UpsertOutcome::Revised,
        })
    }
}
