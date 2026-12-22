//! Option types bound from configuration sections.

mod ingest;
mod snapshot;
mod weather;

pub use ingest::IngestOptions;
pub use snapshot::SnapshotOptions;
pub use weather::WeatherOptions;
