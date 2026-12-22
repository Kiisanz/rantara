use std::cmp::Ordering;

use domain::CommodityProfile;

use crate::{DestinationInput, Evaluation, GradeModel, LotInput, SegmentConditions, evaluate};

/// Sort evaluations by net value, highest first. NaN values sort last.
pub fn sort_by_net_value<T>(items: &mut [T], net_value: impl Fn(&T) -> f64) {
    items.sort_by(|a, b| {
        net_value(b)
            .partial_cmp(&net_value(a))
            .unwrap_or(Ordering::Equal)
    });
}

/// Evaluate and rank destinations by net value (descending).
pub fn rank(
    profile: &CommodityProfile,
    lot: &LotInput,
    candidates: &[(DestinationInput, Vec<SegmentConditions>)],
    model: &GradeModel,
) -> Vec<Evaluation> {
    let mut results: Vec<Evaluation> = candidates
        .iter()
        .map(|(destination, segments)| evaluate(profile, lot, segments, destination, model))
        .collect();
    sort_by_net_value(&mut results, |evaluation| evaluation.net_value);
    results
}

#[cfg(test)]
mod tests {
    use domain::Grade;

    use super::*;
    use crate::test_support::{chili_profile, seg};

    fn destination(id: &str, price: f64, freight: f64) -> DestinationInput {
        DestinationInput {
            node_id: id.into(),
            name: id.into(),
            market_price: price,
            freight_cost: freight,
            queue_cost: 100_000.0,
            handling_cost: 50_000.0,
            reject_rate: 0.05,
        }
    }

    #[test]
    fn rank_orders_by_net_value_descending() {
        let lot = LotInput {
            qty_kg: 1000.0,
            grade: Grade::A,
        };
        let segments = vec![seg(20.0, 4.0, 1.0)];
        let ranked = rank(
            &chili_profile(),
            &lot,
            &[
                (
                    destination("caringin", 15_000.0, 500_000.0),
                    segments.clone(),
                ),
                (destination("kramat_jati", 20_000.0, 1_000_000.0), segments),
            ],
            &GradeModel::default(),
        );
        assert_eq!(ranked[0].destination_id, "kramat_jati");
        assert!(ranked[0].net_value > ranked[1].net_value);
    }
}
