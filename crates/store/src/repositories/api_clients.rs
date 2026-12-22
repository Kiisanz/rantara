use chrono::{DateTime, Utc};
use rustnx::data::DbContext;
use uuid::Uuid;

use crate::StoreError;
use crate::api_keys::IssuedApiKey;
use crate::entities::ApiClientRow;

/// An API client without its key digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiClient {
    pub id: Uuid,
    pub name: String,
    pub plan: String,
    pub key_prefix: String,
    pub created_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

/// An active client with the digest needed to verify a presented key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiClientCredential {
    pub client: ApiClient,
    pub key_sha256: String,
}

impl From<ApiClientRow> for ApiClientCredential {
    fn from(row: ApiClientRow) -> Self {
        Self {
            key_sha256: row.key_sha256,
            client: ApiClient {
                id: row.id,
                name: row.name,
                plan: row.plan,
                key_prefix: row.key_prefix,
                created_at: row.created_at,
                revoked_at: row.revoked_at,
            },
        }
    }
}

#[derive(Clone)]
pub struct ApiClientRepository {
    db: DbContext,
}

impl ApiClientRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }

    /// Create a client and its key. The returned plaintext key is not recoverable later.
    pub async fn create(
        &self,
        name: &str,
        plan: &str,
    ) -> Result<(ApiClient, IssuedApiKey), StoreError> {
        let key = IssuedApiKey::generate();
        let row = ApiClientRow {
            id: Uuid::new_v4(),
            name: name.to_string(),
            plan: plan.to_string(),
            key_prefix: key.prefix.clone(),
            key_sha256: key.sha256.clone(),
            created_at: Utc::now(),
            revoked_at: None,
        };
        self.db.set::<ApiClientRow>().add(&row);
        self.db.save_changes().await?;
        Ok((ApiClientCredential::from(row).client, key))
    }

    /// The non-revoked client owning `prefix`.
    pub async fn find_active_by_prefix(
        &self,
        prefix: &str,
    ) -> Result<Option<ApiClientCredential>, StoreError> {
        let row = self
            .db
            .set::<ApiClientRow>()
            .query()
            .filter(ApiClientRow::KEY_PREFIX.eq(prefix.to_string()))
            .filter(ApiClientRow::REVOKED_AT.is_null())
            .as_no_tracking()
            .first_or_default()
            .await?;
        Ok(row.map(ApiClientCredential::from))
    }

    pub async fn list(&self) -> Result<Vec<ApiClient>, StoreError> {
        let rows = self
            .db
            .set::<ApiClientRow>()
            .query()
            .order_by(ApiClientRow::CREATED_AT)
            .as_no_tracking()
            .to_list()
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| ApiClientCredential::from(row).client)
            .collect())
    }

    /// Revoke the active key with `prefix`. Returns `false` when there was none.
    pub async fn revoke(&self, prefix: &str) -> Result<bool, StoreError> {
        let now = Utc::now();
        let updated = self
            .db
            .set::<ApiClientRow>()
            .query()
            .filter(ApiClientRow::KEY_PREFIX.eq(prefix.to_string()))
            .filter(ApiClientRow::REVOKED_AT.is_null())
            .execute_update(|set| {
                set.set(ApiClientRow::REVOKED_AT, now);
            })
            .await?;
        Ok(updated > 0)
    }
}
