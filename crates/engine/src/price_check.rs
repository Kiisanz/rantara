//! Screening published destination prices before they drive a ranking.
//!
//! Public wholesale series are sometimes left unchanged for weeks or carry a value far from
//! every other market's (a wrong unit, a typo, a stale entry). Ranking on such a price sends a
//! truck across Java for a gap that does not exist, so a suspect price is held back and shown
//! as "to be checked" instead.

use serde::Serialize;

/// Thresholds for holding a price back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceCheck {
    /// A price unchanged for at least this many days is treated as stale.
    pub stale_days: i64,
    /// A price this far (percent) from the median of all markets is treated as an outlier.
    pub outlier_pct: f64,
}

/// Why a price was held back.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PriceIssue {
    /// Same value for `unchanged_days` days.
    Stale { unchanged_days: i64 },
    /// `deviation_pct` away from the `median` of all markets (signed: below is negative).
    Outlier { deviation_pct: f64, median: f64 },
}

impl PriceCheck {
    /// The issue with `price`, unchanged for `unchanged_days`, against the markets' `median`.
    /// Staleness is reported first: a stale price is also the likelier cause of an outlier.
    pub fn check(
        &self,
        price: f64,
        unchanged_days: i64,
        median: Option<f64>,
    ) -> Option<PriceIssue> {
        if unchanged_days >= self.stale_days {
            return Some(PriceIssue::Stale { unchanged_days });
        }
        let median = median.filter(|m| *m > 0.0)?;
        let deviation_pct = (price - median) / median * 100.0;
        (deviation_pct.abs() > self.outlier_pct).then_some(PriceIssue::Outlier {
            deviation_pct,
            median,
        })
    }
}

/// Median of `values`, or `None` when empty.
pub fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    Some(if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHECK: PriceCheck = PriceCheck {
        stale_days: 10,
        outlier_pct: 35.0,
    };

    #[test]
    fn median_of_odd_and_even_counts() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), Some(2.5));
        assert_eq!(median(&[]), None);
    }

    #[test]
    fn a_long_unchanged_price_is_stale() {
        assert_eq!(
            CHECK.check(70_000.0, 13, Some(71_500.0)),
            Some(PriceIssue::Stale { unchanged_days: 13 })
        );
        assert_eq!(CHECK.check(70_000.0, 9, Some(71_500.0)), None);
    }

    #[test]
    fn a_price_far_from_the_median_is_an_outlier() {
        match CHECK.check(35_500.0, 2, Some(71_500.0)) {
            Some(PriceIssue::Outlier { deviation_pct, .. }) => {
                assert!((deviation_pct + 50.3).abs() < 0.1)
            }
            other => panic!("expected an outlier, got {other:?}"),
        }
        // 88,000 is 23% above 71,500: within the band.
        assert_eq!(CHECK.check(88_000.0, 2, Some(71_500.0)), None);
        assert_eq!(CHECK.check(35_500.0, 2, None), None);
    }
}
