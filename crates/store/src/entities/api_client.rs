use chrono::{DateTime, Utc};
use rustnx::data::Entity;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "api_clients")]
pub(crate) struct ApiClientRow {
    #[key]
    pub id: Uuid,
    pub name: String,
    pub plan: String,
    pub key_prefix: String,
    pub key_sha256: String,
    pub created_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}
