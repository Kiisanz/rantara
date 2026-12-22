use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Canonical commodity identifier, e.g. `red_chili`.
///
/// Commodities are data, not code: the catalog lives in `commodity_profiles`, so adding one
/// needs a row, not a recompile. This type only guarantees the code is a well-formed slug
/// (`[a-z0-9_]`, 1..=64 chars, starting with a letter).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CommodityCode(String);

impl CommodityCode {
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 64
            && value.starts_with(|c: char| c.is_ascii_lowercase())
            && value
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if valid {
            Ok(Self(value))
        } else {
            Err(DomainError::invalid("commodity code", value))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CommodityCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for CommodityCode {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<String> for CommodityCode {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<CommodityCode> for String {
    fn from(value: CommodityCode) -> Self {
        value.0
    }
}

/// Q10 spoilage profile for one commodity (row of `commodity_profiles`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommodityProfile {
    pub commodity: CommodityCode,
    pub display_name: String,
    /// Reference temperature for `r_base_pct_per_h`, in degrees Celsius.
    pub t_ref_c: f64,
    /// Rate multiplier per +10 C.
    pub q10: f64,
    /// Base spoilage rate at `t_ref_c`, in percent of mass per hour.
    pub r_base_pct_per_h: f64,
    /// Hours after which the lot is considered unsellable.
    pub critical_shelf_life_h: f64,
    pub notes: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_slugs() {
        assert!(CommodityCode::new("red_chili").is_ok());
        assert!(CommodityCode::new("onion2").is_ok());
    }

    #[test]
    fn rejects_malformed_codes() {
        for bad in ["", "Red", "red chili", "1chili", "chili-red"] {
            assert!(CommodityCode::new(bad).is_err(), "{bad} should be rejected");
        }
    }
}
