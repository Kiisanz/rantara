use domain::CommodityProfile;
use serde::{Deserialize, Serialize};

/// One corridor segment reduced to what the v0 spoilage model needs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SegmentConditions {
    pub temp_c: f64,
    pub duration_h: f64,
    pub road_factor: f64,
}

/// Cumulative spoilage percentage over a sequence of corridor segments:
///
/// `S_total = Σ r_base * Q10^((T_i - T_ref) / 10) * f_road,i * Δt_i`, clamped to `0..=100`.
pub fn spoilage_pct(profile: &CommodityProfile, segments: &[SegmentConditions]) -> f64 {
    let total: f64 = segments
        .iter()
        .map(|segment| {
            profile.r_base_pct_per_h
                * profile.q10.powf((segment.temp_c - profile.t_ref_c) / 10.0)
                * segment.road_factor
                * segment.duration_h
        })
        .sum();
    total.clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{approx, chili_profile, seg};

    #[test]
    fn spoilage_at_reference_temp_is_linear() {
        // 0.18%/h * 1.0 * 1.0 * 4h = 0.72%
        approx(
            spoilage_pct(&chili_profile(), &[seg(20.0, 4.0, 1.0)]),
            0.72,
            1e-9,
        );
    }

    #[test]
    fn spoilage_scales_by_q10_per_10c() {
        // 0.18 * 2.5 * 1.0 * 4 = 1.8%
        approx(
            spoilage_pct(&chili_profile(), &[seg(30.0, 4.0, 1.0)]),
            1.8,
            1e-9,
        );
    }

    #[test]
    fn spoilage_scales_by_road_factor() {
        // 0.18 * 1.0 * 1.3 * 4 = 0.936%
        approx(
            spoilage_pct(&chili_profile(), &[seg(20.0, 4.0, 1.3)]),
            0.936,
            1e-9,
        );
    }

    #[test]
    fn spoilage_accumulates_over_segments() {
        // 0.36 + 0.9 = 1.26
        let s = spoilage_pct(
            &chili_profile(),
            &[seg(20.0, 2.0, 1.0), seg(30.0, 2.0, 1.0)],
        );
        approx(s, 1.26, 1e-9);
    }
}
