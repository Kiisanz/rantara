//! Valuing every corridor for one departure: route plan, trading-hours discount, net value.

use chrono::{Duration, NaiveDateTime, NaiveTime, Timelike};
use domain::ChainLevel;
use engine::{DestinationInput, GradeModel, LotInput, PeakWindow, UnloadingWindow};
use store::MarketHours;

use super::inputs::SimulationInputs;
use super::resolve::ResolvedRequest;
use super::route_plan::{PlanInput, RoutePlan, plan};
use super::service::SimulationService;
use crate::dto::{
    EvaluationContext, EvaluationDto, PriceBasisDto, PriceIssueDto, SkippedCorridorDto,
};

/// Lots are sold wholesale at the destination. Published prices are ungraded averages; the
/// engine treats them as the grade-A reference and applies its grade factors itself.
pub(super) const DESTINATION_CHAIN_LEVEL: ChainLevel = ChainLevel::Wholesale;

/// Corridors valued for one departure, best first, and those that could not be priced.
pub(crate) struct Ranking {
    pub(crate) ranked: Vec<EvaluationDto>,
    pub(crate) skipped: Vec<SkippedCorridorDto>,
}

impl SimulationService {
    /// Values every corridor for one departure, best first. Pure over `inputs`.
    pub(crate) fn rank(
        &self,
        inputs: &SimulationInputs,
        resolved: &ResolvedRequest,
        departure: Option<NaiveDateTime>,
    ) -> Ranking {
        let lot = LotInput {
            qty_kg: resolved.qty_kg,
            grade: resolved.grade,
        };
        let grade_model = GradeModel::from(self.options.grade_model);

        let mut ranked: Vec<EvaluationDto> = Vec::new();
        let mut skipped: Vec<SkippedCorridorDto> = Vec::new();
        for route in &inputs.routes {
            let (Some((origin_id, origin_name)), Some((destination_id, destination_name))) =
                (route.origin(), route.destination())
            else {
                continue;
            };
            let Some(destination_price) = inputs.destination_prices.get(destination_id) else {
                skipped.push(SkippedCorridorDto {
                    corridor_id: route.summary.id.clone(),
                    reason: format!(
                        "no published {} price for {} ({}) between {} and {}",
                        DESTINATION_CHAIN_LEVEL,
                        destination_name,
                        resolved.variant,
                        resolved.prices_not_before,
                        resolved.as_of
                    ),
                    price_issue: None,
                });
                continue;
            };
            if let Some(issue) = inputs.price_issues.get(destination_id) {
                skipped.push(SkippedCorridorDto {
                    corridor_id: route.summary.id.clone(),
                    reason: format!(
                        "the {} price for {} ({}) is held back to be checked: {}",
                        DESTINATION_CHAIN_LEVEL,
                        destination_name,
                        resolved.variant,
                        match issue {
                            engine::PriceIssue::Stale { unchanged_days } =>
                                format!("unchanged for {unchanged_days} days"),
                            engine::PriceIssue::Outlier { deviation_pct, .. } =>
                                format!("{deviation_pct:+.0}% from the median of all markets"),
                        }
                    ),
                    price_issue: Some(PriceIssueDto::new(
                        destination_price.stored.price.price,
                        *issue,
                    )),
                });
                continue;
            }
            let hours = inputs.market_hours.get(destination_id);
            let route_plan = plan(&PlanInput {
                route,
                departure,
                fixed_temp_c: resolved.temp_c,
                forecasts: &inputs.forecasts,
                window: hours.map(unloading_window),
                options: &self.options,
            });
            // Sold when unloaded: arrival plus any wait for the market to open.
            let ready = route_plan.arrival.map(|arrival| {
                arrival + Duration::minutes((route_plan.wait_h * 60.0).round() as i64)
            });
            let hours_late = match (ready, hours.and_then(peak_window)) {
                (Some(ready), Some(peak)) => {
                    peak.hours_late(f64::from(ready.hour() * 60 + ready.minute()))
                }
                _ => 0.0,
            };
            let peak_discount_pct = self.options.peak_penalty.discount_pct(hours_late);
            let tonnes = resolved.qty_kg / 1000.0;
            let distance_cost =
                route.summary.distance_km * resolved.freight_rate_per_km_ton * tonnes;
            let climb_cost =
                route_plan.ascent_m() / 100.0 * self.options.ascent_cost_per_100m_per_ton * tonnes;
            let destination = DestinationInput {
                node_id: destination_id.to_string(),
                name: destination_name.to_string(),
                market_price: destination_price.stored.price.price
                    * (1.0 - peak_discount_pct / 100.0),
                freight_cost: distance_cost + route_plan.toll_cost() + climb_cost,
                queue_cost: resolved.queue_cost,
                handling_cost: resolved.handling_cost,
                reject_rate: resolved.reject_rate,
            };
            let mut evaluation = engine::evaluate(
                &inputs.profile,
                &lot,
                &route_plan.conditions(),
                &destination,
                &grade_model,
            );
            let price = &destination_price.stored.price;
            evaluation.assumptions.push(format!(
                "destination price: {} {} {} for {}, {} (grade A reference)",
                price.source,
                price.chain_level,
                price.location.name,
                price.variant,
                price.observed_on
            ));
            evaluation
                .assumptions
                .extend(plan_assumptions(&route_plan, hours));
            if peak_discount_pct > 0.0 {
                evaluation.assumptions.push(format!(
                    "sold {hours_late:.1} h after the market's main trading hours: price {peak_discount_pct}% lower (estimate)"
                ));
            }
            // Gross value is linear in the price: what the discount took away.
            let peak_discount_value = if peak_discount_pct > 0.0 {
                evaluation.gross_value * peak_discount_pct / (100.0 - peak_discount_pct)
            } else {
                0.0
            };
            let context = EvaluationContext {
                peak_window: hours.and_then(peak_label),
                hours_late,
                peak_discount_pct,
                peak_discount_value,
                unloading_window: hours.map(unloading_label),
                distance_cost,
                climb_cost,
                plan: route_plan,
                corridor_id: route.summary.id.clone(),
                corridor_name: route.summary.name.clone(),
                origin_id: origin_id.to_string(),
                origin_name: origin_name.to_string(),
                distance_km: route.summary.distance_km,
                qty_kg: resolved.qty_kg,
                destination_price: PriceBasisDto::new(destination_price, resolved.as_of),
                origin_farmgate_price: inputs
                    .origin_prices
                    .get(origin_id)
                    .map(|farmgate| PriceBasisDto::new(farmgate, resolved.as_of)),
            };
            ranked.push(EvaluationDto::new(context, evaluation));
        }

        engine::sort_by_net_value(&mut ranked, |evaluation| evaluation.net_value);
        Ranking { ranked, skipped }
    }
}

