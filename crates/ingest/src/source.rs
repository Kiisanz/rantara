use chrono::{DateTime, Utc};
use domain::PriceObservation;

use crate::{IngestError, SourceMappings};

/// A price source that normalizes a raw payload into canonical observations.
pub trait PriceSource {
    /// Stable source name stored in provenance, e.g. `bapanas`.
    fn name(&self) -> &'static str;

    /// Parse `input`; rows whose labels have no mapping are skipped, malformed rows are errors.
    /// `fallback_ts` is used for rows without a timestamp.
    fn parse(
        &self,
        input: &str,
        mappings: &SourceMappings,
        fallback_ts: DateTime<Utc>,
    ) -> Result<Vec<PriceObservation>, IngestError>;
}
