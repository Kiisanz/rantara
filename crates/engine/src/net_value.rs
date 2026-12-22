use domain::{CommodityProfile, Grade};
use serde::{Deserialize, Serialize};

use crate::{GradeModel, SegmentConditions, spoilage_pct};

/// The lot as the engine needs it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LotInput {
    pub qty_kg: f64,
    pub grade: Grade,
}

/// A candidate destination market with its commercial terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DestinationInput {
    pub node_id: String,
    pub name: String,
    /// Market price in IDR/kg for grade A.
    pub market_price: f64,
    /// Total freight cost in IDR.
    pub freight_cost: f64,
    /// Total queue/waiting cost in IDR.
    pub queue_cost: f64,
    /// Total handling/loading cost in IDR.
    pub handling_cost: f64,
    /// Expected reject fraction at arrival, 0.0..=1.0.
    pub reject_rate: f64,
}

/// Full, auditable evaluation of one lot to one destination.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    pub destination_id: String,
    pub destination_name: String,
    pub net_value: f64,
    pub gross_value: f64,
    pub arriving_qty_kg: f64,
    pub spoilage_pct: f64,
    pub spoilage_weight_kg: f64,
    pub effective_grade: Grade,
    pub grade_factor: f64,
    pub unit_price_effective: f64,
    pub reject_loss: f64,
    pub freight_cost: f64,
    pub queue_cost: f64,
    pub handling_cost: f64,
    pub total_cost: f64,
    pub elapsed_h: f64,
    pub within_shelf_life: bool,
    pub shelf_life_remaining_h: f64,
    pub assumptions: Vec<String>,
}

/// Evaluate one lot -> one destination under the v0 model.
pub fn evaluate(
    profile: &CommodityProfile,
    lot: &LotInput,
    segments: &[SegmentConditions],
    destination: &DestinationInput,
    model: &GradeModel,
) -> Evaluation {
    let spoilage_pct = spoilage_pct(profile, segments);
    let elapsed_h: f64 = segments.iter().map(|segment| segment.duration_h).sum();

    let arriving_qty_kg = lot.qty_kg * (1.0 - spoilage_pct / 100.0);
    let spoilage_weight_kg = lot.qty_kg - arriving_qty_kg;

    let effective_grade = model.effective_grade(lot.grade, spoilage_pct);
    let grade_factor = model.price_factor(effective_grade);
    let unit_price_effective = destination.market_price * grade_factor;

    let reject_rate = destination.reject_rate.clamp(0.0, 1.0);
    let gross_before_reject = arriving_qty_kg * unit_price_effective;
    let reject_loss = gross_before_reject * reject_rate;
    let gross_value = gross_before_reject - reject_loss;

    let total_cost = destination.freight_cost + destination.queue_cost + destination.handling_cost;
    let net_value = gross_value - total_cost;

    let shelf_life_remaining_h = profile.critical_shelf_life_h - elapsed_h;
    let within_shelf_life = shelf_life_remaining_h >= 0.0;

    let assumptions = vec![
        format!(
            "spoilage Q10: r_base={}%/h, Q10={}, T_ref={}C ({} segment(s), {:.2}h total)",
            profile.r_base_pct_per_h,
            profile.q10,
            profile.t_ref_c,
            segments.len(),
            elapsed_h
        ),
        format!(
            "grade model: A={}, B={}, C={}; A->B at {}% spoilage, B->C at {}%",
            model.a_factor,
            model.b_factor,
            model.c_factor,
            model.a_to_b_spoilage_pct,
            model.b_to_c_spoilage_pct
        ),
        format!(
            "reject_rate={reject_rate} applied to gross; freight={}, queue={}, handling={} IDR",
            destination.freight_cost, destination.queue_cost, destination.handling_cost
        ),
        format!(
            "critical shelf life {}h vs elapsed {elapsed_h:.2}h -> {}",
            profile.critical_shelf_life_h,
            if within_shelf_life {
                "within"
            } else {
                "EXCEEDED"
            }
        ),
    ];

    Evaluation {
        destination_id: destination.node_id.clone(),
        destination_name: destination.name.clone(),
        net_value,
        gross_value,
        arriving_qty_kg,
        spoilage_pct,
        spoilage_weight_kg,
        effective_grade,
        grade_factor,
        unit_price_effective,
        reject_loss,
        freight_cost: destination.freight_cost,
        queue_cost: destination.queue_cost,
        handling_cost: destination.handling_cost,
        total_cost,
        elapsed_h,
        within_shelf_life,
        shelf_life_remaining_h,
        assumptions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{approx, chili_profile, seg};

    #[test]
    fn net_value_matches_hand_calculation() {
        let lot = LotInput {
            qty_kg: 1000.0,
            grade: Grade::A,
        };
        let destination = DestinationInput {
            node_id: "kramat_jati".into(),
            name: "Kramat Jati Wholesale Market".into(),
            market_price: 20_000.0,
            freight_cost: 1_000_000.0,
            queue_cost: 200_000.0,
            handling_cost: 100_000.0,
            reject_rate: 0.05,
        };
        let eval = evaluate(
            &chili_profile(),
            &lot,
            &[seg(20.0, 4.0, 1.0)],
            &destination,
            &GradeModel::default(),
        );
        // spoilage 0.72% -> arriving 992.8 kg
        approx(eval.spoilage_pct, 0.72, 1e-9);
        approx(eval.arriving_qty_kg, 992.8, 1e-6);
        // 992.8 * 20000 = 19,856,000; * 0.95 = 18,863,200; - 1,300,000 = 17,563,200
        approx(eval.gross_value, 18_863_200.0, 1e-3);
        approx(eval.total_cost, 1_300_000.0, 1e-6);
        approx(eval.net_value, 17_563_200.0, 1e-3);
        assert!(eval.within_shelf_life);
        assert!(!eval.assumptions.is_empty());
    }
}