/// Unloading hours as `HH:MM-HH:MM`.
pub(super) fn unloading_label(hours: &MarketHours) -> String {
    format!(
        "{}-{}",
        hours.opens.format("%H:%M"),
        hours.closes.format("%H:%M")
    )
}

/// Main trading hours as `HH:MM-HH:MM`, when known.
pub(super) fn peak_label(hours: &MarketHours) -> Option<String> {
    hours
        .peak
        .map(|(starts, ends)| format!("{}-{}", starts.format("%H:%M"), ends.format("%H:%M")))
}

fn unloading_window(hours: &MarketHours) -> UnloadingWindow {
    let minutes = |time: NaiveTime| f64::from(time.hour() * 60 + time.minute());
    UnloadingWindow::new(minutes(hours.opens), minutes(hours.closes))
}

fn peak_window(hours: &MarketHours) -> Option<PeakWindow> {
    let minutes = |time: NaiveTime| f64::from(time.hour() * 60 + time.minute());
    hours
        .peak
        .map(|(starts, ends)| PeakWindow::new(minutes(starts), minutes(ends)))
}

fn plan_assumptions(route_plan: &RoutePlan, hours: Option<&MarketHours>) -> Vec<String> {
    let mut lines = vec![format!(
        "temperature: {} of {} leg(s) from the hourly forecast",
        route_plan.forecast_legs(),
        route_plan.legs.len()
    )];
    match (hours, route_plan.arrival) {
        (Some(hours), Some(_)) if route_plan.wait_h > 0.0 => lines.push(format!(
            "arrives outside unloading hours {}-{}: parked {:.1}h until they open ({})",
            hours.opens.format("%H:%M"),
            hours.closes.format("%H:%M"),
            route_plan.wait_h,
            hours.note
        )),
        (Some(hours), Some(_)) => lines.push(format!(
            "arrives within unloading hours {}-{}",
            hours.opens.format("%H:%M"),
            hours.closes.format("%H:%M")
        )),
        (Some(_), None) => lines.push("unloading hours not checked: no departure hour".into()),
        (None, _) => {}
    }
    if route_plan.rainy_legs() > 0 {
        lines.push(format!(
            "rain on {} leg(s) adds {:.0} min of driving (slower on wet roads)",
            route_plan.rainy_legs(),
            route_plan.rain_delay_h() * 60.0
        ));
    }
    lines.push(format!(
        "toll Rp{:.0} (class I, estimated); climb {:.0} m",
        route_plan.toll_cost(),
        route_plan.ascent_m()
    ));
    lines
}
