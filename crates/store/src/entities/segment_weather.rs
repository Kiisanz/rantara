use chrono::{DateTime, Utc};
use rustnx::data::Entity;

/// Row of `segment_weather`. Writes go through `RouteConditionsRepository::upsert_forecasts`
/// (natural-key `ON CONFLICT`).
#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "segment_weather")]
pub(crate) struct SegmentWeatherRow {
    #[key]
    pub from_node: String,
    #[key]
    pub to_node: String,
    #[key]
    pub valid_at: DateTime<Utc>,
    pub temp_c: f64,
    pub precip_mm: Option<f64>,
    pub precip_prob_pct: Option<f64>,
    pub source: String,
    pub fetched_at: DateTime<Utc>,
}
