use serde::{Deserialize, Serialize};

const MINUTES_PER_DAY: f64 = 1440.0;

/// A market's main trading hours, in minutes after local midnight; `starts > ends` wraps
/// midnight. A lot sold after them meets fewer and smaller buyers and fetches less.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PeakWindow {
    pub starts_min: f64,
    pub ends_min: f64,
}

impl PeakWindow {
    pub fn new(starts_min: f64, ends_min: f64) -> Self {
        Self {
            starts_min: starts_min.rem_euclid(MINUTES_PER_DAY),
            ends_min: ends_min.rem_euclid(MINUTES_PER_DAY),
        }
    }

    pub fn contains(&self, minute_of_day: f64) -> bool {
        let m = minute_of_day.rem_euclid(MINUTES_PER_DAY);
        if self.starts_min <= self.ends_min {
            (self.starts_min..self.ends_min).contains(&m)
        } else {
            m >= self.starts_min || m < self.ends_min
        }
    }

    /// Hours past the end of the trading hours for a lot ready to sell at `minute_of_day`, or 0
    /// when it is ready during them or early for the next ones (it is held for those; waiting
    /// for the market to open is already costed as the wait). A lot counts as late when the last
    /// end is nearer than the next start.
    pub fn hours_late(&self, minute_of_day: f64) -> f64 {
        if self.contains(minute_of_day) {
            return 0.0;
        }
        let since_end = (minute_of_day - self.ends_min).rem_euclid(MINUTES_PER_DAY);
        let until_start = (self.starts_min - minute_of_day).rem_euclid(MINUTES_PER_DAY);
        if since_end < until_start {
            since_end / 60.0
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: f64) -> f64 {
        h * 60.0
    }

    #[test]
    fn ready_during_or_before_the_trading_hours_is_on_time() {
        let peak = PeakWindow::new(at(2.0), at(6.0));
        assert_eq!(peak.hours_late(at(3.0)), 0.0);
        // Unloaded at 18:00 after waiting for the market: held for the 02:00 trade.
        assert_eq!(peak.hours_late(at(18.0)), 0.0);
        assert_eq!(peak.hours_late(at(1.5)), 0.0);
    }

    #[test]
    fn ready_after_the_trading_hours_is_late_by_the_hours_since_they_ended() {
        let peak = PeakWindow::new(at(2.0), at(6.0));
        assert_eq!(peak.hours_late(at(6.5)), 0.5);
        assert_eq!(peak.hours_late(at(13.0)), 7.0);
    }

    #[test]
    fn windows_may_wrap_midnight() {
        let peak = PeakWindow::new(at(23.0), at(4.0));
        assert!(peak.contains(at(0.5)));
        assert_eq!(peak.hours_late(at(5.0)), 1.0);
        assert_eq!(peak.hours_late(at(20.0)), 0.0);
    }
}
