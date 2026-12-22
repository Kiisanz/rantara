use domain::CommodityProfile;
use rustnx::openapi::JsonSchema;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct CommodityProfileDto {
    pub commodity: String,
    pub display_name: String,
    pub t_ref_c: f64,
    pub q10: f64,
    pub r_base_pct_per_h: f64,
    pub critical_shelf_life_h: f64,
    pub notes: Option<String>,
}

impl From<CommodityProfile> for CommodityProfileDto {
    fn from(profile: CommodityProfile) -> Self {
        Self {
            commodity: profile.commodity.into(),
            display_name: profile.display_name,
            t_ref_c: profile.t_ref_c,
            q10: profile.q10,
            r_base_pct_per_h: profile.r_base_pct_per_h,
            critical_shelf_life_h: profile.critical_shelf_life_h,
            notes: profile.notes,
        }
    }
}
