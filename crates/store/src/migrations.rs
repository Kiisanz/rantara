use std::path::Path;

use rustnx::data::{DbPool, Migrator};

use crate::StoreError;

/// Apply pending SQL migrations from `dir`; returns the ids that were applied.
pub async fn run_migrations(
    pool: DbPool,
    dir: impl AsRef<Path>,
) -> Result<Vec<String>, StoreError> {
    let migrator = Migrator::from_dir(pool, dir)?;
    Ok(migrator.migrate().await?)
}
