use chrono::{Duration, NaiveDate};
use domain::{ChainLevel, CommodityCode, LocationLevel};
use rustnx::data::{FromRow, count};
use sqlx::Row;

use super::filter::{WHERE, WHERE_PARAMS};
use super::records::{COLUMNS, stored_from_row};
use super::{
    DailyAggregate, LatestMarketPrice, LevelSummary, MarketPriceFilter, MarketPriceRepository,
    StoredMarketPrice,
};
use crate::StoreError;
use crate::entities::MarketPriceRow;
use crate::repositories::postgres;

/// Columns identifying one price series.
const SERIES_KEY: &str =
    "source, location_level, location_ref, market_type, commodity, variant, chain_level";

impl MarketPriceRepository {
    /// Matching prices, newest day first.
    pub async fn search(
        &self,
        filter: &MarketPriceFilter,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<StoredMarketPrice>, StoreError> {
        let rows = filter
            .apply(self.db.set::<MarketPriceRow>().query())
            .order_by_desc(MarketPriceRow::OBSERVED_ON)
            .then_by(MarketPriceRow::COMMODITY)
            .then_by(MarketPriceRow::VARIANT)
            .then_by(MarketPriceRow::CHAIN_LEVEL)
            .then_by(MarketPriceRow::LOCATION_NAME)
            .skip(u64::try_from(offset).unwrap_or(0))
            .take(u64::try_from(limit).unwrap_or(1))
            .as_no_tracking()
            .to_list()
            .await?;
        rows.into_iter().map(StoredMarketPrice::try_from).collect()
    }

    /// The newest price of every matching series.
    ///
    /// Raw SQL: `DISTINCT ON` per series plus a correlated subquery for `unchanged_since`; the
    /// fluent builder would have to load each series' full history to compute the same.
    pub async fn latest(
        &self,
        filter: &MarketPriceFilter,
        limit: i64,
    ) -> Result<Vec<LatestMarketPrice>, StoreError> {
        // `unchanged_since`: the first day after the last different value of the same series.
        let sql = format!(
            "WITH latest AS ( \
                SELECT DISTINCT ON ({SERIES_KEY}) {COLUMNS} FROM market_prices WHERE {WHERE} \
                ORDER BY {SERIES_KEY}, observed_on DESC \
             ) \
             SELECT l.*, COALESCE(( \
                SELECT min(m.observed_on) FROM market_prices m \
                WHERE m.source = l.source AND m.location_level = l.location_level \
                  AND m.location_ref = l.location_ref \
                  AND m.market_type IS NOT DISTINCT FROM l.market_type \
                  AND m.commodity = l.commodity AND m.variant = l.variant \
                  AND m.chain_level = l.chain_level \
                  AND m.observed_on > COALESCE(( \
                      SELECT max(c.observed_on) FROM market_prices c \
                      WHERE c.source = l.source AND c.location_level = l.location_level \
                        AND c.location_ref = l.location_ref \
                        AND c.market_type IS NOT DISTINCT FROM l.market_type \
                        AND c.commodity = l.commodity AND c.variant = l.variant \
                        AND c.chain_level = l.chain_level \
                        AND c.observed_on < l.observed_on AND c.price <> l.price \
                  ), '-infinity'::date) \
             ), l.observed_on) AS unchanged_since \
             FROM latest l \
             ORDER BY l.commodity, l.variant, l.chain_level, l.province, l.location_name \
             LIMIT ${}",
            WHERE_PARAMS + 1
        );
        let rows = filter
            .bind(sqlx::query(&sql))
            .bind(limit)
            .fetch_all(postgres(&self.db)?)
            .await?;
        rows.iter()
            .map(|row| {
                Ok(LatestMarketPrice {
                    stored: stored_from_row(row)?,
                    unchanged_since: row.try_get("unchanged_since")?,
                })
            })
            .collect()
    }

    /// Average, minimum and maximum per day over all matching series, oldest day first.
    pub async fn daily(
        &self,
        filter: &MarketPriceFilter,
    ) -> Result<Vec<DailyAggregate>, StoreError> {
        let rows: Vec<DailyRow> = filter
            .apply(self.db.set::<MarketPriceRow>().query())
            .group_by(MarketPriceRow::OBSERVED_ON)
            .select((
                MarketPriceRow::OBSERVED_ON,
                MarketPriceRow::PRICE.avg(),
                MarketPriceRow::PRICE.min(),
                MarketPriceRow::PRICE.max(),
                count::<MarketPriceRow>(),
            ))
            .order_by(MarketPriceRow::OBSERVED_ON)
            .to_list()
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| DailyAggregate {
                observed_on: row.observed_on,
                avg: row.avg,
                min: row.min,
                max: row.max,
                locations: row.locations,
            })
            .collect())
    }

    /// For each chain level: prices in `province` on the most recent day within `window_days` up
    /// to `as_of`. Regency averages are preferred because every source publishes them, so levels
    /// stay comparable; a level without regency data falls back to the province figure.
    pub async fn level_summaries(
        &self,
        commodity: &CommodityCode,
        variant: &str,
        province: &str,
        as_of: NaiveDate,
        window_days: u32,
    ) -> Result<Vec<LevelSummary>, StoreError> {
        let mut summaries: Vec<LevelSummary> = Vec::new();
        for location_level in [LocationLevel::Regency, LocationLevel::Province] {
            let filter = MarketPriceFilter {
                commodity: Some(commodity.clone()),
                variant: Some(variant.to_string()),
                location_level: Some(location_level),
                province: Some(province.to_string()),
                from: Some(as_of - Duration::days(i64::from(window_days))),
                to: Some(as_of),
                ..MarketPriceFilter::default()
            };
            for summary in self.latest_day_per_level(&filter, location_level).await? {
                if !summaries
                    .iter()
                    .any(|s| s.chain_level == summary.chain_level)
                {
                    summaries.push(summary);
                }
            }
        }
        summaries.sort_by_key(|summary| level_order(summary.chain_level));
        Ok(summaries)
    }

    /// Daily aggregates per chain level, keeping each level's most recent day.
    async fn latest_day_per_level(
        &self,
        filter: &MarketPriceFilter,
        location_level: LocationLevel,
    ) -> Result<Vec<LevelSummary>, StoreError> {
        let rows: Vec<LevelDayRow> = filter
            .apply(self.db.set::<MarketPriceRow>().query())
            .group_by(MarketPriceRow::CHAIN_LEVEL)
            .group_by(MarketPriceRow::OBSERVED_ON)
            .select((
                MarketPriceRow::CHAIN_LEVEL,
                MarketPriceRow::OBSERVED_ON,
                MarketPriceRow::PRICE.avg(),
                MarketPriceRow::PRICE.min(),
                MarketPriceRow::PRICE.max(),
                count::<MarketPriceRow>(),
            ))
            .order_by(MarketPriceRow::CHAIN_LEVEL)
            .order_by_desc(MarketPriceRow::OBSERVED_ON)
            .to_list()
            .await?;

        let mut summaries: Vec<LevelSummary> = Vec::new();
        for row in rows {
            let chain_level: ChainLevel = row.chain_level.parse()?;
            if summaries.iter().any(|s| s.chain_level == chain_level) {
                continue; // rows are newest first within a level
            }
            summaries.push(LevelSummary {
                chain_level,
                location_level,
                observed_on: row.observed_on,
                avg: row.avg,
                min: row.min,
                max: row.max,
                locations: row.locations,
            });
        }
        Ok(summaries)
    }
}

#[derive(Debug, FromRow)]
struct DailyRow {
    observed_on: NaiveDate,
    avg: f64,
    min: f64,
    max: f64,
    locations: i64,
}

#[derive(Debug, FromRow)]
struct LevelDayRow {
    chain_level: String,
    observed_on: NaiveDate,
    avg: f64,
    min: f64,
    max: f64,
    locations: i64,
}

fn level_order(level: ChainLevel) -> u8 {
    match level {
        ChainLevel::Farmgate => 0,
        ChainLevel::Wholesale => 1,
        ChainLevel::Retail => 2,
    }
}
