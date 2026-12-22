use std::collections::HashMap;

use chrono::{DateTime, Utc};
use domain::{ChainLevel, CommodityCode, Grade, PriceObservation};
use rustnx::data::DbContext;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use super::postgres;
use crate::StoreError;
use crate::entities::PriceObservationRow;

/// Stored price observation as returned to readers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceRecord {
    pub source: String,
    pub node_id: String,
    pub commodity: String,
    pub grade: String,
    pub chain_level: String,
    pub price: f64,
    pub unit: String,
    pub ts: DateTime<Utc>,
}

/// Optional filters for [`PriceRepository::recent`].
#[derive(Debug, Clone, Default)]
pub struct PriceFilter {
    pub commodity: Option<CommodityCode>,
    pub node_id: Option<String>,
    pub limit: i64,
}

/// Price observations (append-only, idempotent on the natural key).
#[derive(Clone)]
pub struct PriceRepository {
    db: DbContext,
}

impl PriceRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }

    /// Insert an observation; duplicates of `(source, node, commodity, grade, level, ts)` are
    /// ignored. Returns `true` when a row was written.
    ///
    /// Raw SQL: the built-in `upsert` conflicts on the primary key only, and this needs
    /// `ON CONFLICT DO NOTHING` on the natural key plus the affected-row count.
    pub async fn insert(&self, observation: &PriceObservation) -> Result<bool, StoreError> {
        let provenance = serde_json::to_value(&observation.provenance)
            .map_err(|error| StoreError::InvalidData(error.to_string()))?;
        let result = sqlx::query(
            "INSERT INTO price_observations \
                (source, node_id, commodity, grade, chain_level, price, unit, ts, provenance, confidence) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (source, node_id, commodity, grade, chain_level, ts) DO NOTHING",
        )
        .bind(observation.source())
        .bind(&observation.node_id)
        .bind(observation.commodity.as_str())
        .bind(observation.grade.as_str())
        .bind(observation.chain_level.as_str())
        .bind(observation.price)
        .bind(&observation.unit)
        .bind(observation.ts)
        .bind(provenance)
        .bind(observation.confidence)
        .execute(postgres(&self.db)?)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Latest price for one node.
    pub async fn latest(
        &self,
        node_id: &str,
        commodity: &CommodityCode,
        chain_level: ChainLevel,
        grade: Grade,
    ) -> Result<Option<f64>, StoreError> {
        let row = self
            .db
            .set::<PriceObservationRow>()
            .query()
            .filter(PriceObservationRow::NODE_ID.eq(node_id.to_string()))
            .filter(PriceObservationRow::COMMODITY.eq(commodity.as_str().to_string()))
            .filter(PriceObservationRow::CHAIN_LEVEL.eq(chain_level.as_str().to_string()))
            .filter(PriceObservationRow::GRADE.eq(grade.as_str().to_string()))
            .order_by_desc(PriceObservationRow::TS)
            .as_no_tracking()
            .first_or_default()
            .await?;
        Ok(row.map(|row| row.price))
    }

    /// Latest price per node for many nodes in one query; nodes without a price are absent.
    /// Raw SQL: `DISTINCT ON` picks the newest row per node in the database, which the fluent
    /// builder cannot express (the alternative loads every node's full history).
    pub async fn latest_for_nodes(
        &self,
        node_ids: &[String],
        commodity: &CommodityCode,
        chain_level: ChainLevel,
        grade: Grade,
    ) -> Result<HashMap<String, f64>, StoreError> {
        if node_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = sqlx::query(
            "SELECT DISTINCT ON (node_id) node_id, price FROM price_observations \
             WHERE node_id = ANY($1) AND commodity = $2 AND chain_level = $3 AND grade = $4 \
             ORDER BY node_id, ts DESC",
        )
        .bind(node_ids)
        .bind(commodity.as_str())
        .bind(chain_level.as_str())
        .bind(grade.as_str())
        .fetch_all(postgres(&self.db)?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get("node_id"), row.get("price")))
            .collect())
    }

    /// Most recent observations first.
    pub async fn recent(&self, filter: &PriceFilter) -> Result<Vec<PriceRecord>, StoreError> {
        let mut query = self.db.set::<PriceObservationRow>().query();
        if let Some(commodity) = &filter.commodity {
            query = query.filter(PriceObservationRow::COMMODITY.eq(commodity.as_str().to_string()));
        }
        if let Some(node_id) = &filter.node_id {
            query = query.filter(PriceObservationRow::NODE_ID.eq(node_id.clone()));
        }
        let rows = query
            .order_by_desc(PriceObservationRow::TS)
            .then_by(PriceObservationRow::COMMODITY)
            .then_by(PriceObservationRow::NODE_ID)
            .take(u64::try_from(filter.limit.max(1)).unwrap_or(1))
            .as_no_tracking()
            .to_list()
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| PriceRecord {
                source: row.source,
                node_id: row.node_id,
                commodity: row.commodity,
                grade: row.grade,
                chain_level: row.chain_level,
                price: row.price,
                unit: row.unit,
                ts: row.ts,
            })
            .collect())
    }
}
