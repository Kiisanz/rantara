use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{CommodityCode, Grade, Storage};

/// A physical batch of produce leaving an origin node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lot {
    pub id: Uuid,
    pub commodity: CommodityCode,
    pub grade: Grade,
    pub origin_node: String,
    pub harvest_ts: DateTime<Utc>,
    pub qty_kg: f64,
    pub storage: Storage,
    pub quality0: f64,
}
