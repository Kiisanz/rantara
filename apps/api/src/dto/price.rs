use rustnx::openapi::JsonSchema;
use serde::{Deserialize, Serialize};
use store::PriceRecord;

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct PriceObservationDto {
    pub source: String,
    pub node_id: String,
    pub commodity: String,
    pub grade: String,
    pub chain_level: String,
    pub price: f64,
    pub unit: String,
    /// RFC 3339 timestamp.
    pub ts: String,
}

impl From<PriceRecord> for PriceObservationDto {
    fn from(record: PriceRecord) -> Self {
        Self {
            source: record.source,
            node_id: record.node_id,
            commodity: record.commodity,
            grade: record.grade,
            chain_level: record.chain_level,
            price: record.price,
            unit: record.unit,
            ts: record.ts.to_rfc3339(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct PricesQuery {
    #[serde(default)]
    pub commodity: Option<String>,
    #[serde(default)]
    pub node: Option<String>,
    /// 1..=500, default 50.
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct LatestPriceQuery {
    pub node: String,
    pub commodity: String,
    /// `farmgate`, `wholesale` (default) or `retail`.
    #[serde(default)]
    pub chain_level: Option<String>,
    /// `A` (default), `B` or `C`.
    #[serde(default)]
    pub grade: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct LatestPriceResponse {
    pub node_id: String,
    pub commodity: String,
    pub chain_level: String,
    pub grade: String,
    pub price: Option<f64>,
}
