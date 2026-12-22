//! Daily published prices per market or area (`market_prices`).

mod filter;
mod freshness;
mod node_prices;
mod read;
mod records;
mod write;

use rustnx::data::DbContext;

pub use filter::MarketPriceFilter;
pub use freshness::SourceFreshness;
pub use node_prices::NodePrice;
pub use records::{DailyAggregate, LatestMarketPrice, LevelSummary, StoredMarketPrice};
pub use write::UpsertOutcome;

#[derive(Clone)]
pub struct MarketPriceRepository {
    db: DbContext,
}

impl MarketPriceRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }
}
