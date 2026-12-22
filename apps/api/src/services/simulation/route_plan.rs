//! A corridor turned into timed legs: when the lot passes each segment, at what air
//! temperature and in how much rain (which slows the truck), and how long it waits at the
//! market before it can be unloaded.

use chrono::{DateTime, Duration, NaiveDateTime, Timelike, Utc};
use engine::{SegmentConditions, UnloadingWindow};
use serde::Serialize;
use store::{CorridorRoute, ForecastHour, WeatherSeries};

use crate::settings::{RainBand, SimulationOptions};

/// WIB is UTC+7 all year.
const WIB_OFFSET_H: i64 = 7;
/// A forecast value counts for a leg when it is valid within this of the leg's midpoint.
const FORECAST_TOLERANCE_MIN: i64 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LegKind {
    Drive,
    /// Parked at the market until the unloading window opens.
    Wait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TempSource {
    /// `temp_c` given in the request.
    Explicit,
    /// Hourly forecast at the segment's midpoint.
    Forecast,
    /// `Simulation:DayTempC`/`NightTempC` by the local hour, when no forecast covers the leg.
    DayNightDefault,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Leg {
    pub kind: LegKind,
    pub from_node: String,
    pub to_node: String,
    /// Local (WIB) start, known when the departure hour is.
    pub start: Option<NaiveDateTime>,
    pub duration_h: f64,
    pub temp_c: f64,
    pub temp_source: TempSource,
    pub road_factor: f64,
    pub toll_cost: f64,
    pub ascent_m: f64,
    /// Forecast rain over the leg's middle hour, when there is a forecast.
    pub precip_mm: Option<f64>,
    pub precip_prob_pct: Option<f64>,
    pub rain: RainBand,
    /// Driving time added by rain (already in `duration_h`).
    pub rain_delay_h: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutePlan {
    pub legs: Vec<Leg>,
    pub arrival: Option<NaiveDateTime>,
    pub wait_h: f64,
}

impl RoutePlan {
    pub fn conditions(&self) -> Vec<SegmentConditions> {
        self.legs
            .iter()
            .map(|leg| SegmentConditions {
                temp_c: leg.temp_c,
                duration_h: leg.duration_h,
                road_factor: leg.road_factor,
            })
            .collect()
    }

    pub fn toll_cost(&self) -> f64 {
        self.legs.iter().map(|leg| leg.toll_cost).sum()
    }

    pub fn ascent_m(&self) -> f64 {
        self.legs.iter().map(|leg| leg.ascent_m).sum()
    }

    pub fn rain_delay_h(&self) -> f64 {
        self.legs.iter().map(|leg| leg.rain_delay_h).sum()
    }

    pub fn rainy_legs(&self) -> usize {
        self.legs
            .iter()
            .filter(|leg| leg.kind == LegKind::Drive && leg.rain != RainBand::None)
            .count()
    }

    pub fn forecast_legs(&self) -> usize {
        self.legs
            .iter()
            .filter(|leg| leg.temp_source == TempSource::Forecast)
            .count()
    }
}

pub struct PlanInput<'a> {
    pub route: &'a CorridorRoute,
    /// Local (WIB) departure; without it legs use the daytime default and the unloading window
    /// is not checked.
    pub departure: Option<NaiveDateTime>,
    pub fixed_temp_c: Option<f64>,
    pub forecasts: &'a WeatherSeries,
    pub window: Option<UnloadingWindow>,
    pub options: &'a SimulationOptions,
}

pub fn plan(input: &PlanInput<'_>) -> RoutePlan {
    let mut legs = Vec::with_capacity(input.route.segments.len() + 1);
    let mut clock = input.departure;
    for item in &input.route.segments {
        let segment = &item.segment;
        let baseline_h = segment.baseline_min / 60.0;
        // Sampled at the dry-road midpoint: the forecast is hourly, a rain delay does not
        // move it into another hour often enough to matter.
        let hour = forecast(
            input,
            &segment.from_node,
            &segment.to_node,
            clock,
            baseline_h,
        );
        let (temp_c, temp_source) = temperature(input, hour, clock, baseline_h);
        let precip_mm = hour.and_then(|h| h.precip_mm);
        let (rain, slowdown) = input.options.rain.classify(precip_mm.unwrap_or(0.0));
        let duration_h = baseline_h * slowdown;
        legs.push(Leg {
            kind: LegKind::Drive,
            from_node: segment.from_node.clone(),
            to_node: segment.to_node.clone(),
            start: clock,
            duration_h,
            temp_c,
            temp_source,
            road_factor: segment.road_factor,
            toll_cost: segment.toll_cost,
            ascent_m: segment.ascent_m,
            precip_mm,
            precip_prob_pct: hour.and_then(|h| h.precip_prob_pct),
            rain,
            rain_delay_h: duration_h - baseline_h,
        });
        clock = clock.map(|time| time + minutes(duration_h * 60.0));
    }
    let arrival = clock;

    let mut wait_h = 0.0;
    if let (Some(arrived), Some(window), Some(last)) =
        (arrival, input.window, input.route.segments.last())
    {
        let minute_of_day = f64::from(arrived.hour() * 60 + arrived.minute());
        wait_h = window.wait_minutes(minute_of_day) / 60.0;
        if wait_h > 0.0 {
            let last = &last.segment;
            // The truck is parked: sampled at the last segment, no road shocks, and rain does
            // not lengthen the wait.
            let hour = forecast(input, &last.from_node, &last.to_node, arrival, wait_h);
            let (temp_c, temp_source) = temperature(input, hour, arrival, wait_h);
            let precip_mm = hour.and_then(|h| h.precip_mm);
            legs.push(Leg {
                kind: LegKind::Wait,
                from_node: last.to_node.clone(),
                to_node: last.to_node.clone(),
                start: arrival,
                duration_h: wait_h,
                temp_c,
                temp_source,
                road_factor: 1.0,
                toll_cost: 0.0,
                ascent_m: 0.0,
                precip_mm,
                precip_prob_pct: hour.and_then(|h| h.precip_prob_pct),
                rain: input.options.rain.classify(precip_mm.unwrap_or(0.0)).0,
                rain_delay_h: 0.0,
            });
        }
    }
    RoutePlan {
        legs,
        arrival,
        wait_h,
    }
}

/// Local (WIB) time to UTC.
pub fn wib_to_utc(local: NaiveDateTime) -> DateTime<Utc> {
    (local - Duration::hours(WIB_OFFSET_H)).and_utc()
}

fn minutes(value: f64) -> Duration {
    Duration::seconds((value * 60.0).round() as i64)
}

/// The forecast hour nearest the middle of a leg, when the start is known and a forecast
/// covers it.
fn forecast(
    input: &PlanInput<'_>,
    from_node: &str,
    to_node: &str,
    start: Option<NaiveDateTime>,
    duration_h: f64,
) -> Option<ForecastHour> {
    let midpoint = start? + minutes(duration_h * 60.0 / 2.0);
    input
        .forecasts
        .get(&(from_node.to_string(), to_node.to_string()))
        .and_then(|series| nearest(series, wib_to_utc(midpoint)))
}

fn temperature(
    input: &PlanInput<'_>,
    hour: Option<ForecastHour>,
    start: Option<NaiveDateTime>,
    duration_h: f64,
) -> (f64, TempSource) {
    if let Some(temp) = input.fixed_temp_c {
        return (temp, TempSource::Explicit);
    }
    let options = input.options;
    let Some(start) = start else {
        return (options.day_temp_c, TempSource::DayNightDefault);
    };
    if let Some(hour) = hour {
        return (hour.temp_c, TempSource::Forecast);
    }
    let midpoint = start + minutes(duration_h * 60.0 / 2.0);
    let local_hour = u8::try_from(midpoint.hour()).unwrap_or(0);
    let temp = if options.is_night(local_hour) {
        options.night_temp_c
    } else {
        options.day_temp_c
    };
    (temp, TempSource::DayNightDefault)
}

fn nearest(series: &[ForecastHour], at: DateTime<Utc>) -> Option<ForecastHour> {
    series
        .iter()
        .map(|hour| ((hour.valid_at - at).num_minutes().abs(), *hour))
        .filter(|(distance, _)| *distance <= FORECAST_TOLERANCE_MIN)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, hour)| hour)
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use domain::{RoadClass, Segment};
    use store::{CorridorSummary, RouteSegment};

    use super::*;

    fn segment(seq: i32, from: &str, to: &str, minutes: f64, toll: f64) -> RouteSegment {
        RouteSegment {
            segment: Segment {
                corridor_id: "c".into(),
                seq,
                from_node: from.into(),
                to_node: to.into(),
                distance_km: 10.0,
                baseline_min: minutes,
                road_class: RoadClass::Toll,
                road_factor: 1.2,
                elev_m: None,
                toll_cost: toll,
                ascent_m: 100.0,
            },
            from_node_name: from.into(),
            to_node_name: to.into(),
        }
    }

    fn route() -> CorridorRoute {
        CorridorRoute {
            summary: CorridorSummary {
                id: "c".into(),
                name: "C".into(),
                description: None,
                segment_count: 2,
                distance_km: 20.0,
                baseline_min: 120.0,
            },
            segments: vec![
                segment(1, "a", "b", 60.0, 5_000.0),
                segment(2, "b", "m", 60.0, 0.0),
            ],
        }
    }

    fn at(hour: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(hour, 0, 0)
            .unwrap()
    }

    fn hour_at(hour: u32, temp_c: f64, precip_mm: Option<f64>) -> ForecastHour {
        ForecastHour {
            valid_at: wib_to_utc(at(hour)),
            temp_c,
            precip_mm,
            precip_prob_pct: None,
        }
    }

    #[test]
    fn rain_slows_the_leg_and_pushes_arrival_back() {
        let options = SimulationOptions::default();
        let mut forecasts = WeatherSeries::new();
        // Moderate rain (6 mm/h) on a->b, 13:00-14:00 WIB.
        forecasts.insert(
            ("a".into(), "b".into()),
            vec![hour_at(13, 26.0, Some(6.0)), hour_at(14, 26.0, Some(6.0))],
        );
        let route = route();
        let plan = plan(&PlanInput {
            route: &route,
            departure: Some(at(13)),
            fixed_temp_c: None,
            forecasts: &forecasts,
            window: None,
            options: &options,
        });
        let wet = &plan.legs[0];
        assert_eq!(wet.rain, RainBand::Moderate);
        assert_eq!(wet.precip_mm, Some(6.0));
        assert!((wet.duration_h - 1.2).abs() < 1e-9);
        assert!((wet.rain_delay_h - 0.2).abs() < 1e-9);
        assert_eq!(plan.legs[1].rain, RainBand::None, "no forecast, no rain");
        assert_eq!(plan.legs[1].start, Some(at(14) + Duration::minutes(12)));
        assert!((plan.rain_delay_h() - 0.2).abs() < 1e-9);
        assert_eq!(plan.rainy_legs(), 1);
    }

    #[test]
    fn legs_take_the_forecast_at_their_midpoint() {
        let options = SimulationOptions::default();
        let mut forecasts = WeatherSeries::new();
        // Leg a->b runs 13:00-14:00 WIB, midpoint 13:30 WIB = 06:30 UTC.
        forecasts.insert(
            ("a".into(), "b".into()),
            vec![hour_at(13, 30.0, None), hour_at(14, 34.0, None)],
        );
        let route = route();
        let plan = plan(&PlanInput {
            route: &route,
            departure: Some(at(13)),
            fixed_temp_c: None,
            forecasts: &forecasts,
            window: None,
            options: &options,
        });
        assert_eq!(plan.legs[0].temp_source, TempSource::Forecast);
        // Equidistant: the earlier value wins deterministically.
        assert_eq!(plan.legs[0].temp_c, 30.0);
        assert_eq!(plan.legs[1].temp_source, TempSource::DayNightDefault);
        assert_eq!(plan.legs[1].temp_c, options.day_temp_c);
        assert_eq!(plan.arrival, Some(at(15)));
        assert_eq!(plan.toll_cost(), 5_000.0);
        assert_eq!(plan.ascent_m(), 200.0);
    }

    #[test]
    fn arriving_before_the_window_adds_a_parked_wait() {
        let options = SimulationOptions::default();
        let forecasts = WeatherSeries::new();
        let route = route();
        let plan = plan(&PlanInput {
            route: &route,
            departure: Some(at(13)),
            fixed_temp_c: None,
            forecasts: &forecasts,
            window: Some(UnloadingWindow::new(18.0 * 60.0, 8.0 * 60.0)),
            options: &options,
        });
        assert_eq!(plan.wait_h, 3.0);
        let wait = plan.legs.last().unwrap();
        assert_eq!(wait.kind, LegKind::Wait);
        assert_eq!(wait.road_factor, 1.0);
        assert_eq!(wait.start, Some(at(15)));
        // Waiting 15:00-18:00: midpoint 16:30 is daytime.
        assert_eq!(wait.temp_c, options.day_temp_c);
    }

    #[test]
    fn unknown_departure_skips_the_window_and_uses_daytime() {
        let options = SimulationOptions::default();
        let forecasts = WeatherSeries::new();
        let route = route();
        let plan = plan(&PlanInput {
            route: &route,
            departure: None,
            fixed_temp_c: None,
            forecasts: &forecasts,
            window: Some(UnloadingWindow::new(18.0 * 60.0, 8.0 * 60.0)),
            options: &options,
        });
        assert_eq!(plan.legs.len(), 2);
        assert_eq!(plan.wait_h, 0.0);
        assert!(plan.legs.iter().all(|leg| leg.temp_c == options.day_temp_c));
    }
}
