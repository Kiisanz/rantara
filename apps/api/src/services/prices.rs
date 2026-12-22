//! Price observations recorded per network node (the older, node-level price store).

use domain::{ChainLevel, CommodityCode, Grade};
use rustnx::hosting::{DiError, ResolveContext};
use store::{PriceFilter, PriceRepository};

use crate::dto::{LatestPriceQuery, LatestPriceResponse, PriceObservationDto, PricesQuery};
use crate::error::ApiError;

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 500;

pub struct PriceService {
    prices: PriceRepository,
}

impl PriceService {
    /// DI factory.
    pub fn from_services(ctx: &mut ResolveContext<'_>) -> Result<Self, DiError> {
        Ok(Self {
            prices: (*ctx.get::<PriceRepository>()?).clone(),
        })
    }

    pub async fn recent(&self, query: PricesQuery) -> Result<Vec<PriceObservationDto>, ApiError> {
        let filter = PriceFilter {
            commodity: query
                .commodity
                .as_deref()
                .map(str::parse::<CommodityCode>)
                .transpose()?,
            node_id: query.node,
            limit: query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
        };
        Ok(self
            .prices
            .recent(&filter)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub async fn latest(&self, query: LatestPriceQuery) -> Result<LatestPriceResponse, ApiError> {
        let commodity: CommodityCode = query.commodity.parse()?;
        let chain_level = match query.chain_level.as_deref() {
            Some(raw) => raw.parse::<ChainLevel>()?,
            None => ChainLevel::Wholesale,
        };
        let grade = match query.grade.as_deref() {
            Some(raw) => raw.parse::<Grade>()?,
            None => Grade::A,
        };
        let price = self
            .prices
            .latest(&query.node, &commodity, chain_level, grade)
            .await?;
        Ok(LatestPriceResponse {
            node_id: query.node,
            commodity: commodity.into(),
            chain_level: chain_level.to_string(),
            grade: grade.to_string(),
            price,
        })
    }
}
