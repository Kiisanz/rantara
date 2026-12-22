//! Loading what a simulation reads: profile, network, prices, market hours and forecasts.

use std::collections::{BTreeMap, HashMap};

use chrono::{Duration, NaiveDateTime};
use domain::{ChainLevel, CommodityProfile};
use engine::{PriceCheck, PriceIssue, median};
use store::{CorridorRoute, MarketHours, NodePrice, WeatherSeries};

use super::rank::DESTINATION_CHAIN_LEVEL;
use super::resolve::ResolvedRequest;
use super::route_plan::wib_to_utc;
use super::service::SimulationService;
use crate::error::ApiError;

/// Lots are bought at farmgate at the origin.
const ORIGIN_CHAIN_LEVEL: ChainLevel = ChainLevel::Farmgate;

/// Everything a simulation reads, loaded once for one departure or a sweep of them.
pub(crate) struct SimulationInputs {
    pub(super) profile: CommodityProfile,
    pub(super) routes: Vec<CorridorRoute>,
    pub(super) destination_prices: HashMap<String, NodePrice>,
    /// Destination prices held back as "to be checked", by node.
    pub(super) price_issues: HashMap<String, PriceIssue>,
    pub(super) origin_prices: HashMap<String, NodePrice>,
    pub(super) market_hours: HashMap<String, MarketHours>,
    pub(super) forecasts: WeatherSeries,
}

impl SimulationService {
    /// Profile, network, prices, market hours and forecasts covering every departure, for
    /// the corridors the request's filters keep.
    pub(crate) async fn load(
        &self,
        resolved: &ResolvedRequest,
        departures: &[NaiveDateTime],
    ) -> Result<SimulationInputs, ApiError> {
        let all_routes = self.network_routes().await?;
        for (filter, value, side) in [
            ("origin", &resolved.origin, 0),
            ("destination", &resolved.destination, 1),
        ] {
            if let Some(node) = value {
                let known = all_routes.iter().any(|route| {
                    let end = if side == 0 {
                        route.origin()
                    } else {
                        route.destination()
                    };
                    end.is_some_and(|(id, _)| id == node)
                });
                if !known {
                    return Err(ApiError::BadRequest(format!(
                        "no corridor has {filter} '{node}'"
                    )));
                }
            }
        }

        let routes: Vec<CorridorRoute> = all_routes
            .iter()
            .filter(|route| match (route.origin(), route.destination()) {
                (Some((origin, _)), Some((destination, _))) => {
                    resolved.keeps(&route.summary.id, origin, destination)
                }
                _ => false,
            })
            .cloned()
            .collect();
        self.load_for(resolved, &all_routes, routes, departures)
            .await
    }

    /// Every corridor of the network with its segments.
    pub(crate) async fn network_routes(&self) -> Result<Vec<CorridorRoute>, ApiError> {
        Ok(self
            .network
            .corridor_routes()
            .await?
            .into_iter()
            .filter(|route| !route.segments.is_empty())
            .collect())
    }

    /// As `load`, for `routes` built by the caller (parts of `all_routes`, or routes to and
    /// from a point off the network).
    pub(crate) async fn load_for(
        &self,
        resolved: &ResolvedRequest,
        all_routes: &[CorridorRoute],
        routes: Vec<CorridorRoute>,
        departures: &[NaiveDateTime],
    ) -> Result<SimulationInputs, ApiError> {
        let profile = self
            .profiles
            .find(&resolved.commodity, &self.options.tenant_id)
            .await?
            .ok_or_else(|| {
                ApiError::BadRequest(format!("unknown commodity '{}'", resolved.commodity))
            })?;

        // Every destination is priced, whatever the filters, so the price check compares each
        // market with all of them.
        let mut destination_ids: Vec<String> = all_routes
            .iter()
            .filter_map(|route| route.destination().map(|(id, _)| id.to_string()))
            .collect();
        destination_ids.sort();
        destination_ids.dedup();
        let origin_ids: Vec<String> = routes
            .iter()
            .filter_map(|route| route.origin().map(|(id, _)| id.to_string()))
            .collect();
        let destination_prices = self
            .prices
            .latest_for_nodes(
                &destination_ids,
                &resolved.commodity,
                &resolved.variant,
                DESTINATION_CHAIN_LEVEL,
                resolved.prices_not_before,
                resolved.as_of,
            )
            .await?;
        let origin_prices = self
            .prices
            .latest_for_nodes(
                &origin_ids,
                &resolved.commodity,
                &resolved.variant,
                ORIGIN_CHAIN_LEVEL,
                resolved.prices_not_before,
                resolved.as_of,
            )
            .await?;

        let price_issues = price_issues(
            &destination_prices,
            PriceCheck::from(self.options.price_check),
        );

        let market_hours = self.conditions.market_hours().await?;
        // Waits can push a lot into the next day: load a day and a half of forecasts past the
        // last departure. Loaded even with an explicit temperature, for the rain.
        let forecasts = match (departures.iter().min(), departures.iter().max()) {
            (Some(first), Some(last)) => {
                self.conditions
                    .forecasts(
                        wib_to_utc(*first) - Duration::hours(2),
                        wib_to_utc(*last) + Duration::hours(38),
                    )
                    .await?
            }
            _ => Default::default(),
        };

        Ok(SimulationInputs {
            profile,
            routes,
            destination_prices,
            price_issues,
            origin_prices,
            market_hours,
            forecasts,
        })
    }
}

/// Screens each destination price: unchanged too long, or too far from the median of all
/// destination series (each series counted once, however many nodes share it).
fn price_issues(
    prices: &HashMap<String, NodePrice>,
    check: PriceCheck,
) -> HashMap<String, PriceIssue> {
    let series: BTreeMap<(String, String), f64> = prices
        .values()
        .map(|node| {
            let location = &node.stored.price.location;
            (
                (location.level.to_string(), location.source_ref.clone()),
                node.stored.price.price,
            )
        })
        .collect();
    let median = median(&series.values().copied().collect::<Vec<_>>());
    prices
        .iter()
        .filter_map(|(node_id, node)| {
            let unchanged_days = (node.stored.price.observed_on - node.unchanged_since).num_days();
            check
                .check(node.stored.price.price, unchanged_days, median)
                .map(|issue| (node_id.clone(), issue))
        })
        .collect()
}
