use serde::Deserialize;

/// `Ingest` section. Relative paths resolve against the content root.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct IngestOptions {
    pub migrations_dir: String,
    /// Source label mappings; `null` uses the mappings embedded in the `ingest` crate.
    pub mappings_path: Option<String>,
}

impl Default for IngestOptions {
    fn default() -> Self {
        Self {
            migrations_dir: "migrations".to_string(),
            mappings_path: None,
        }
    }
}
