use chrono::NaiveDate;
use rustnx::openapi::JsonSchema;
use serde::{Deserialize, Serialize};

use super::MarketPriceDto;
use crate::services::{Anomaly, AnomalyKind};

/// Filters for `GET /anomalies`.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct AnomalyQuery {
    /// Province name, case-insensitive, e.g. `Jawa Barat`.
    #[serde(default)]
    pub province: Option<String>,
    /// Commodity code, e.g. `red_chili`.
    #[serde(default)]
    pub commodity: Option<String>,
    #[serde(default)]
    pub variant: Option<String>,
    /// `market`, `regency` or `province`; all levels when omitted.
    #[serde(default)]
    pub location_level: Option<String>,
    /// `high`, `medium` or `low`: the least severe level returned (default `low`).
    #[serde(default)]
    pub min_severity: Option<String>,
    /// Most anomalies returned (1–200, default 50).
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct AnomaliesDto {
    #[schemars(with = "String")]
    pub as_of: NaiveDate,
    /// Days of history each series was judged against.
    pub baseline_days: u32,
    pub anomalies: Vec<AnomalyDto>,
}

/// One anomaly. Which optional fields are set depends on `kind`:
/// - `price_outlier`: `price`, `baseline_median`, `change_pct`, `robust_z` (absent when the
///   baseline was flat), `peer_change_pct`;
/// - `stale_value`: `price`, `unchanged_days`;
/// - `inverted_chain`: `price` (the lower chain level) and `higher_price`, priced below it;
/// - `late_source`: `source`, `latest_observed_on`, `age_days`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct AnomalyDto {
    pub kind: String,
    /// `high`, `medium` or `low`.
    pub severity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<MarketPriceDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline_median: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub robust_z: Option<f64>,
    /// Median change of the peer series (same commodity, variant, chain level).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer_change_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unchanged_days: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub higher_price: Option<MarketPriceDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub latest_observed_on: Option<NaiveDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age_days: Option<i64>,
}

impl From<Anomaly> for AnomalyDto {
    fn from(anomaly: Anomaly) -> Self {
        let mut dto = Self {
            kind: String::new(),
            severity: anomaly.severity.as_str().to_string(),
            price: anomaly.price.map(Into::into),
            baseline_median: None,
            change_pct: None,
            robust_z: None,
            peer_change_pct: None,
            unchanged_days: None,
            higher_price: None,
            source: None,
            latest_observed_on: None,
            age_days: None,
        };
        match anomaly.kind {
            AnomalyKind::PriceOutlier {
                baseline_median,
                change_pct,
                robust_z,
                peer_change_pct,
            } => {
                dto.kind = "price_outlier".into();
                dto.baseline_median = Some(baseline_median);
                dto.change_pct = Some(change_pct);
                dto.robust_z = robust_z.is_finite().then_some(robust_z);
                dto.peer_change_pct = Some(peer_change_pct);
            }
            AnomalyKind::StaleValue { unchanged_days } => {
                dto.kind = "stale_value".into();
                dto.unchanged_days = Some(unchanged_days);
            }
            AnomalyKind::InvertedChain { higher } => {
                dto.kind = "inverted_chain".into();
                dto.higher_price = Some((*higher).into());
            }
            AnomalyKind::LateSource {
                source,
                latest_observed_on,
                age_days,
            } => {
                dto.kind = "late_source".into();
                dto.source = Some(source);
                dto.latest_observed_on = Some(latest_observed_on);
                dto.age_days = Some(age_days);
            }
        }
        dto
    }
}
