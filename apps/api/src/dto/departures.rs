use chrono::{NaiveDate, NaiveDateTime};
use rustnx::openapi::JsonSchema;
use serde::{Deserialize, Serialize};

use super::EvaluationDto;

fn default_grade() -> String {
    "A".to_string()
}

/// A lot to value at every departure hour over a span, to find when leaving pays best.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct DepartureSweepRequest {
    pub commodity: String,
    #[serde(default)]
    pub variant: Option<String>,
    #[serde(default = "default_grade")]
    pub grade: String,
    pub qty_kg: f64,
    /// First local (WIB) departure, `YYYY-MM-DDTHH:MM:SS`; defaults to the next full hour.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub from: Option<NaiveDateTime>,
    /// Hourly departures to value, 1..=48; defaults to 24.
    #[serde(default)]
    pub hours: Option<u8>,
    /// Restrict evaluation to these corridor ids.
    #[serde(default)]
    pub corridors: Option<Vec<String>>,
    /// Restrict evaluation to corridors from this production area (node id, see `GET
    /// /api/v1/nodes`): "where should I sell from here?".
    #[serde(default)]
    pub origin: Option<String>,
    /// Restrict evaluation to corridors into this market (node id): "where does supply for
    /// this market come from?".
    #[serde(default)]
    pub destination: Option<String>,
    /// Corridors listed per departure, best first; default all.
    #[serde(default)]
    pub top: Option<u16>,
}

/// One corridor at one departure, the figures that change with the hour.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct DepartureCorridorDto {
    pub corridor_id: String,
    pub net_per_kg: f64,
    /// Local (WIB) arrival, `YYYY-MM-DDTHH:MM`.
    pub arrives_at: Option<String>,
    pub wait_h: f64,
    pub rain_delay_min: f64,
    /// Percent off the price for arriving after the market's main trading hours.
    pub peak_discount_pct: f64,
    pub spoilage_pct: f64,
    pub effective_grade: String,
}

impl From<&EvaluationDto> for DepartureCorridorDto {
    fn from(evaluation: &EvaluationDto) -> Self {
        Self {
            corridor_id: evaluation.corridor_id.clone(),
            net_per_kg: evaluation.net_per_kg,
            arrives_at: evaluation.arrives_at.clone(),
            wait_h: evaluation.wait_h,
            rain_delay_min: evaluation.rain_delay_min,
            peak_discount_pct: evaluation.peak_discount_pct,
            spoilage_pct: evaluation.spoilage_pct,
            effective_grade: evaluation.effective_grade.clone(),
        }
    }
}

/// Every priced corridor for one departure hour, best first.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct DepartureOptionDto {
    /// Local (WIB) departure, `YYYY-MM-DDTHH:MM`.
    pub departs_at: String,
    pub corridors: Vec<DepartureCorridorDto>,
}

/// Consecutive departures whose best value is within the tolerance of the best hour.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct DepartureWindowDto {
    /// First and last departure in the window, local (WIB) `YYYY-MM-DDTHH:MM`.
    pub starts_at: String,
    pub ends_at: String,
    /// The single best departure and its best corridor.
    pub best_departs_at: String,
    pub best_corridor_id: String,
    pub net_per_kg: f64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct DepartureSweepResponse {
    pub commodity: String,
    pub variant: String,
    pub qty_kg: f64,
    #[schemars(with = "String")]
    pub as_of: NaiveDate,
    /// `Simulation:BestWindowTolerancePct`.
    pub window_tolerance_pct: f64,
    pub options: Vec<DepartureOptionDto>,
    /// Absent when no departure could be priced.
    pub best_window: Option<DepartureWindowDto>,
}
