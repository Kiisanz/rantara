use rustnx::openapi::JsonSchema;
use serde::Serialize;

use super::PriceIssueDto;

/// A destination market in a simulation: its price, hours and best corridor. Listed for every
/// market the request's corridors reach, however `limit` cuts the ranking.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct MarketQuoteDto {
    pub node_id: String,
    pub name: String,
    /// Published wholesale price used (grade A reference); absent without a recent one.
    pub price: Option<f64>,
    /// Unloading window (WIB), e.g. `18:00-08:00`, when known.
    pub unloading_window: Option<String>,
    /// Main trading hours (WIB), when known (estimate).
    pub peak_window: Option<String>,
    /// The best-ranked corridor into the market and its net value per kg.
    pub best_corridor_id: Option<String>,
    pub best_net_per_kg: Option<f64>,
    /// Set when the price was held back from the ranking as "to be checked".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_issue: Option<PriceIssueDto>,
}
