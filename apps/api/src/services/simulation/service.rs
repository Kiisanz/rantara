//! The simulation service: one lot, one departure, every corridor ranked and stored.

use chrono::NaiveDateTime;
use rustnx::hosting::{DiError, Options, ResolveContext};
use store::{
    CommodityProfileRepository, MarketPriceRepository, NetworkRepository,
    RouteConditionsRepository, SimulationRepository,
};
use uuid::Uuid;

use super::markets::market_quotes;
use super::rank::Ranking;
use super::resolve::no_priced_corridor;
use crate::dto::{SimulateRequest, SimulateResponse};
use crate::error::ApiError;
use crate::settings::SimulationOptions;

/// Scoped application service; every dependency comes from the DI container.
pub struct SimulationService {
    pub(super) profiles: CommodityProfileRepository,
    pub(super) network: NetworkRepository,
    pub(super) prices: MarketPriceRepository,
    pub(super) conditions: RouteConditionsRepository,
    pub(super) simulations: SimulationRepository,
    pub(super) options: Options<SimulationOptions>,
}

impl SimulationService {
    /// DI factory.
    pub fn from_services(ctx: &mut ResolveContext<'_>) -> Result<Self, DiError> {
        Ok(Self {
            profiles: (*ctx.get::<CommodityProfileRepository>()?).clone(),
            network: (*ctx.get::<NetworkRepository>()?).clone(),
            prices: (*ctx.get::<MarketPriceRepository>()?).clone(),
            conditions: (*ctx.get::<RouteConditionsRepository>()?).clone(),
            simulations: (*ctx.get::<SimulationRepository>()?).clone(),
            options: (*ctx.get::<Options<SimulationOptions>>()?).clone(),
        })
    }

    pub(crate) fn options(&self) -> &SimulationOptions {
        &self.options
    }

    pub async fn simulate(&self, request: SimulateRequest) -> Result<SimulateResponse, ApiError> {
        let resolved = self.resolve(&request)?;
        let departures: Vec<NaiveDateTime> = resolved.departure.into_iter().collect();
        let inputs = self.load(&resolved, &departures).await?;
        let Ranking {
            mut ranked,
            skipped,
        } = self.rank(&inputs, &resolved, resolved.departure);
        if ranked.is_empty() {
            return Err(no_priced_corridor(&resolved));
        }
        let markets = market_quotes(&inputs, &ranked);
        let ranked_total = ranked.len();
        if let Some(limit) = resolved.limit {
            ranked.truncate(limit);
        }
        if request.include_details == Some(false) {
            for evaluation in &mut ranked {
                evaluation.legs.clear();
                evaluation.assumptions.clear();
            }
        }

        let simulation_id = Uuid::new_v4();
        let response = SimulateResponse {
            simulation_id: simulation_id.to_string(),
            commodity: resolved.commodity.to_string(),
            variant: resolved.variant,
            grade: resolved.grade.to_string(),
            qty_kg: resolved.qty_kg,
            as_of: resolved.as_of,
            prices_not_before: resolved.prices_not_before,
            temp_c: resolved.temp_c,
            temp_basis: resolved.temp_basis,
            freight_rate_per_km_ton: resolved.freight_rate_per_km_ton,
            ascent_cost_per_100m_per_ton: self.options.ascent_cost_per_100m_per_ton,
            reject_rate: resolved.reject_rate,
            queue_cost: resolved.queue_cost,
            handling_cost: resolved.handling_cost,
            ranked,
            ranked_total,
            markets,
            skipped,
        };

        self.simulations
            .insert(
                simulation_id,
                &serde_json::to_value(&request)?,
                &audit_record(&response)?,
            )
            .await?;
        Ok(response)
    }
}

/// Evaluations kept in the audit log; the rest are counted. A full Java ranking is close to a
/// megabyte and the request replays it (same `as_of`), so the log keeps what was shown first.
const AUDITED_EVALUATIONS: usize = 10;

/// The response as logged: settings and the best evaluations, without their legs.
fn audit_record(response: &SimulateResponse) -> Result<serde_json::Value, serde_json::Error> {
    let mut record = serde_json::to_value(response)?;
    if let Some(object) = record.as_object_mut() {
        if let Some(serde_json::Value::Array(ranked)) = object.get_mut("ranked") {
            ranked.truncate(AUDITED_EVALUATIONS);
            for evaluation in ranked.iter_mut().filter_map(|e| e.as_object_mut()) {
                evaluation.remove("legs");
            }
        }
        object.insert("ranked_count".into(), response.ranked.len().into());
        object.insert("skipped_count".into(), response.skipped.len().into());
        object.remove("skipped");
    }
    Ok(record)
}
