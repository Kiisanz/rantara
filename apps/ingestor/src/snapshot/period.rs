use chrono::{Duration, FixedOffset, NaiveDate, Utc};

/// Inclusive range of calendar days (WIB, UTC+7) a run records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub first: NaiveDate,
    pub last: NaiveDate,
}

impl Period {
    /// `days` days ending at `last`, or ending today in WIB when `last` is unset.
    pub fn ending(last: Option<NaiveDate>, days: u32) -> Self {
        let last = last.unwrap_or_else(today_wib);
        let first = last - Duration::days(i64::from(days.max(1)) - 1);
        Self { first, last }
    }

    pub fn days(&self) -> impl Iterator<Item = NaiveDate> + '_ {
        self.first.iter_days().take_while(|day| *day <= self.last)
    }

    /// This period widened backwards to at least `days` days.
    pub fn with_lookback(&self, days: u32) -> Self {
        let lookback_first = self.last - Duration::days(i64::from(days.max(1)) - 1);
        Self {
            first: self.first.min(lookback_first),
            last: self.last,
        }
    }
}

fn today_wib() -> NaiveDate {
    let wib = FixedOffset::east_opt(7 * 3600).expect("valid offset");
    Utc::now().with_timezone(&wib).date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    #[test]
    fn single_day_by_default() {
        let period = Period::ending(Some(day(22)), 1);
        assert_eq!(period.days().collect::<Vec<_>>(), vec![day(22)]);
    }

    #[test]
    fn backfill_and_lookback() {
        let period = Period::ending(Some(day(22)), 3);
        assert_eq!(period.first, day(20));
        assert_eq!(period.with_lookback(7).first, day(16));
        assert_eq!(period.with_lookback(2).first, day(20));
    }
}
