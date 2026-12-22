use chrono::{DateTime, Utc};
use rustnx::data::DbContext;
use sqlx::Row;

use super::postgres;
use crate::StoreError;

/// Distinct source responses, deduplicated on `(source, request_key, content_sha256)`.
#[derive(Clone)]
pub struct RawPayloadRepository {
    db: DbContext,
}

impl RawPayloadRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }

    /// Store a payload, or touch `last_fetched_at` when the same content was seen before.
    /// Returns the payload id either way.
    pub async fn save(
        &self,
        source: &str,
        request_key: &str,
        content_sha256: &str,
        content: &serde_json::Value,
        fetched_at: DateTime<Utc>,
    ) -> Result<i64, StoreError> {
        let row = sqlx::query(
            "INSERT INTO raw_payloads \
                (source, request_key, content_sha256, content, first_fetched_at, last_fetched_at) \
             VALUES ($1, $2, $3, $4, $5, $5) \
             ON CONFLICT (source, request_key, content_sha256) \
             DO UPDATE SET last_fetched_at = EXCLUDED.last_fetched_at \
             RETURNING id",
        )
        .bind(source)
        .bind(request_key)
        .bind(content_sha256)
        .bind(content)
        .bind(fetched_at)
        .fetch_one(postgres(&self.db)?)
        .await?;
        Ok(row.try_get("id")?)
    }
}
