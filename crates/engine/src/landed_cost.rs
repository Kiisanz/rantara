//! Supply side: what a lot bought at a farmgate costs per usable kg once delivered.
//!
//! The mirror of [`crate::evaluate`]: instead of the value a lot fetches at a market, the cost
//! of buying it at the origin, hauling it, and losing part of it on the way.

use domain::{CommodityProfile, Grade};
use serde::{Deserialize, Serialize};

use crate::{GradeModel, LotInput, SegmentConditions, spoilage_pct};

/// Terms of one purchase and its haul.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PurchaseInput {
    /// Farmgate price at the origin, IDR/kg.
    pub farmgate_price: f64,
    /// Freight for the whole lot (distance, toll, climb), IDR.
    pub freight_cost: f64,
    /// Loading and unloading for the whole lot, IDR.
    pub handling_cost: f64,
    /// Fraction rejected on receipt, 0.0..=1.0.
    pub reject_rate: f64,
}

/// A lot's cost from farmgate to the buyer's door.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LandedCost {
    pub purchase_cost: f64,
    pub freight_cost: f64,
    pub handling_cost: f64,
    pub total_cost: f64,
    pub spoilage_pct: f64,
    pub arriving_qty_kg: f64,
    /// Arriving weight less rejects: what the buyer can use.
    pub usable_qty_kg: f64,
    pub effective_grade: Grade,
    /// `total_cost / usable_qty_kg`.
    pub landed_cost_per_kg: f64,
    pub elapsed_h: f64,
    pub within_shelf_life: bool,
}

/// Buy `lot` at the farmgate, haul it over `segments`, receive what survives.
pub fn landed_cost(
    profile: &CommodityProfile,
    lot: &LotInput,
    segments: &[SegmentConditions],
    purchase: &PurchaseInput,
    model: &GradeModel,
) -> LandedCost {
    let spoilage_pct = spoilage_pct(profile, segments);
    let elapsed_h: f64 = segments.iter().map(|segment| segment.duration_h).sum();
    let arriving_qty_kg = lot.qty_kg * (1.0 - spoilage_pct / 100.0);
    let usable_qty_kg = arriving_qty_kg * (1.0 - purchase.reject_rate.clamp(0.0, 1.0));
    let purchase_cost = lot.qty_kg * purchase.farmgate_price;
    let total_cost = purchase_cost + purchase.freight_cost + purchase.handling_cost;
    LandedCost {
        purchase_cost,
        freight_cost: purchase.freight_cost,
        handling_cost: purchase.handling_cost,
        total_cost,
        spoilage_pct,
        arriving_qty_kg,
        usable_qty_kg,
        effective_grade: model.effective_grade(lot.grade, spoilage_pct),
        landed_cost_per_kg: if usable_qty_kg > 0.0 {
            total_cost / usable_qty_kg
        } else {
            f64::INFINITY
        },
        elapsed_h,
        within_shelf_life: elapsed_h <= profile.critical_shelf_life_h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{approx, chili_profile, seg};

    fn purchase(freight_cost: f64) -> PurchaseInput {
        PurchaseInput {
            farmgate_price: 40_000.0,
            freight_cost,
            handling_cost: 100_000.0,
            reject_rate: 0.05,
        }
    }

    #[test]
    fn spreads_every_cost_over_the_usable_weight() {
        let lot = LotInput {
            qty_kg: 1000.0,
            grade: Grade::A,
        };
        let result = landed_cost(
            &chili_profile(),
            &lot,
            &[seg(20.0, 0.0, 1.0)],
            &purchase(500_000.0),
            &GradeModel::default(),
        );
        // No time on the road: no spoilage, only rejects.
        approx(result.usable_qty_kg, 950.0, 1e-9);
        approx(result.total_cost, 40_600_000.0, 1e-6);
        approx(result.landed_cost_per_kg, 40_600_000.0 / 950.0, 1e-6);
    }

    #[test]
    fn a_longer_hotter_haul_costs_more_per_usable_kg() {
        let lot = LotInput {
            qty_kg: 1000.0,
            grade: Grade::A,
        };
        let model = GradeModel::default();
        let near = landed_cost(
            &chili_profile(),
            &lot,
            &[seg(22.0, 2.0, 1.0)],
            &purchase(300_000.0),
            &model,
        );
        let far = landed_cost(
            &chili_profile(),
            &lot,
            &[seg(32.0, 10.0, 1.3)],
            &purchase(1_500_000.0),
            &model,
        );
        assert!(far.spoilage_pct > near.spoilage_pct);
        assert!(far.landed_cost_per_kg > near.landed_cost_per_kg);
    }
}
