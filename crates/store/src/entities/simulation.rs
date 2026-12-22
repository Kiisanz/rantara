use chrono::{DateTime, Utc};
use rustnx::data::{Entity, Json};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "simulations")]
pub(crate) struct SimulationRow {
    #[key]
    pub id: Uuid,
    pub lot_id: Option<Uuid>,
    pub request: Json<serde_json::Value>,
    pub response: Json<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}
