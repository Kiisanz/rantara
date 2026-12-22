//! Departure sweep: the same lot valued at every hourly departure over a span, to answer
//! "when should the truck leave?". Inputs are loaded once and each hour is ranked in memory.

use chrono::{Duration, NaiveDateTime, Timelike};

use super::departure_window::best_window;
use super::rank::Ranking;
use super::resolve::MAX_DEPARTURE_DAYS_AHEAD;
use super::service::SimulationService;
use crate::dto::{
    DepartureCorridorDto, DepartureOptionDto, DepartureSweepRequest, DepartureSweepResponse,
    SimulateRequest,
};
use crate::error::ApiError;
use crate::services::now_wib;

const DEFAULT_HOURS: u8 = 24;
const MAX_HOURS: u8 = 48;
const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M";

impl SimulationService {
    pub async fn departures(
        &self,
        request: DepartureSweepRequest,
    ) -> Result<DepartureSweepResponse, ApiError> {
        let hours = request.hours.unwrap_or(DEFAULT_HOURS);
        if !(1..=MAX_HOURS).contains(&hours) {
            return Err(ApiError::BadRequest(format!(
                "hours must be within 1..={MAX_HOURS}"
            )));
        }
        let top = request.top.map_or(usize::MAX, usize::from);
        if top == 0 {
            return Err(ApiError::BadRequest("top must be at least 1".into()));
        }
        let from = request.from.unwrap_or_else(next_full_hour);
        let departures: Vec<NaiveDateTime> = (0..i64::from(hours))
            .map(|hour| from + Duration::hours(hour))
            .collect();
        // Resolved as a single simulation at the last departure, which also checks the span
        // stays within the forecast horizon.
        let lot = SimulateRequest {
            commodity: request.commodity,
            variant: request.variant,
            grade: request.grade,
            qty_kg: request.qty_kg,
            depart_hour: None,
            departs_at: departures.last().copied(),
            temp_c: None,
            as_of: None,
            corridors: request.corridors,
            origin: request.origin,
            destination: request.destination,
            include_details: Some(false),
            limit: None,
            reject_rate: None,
            queue_cost: None,
            handling_cost: None,
            freight_rate_per_km_ton: None,
        };
        let resolved = self.resolve(&lot).map_err(|error| match error {
            ApiError::BadRequest(_) => ApiError::BadRequest(format!(
                "from and hours must stay within {MAX_DEPARTURE_DAYS_AHEAD} days of today"
            )),
            other => other,
        })?;
        let inputs = self.load(&resolved, &departures).await?;

        let options: Vec<DepartureOptionDto> = departures
            .iter()
            .map(|departure| {
                let Ranking { ranked, .. } = self.rank(&inputs, &resolved, Some(*departure));
                DepartureOptionDto {
                    departs_at: departure.format(TIME_FORMAT).to_string(),
                    corridors: ranked
                        .iter()
                        .take(top)
                        .map(DepartureCorridorDto::from)
                        .collect(),
                }
            })
            .collect();
        if options.iter().all(|option| option.corridors.is_empty()) {
            return Err(ApiError::NotFound(format!(
                "no corridor has a published price for '{}' ({})",
                resolved.commodity, resolved.variant
            )));
        }
        let tolerance = self.options().best_window_tolerance_pct;
        Ok(DepartureSweepResponse {
            commodity: resolved.commodity.to_string(),
            variant: resolved.variant.clone(),
            qty_kg: resolved.qty_kg,
            as_of: resolved.as_of,
            window_tolerance_pct: tolerance,
            best_window: best_window(&options, tolerance),
            options,
        })
    }
}

fn next_full_hour() -> NaiveDateTime {
    let now = now_wib();
    let hour = now
        .with_minute(0)
        .and_then(|time| time.with_second(0))
        .and_then(|time| time.with_nanosecond(0))
        .unwrap_or(now);
    hour + Duration::hours(1)
}
