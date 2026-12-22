use domain::{CommodityCode, CommodityProfile, DomainError};
use rustnx::data::Entity;
use serde::Serialize;

/// Row of `commodity_profiles`; composite key `(commodity, tenant_id)`.
#[derive(Debug, Clone, PartialEq, Serialize, Entity)]
#[entity(table = "commodity_profiles")]
pub(crate) struct CommodityProfileRow {
    #[key]
    pub commodity: String,
    #[key]
    pub tenant_id: String,
    pub display_name: String,
    pub t_ref_c: f64,
    pub q10: f64,
    pub r_base_pct_per_h: f64,
    pub critical_shelf_life_h: f64,
    pub notes: Option<String>,
}

impl TryFrom<CommodityProfileRow> for CommodityProfile {
    type Error = DomainError;

    fn try_from(row: CommodityProfileRow) -> Result<Self, Self::Error> {
        Ok(Self {
            commodity: CommodityCode::new(row.commodity)?,
            display_name: row.display_name,
            t_ref_c: row.t_ref_c,
            q10: row.q10,
            r_base_pct_per_h: row.r_base_pct_per_h,
            critical_shelf_life_h: row.critical_shelf_life_h,
            notes: row.notes,
        })
    }
}
