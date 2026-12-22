use domain::{CommodityCode, CommodityProfile};
use rustnx::data::DbContext;

use crate::StoreError;
use crate::entities::CommodityProfileRow;

/// Commodity catalog and Q10 spoilage profiles (tenant `""` holds the defaults).
#[derive(Clone)]
pub struct CommodityProfileRepository {
    db: DbContext,
}

impl CommodityProfileRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }

    pub async fn find(
        &self,
        commodity: &CommodityCode,
        tenant_id: &str,
    ) -> Result<Option<CommodityProfile>, StoreError> {
        let rows = self
            .db
            .set::<CommodityProfileRow>()
            .query()
            .filter(CommodityProfileRow::COMMODITY.eq(commodity.as_str().to_string()))
            .filter(CommodityProfileRow::TENANT_ID.eq(tenant_id.to_string()))
            .as_no_tracking()
            .to_list()
            .await?;
        match rows.into_iter().next() {
            Some(row) => Ok(Some(row.try_into()?)),
            None => Ok(None),
        }
    }

    pub async fn list(&self, tenant_id: &str) -> Result<Vec<CommodityProfile>, StoreError> {
        let rows = self
            .db
            .set::<CommodityProfileRow>()
            .query()
            .filter(CommodityProfileRow::TENANT_ID.eq(tenant_id.to_string()))
            .as_no_tracking()
            .to_list()
            .await?;
        let mut profiles = rows
            .into_iter()
            .map(CommodityProfile::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        profiles.sort_by(|a, b| a.commodity.cmp(&b.commodity));
        Ok(profiles)
    }
}
