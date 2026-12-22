use chrono::NaiveDate;
use rustnx::openapi::JsonSchema;
use serde::{Deserialize, Serialize};
use store::SourceFreshness;

use super::MarketPriceDto;
use crate::services::PriceMove;

/// Filters for `GET /feed`.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct FeedQuery {
    /// Province name, case-insensitive, e.g. `Jawa Barat`.
    #[serde(default)]
    pub province: Option<String>,
    /// Commodity code, e.g. `red_chili`.
    #[serde(default)]
    pub commodity: Option<String>,
    #[serde(default)]
    pub variant: Option<String>,
    /// `market`, `regency` (default) or `province`.
    #[serde(default)]
    pub location_level: Option<String>,
    /// Compare with the price at least this many days earlier (1–30, default 7).
    #[serde(default)]
    pub window_days: Option<u32>,
    /// Smallest move reported, in percent either way (0–100, default 10).
    #[serde(default)]
    pub min_change_pct: Option<f64>,
    /// Most events returned (1–200, default 50).
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Notable changes in recorded prices, plus how current each source is.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct FeedDto {
    /// Today in WIB, the day the feed was computed for.
    #[schemars(with = "String")]
    pub as_of: NaiveDate,
    pub window_days: u32,
    pub min_change_pct: f64,
    pub sources: Vec<SourceFreshnessDto>,
    pub events: Vec<FeedEventDto>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SourceFreshnessDto {
    pub source: String,
    /// Newest day the source's prices refer to.
    #[schemars(with = "String")]
    pub latest_observed_on: NaiveDate,
    /// When a snapshot last recorded the source (RFC 3339).
    pub last_recorded_at: String,
    /// Days between `latest_observed_on` and `as_of`.
    pub age_days: i64,
}

impl SourceFreshnessDto {
    pub fn new(freshness: SourceFreshness, as_of: NaiveDate) -> Self {
        Self {
            age_days: (as_of - freshness.latest_observed_on).num_days(),
            source: freshness.source,
            latest_observed_on: freshness.latest_observed_on,
            last_recorded_at: freshness.last_recorded_at.to_rfc3339(),
        }
    }
}

/// One feed entry. `kind` names the event type; only `price_move` exists so far.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct FeedEventDto {
    pub kind: String,
    /// The series' newest price.
    pub price: MarketPriceDto,
    pub previous_price: f64,
    #[schemars(with = "String")]
    pub previous_on: NaiveDate,
    /// Percent change from `previous_price`.
    pub change_pct: f64,
}

impl From<PriceMove> for FeedEventDto {
    fn from(price_move: PriceMove) -> Self {
        Self {
            kind: "price_move".to_string(),
            price: price_move.current.into(),
            previous_price: price_move.previous_price,
            previous_on: price_move.previous_on,
            change_pct: price_move.change_pct,
        }
    }
}
