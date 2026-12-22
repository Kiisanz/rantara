//! Commodity profiles (Q10 spoilage parameters) of the configured tenant.

use rustnx::hosting::{DiError, Options, ResolveContext};
use store::CommodityProfileRepository;

use crate::dto::CommodityProfileDto;
use crate::error::ApiError;
use crate::settings::SimulationOptions;

pub struct CommodityService {
    profiles: CommodityProfileRepository,
    options: Options<SimulationOptions>,
}

impl CommodityService {
    /// DI factory.
    pub fn from_services(ctx: &mut ResolveContext<'_>) -> Result<Self, DiError> {
        Ok(Self {
            profiles: (*ctx.get::<CommodityProfileRepository>()?).clone(),
            options: (*ctx.get::<Options<SimulationOptions>>()?).clone(),
        })
    }

    pub async fn list(&self) -> Result<Vec<CommodityProfileDto>, ApiError> {
        Ok(self
            .profiles
            .list(&self.options.tenant_id)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }
}
