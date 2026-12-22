use chrono::{NaiveDate, NaiveDateTime};
use engine::Evaluation;
use rustnx::openapi::JsonSchema;
use serde::{Deserialize, Serialize};
use store::NodePrice;

use super::MarketQuoteDto;
use crate::services::{Leg, LegKind, RoutePlan, TempSource};
use crate::settings::RainBand;

fn default_grade() -> String {
    "A".to_string()
}

/// Lot and optional overrides; omitted parameters fall back to the `Simulation` settings.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SimulateRequest {
    /// Commodity code, e.g. `red_chili` (see `GET /api/v1/commodities`).
    pub commodity: String,
    /// Published price variant, e.g. `curly` or `large` for `red_chili`. Defaults per commodity.
    #[serde(default)]
    pub variant: Option<String>,
    #[serde(default = "default_grade")]
    pub grade: String,
    pub qty_kg: f64,
    /// Local departure hour (0..=23); picks day or night ambient temperature when `temp_c` is absent.
    #[serde(default)]
    pub depart_hour: Option<u8>,
    /// Local (WIB) departure date and time, `YYYY-MM-DDTHH:MM:SS`; instead of `depart_hour`
    /// when the departure is not on `as_of` (e.g. after midnight). Up to 3 days ahead.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub departs_at: Option<NaiveDateTime>,
    #[serde(default)]
    pub temp_c: Option<f64>,
    /// Price the lot as of this day (published prices up to it); defaults to today. Lets a
    /// client replay past days.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub as_of: Option<NaiveDate>,
    /// Restrict evaluation to these corridor ids.
    #[serde(default)]
    pub corridors: Option<Vec<String>>,
    /// Restrict evaluation to corridors from this production area (node id, see `GET
    /// /api/v1/nodes`): "where should I sell from here?".
    #[serde(default)]
    pub origin: Option<String>,
    /// Restrict evaluation to corridors into this market (node id): "where does supply for
    /// this market come from?".
    #[serde(default)]
    pub destination: Option<String>,
    /// Return only the best `limit` corridors (1..=1000); `markets` still covers every
    /// destination reached.
    #[serde(default)]
    pub limit: Option<u32>,
    /// Include each corridor's legs (timeline, weather per leg) and assumptions; default
    /// true. Leave them out when only the ranking is needed: they are most of the response.
    #[serde(default)]
    pub include_details: Option<bool>,
    #[serde(default)]
    pub reject_rate: Option<f64>,
    #[serde(default)]
    pub queue_cost: Option<f64>,
    #[serde(default)]
    pub handling_cost: Option<f64>,
    #[serde(default)]
    pub freight_rate_per_km_ton: Option<f64>,
}

/// A published price used by the simulation, and where it comes from.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct PriceBasisDto {
    /// Rupiah per kg.
    pub price: f64,
    #[schemars(with = "String")]
    pub observed_on: NaiveDate,
    /// Days between `observed_on` and the simulation's `as_of`.
    pub age_days: i64,
    pub source: String,
    pub chain_level: String,
    pub location_level: String,
    pub location_name: String,
}

