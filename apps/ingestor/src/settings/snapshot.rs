use chrono::NaiveDate;
use serde::Deserialize;

/// `Snapshot` section: which public sources to record and how politely.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SnapshotOptions {
    /// Last day to record (WIB). Unset means today.
    pub date: Option<NaiveDate>,
    /// Number of days ending at `date` to record; more than 1 backfills history.
    pub days: u32,
    /// Pause between two requests to the same public service.
    pub request_delay_ms: u64,
    pub timeout_secs: u64,
    /// Extra attempts after a timeout, transport error or 5xx/429 response.
    pub retries: u32,
    /// Wait before the first retry; doubles on each further retry.
    pub retry_backoff_ms: u64,
    /// Sent as `User-Agent`. Keep it generic: no personal names or addresses.
    pub user_agent: String,
    pub sp2kp: Sp2kpOptions,
    pub pihps: PihpsOptions,
}

impl Default for SnapshotOptions {
    fn default() -> Self {
        Self {
            date: None,
            days: 1,
            request_delay_ms: 1_000,
            timeout_secs: 60,
            retries: 2,
            retry_backoff_ms: 5_000,
            user_agent: "rantara-snapshot/0.1".to_string(),
            sp2kp: Sp2kpOptions::default(),
            pihps: PihpsOptions::default(),
        }
    }
}

impl SnapshotOptions {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=366).contains(&self.days) {
            return Err("Snapshot:Days must be between 1 and 366".to_string());
        }
        if self.retries > 5 {
            return Err("Snapshot:Retries must be at most 5".to_string());
        }
        if self.timeout_secs == 0 {
            return Err("Snapshot:TimeoutSecs must be positive".to_string());
        }
        let user_agent = self.user_agent.trim();
        if user_agent.is_empty() || !user_agent.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
            return Err("Snapshot:UserAgent must be non-empty printable ASCII".to_string());
        }
        if self.sp2kp.page_size == 0 {
            return Err("Snapshot:Sp2kp:PageSize must be positive".to_string());
        }
        if let Some(bad) = self
            .pihps
            .price_types
            .iter()
            .find(|t| !(1..=4).contains(*t))
        {
            return Err(format!(
                "Snapshot:Pihps:PriceTypes has unknown type {bad} (1-4)"
            ));
        }
        if self.pihps.lookback_days == 0 {
            return Err("Snapshot:Pihps:LookbackDays must be positive".to_string());
        }
        Ok(())
    }
}

/// `Snapshot:Sp2kp`: Ministry of Trade daily per-market retail prices.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Sp2kpOptions {
    pub enabled: bool,
    pub base_url: String,
    /// BPS province codes, e.g. `32` (West Java) and `31` (Jakarta).
    pub province_codes: Vec<String>,
    /// SP2KP variant ids (2 curly red chili, 9 large red chili, 10 red bird's-eye, 11 green
    /// bird's-eye, 13 shallot).
    pub variant_ids: Vec<u32>,
    pub page_size: u32,
}

impl Default for Sp2kpOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: "https://api-sp2kp.kemendag.go.id/report/api".to_string(),
            province_codes: vec!["32".to_string(), "31".to_string()],
            variant_ids: vec![2, 9, 10, 11, 13],
            page_size: 500,
        }
    }
}

/// `Snapshot:Pihps`: Bank Indonesia price grids per province and regency.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PihpsOptions {
    pub enabled: bool,
    pub base_url: String,
    /// PIHPS province ids (12 West Java, 13 Jakarta); not BPS codes.
    pub province_ids: Vec<u32>,
    /// 1 traditional market, 2 modern market, 3 wholesale, 4 producer.
    pub price_types: Vec<u8>,
    /// PIHPS commodity ids (com_11 shallot, com_13-16 chili variants).
    pub commodity_ids: Vec<String>,
    /// Days re-read on every run: PIHPS fills in and corrects recent days late.
    pub lookback_days: u32,
}

impl Default for PihpsOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: "https://www.bi.go.id/hargapangan/WebSite/TabelHarga".to_string(),
            province_ids: vec![12, 13],
            price_types: vec![1, 3, 4],
            commodity_ids: ["com_11", "com_13", "com_14", "com_15", "com_16"]
                .map(String::from)
                .to_vec(),
            lookback_days: 7,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert_eq!(SnapshotOptions::default().validate(), Ok(()));
    }

    #[test]
    fn rejects_non_ascii_user_agent() {
        let options = SnapshotOptions {
            user_agent: "rantara\u{1}bot".to_string(),
            ..SnapshotOptions::default()
        };
        assert!(options.validate().is_err());
    }

    #[test]
    fn rejects_unknown_pihps_price_type() {
        let mut options = SnapshotOptions::default();
        options.pihps.price_types = vec![3, 7];
        assert!(options.validate().unwrap_err().contains('7'));
    }
}
