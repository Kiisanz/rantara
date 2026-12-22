//! The destination markets of a simulation, summarised once whatever the ranking's limit.

use std::collections::BTreeMap;

use super::inputs::SimulationInputs;
use super::rank::{peak_label, unloading_label};
use crate::dto::{EvaluationDto, MarketQuoteDto, PriceIssueDto};

/// One quote per destination of `inputs.routes`, in name order; `ranked` is best first.
pub(super) fn market_quotes(
    inputs: &SimulationInputs,
    ranked: &[EvaluationDto],
) -> Vec<MarketQuoteDto> {
    let destinations: BTreeMap<&str, &str> = inputs
        .routes
        .iter()
        .filter_map(|route| route.destination())
        .collect();
    let mut quotes: Vec<MarketQuoteDto> = destinations
        .into_iter()
        .map(|(id, name)| {
            let best = ranked.iter().find(|e| e.destination_id == id);
            let price = inputs
                .destination_prices
                .get(id)
                .map(|p| p.stored.price.price);
            let hours = inputs.market_hours.get(id);
            MarketQuoteDto {
                node_id: id.to_string(),
                name: name.to_string(),
                price,
                unloading_window: hours.map(unloading_label),
                peak_window: hours.and_then(peak_label),
                best_corridor_id: best.map(|e| e.corridor_id.clone()),
                best_net_per_kg: best.map(|e| e.net_per_kg),
                price_issue: inputs
                    .price_issues
                    .get(id)
                    .zip(price)
                    .map(|(issue, price)| PriceIssueDto::new(price, *issue)),
            }
        })
        .collect();
    quotes.sort_by(|a, b| a.name.cmp(&b.name));
    quotes
}
