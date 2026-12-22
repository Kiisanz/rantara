use chrono::{Duration, NaiveDate};
use rustnx::openapi::JsonSchema;
use serde::{Deserialize, Serialize};
use store::{
    DailyAggregate, LatestMarketPrice, LevelSummary, MarketPriceFilter, StoredMarketPrice,
};

use crate::error::ApiError;

/// Filters for the `/market-prices` endpoints. Dates are `YYYY-MM-DD` (WIB calendar days).
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct MarketPriceQuery {
    /// Commodity code, e.g. `red_chili`.
    #[serde(default)]
    pub commodity: Option<String>,
    /// Variant, e.g. `curly`, `large`, `red`, `green`, `medium`, `standard`.
    #[serde(default)]
    pub variant: Option<String>,
    /// `farmgate`, `wholesale` or `retail`.
    #[serde(default)]
    pub chain_level: Option<String>,
    /// `sp2kp` or `pihps`.
    #[serde(default)]
    pub source: Option<String>,
    /// `market`, `regency` or `province`.
    #[serde(default)]
    pub location_level: Option<String>,
    /// Province name, case-insensitive, e.g. `Jawa Barat`.
    #[serde(default)]
    pub province: Option<String>,
    /// BPS regency/city code, e.g. `3273` (SP2KP rows only).
    #[serde(default)]
    pub region_code: Option<String>,
    /// Part of the location name, case-insensitive.
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    /// Page size; bounds depend on the endpoint.
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

impl MarketPriceQuery {
    pub fn to_filter(&self) -> Result<MarketPriceFilter, ApiError> {
        let filter = MarketPriceFilter {
            commodity: self.commodity.as_deref().map(str::parse).transpose()?,
            variant: non_blank(&self.variant),
            chain_level: self.chain_level.as_deref().map(str::parse).transpose()?,
            source: non_blank(&self.source),
            location_level: self.location_level.as_deref().map(str::parse).transpose()?,
            province: non_blank(&self.province),
            region_code: non_blank(&self.region_code),
            location: non_blank(&self.location),
            from: parse_date("from", self.from.as_deref())?,
            to: parse_date("to", self.to.as_deref())?,
        };
        if let (Some(from), Some(to)) = (filter.from, filter.to)
            && from > to
        {
            return Err(ApiError::BadRequest(
                "'from' must not be after 'to'".to_string(),
            ));
        }
        Ok(filter)
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SpreadQuery {
    pub commodity: String,
    /// Variant, e.g. `curly`; defaults to `standard`.
    #[serde(default)]
    pub variant: Option<String>,
    /// Province name, e.g. `Jawa Barat` or `DKI Jakarta`.
    pub province: String,
    /// Reference day (`YYYY-MM-DD`); defaults to today (WIB).
    #[serde(default)]
    pub date: Option<String>,
    /// How far back to look for each level's latest report; 1..=60, default 14.
    #[serde(default)]
    pub window_days: Option<u32>,
}

pub fn parse_date(name: &str, raw: Option<&str>) -> Result<Option<NaiveDate>, ApiError> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some(value) => NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| ApiError::BadRequest(format!("'{name}' must be a date like 2026-12-22"))),
    }
}

