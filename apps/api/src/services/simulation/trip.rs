//! Validation shared by the supply and sell modes: the lot as a simulation request, plus the
//! point and the freshness limits.

use super::point;
use super::resolve::ResolvedRequest;
use super::service::SimulationService;
use crate::dto::{ExclusionKind, PointTripRequest, SimulateRequest};
use crate::error::ApiError;

/// A point trip after validation.
pub(super) struct Trip {
    pub(super) resolved: ResolvedRequest,
    max_hours: Option<f64>,
    max_spoilage_pct: Option<f64>,
}

impl Trip {
    /// Why a trip of `drive_h` hours and `spoilage_pct` breaks the freshness limits, if it does.
    pub(super) fn too_far(
        &self,
        drive_h: f64,
        spoilage_pct: f64,
    ) -> Option<(ExclusionKind, String)> {
        if let Some(max) = self.max_hours.filter(|max| drive_h > *max) {
            return Some((
                ExclusionKind::TooLong,
                format!("{drive_h:.1} h of driving, over the {max} h limit"),
            ));
        }
        self.max_spoilage_pct
            .filter(|max| spoilage_pct > *max)
            .map(|max| {
                (
                    ExclusionKind::TooMuchSpoilage,
                    format!("{spoilage_pct:.1}% spoilage, over the {max}% limit"),
                )
            })
    }
}

impl SimulationService {
    pub(super) fn resolve_trip(&self, request: &PointTripRequest) -> Result<Trip, ApiError> {
        point::validate(&request.point)?;
        if request
            .max_hours
            .is_some_and(|hours| !(hours.is_finite() && hours > 0.0))
        {
            return Err(ApiError::BadRequest(
                "max_hours must be greater than 0".into(),
            ));
        }
        if request
            .max_spoilage_pct
            .is_some_and(|pct| !(0.0..=100.0).contains(&pct))
        {
            return Err(ApiError::BadRequest(
                "max_spoilage_pct must be within 0..=100".into(),
            ));
        }
        let lot = SimulateRequest {
            commodity: request.commodity.clone(),
            variant: request.variant.clone(),
            grade: request.grade.clone(),
            qty_kg: request.qty_kg,
            depart_hour: None,
            departs_at: request.departs_at,
            temp_c: None,
            as_of: None,
            corridors: None,
            origin: None,
            destination: None,
            limit: request.limit,
            include_details: Some(false),
            reject_rate: None,
            queue_cost: None,
            handling_cost: None,
            freight_rate_per_km_ton: None,
        };
        Ok(Trip {
            resolved: self.resolve(&lot)?,
            max_hours: request.max_hours,
            max_spoilage_pct: request.max_spoilage_pct,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trip(max_hours: Option<f64>, max_spoilage_pct: Option<f64>) -> Trip {
        Trip {
            resolved: test_resolved(),
            max_hours,
            max_spoilage_pct,
        }
    }

    fn test_resolved() -> ResolvedRequest {
        use chrono::NaiveDate;
        let day = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        ResolvedRequest {
            commodity: "red_chili".parse().unwrap(),
            variant: "curly".into(),
            as_of: day,
            prices_not_before: day,
            grade: "A".parse().unwrap(),
            qty_kg: 1000.0,
            departure: None,
            temp_c: None,
            temp_basis: String::new(),
            freight_rate_per_km_ton: 5000.0,
            reject_rate: 0.05,
            queue_cost: 0.0,
            handling_cost: 0.0,
            corridors: None,
            origin: None,
            destination: None,
            limit: None,
        }
    }

    #[test]
    fn limits_apply_only_when_given() {
        assert_eq!(trip(None, None).too_far(30.0, 40.0), None);
        assert!(
            trip(Some(6.0), None)
                .too_far(7.0, 1.0)
                .unwrap()
                .1
                .contains("driving")
        );
        assert_eq!(trip(Some(6.0), None).too_far(5.0, 1.0), None);
        assert!(
            trip(None, Some(3.0))
                .too_far(1.0, 4.0)
                .unwrap()
                .1
                .contains("spoilage")
        );
    }
}
