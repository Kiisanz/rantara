use std::collections::HashMap;

use chrono::NaiveDate;
use domain::{ChainLevel, CommodityCode};
use sqlx::Row;

use super::records::{COLUMNS, stored_from_row};
use super::{MarketPriceRepository, StoredMarketPrice};
use crate::StoreError;
use crate::repositories::postgres;

/// The newest published price of the series that stands for a network node
/// (`node_price_series`).
#[derive(Debug, Clone, PartialEq)]
pub struct NodePrice {
    pub node_id: String,
    pub stored: StoredMarketPrice,
    /// First day of the run of identical values the newest price belongs to (as far back as
    /// stored data goes), as in `LatestMarketPrice`.
    pub unchanged_since: NaiveDate,
}

impl MarketPriceRepository {
    /// For each node, the newest price of its mapped series for one chain level, observed
    /// within `from..=to`. Nodes without a mapping or without a price in the window are absent.
    ///
    /// Raw SQL: `DISTINCT ON` per node over a join with the mapping table, plus a correlated
    /// subquery for `unchanged_since` (see `latest`).
    pub async fn latest_for_nodes(
        &self,
        node_ids: &[String],
        commodity: &CommodityCode,
        variant: &str,
        chain_level: ChainLevel,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<HashMap<String, NodePrice>, StoreError> {
        let columns = COLUMNS
            .split(", ")
            .map(|column| format!("m.{}", column.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "WITH latest AS ( \
                SELECT DISTINCT ON (s.node_id) s.node_id, {columns} \
                FROM node_price_series s \
                JOIN market_prices m ON m.source = s.source \
                   AND m.location_level = s.location_level \
                   AND m.location_ref = s.location_ref \
                   AND m.chain_level = s.chain_level \
                WHERE s.node_id = ANY($1) AND s.chain_level = $2 \
                  AND m.commodity = $3 AND m.variant = $4 \
                  AND m.observed_on BETWEEN $5 AND $6 \
                ORDER BY s.node_id, m.observed_on DESC \
             ) \
             SELECT l.*, COALESCE(( \
                SELECT min(m.observed_on) FROM market_prices m \
                WHERE m.source = l.source AND m.location_level = l.location_level \
                  AND m.location_ref = l.location_ref \
                  AND m.market_type IS NOT DISTINCT FROM l.market_type \
                  AND m.commodity = l.commodity AND m.variant = l.variant \
                  AND m.chain_level = l.chain_level AND m.observed_on <= l.observed_on \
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
             FROM latest l"
        );
        let rows = sqlx::query(&sql)
            .bind(node_ids)
            .bind(chain_level.to_string())
            .bind(commodity.to_string())
            .bind(variant)
            .bind(from)
            .bind(to)
            .fetch_all(postgres(&self.db)?)
            .await?;
        rows.iter()
            .map(|row| {
                let price = NodePrice {
                    node_id: row.try_get("node_id")?,
                    stored: stored_from_row(row)?,
                    unchanged_since: row.try_get("unchanged_since")?,
                };
                Ok((price.node_id.clone(), price))
            })
            .collect()
    }
}