fn non_blank(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct PriceLocationDto {
    /// `market`, `regency` or `province`.
    pub level: String,
    /// The source's own id for this location.
    pub source_ref: String,
    pub name: String,
    pub region_code: Option<String>,
    pub province: Option<String>,
    /// `traditional`, `modern`, `wholesale`, `producer`, ... when known.
    pub market_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct MarketPriceDto {
    pub source: String,
    pub location: PriceLocationDto,
    pub commodity: String,
    pub variant: String,
    /// Label as published by the source.
    pub source_label: String,
    pub chain_level: String,
    pub price: f64,
    pub unit: String,
    /// Calendar day (WIB) the price refers to.
    #[schemars(with = "String")]
    pub observed_on: NaiveDate,
    /// When Rantara first recorded this value (RFC 3339).
    pub first_seen_at: String,
    /// When Rantara last confirmed or updated this value (RFC 3339).
    pub last_seen_at: String,
    /// How often the source changed the value after it was first recorded.
    pub revisions: i32,
}

impl From<StoredMarketPrice> for MarketPriceDto {
    fn from(stored: StoredMarketPrice) -> Self {
        let price = stored.price;
        Self {
            source: price.source,
            location: PriceLocationDto {
                level: price.location.level.to_string(),
                source_ref: price.location.source_ref,
                name: price.location.name,
                region_code: price.location.region_code,
                province: price.location.province,
                market_type: price.location.market_type,
            },
            commodity: price.commodity.into(),
            variant: price.variant,
            source_label: price.source_label,
            chain_level: price.chain_level.to_string(),
            price: price.price,
            unit: price.unit,
            observed_on: price.observed_on,
            first_seen_at: stored.first_seen_at.to_rfc3339(),
            last_seen_at: stored.last_seen_at.to_rfc3339(),
            revisions: stored.revisions,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct FreshnessDto {
    /// Days between `observed_on` and today (WIB).
    pub age_days: i64,
    /// First day of the current run of identical values.
    #[schemars(with = "String")]
    pub unchanged_since: NaiveDate,
    /// Length of that run in days. Long runs usually mean the value is carried forward.
    pub unchanged_days: i64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct LatestMarketPriceDto {
    #[serde(flatten)]
    pub price: MarketPriceDto,
    pub freshness: FreshnessDto,
}

impl LatestMarketPriceDto {
    pub fn new(latest: LatestMarketPrice, today: NaiveDate) -> Self {
        let observed_on = latest.stored.price.observed_on;
        Self {
            freshness: FreshnessDto {
                age_days: (today - observed_on).num_days(),
                unchanged_since: latest.unchanged_since,
                unchanged_days: (observed_on - latest.unchanged_since).num_days() + 1,
            },
            price: latest.stored.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct DailyPriceDto {
    #[schemars(with = "String")]
    pub observed_on: NaiveDate,
    pub avg: f64,
    pub min: f64,
    pub max: f64,
    /// Number of series (locations) reporting that day.
    pub locations: i64,
}

impl From<DailyAggregate> for DailyPriceDto {
    fn from(day: DailyAggregate) -> Self {
        Self {
            observed_on: day.observed_on,
            avg: day.avg,
            min: day.min,
            max: day.max,
            locations: day.locations,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct LevelPriceDto {
    pub chain_level: String,
    /// `regency` (average of regency/city figures) or `province` (fallback).
    pub location_level: String,
    /// Latest reporting day used for this level.
    #[schemars(with = "String")]
    pub observed_on: NaiveDate,
    pub avg: f64,
    pub min: f64,
    pub max: f64,
    /// Number of figures averaged.
    pub locations: i64,
}

impl From<&LevelSummary> for LevelPriceDto {
    fn from(summary: &LevelSummary) -> Self {
        Self {
            chain_level: summary.chain_level.to_string(),
            location_level: summary.location_level.to_string(),
            observed_on: summary.observed_on,
            avg: summary.avg,
            min: summary.min,
            max: summary.max,
            locations: summary.locations,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct MarginDto {
    pub from_level: String,
    pub to_level: String,
    /// `to.avg - from.avg`, IDR/kg.
    pub amount: f64,
    /// `amount / from.avg * 100`.
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SpreadDto {
    pub commodity: String,
    pub variant: String,
    pub province: String,
    #[schemars(with = "String")]
    pub as_of: NaiveDate,
    /// Levels with data, farmgate first.
    pub levels: Vec<LevelPriceDto>,
    pub margins: Vec<MarginDto>,
    /// Set when the levels were reported on different days.
    pub warning: Option<String>,
}

/// Default and bound for `/daily` when no range is given: the last 30 days.
pub fn default_daily_range(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    (today - Duration::days(29), today)
}
