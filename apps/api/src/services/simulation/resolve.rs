//! Request validation and defaults.

use std::collections::HashSet;

use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime};
use domain::{CommodityCode, Grade};

use super::rank::DESTINATION_CHAIN_LEVEL;
use super::service::SimulationService;
use crate::dto::SimulateRequest;
use crate::error::ApiError;
use crate::services::today_wib;

/// Departures further ahead have no forecast (Open-Meteo, `Weather:ForecastDays`).
pub(crate) const MAX_DEPARTURE_DAYS_AHEAD: i64 = 3;

/// Most corridors a ranking can be cut to.
const MAX_LIMIT: u32 = 1000;

/// Request after validation and defaulting.
pub(crate) struct ResolvedRequest {
    pub(crate) commodity: CommodityCode,
    pub(crate) variant: String,
    pub(crate) as_of: NaiveDate,
    pub(crate) prices_not_before: NaiveDate,
    pub(crate) grade: Grade,
    pub(crate) qty_kg: f64,
    /// Local (WIB) departure, from `departs_at` or `depart_hour`.
    pub(crate) departure: Option<NaiveDateTime>,
    pub(crate) temp_c: Option<f64>,
    pub(crate) temp_basis: String,
    pub(crate) freight_rate_per_km_ton: f64,
    pub(crate) reject_rate: f64,
    pub(crate) queue_cost: f64,
    pub(crate) handling_cost: f64,
    pub(crate) corridors: Option<HashSet<String>>,
    pub(crate) origin: Option<String>,
    pub(crate) destination: Option<String>,
    pub(crate) limit: Option<usize>,
}

impl ResolvedRequest {
    /// Whether the request's filters keep the corridor `id` from `origin` to `destination`.
    pub(crate) fn keeps(&self, id: &str, origin: &str, destination: &str) -> bool {
        self.corridors.as_ref().is_none_or(|ids| ids.contains(id))
            && self.origin.as_deref().is_none_or(|o| o == origin)
            && self.destination.as_deref().is_none_or(|d| d == destination)
    }
}

impl SimulationService {
    pub(crate) fn resolve(&self, request: &SimulateRequest) -> Result<ResolvedRequest, ApiError> {
        let options = &self.options;
        let commodity: CommodityCode = request.commodity.parse()?;
        let grade: Grade = request.grade.parse()?;
        let variant = request
            .variant
            .clone()
            .or_else(|| options.default_variants.get(commodity.as_str()).cloned())
            .ok_or_else(|| {
                ApiError::BadRequest(format!("variant is required for '{commodity}'"))
            })?;
        let today = today_wib();
        let as_of = request.as_of.unwrap_or(today);
        if as_of > today {
            return Err(ApiError::BadRequest(
                "as_of must not be in the future".into(),
            ));
        }
        let prices_not_before = as_of - Duration::days(i64::from(options.max_price_age_days));

        if !(request.qty_kg.is_finite() && request.qty_kg > 0.0) {
            return Err(ApiError::BadRequest("qty_kg must be greater than 0".into()));
        }
        if request.depart_hour.is_some_and(|hour| hour > 23) {
            return Err(ApiError::BadRequest(
                "depart_hour must be within 0..=23".into(),
            ));
        }
        let reject_rate = request.reject_rate.unwrap_or(options.reject_rate);
        if !(0.0..=1.0).contains(&reject_rate) {
            return Err(ApiError::BadRequest(
                "reject_rate must be within 0..=1".into(),
            ));
        }
        let costs = [
            request.queue_cost,
            request.handling_cost,
            request.freight_rate_per_km_ton,
        ];
        if costs
            .into_iter()
            .flatten()
            .any(|cost| !cost.is_finite() || cost < 0.0)
        {
            return Err(ApiError::BadRequest("costs must not be negative".into()));
        }

        if request
            .limit
            .is_some_and(|limit| !(1..=MAX_LIMIT).contains(&limit))
        {
            return Err(ApiError::BadRequest(format!(
                "limit must be within 1..={MAX_LIMIT}"
            )));
        }
        if request.depart_hour.is_some() && request.departs_at.is_some() {
            return Err(ApiError::BadRequest(
                "give depart_hour or departs_at, not both".into(),
            ));
        }
        if let Some(departs_at) = request.departs_at {
            let days = (departs_at.date() - as_of).num_days();
            if !(-1..=MAX_DEPARTURE_DAYS_AHEAD).contains(&days) {
                return Err(ApiError::BadRequest(format!(
                    "departs_at must be within a day before as_of and {MAX_DEPARTURE_DAYS_AHEAD} \
                     days after it (the forecast horizon)"
                )));
            }
        }
        let departure = request.departs_at.or_else(|| {
            request.depart_hour.map(|hour| {
                as_of.and_time(NaiveTime::from_hms_opt(u32::from(hour), 0, 0).unwrap_or_default())
            })
        });
        let temp_basis = match (request.temp_c, departure) {
            (Some(_), _) => "explicit temp_c on every leg".to_string(),
            (None, Some(departure)) => format!(
                "per leg: hourly forecast at the segment midpoint for its time of passage from a \
                 {} WIB departure, else the day/night default",
                departure.format("%H:%M")
            ),
            (None, None) => {
                "no departure hour: daytime default on every leg, unloading hours not checked"
                    .to_string()
            }
        };

        Ok(ResolvedRequest {
            commodity,
            variant,
            as_of,
            prices_not_before,
            grade,
            qty_kg: request.qty_kg,
            departure,
            temp_c: request.temp_c,
            temp_basis,
            freight_rate_per_km_ton: request
                .freight_rate_per_km_ton
                .unwrap_or(options.freight_rate_per_km_ton),
            reject_rate,
            queue_cost: request.queue_cost.unwrap_or(options.queue_cost),
            handling_cost: request.handling_cost.unwrap_or(options.handling_cost),
            corridors: request
                .corridors
                .as_ref()
                .map(|ids| ids.iter().cloned().collect()),
            origin: request.origin.clone(),
            destination: request.destination.clone(),
            limit: request.limit.map(|limit| limit as usize),
        })
    }
}

pub(super) fn no_priced_corridor(resolved: &ResolvedRequest) -> ApiError {
    ApiError::NotFound(format!(
        "no corridor has a published {} price for '{}' ({}) between {} and {}",
        DESTINATION_CHAIN_LEVEL,
        resolved.commodity,
        resolved.variant,
        resolved.prices_not_before,
        resolved.as_of
    ))
}
