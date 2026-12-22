use chrono::{DateTime, Utc};
use rustnx::data::{Entity, Json};

/// Row of `price_observations`. Writes go through `PriceRepository::insert`, which needs
/// `ON CONFLICT` on the natural key.
#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "price_observations")]
pub(crate) struct PriceObservationRow {
    #[key]
    pub id: i64,
    pub source: String,
    pub node_id: String,
    pub commodity: String,
    pub grade: String,
    pub chain_level: String,
    pub price: f64,
    pub unit: String,
    pub ts: DateTime<Utc>,
    pub provenance: Json<serde_json::Value>,
    pub confidence: f64,
}
