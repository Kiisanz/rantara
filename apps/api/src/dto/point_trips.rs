use chrono::{NaiveDate, NaiveDateTime};
use rustnx::openapi::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{EvaluationDto, PriceBasisDto};
use crate::settings::RainBand;

fn default_grade() -> String {
    "A".to_string()
}

/// A position, WGS 84 degrees.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct PointDto {
    pub lon: f64,
    pub lat: f64,
}

/// A lot to bring to a point (supply: a factory, a warehouse) or to take from one (sell: a
/// farm), when the point is not on the network.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct PointTripRequest {
    pub commodity: String,
    #[serde(default)]
    pub variant: Option<String>,
    #[serde(default = "default_grade")]
    pub grade: String,
    pub qty_kg: f64,
    pub point: PointDto,
    /// Local (WIB) departure, `YYYY-MM-DDTHH:MM:SS`; without it the daytime default
    /// temperature is used and market hours are not checked.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub departs_at: Option<NaiveDateTime>,
    /// Freshness limits: leave out trips over this many hours of driving ...
    #[serde(default)]
    pub max_hours: Option<f64>,
    /// ... or over this much spoilage, percent.
    #[serde(default)]
    pub max_spoilage_pct: Option<f64>,
    /// Return only the best `limit` options (1..=1000).
    #[serde(default)]
    pub limit: Option<u32>,
}

/// The stretch between the point and the network: not routed, a straight line times the
/// detour factor at an average speed (`Simulation:PointAccess`, estimates).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct AccessDto {
    pub node_id: String,
    pub node_name: String,
    pub node_type: String,
    pub straight_km: f64,
    pub road_km: f64,
    pub drive_h: f64,
}

/// One producing area as a source for the point: what a usable kg costs delivered.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SourceDto {
    pub origin_id: String,
    pub origin_name: String,
    /// The corridor whose road the haul follows up to `access.node_id`; absent when the
    /// producing area itself is the nearest way in.
    pub corridor_id: Option<String>,
    /// How the haul leaves the network for the point.
    pub access: AccessDto,
    /// Node ids driven through, origin first, ending at `access.node_id`.
    pub path: Vec<String>,
    pub farmgate_price: PriceBasisDto,
    /// Network and access distance together.
    pub distance_km: f64,
    pub drive_h: f64,
    /// Local (WIB), `YYYY-MM-DDTHH:MM`, when the departure is known.
    pub departs_at: Option<String>,
    pub arrives_at: Option<String>,
    pub temp_min_c: f64,
    pub temp_max_c: f64,
    pub rain: RainBand,
    pub spoilage_pct: f64,
    pub effective_grade: String,
    pub within_shelf_life: bool,
    pub purchase_cost: f64,
    /// Distance, toll and climb; `toll_cost` and `climb_cost` are part of it.
    pub freight_cost: f64,
    pub toll_cost: f64,
    pub climb_cost: f64,
    pub handling_cost: f64,
    pub total_cost: f64,
    /// Arriving weight less rejects.
    pub usable_qty_kg: f64,
    /// `total_cost / usable_qty_kg`: what each usable kg costs at the point.
    pub landed_cost_per_kg: f64,
}

/// An option left out, and why.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct ExcludedOptionDto {
    pub id: String,
    pub name: String,
    pub kind: ExclusionKind,
    pub reason: String,
}

/// Why an option was left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
#[serde(rename_all = "snake_case")]
pub enum ExclusionKind {
    /// Over `max_hours` of driving.
    TooLong,
    /// Over `max_spoilage_pct`.
    TooMuchSpoilage,
    /// No recent published price at the origin (supply) or the market (sell).
    NoPrice,
    /// The market's price is held back to be checked.
    PriceCheck,
}

/// Supply mode: producing areas ranked by landed cost per usable kg at the point, cheapest
/// first.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SourcingResponse {
    pub commodity: String,
    pub variant: String,
    pub grade: String,
    pub qty_kg: f64,
    #[schemars(with = "String")]
    pub as_of: NaiveDate,
    pub point: PointDto,
    /// The network node nearest the point.
    pub nearest: AccessDto,
    pub sources: Vec<SourceDto>,
    /// Sources before `limit` applied.
    pub sources_total: usize,
    pub excluded: Vec<ExcludedOptionDto>,
    pub assumptions: Vec<String>,
}

/// One market to sell the point's lot at: the usual evaluation of the route from the point,
/// and how it joins the network.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct OutletDto {
    pub access: AccessDto,
    #[serde(flatten)]
    pub evaluation: EvaluationDto,
}

/// Sell mode: markets ranked by net value per kg for a lot leaving the point, best first.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SellingResponse {
    pub commodity: String,
    pub variant: String,
    pub grade: String,
    pub qty_kg: f64,
    #[schemars(with = "String")]
    pub as_of: NaiveDate,
    pub point: PointDto,
    pub nearest: AccessDto,
    /// Farmgate price of the nearest producing area, as a reference for the lot's value at
    /// the point.
    pub farmgate_price: Option<PriceBasisDto>,
    pub outlets: Vec<OutletDto>,
    pub outlets_total: usize,
    pub excluded: Vec<ExcludedOptionDto>,
}
