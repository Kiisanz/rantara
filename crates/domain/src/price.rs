use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{ChainLevel, CommodityCode, Grade};

/// Where an observation came from and how much it should be trusted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub source: String,
    pub source_ref: Option<String>,
    pub reporter_id: Option<String>,
    pub method: String,
    pub verified: bool,
    pub fetched_at: DateTime<Utc>,
    pub raw_hash: Option<String>,
}

impl Provenance {
    pub fn new(
        source: impl Into<String>,
        method: impl Into<String>,
        fetched_at: DateTime<Utc>,
    ) -> Self {
        Self {
            source: source.into(),
            source_ref: None,
            reporter_id: None,
            method: method.into(),
            verified: false,
            fetched_at,
            raw_hash: None,
        }
    }
}

/// A single observed price; the source name lives in `provenance.source`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceObservation {
    pub node_id: String,
    pub commodity: CommodityCode,
    pub grade: Grade,
    pub chain_level: ChainLevel,
    pub price: f64,
    pub unit: String,
    pub ts: DateTime<Utc>,
    pub provenance: Provenance,
    pub confidence: f64,
}

impl PriceObservation {
    pub fn source(&self) -> &str {
        &self.provenance.source
    }
}
