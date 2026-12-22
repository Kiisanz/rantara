//! Deterministic, auditable simulation engine: Q10 spoilage, net value, and arbitrage ranking.
//!
//! This crate is intentionally pure: no I/O, no database, no clock. Every number it returns is a
//! function of its inputs, and every assumption is surfaced in the output.

mod grade_model;
mod landed_cost;
mod net_value;
mod peak;
mod price_check;
mod ranking;
mod schedule;
mod spoilage;

pub use grade_model::GradeModel;
pub use landed_cost::{LandedCost, PurchaseInput, landed_cost};
pub use net_value::{DestinationInput, Evaluation, LotInput, evaluate};
pub use peak::PeakWindow;
pub use price_check::{PriceCheck, PriceIssue, median};
pub use ranking::{rank, sort_by_net_value};
pub use schedule::UnloadingWindow;
pub use spoilage::{SegmentConditions, spoilage_pct};

#[cfg(test)]
pub(crate) mod test_support {
    use domain::{CommodityCode, CommodityProfile};

    use crate::SegmentConditions;

    pub fn chili_profile() -> CommodityProfile {
        CommodityProfile {
            commodity: CommodityCode::new("red_chili").unwrap(),
            display_name: "Red chili".into(),
            t_ref_c: 20.0,
            q10: 2.5,
            r_base_pct_per_h: 0.18,
            critical_shelf_life_h: 48.0,
            notes: None,
        }
    }

    pub fn seg(temp_c: f64, duration_h: f64, road_factor: f64) -> SegmentConditions {
        SegmentConditions {
            temp_c,
            duration_h,
            road_factor,
        }
    }

    pub fn approx(actual: f64, expected: f64, eps: f64) {
        assert!(
            (actual - expected).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }
}
