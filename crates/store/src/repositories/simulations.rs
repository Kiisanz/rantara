use chrono::Utc;
use rustnx::data::{DbContext, Json};
use uuid::Uuid;

use crate::StoreError;
use crate::entities::SimulationRow;

/// Audit log of simulation requests and their responses.
#[derive(Clone)]
pub struct SimulationRepository {
    db: DbContext,
}

impl SimulationRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }

    pub async fn insert(
        &self,
        id: Uuid,
        request: &serde_json::Value,
        response: &serde_json::Value,
    ) -> Result<(), StoreError> {
        self.db.set::<SimulationRow>().add(&SimulationRow {
            id,
            lot_id: None,
            request: Json(request.clone()),
            response: Json(response.clone()),
            created_at: Utc::now(),
        });
        self.db.save_changes().await?;
        Ok(())
    }
}
