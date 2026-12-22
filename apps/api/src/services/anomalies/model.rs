//! What an anomaly is: its kind, the price concerned, and how severe it is.

use chrono::NaiveDate;
use store::StoredMarketPrice;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    High,
    Medium,
    Low,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AnomalyKind {
    /// The newest value is far outside the series' recent range and moved unlike its peers:
    /// up or down while they did not, or much more or less than they did.
    PriceOutlier {
        baseline_median: f64,
        change_pct: f64,
        robust_z: f64,
        /// Median `change_pct` of the peer series over the same baseline.
        peer_change_pct: f64,
    },
    /// The same value repeated on consecutive observation days of a series that normally moves.
    StaleValue { unchanged_days: usize },
    /// A lower chain level priced above a higher one at the same place and day
    /// (farmgate over wholesale, or wholesale over retail).
    InvertedChain { higher: Box<StoredMarketPrice> },
    /// A source with no new day for a while.
    LateSource {
        source: String,
        latest_observed_on: NaiveDate,
        age_days: i64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Anomaly {
    pub kind: AnomalyKind,
    pub severity: Severity,
    /// The price concerned; `None` for source-level anomalies.
    pub price: Option<StoredMarketPrice>,
}
