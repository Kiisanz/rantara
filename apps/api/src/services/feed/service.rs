//! The feed for the API: validated query, recent rows, moves and source freshness.

use chrono::Duration;
use domain::LocationLevel;
use rustnx::hosting::{DiError, ResolveContext};
use store::{MarketPriceFilter, MarketPriceRepository};

use super::moves::price_moves;
use crate::dto::{FeedDto, FeedEventDto, FeedQuery, SourceFreshnessDto};
use crate::error::ApiError;
use crate::services::today_wib;

const DEFAULT_WINDOW_DAYS: u32 = 7;
const MAX_WINDOW_DAYS: u32 = 30;
const DEFAULT_MIN_CHANGE_PCT: f64 = 10.0;
const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;
/// Extra days loaded before the window so a baseline exists despite weekends and gaps.
const BASELINE_SLACK_DAYS: i64 = 7;
/// Upper bound on rows scanned for one feed.
const MAX_ROWS: i64 = 50_000;

pub struct FeedService {
    prices: MarketPriceRepository,
}

impl FeedService {
    /// DI factory.
    pub fn from_services(ctx: &mut ResolveContext<'_>) -> Result<Self, DiError> {
        Ok(Self {
            prices: (*ctx.get::<MarketPriceRepository>()?).clone(),
        })
    }

    pub async fn feed(&self, query: FeedQuery) -> Result<FeedDto, ApiError> {
        let window_days = query.window_days.unwrap_or(DEFAULT_WINDOW_DAYS);
        if !(1..=MAX_WINDOW_DAYS).contains(&window_days) {
            return Err(ApiError::BadRequest(format!(
                "'window_days' must be between 1 and {MAX_WINDOW_DAYS}"
            )));
        }
        let min_change_pct = query.min_change_pct.unwrap_or(DEFAULT_MIN_CHANGE_PCT);
        if !(0.0..=100.0).contains(&min_change_pct) {
            return Err(ApiError::BadRequest(
                "'min_change_pct' must be between 0 and 100".to_string(),
            ));
        }
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let as_of = today_wib();
        let from = as_of - Duration::days(i64::from(window_days) + BASELINE_SLACK_DAYS);

        let filter = MarketPriceFilter {
            commodity: query.commodity.as_deref().map(str::parse).transpose()?,
            variant: query.variant.clone().filter(|v| !v.trim().is_empty()),
            location_level: Some(
                query
                    .location_level
                    .as_deref()
                    .map(str::parse)
                    .transpose()?
                    .unwrap_or(LocationLevel::Regency),
            ),
            province: query.province.clone().filter(|p| !p.trim().is_empty()),
            from: Some(from),
            ..MarketPriceFilter::default()
        };

        let rows = self.prices.search(&filter, MAX_ROWS, 0).await?;
        let events: Vec<FeedEventDto> = price_moves(rows, window_days, min_change_pct)
            .into_iter()
            .take(limit)
            .map(Into::into)
            .collect();
        let sources = self
            .prices
            .source_freshness()
            .await?
            .into_iter()
            .map(|freshness| SourceFreshnessDto::new(freshness, as_of))
            .collect();

        Ok(FeedDto {
            as_of,
            window_days,
            min_change_pct,
            sources,
            events,
        })
    }
}
