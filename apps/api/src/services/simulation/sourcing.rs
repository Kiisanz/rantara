//! Supply mode ("Pasok"): which producing area to buy from for a point (a factory, a
//! warehouse), by landed cost per usable kg.
//!
//! Corridors run from producing areas to markets, so a haul to the point follows a corridor
//! up to a node near the point and covers the rest by the access estimate. Several nodes near
//! the point are tried; each producing area keeps its quickest way in.

use std::collections::HashMap;

use domain::ChainLevel;
use engine::{GradeModel, LotInput, PurchaseInput};
use store::CorridorRoute;

use super::point::{self, Access, POINT_NODE};
use super::route_plan::{LegKind, PlanInput, plan};
use super::service::SimulationService;
use crate::dto::{
    ExcludedOptionDto, ExclusionKind, PointTripRequest, PriceBasisDto, SourceDto, SourcingResponse,
};
use crate::error::ApiError;
use crate::settings::RainBand;

const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M";

/// How one producing area reaches the point.
struct Haul {
    corridor_id: Option<String>,
    access: Access,
}

impl SimulationService {
    pub async fn sourcing(&self, request: PointTripRequest) -> Result<SourcingResponse, ApiError> {
        let trip = self.resolve_trip(&request)?;
        let nodes = self.network.node_points().await?;
        let settings = self.options.point_access;
        let ways = point::candidates(&nodes, &request.point, |_| true, &settings)?;
        let nearest = point::nearest(&nodes, &request.point, &settings)
            .map(|access| access.dto())
            .unwrap_or_else(|| ways[0].dto());
        let all_routes = self.network_routes().await?;

        // Per producing area, the quickest route into the point over any of the ways in.
        let mut best: HashMap<String, (CorridorRoute, Haul)> = HashMap::new();
        for access in &ways {
            let options: Vec<(CorridorRoute, Option<String>)> =
                if access.node.node_type == "producer" {
                    let id = format!("local_{}", access.node.id);
                    let name = format!("{} -> point", access.node.name);
                    vec![(point::with_access(None, access, true, &id, &name), None)]
                } else {
                    all_routes
                        .iter()
                        .filter_map(|route| {
                            let prefix = route.up_to(&access.node.id)?;
                            let id = route.summary.id.clone();
                            let name = route.summary.name.clone();
                            Some((
                                point::with_access(Some(prefix), access, true, &id, &name),
                                Some(id),
                            ))
                        })
                        .collect()
                };
            for (route, corridor_id) in options {
                let Some((origin, _)) = route.origin() else {
                    continue;
                };
                let origin = origin.to_string();
                let quicker = best.get(&origin).is_none_or(|(current, _)| {
                    route.summary.baseline_min < current.summary.baseline_min
                });
                if quicker {
                    let haul = Haul {
                        corridor_id,
                        access: access.clone(),
                    };
                    best.insert(origin, (route, haul));
                }
            }
        }
        let (routes, hauls): (Vec<CorridorRoute>, Vec<(String, Haul)>) = best
            .into_values()
            .map(|(route, haul)| {
                let id = route.summary.id.clone();
                (route, (id, haul))
            })
            .unzip();
        let hauls: HashMap<String, Haul> = hauls.into_iter().collect();

        let departures: Vec<_> = trip.resolved.departure.into_iter().collect();
        let inputs = self
            .load_for(&trip.resolved, &all_routes, routes, &departures)
            .await?;
        let resolved = &trip.resolved;
        let lot = LotInput {
            qty_kg: resolved.qty_kg,
            grade: resolved.grade,
        };
        let grade_model = GradeModel::from(self.options.grade_model);
        let tonnes = resolved.qty_kg / 1000.0;

        let mut sources = Vec::new();
        let mut excluded = Vec::new();
        for route in &inputs.routes {
            let Some((origin_id, origin_name)) = route.origin() else {
                continue;
            };
            let Some(haul) = hauls.get(&route.summary.id) else {
                continue;
            };
            let Some(farmgate) = inputs.origin_prices.get(origin_id) else {
                excluded.push(ExcludedOptionDto {
                    id: origin_id.to_string(),
                    name: origin_name.to_string(),
                    kind: ExclusionKind::NoPrice,
                    reason: format!(
                        "no published {} price for {} between {} and {}",
                        ChainLevel::Farmgate,
                        resolved.variant,
                        resolved.prices_not_before,
                        resolved.as_of
                    ),
                });
                continue;
            };
            let route_plan = plan(&PlanInput {
                route,
                departure: resolved.departure,
                fixed_temp_c: resolved.temp_c,
                forecasts: &inputs.forecasts,
                window: None,
                options: &self.options,
            });
            let distance_cost =
                route.summary.distance_km * resolved.freight_rate_per_km_ton * tonnes;
            let climb_cost =
                route_plan.ascent_m() / 100.0 * self.options.ascent_cost_per_100m_per_ton * tonnes;
            let toll_cost = route_plan.toll_cost();
            let cost = engine::landed_cost(
                &inputs.profile,
                &lot,
                &route_plan.conditions(),
                &PurchaseInput {
                    farmgate_price: farmgate.stored.price.price,
                    freight_cost: distance_cost + toll_cost + climb_cost,
                    handling_cost: resolved.handling_cost,
                    reject_rate: resolved.reject_rate,
                },
                &grade_model,
            );
            let drives: Vec<_> = route_plan
                .legs
                .iter()
                .filter(|leg| leg.kind == LegKind::Drive)
                .collect();
            let drive_h: f64 = drives.iter().map(|leg| leg.duration_h).sum();
            if let Some((kind, reason)) = trip.too_far(drive_h, cost.spoilage_pct) {
                excluded.push(ExcludedOptionDto {
                    id: origin_id.to_string(),
                    name: origin_name.to_string(),
                    kind,
                    reason,
                });
                continue;
            }
            let path: Vec<String> = route
                .segments
                .first()
                .map(|first| first.segment.from_node.clone())
                .into_iter()
                .chain(route.segments.iter().map(|s| s.segment.to_node.clone()))
                .filter(|node| node != POINT_NODE)
                .collect();
            sources.push(SourceDto {
                origin_id: origin_id.to_string(),
                origin_name: origin_name.to_string(),
                corridor_id: haul.corridor_id.clone(),
                access: haul.access.dto(),
                path,
                farmgate_price: PriceBasisDto::new(farmgate, resolved.as_of),
                distance_km: (route.summary.distance_km * 10.0).round() / 10.0,
                drive_h,
                departs_at: resolved
                    .departure
                    .map(|time| time.format(TIME_FORMAT).to_string()),
                arrives_at: route_plan
                    .arrival
                    .map(|time| time.format(TIME_FORMAT).to_string()),
                temp_min_c: drives
                    .iter()
                    .map(|l| l.temp_c)
                    .fold(f64::INFINITY, f64::min),
                temp_max_c: drives
                    .iter()
                    .map(|l| l.temp_c)
                    .fold(f64::NEG_INFINITY, f64::max),
                rain: drives
                    .iter()
                    .map(|l| l.rain)
                    .max()
                    .unwrap_or(RainBand::None),
                spoilage_pct: cost.spoilage_pct,
                effective_grade: cost.effective_grade.to_string(),
                within_shelf_life: cost.within_shelf_life,
                purchase_cost: cost.purchase_cost,
                freight_cost: cost.freight_cost,
                toll_cost,
                climb_cost,
                handling_cost: cost.handling_cost,
                total_cost: cost.total_cost,
                usable_qty_kg: cost.usable_qty_kg,
                landed_cost_per_kg: cost.landed_cost_per_kg,
            });
        }
        if sources.is_empty() && excluded.is_empty() {
            return Err(ApiError::NotFound(
                "no producing area reaches the point".into(),
            ));
        }
        sources.sort_by(|a, b| a.landed_cost_per_kg.total_cmp(&b.landed_cost_per_kg));
        excluded.sort_by(|a, b| a.name.cmp(&b.name));
        let sources_total = sources.len();
        if let Some(limit) = resolved.limit {
            sources.truncate(limit);
        }

        Ok(SourcingResponse {
            commodity: resolved.commodity.to_string(),
            variant: resolved.variant.clone(),
            grade: resolved.grade.to_string(),
            qty_kg: resolved.qty_kg,
            as_of: resolved.as_of,
            point: request.point,
            nearest,
            sources,
            sources_total,
            excluded,
            assumptions: vec![
                format!(
                    "access to the point: straight line x {} at {} km/h (estimate, not routed)",
                    settings.detour_factor, settings.speed_kmh
                ),
                "the farmgate price is paid for the whole lot; spoilage and rejects reduce \
                 the usable weight the cost is spread over"
                    .to_string(),
                format!(
                    "freight {} IDR per km-tonne, handling {} IDR per lot, rejects {}",
                    resolved.freight_rate_per_km_ton, resolved.handling_cost, resolved.reject_rate
                ),
            ],
        })
    }
}
