use std::fmt;

use store::UpsertOutcome;

/// Counters for one snapshot run.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub requests: usize,
    pub failed_requests: usize,
    pub inserted: usize,
    pub revised: usize,
    pub unchanged: usize,
    /// Rows the parsers could not map (unknown commodity, empty price, ...).
    pub skipped_rows: usize,
}

impl Report {
    pub fn record(&mut self, outcome: UpsertOutcome) {
        match outcome {
            UpsertOutcome::Inserted => self.inserted += 1,
            UpsertOutcome::Revised => self.revised += 1,
            UpsertOutcome::Unchanged => self.unchanged += 1,
        }
    }

    pub fn fail(&mut self, what: &str, error: impl fmt::Display) {
        self.failed_requests += 1;
        eprintln!("snapshot: {what} failed: {error}");
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} request(s), {} failed; prices: {} new, {} revised, {} unchanged; {} row(s) skipped",
            self.requests,
            self.failed_requests,
            self.inserted,
            self.revised,
            self.unchanged,
            self.skipped_rows
        )
    }
}
