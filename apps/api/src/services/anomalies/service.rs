//! Anomalies over the last weeks of prices, filtered and ranked for the API.

use chrono::Duration;
use rustnx::hosting::{DiError, ResolveContext};
use store::{MarketPriceFilter, MarketPriceRepository};

use super::detect::detect;
use super::model::Severity;
use crate::dto::{AnomaliesDto, AnomalyDto, AnomalyQuery};
use crate::error::ApiError;
use crate::services::today_wib;

/// History each series is judged against.
const BASELINE_DAYS: u32 = 30;
const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;
/// Upper bound on rows scanned.
const MAX_ROWS: i64 = 100_000;

pub struct AnomalyService {
    prices: MarketPriceRepository,
}

impl AnomalyService {
    /// DI factory.
    pub fn from_services(ctx: &mut ResolveContext<'_>) -> Result<Self, DiError> {
        Ok(Self {
            prices: (*ctx.get::<MarketPriceRepository>()?).clone(),
        })
    }

    pub async fn list(&self, query: AnomalyQuery) -> Result<AnomaliesDto, ApiError> {
        let min_severity = match query.min_severity.as_deref() {
            None | Some("low") => Severity::Low,
            Some("medium") => Severity::Medium,
            Some("high") => Severity::High,
            Some(other) => {
                return Err(ApiError::BadRequest(format!(
                    "'min_severity' must be high, medium or low, not '{other}'"
                )));
            }
        };
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let as_of = today_wib();
        let filter = MarketPriceFilter {
            commodity: query.commodity.as_deref().map(str::parse).transpose()?,
            variant: query.variant.clone().filter(|v| !v.trim().is_empty()),
            location_level: query
                .location_level
                .as_deref()
                .map(str::parse)
                .transpose()?,
            province: query.province.clone().filter(|p| !p.trim().is_empty()),
            from: Some(as_of - Duration::days(i64::from(BASELINE_DAYS))),
            ..MarketPriceFilter::default()
        };
        let rows = self.prices.search(&filter, MAX_ROWS, 0).await?;
        let sources = self.prices.source_freshness().await?;

        let anomalies = detect(rows, &sources, as_of)
            .into_iter()
            .filter(|anomaly| anomaly.severity <= min_severity)
            .take(limit)
            .map(AnomalyDto::from)
            .collect();
        Ok(AnomaliesDto {
            as_of,
            baseline_days: BASELINE_DAYS,
            anomalies,
        })
    }
}
