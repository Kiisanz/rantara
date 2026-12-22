use serde::{Deserialize, Serialize};

const MINUTES_PER_DAY: f64 = 1440.0;

/// When a market accepts unloading, in minutes after local midnight. `opens > closes` wraps
/// midnight (18:00 to 08:00); `opens == closes` means always open.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UnloadingWindow {
    pub opens_min: f64,
    pub closes_min: f64,
}

impl UnloadingWindow {
    pub fn new(opens_min: f64, closes_min: f64) -> Self {
        Self {
            opens_min: opens_min.rem_euclid(MINUTES_PER_DAY),
            closes_min: closes_min.rem_euclid(MINUTES_PER_DAY),
        }
    }

    pub fn is_open_at(&self, minute_of_day: f64) -> bool {
        let m = minute_of_day.rem_euclid(MINUTES_PER_DAY);
        if self.opens_min == self.closes_min {
            true
        } else if self.opens_min < self.closes_min {
            (self.opens_min..self.closes_min).contains(&m)
        } else {
            m >= self.opens_min || m < self.closes_min
        }
    }

    /// Minutes a lot arriving at `minute_of_day` waits before it can be unloaded.
    pub fn wait_minutes(&self, minute_of_day: f64) -> f64 {
        if self.is_open_at(minute_of_day) {
            0.0
        } else {
            (self.opens_min - minute_of_day).rem_euclid(MINUTES_PER_DAY)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hours(h: f64) -> f64 {
        h * 60.0
    }

    #[test]
    fn overnight_window_wraps_midnight() {
        let window = UnloadingWindow::new(hours(18.0), hours(8.0));
        assert!(window.is_open_at(hours(23.0)));
        assert!(window.is_open_at(hours(2.0)));
        assert!(!window.is_open_at(hours(8.0)));
        assert!(!window.is_open_at(hours(15.0)));
    }

    #[test]
    fn late_arrival_waits_until_the_window_opens() {
        let window = UnloadingWindow::new(hours(18.0), hours(8.0));
        assert_eq!(window.wait_minutes(hours(15.0)), hours(3.0));
        assert_eq!(window.wait_minutes(hours(9.5)), hours(8.5));
        assert_eq!(window.wait_minutes(hours(6.0)), 0.0);
    }

    #[test]
    fn daytime_window_and_always_open() {
        let day = UnloadingWindow::new(hours(4.0), hours(10.0));
        assert_eq!(day.wait_minutes(hours(11.0)), hours(17.0));
        assert_eq!(day.wait_minutes(hours(3.0)), hours(1.0));
        let always = UnloadingWindow::new(0.0, 0.0);
        assert_eq!(always.wait_minutes(hours(13.0)), 0.0);
    }
}
