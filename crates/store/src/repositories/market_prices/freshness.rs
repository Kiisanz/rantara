use chrono::{DateTime, NaiveDate, Utc};
use rustnx::data::FromRow;

use super::MarketPriceRepository;
use crate::StoreError;
use crate::entities::MarketPriceRow;

/// How current one source's recorded prices are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFreshness {
    pub source: String,
    /// Newest day any of its prices refer to.
    pub latest_observed_on: NaiveDate,
    /// When a snapshot last recorded one of its prices (new or unchanged).
    pub last_recorded_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct FreshnessRow {
    source: String,
    latest_observed_on: NaiveDate,
    last_recorded_at: DateTime<Utc>,
}

impl MarketPriceRepository {
    /// Newest observation day and recording time per source.
    pub async fn source_freshness(&self) -> Result<Vec<SourceFreshness>, StoreError> {
        let rows: Vec<FreshnessRow> = self
            .db
            .set::<MarketPriceRow>()
            .query()
            .group_by(MarketPriceRow::SOURCE)
            .select((
                MarketPriceRow::SOURCE,
                MarketPriceRow::OBSERVED_ON.max(),
                MarketPriceRow::LAST_SEEN_AT.max(),
            ))
            .order_by(MarketPriceRow::SOURCE)
            .to_list()
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| SourceFreshness {
                source: row.source,
                latest_observed_on: row.latest_observed_on,
                last_recorded_at: row.last_recorded_at,
            })
            .collect())
    }
}
