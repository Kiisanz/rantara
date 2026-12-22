//! Sell mode ("Jual"): where a lot leaving a point (a farm) fetches the most per kg.
//!
//! The mirror of supply mode: the lot joins the network at a node near the point (a producing
//! area or a waypoint) by the access estimate, then follows a corridor from there to its
//! market. Each market keeps its quickest way; the usual ranking values the routes.

use std::collections::HashMap;

use domain::ChainLevel;
use store::CorridorRoute;

use super::point::{self, Access, POINT_NODE};
use super::rank::Ranking;
use super::service::SimulationService;
use crate::dto::{
    ExcludedOptionDto, ExclusionKind, OutletDto, PointTripRequest, PriceBasisDto, SellingResponse,
};
use crate::error::ApiError;

impl SimulationService {
    pub async fn selling(&self, request: PointTripRequest) -> Result<SellingResponse, ApiError> {
        let trip = self.resolve_trip(&request)?;
        let nodes = self.network.node_points().await?;
        let settings = self.options.point_access;
        // A lot joins the network on the way out: anywhere but at a market.
        let ways = point::candidates(
            &nodes,
            &request.point,
            |n| n.node_type != "market",
            &settings,
        )?;
        let nearest = point::nearest(&nodes, &request.point, &settings)
            .map(|access| access.dto())
            .unwrap_or_else(|| ways[0].dto());
        let all_routes = self.network_routes().await?;

        let mut best: HashMap<String, (CorridorRoute, Access)> = HashMap::new();
        for access in &ways {
            for route in &all_routes {
                let Some(rest) = route.from_node(&access.node.id) else {
                    continue;
                };
                let routed = point::with_access(
                    Some(rest),
                    access,
                    false,
                    &route.summary.id,
                    &route.summary.name,
                );
                let Some((destination, _)) = routed.destination() else {
                    continue;
                };
                let destination = destination.to_string();
                let quicker = best.get(&destination).is_none_or(|(current, _)| {
                    routed.summary.baseline_min < current.summary.baseline_min
                });
                if quicker {
                    best.insert(destination, (routed, access.clone()));
                }
            }
        }
        if best.is_empty() {
            return Err(ApiError::NotFound(
                "no market is reachable from the point".into(),
            ));
        }
        let (routes, accesses): (Vec<CorridorRoute>, Vec<(String, Access)>) = best
            .into_values()
            .map(|(route, access)| {
                let id = route.summary.id.clone();
                (route, (id, access))
            })
            .unzip();
        let accesses: HashMap<String, Access> = accesses.into_iter().collect();

        let resolved = &trip.resolved;
        let departures: Vec<_> = resolved.departure.into_iter().collect();
        let mut inputs = self
            .load_for(resolved, &all_routes, routes, &departures)
            .await?;
        // The lot's value at the point: the nearest producing area's farmgate price.
        let farmgate = match point::candidates(
            &nodes,
            &request.point,
            |n| n.node_type == "producer",
            &settings,
        ) {
            Ok(producers) => {
                let ids: Vec<String> = producers.iter().map(|a| a.node.id.clone()).collect();
                let prices = self
                    .prices
                    .latest_for_nodes(
                        &ids,
                        &resolved.commodity,
                        &resolved.variant,
                        ChainLevel::Farmgate,
                        resolved.prices_not_before,
                        resolved.as_of,
                    )
                    .await?;
                ids.iter().find_map(|id| prices.get(id).cloned())
            }
            Err(_) => None,
        };
        if let Some(price) = &farmgate {
            inputs
                .origin_prices
                .insert(POINT_NODE.to_string(), price.clone());
        }

        let market_names: HashMap<String, (String, String)> = inputs
            .routes
            .iter()
            .filter_map(|route| {
                route.destination().map(|(id, name)| {
                    (route.summary.id.clone(), (id.to_string(), name.to_string()))
                })
            })
            .collect();
        let Ranking { ranked, skipped } = self.rank(&inputs, resolved, resolved.departure);
        let mut excluded: Vec<ExcludedOptionDto> = skipped
            .into_iter()
            .map(|skip| {
                let (id, name) = market_names
                    .get(&skip.corridor_id)
                    .cloned()
                    .unwrap_or_else(|| (skip.corridor_id.clone(), skip.corridor_id.clone()));
                ExcludedOptionDto {
                    id,
                    name,
                    kind: if skip.price_issue.is_some() {
                        ExclusionKind::PriceCheck
                    } else {
                        ExclusionKind::NoPrice
                    },
                    reason: skip.reason,
                }
            })
            .collect();
        let mut outlets = Vec::new();
        for mut evaluation in ranked {
            let Some(access) = accesses.get(&evaluation.corridor_id) else {
                continue;
            };
            if let Some((kind, reason)) = trip.too_far(evaluation.drive_h, evaluation.spoilage_pct)
            {
                excluded.push(ExcludedOptionDto {
                    id: evaluation.destination_id.clone(),
                    name: evaluation.destination_name.clone(),
                    kind,
                    reason,
                });
                continue;
            }
            evaluation.legs.clear();
            evaluation.assumptions.clear();
            outlets.push(OutletDto {
                access: access.dto(),
                evaluation,
            });
        }
        let outlets_total = outlets.len();
        if let Some(limit) = resolved.limit {
            outlets.truncate(limit);
        }

        Ok(SellingResponse {
            commodity: resolved.commodity.to_string(),
            variant: resolved.variant.clone(),
            grade: resolved.grade.to_string(),
            qty_kg: resolved.qty_kg,
            as_of: resolved.as_of,
            point: request.point,
            nearest,
            farmgate_price: farmgate.map(|price| PriceBasisDto::new(&price, resolved.as_of)),
            outlets,
            outlets_total,
            excluded,
        })
    }
}
