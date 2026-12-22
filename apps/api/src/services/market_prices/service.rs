//! Market price queries for the API, validated and bounded.

use chrono::Duration;
use domain::CommodityCode;
use rustnx::hosting::{DiError, ResolveContext};
use store::MarketPriceRepository;

use super::spread::spread;
use crate::dto::{
    DailyPriceDto, LatestMarketPriceDto, MarketPriceDto, MarketPriceQuery, SpreadDto, SpreadQuery,
    default_daily_range, parse_date,
};
use crate::error::ApiError;
use crate::services::today_wib;

const DEFAULT_LIMIT: i64 = 100;
const MAX_LIMIT: i64 = 1_000;
const MAX_DAILY_DAYS: i64 = 366;
const DEFAULT_SPREAD_WINDOW: u32 = 14;
const MAX_SPREAD_WINDOW: u32 = 60;
const DEFAULT_VARIANT: &str = "standard";

pub struct MarketPriceService {
    prices: MarketPriceRepository,
}

impl MarketPriceService {
    /// DI factory.
    pub fn from_services(ctx: &mut ResolveContext<'_>) -> Result<Self, DiError> {
        Ok(Self {
            prices: (*ctx.get::<MarketPriceRepository>()?).clone(),
        })
    }

    pub async fn list(&self, query: MarketPriceQuery) -> Result<Vec<MarketPriceDto>, ApiError> {
        let filter = query.to_filter()?;
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let offset = query.offset.unwrap_or(0).max(0);
        Ok(self
            .prices
            .search(&filter, limit, offset)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub async fn latest(
        &self,
        query: MarketPriceQuery,
    ) -> Result<Vec<LatestMarketPriceDto>, ApiError> {
        let filter = query.to_filter()?;
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let today = today_wib();
        Ok(self
            .prices
            .latest(&filter, limit)
            .await?
            .into_iter()
            .map(|latest| LatestMarketPriceDto::new(latest, today))
            .collect())
    }

    pub async fn daily(&self, query: MarketPriceQuery) -> Result<Vec<DailyPriceDto>, ApiError> {
        let mut filter = query.to_filter()?;
        if filter.commodity.is_none() {
            return Err(ApiError::BadRequest(
                "'commodity' is required: averaging across commodities is meaningless".to_string(),
            ));
        }
        let (default_from, default_to) = default_daily_range(today_wib());
        let to = filter.to.unwrap_or(default_to);
        let from = filter
            .from
            .unwrap_or_else(|| to.min(default_to) - (default_to - default_from));
        if (to - from).num_days() >= MAX_DAILY_DAYS {
            return Err(ApiError::BadRequest(format!(
                "the range may cover at most {MAX_DAILY_DAYS} days"
            )));
        }
        filter.from = Some(from);
        filter.to = Some(to);
        Ok(self
            .prices
            .daily(&filter)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub async fn spread(&self, query: SpreadQuery) -> Result<SpreadDto, ApiError> {
        let commodity: CommodityCode = query.commodity.parse()?;
        let variant = query
            .variant
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or(DEFAULT_VARIANT)
            .to_string();
        let province = query.province.trim().to_string();
        if province.is_empty() {
            return Err(ApiError::BadRequest("'province' is required".to_string()));
        }
        let window = query.window_days.unwrap_or(DEFAULT_SPREAD_WINDOW);
        if !(1..=MAX_SPREAD_WINDOW).contains(&window) {
            return Err(ApiError::BadRequest(format!(
                "'window_days' must be between 1 and {MAX_SPREAD_WINDOW}"
            )));
        }
        let as_of = parse_date("date", query.date.as_deref())?.unwrap_or_else(today_wib);

        let summaries = self
            .prices
            .level_summaries(&commodity, &variant, &province, as_of, window)
            .await?;
        if summaries.is_empty() {
            return Err(ApiError::NotFound(format!(
                "no regency prices for {commodity} ({variant}) in '{province}' between {} and {as_of}",
                as_of - Duration::days(i64::from(window))
            )));
        }
        Ok(spread(&commodity, &variant, &province, as_of, &summaries))
    }
}
