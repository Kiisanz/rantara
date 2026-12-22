use chrono::NaiveTime;
use rustnx::data::Entity;

/// Row of `market_hours`: when a wholesale market accepts unloading and trades most (WIB).
#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "market_hours")]
pub(crate) struct MarketHoursRow {
    #[key]
    pub node_id: String,
    pub unloading_opens: NaiveTime,
    pub unloading_closes: NaiveTime,
    pub note: String,
    pub peak_starts: Option<NaiveTime>,
    pub peak_ends: Option<NaiveTime>,
}
