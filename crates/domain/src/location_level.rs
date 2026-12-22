use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Granularity of the place a published price describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationLevel {
    /// A single market reported by name.
    Market,
    /// A regency or city average.
    Regency,
    /// A province average.
    Province,
}

impl LocationLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Market => "market",
            Self::Regency => "regency",
            Self::Province => "province",
        }
    }
}

impl fmt::Display for LocationLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LocationLevel {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "market" => Ok(Self::Market),
            "regency" => Ok(Self::Regency),
            "province" => Ok(Self::Province),
            _ => Err(DomainError::invalid("location level", s)),
        }
    }
}