impl PriceBasisDto {
    pub fn new(node_price: &NodePrice, as_of: NaiveDate) -> Self {
        let price = &node_price.stored.price;
        Self {
            price: price.price,
            observed_on: price.observed_on,
            age_days: (as_of - price.observed_on).num_days(),
            source: price.source.clone(),
            chain_level: price.chain_level.to_string(),
            location_level: price.location.level.to_string(),
            location_name: price.location.name.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct EvaluationDto {
    pub corridor_id: String,
    pub corridor_name: String,
    pub origin_id: String,
    pub origin_name: String,
    pub destination_id: String,
    pub destination_name: String,
    pub distance_km: f64,
    /// Published wholesale price standing for the destination market (grade A reference).
    pub destination_price: PriceBasisDto,
    /// Published farmgate price standing for the origin, when one is mapped.
    pub origin_farmgate_price: Option<PriceBasisDto>,
    /// Local (WIB) departure and arrival, when `depart_hour` was given.
    pub departs_at: Option<String>,
    pub arrives_at: Option<String>,
    /// Market unloading window (WIB), e.g. `18:00-08:00`, when the destination has one.
    pub unloading_window: Option<String>,
    /// Hours parked at the market before the window opens.
    pub wait_h: f64,
    /// Market's main trading hours (WIB), e.g. `02:00-06:00`, when known (estimate).
    pub peak_window: Option<String>,
    /// Hours after the trading hours that the lot is ready to sell; 0 when on time or early.
    pub hours_late: f64,
    /// Percent taken off the destination price for selling late (`Simulation:PeakPenalty`).
    pub peak_discount_pct: f64,
    /// What that discount costs the whole lot, rupiah (already in `gross_value`).
    pub peak_discount_value: f64,
    /// Freight by distance only; `freight_cost` also includes `toll_cost` and `climb_cost`.
    pub distance_cost: f64,
    pub toll_cost: f64,
    /// Extra fuel for `ascent_m` of climbing.
    pub climb_cost: f64,
    pub ascent_m: f64,
    /// Driving time added by rain, minutes (already in the leg durations and arrival).
    pub rain_delay_min: f64,
    /// Driving time, hours, without any wait at the market.
    pub drive_h: f64,
    /// Air temperature range over the driven legs, °C, and whether it is forecast.
    pub temp_min_c: f64,
    pub temp_max_c: f64,
    pub temp_forecast: bool,
    /// Heaviest rain band on the way.
    pub rain: RainBand,
    /// Node ids the route passes, origin first: with `GET /segments/geometry` (ids
    /// `from|to`) this draws the route without its legs.
    pub path: Vec<String>,
    /// Every segment driven, then any wait at the market, with the temperature applied.
    /// Empty when the request set `include_details: false`.
    pub legs: Vec<LegDto>,
    pub net_value: f64,
    /// `net_value / qty_kg`: what each loaded kg is worth after losses and costs.
    pub net_per_kg: f64,
    /// `net_per_kg` over the origin farmgate price, in percent.
    pub uplift_pct: Option<f64>,
    pub gross_value: f64,
    pub arriving_qty_kg: f64,
    pub spoilage_pct: f64,
    pub spoilage_weight_kg: f64,
    pub effective_grade: String,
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
    /// Empty when the request set `include_details: false`.
    pub assumptions: Vec<String>,
}

/// Route context the engine does not know about.
pub struct EvaluationContext {
    pub peak_window: Option<String>,
    pub hours_late: f64,
    pub peak_discount_pct: f64,
    pub peak_discount_value: f64,
    pub plan: RoutePlan,
    pub unloading_window: Option<String>,
    pub distance_cost: f64,
    pub climb_cost: f64,
    pub corridor_id: String,
    pub corridor_name: String,
    pub origin_id: String,
    pub origin_name: String,
    pub distance_km: f64,
    pub qty_kg: f64,
    pub destination_price: PriceBasisDto,
    pub origin_farmgate_price: Option<PriceBasisDto>,
}

impl EvaluationDto {
    pub fn new(context: EvaluationContext, evaluation: Evaluation) -> Self {
        let net_per_kg = evaluation.net_value / context.qty_kg;
        let uplift_pct = context
            .origin_farmgate_price
            .as_ref()
            .filter(|farmgate| farmgate.price > 0.0)
            .map(|farmgate| (net_per_kg / farmgate.price - 1.0) * 100.0);
        let drives: Vec<&Leg> = context
            .plan
            .legs
            .iter()
            .filter(|leg| leg.kind == LegKind::Drive)
            .collect();
        let temps = drives.iter().map(|leg| leg.temp_c);
        let path = drives
            .first()
            .map(|leg| leg.from_node.clone())
            .into_iter()
            .chain(drives.iter().map(|leg| leg.to_node.clone()))
            .collect();
        Self {
            drive_h: drives.iter().map(|leg| leg.duration_h).sum(),
            temp_min_c: temps.clone().fold(f64::INFINITY, f64::min),
            temp_max_c: temps.fold(f64::NEG_INFINITY, f64::max),
            temp_forecast: drives
                .iter()
                .any(|leg| leg.temp_source == TempSource::Forecast),
            rain: drives
                .iter()
                .map(|leg| leg.rain)
                .max()
                .unwrap_or(RainBand::None),
            path,
            corridor_id: context.corridor_id,
            corridor_name: context.corridor_name,
            origin_id: context.origin_id,
            origin_name: context.origin_name,
            destination_id: evaluation.destination_id,
            destination_name: evaluation.destination_name,
            // Summed from segments: round so the response carries no float noise.
            distance_km: (context.distance_km * 10.0).round() / 10.0,
            departs_at: context
                .plan
                .legs
                .first()
                .and_then(|leg| leg.start)
                .map(|time| time.format(TIME_FORMAT).to_string()),
            arrives_at: context
                .plan
                .arrival
                .map(|time| time.format(TIME_FORMAT).to_string()),
            unloading_window: context.unloading_window,
            wait_h: context.plan.wait_h,
            peak_window: context.peak_window,
            hours_late: context.hours_late,
            peak_discount_pct: context.peak_discount_pct,
            peak_discount_value: context.peak_discount_value,
            distance_cost: context.distance_cost,
            toll_cost: context.plan.toll_cost(),
            climb_cost: context.climb_cost,
            ascent_m: context.plan.ascent_m(),
            rain_delay_min: (context.plan.rain_delay_h() * 60.0).round(),
            legs: context.plan.legs.iter().map(LegDto::from).collect(),
            destination_price: context.destination_price,
            origin_farmgate_price: context.origin_farmgate_price,
            net_value: evaluation.net_value,
            net_per_kg,
            uplift_pct,
            gross_value: evaluation.gross_value,
            arriving_qty_kg: evaluation.arriving_qty_kg,
            spoilage_pct: evaluation.spoilage_pct,
            spoilage_weight_kg: evaluation.spoilage_weight_kg,
            effective_grade: evaluation.effective_grade.to_string(),
            grade_factor: evaluation.grade_factor,
            unit_price_effective: evaluation.unit_price_effective,
            reject_loss: evaluation.reject_loss,
            freight_cost: evaluation.freight_cost,
            queue_cost: evaluation.queue_cost,
            handling_cost: evaluation.handling_cost,
            total_cost: evaluation.total_cost,
            elapsed_h: evaluation.elapsed_h,
            within_shelf_life: evaluation.within_shelf_life,
            shelf_life_remaining_h: evaluation.shelf_life_remaining_h,
            assumptions: evaluation.assumptions,
        }
    }
}

/// Local time as `YYYY-MM-DDTHH:MM` (WIB, no offset suffix).
const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M";

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct LegDto {
    /// `drive` or `wait` (parked at the market until unloading opens).
    pub kind: String,
    pub from_node: String,
    pub to_node: String,
    /// Local (WIB) start, when the departure hour is known.
    pub starts_at: Option<String>,
    pub duration_h: f64,
    pub temp_c: f64,
    /// `explicit`, `forecast` or `day_night_default`.
    pub temp_source: String,
    pub road_factor: f64,
    pub toll_cost: f64,
    pub ascent_m: f64,
    /// Forecast rain over the leg's middle hour, mm; absent without a forecast.
    pub precip_mm: Option<f64>,
    /// Chance of rain, percent; absent for past hours.
    pub precip_prob_pct: Option<f64>,
    /// BMKG hourly band: `none`, `light` (1-5 mm/h), `moderate` (5-10) or `heavy` (10+).
    pub rain: RainBand,
    /// Driving time added by rain, minutes (already in `duration_h`).
    pub rain_delay_min: f64,
}

impl From<&Leg> for LegDto {
    fn from(leg: &Leg) -> Self {
        Self {
            kind: match leg.kind {
                LegKind::Drive => "drive",
                LegKind::Wait => "wait",
            }
            .to_string(),
            from_node: leg.from_node.clone(),
            to_node: leg.to_node.clone(),
            starts_at: leg.start.map(|time| time.format(TIME_FORMAT).to_string()),
            duration_h: leg.duration_h,
            temp_c: leg.temp_c,
            temp_source: match leg.temp_source {
                TempSource::Explicit => "explicit",
                TempSource::Forecast => "forecast",
                TempSource::DayNightDefault => "day_night_default",
            }
            .to_string(),
            road_factor: leg.road_factor,
            toll_cost: leg.toll_cost,
            ascent_m: leg.ascent_m,
            precip_mm: leg.precip_mm,
            precip_prob_pct: leg.precip_prob_pct,
            rain: leg.rain,
            rain_delay_min: (leg.rain_delay_h * 60.0).round(),
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SimulateResponse {
    pub simulation_id: String,
    pub commodity: String,
    pub variant: String,
    pub grade: String,
    pub qty_kg: f64,
    /// Pricing day: published prices observed up to this day were considered.
    #[schemars(with = "String")]
    pub as_of: NaiveDate,
    /// Oldest observation day accepted (`as_of` minus `Simulation:MaxPriceAgeDays`).
    #[schemars(with = "String")]
    pub prices_not_before: NaiveDate,
    /// Uniform temperature override from the request, if any; otherwise see each leg.
    pub temp_c: Option<f64>,
    pub temp_basis: String,
    pub freight_rate_per_km_ton: f64,
    pub ascent_cost_per_100m_per_ton: f64,
    pub reject_rate: f64,
    pub queue_cost: f64,
    pub handling_cost: f64,
    /// Corridors ranked by net value, best first (the best `limit` when one was given).
    pub ranked: Vec<EvaluationDto>,
    /// Corridors ranked before `limit` applied.
    pub ranked_total: usize,
    /// Every destination market the corridors reach: price, hours, best corridor, and any
    /// price held back to be checked.
    pub markets: Vec<MarketQuoteDto>,
    /// Corridors left out, with the reason (e.g. no recent published price at the destination).
    pub skipped: Vec<SkippedCorridorDto>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SkippedCorridorDto {
    pub corridor_id: String,
    pub reason: String,
    /// Set when the destination has a price that was held back as "to be checked".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_issue: Option<PriceIssueDto>,
}

/// Why a published destination price was held back from the ranking.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PriceIssueDto {
    /// The price stayed the same for `unchanged_days` days.
    Stale { price: f64, unchanged_days: i64 },
    /// The price is `deviation_pct` away from the `median` of all destination markets.
    Outlier {
        price: f64,
        deviation_pct: f64,
        median: f64,
    },
}

impl PriceIssueDto {
    pub fn new(price: f64, issue: engine::PriceIssue) -> Self {
        match issue {
            engine::PriceIssue::Stale { unchanged_days } => Self::Stale {
                price,
                unchanged_days,
            },
            engine::PriceIssue::Outlier {
                deviation_pct,
                median,
            } => Self::Outlier {
                price,
                deviation_pct,
                median,
            },
        }
    }
}
