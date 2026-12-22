use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Point in the supply chain a price was observed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChainLevel {
    /// Price paid to the producer at origin.
    Farmgate,
    /// Wholesale market price at destination.
    Wholesale,
    /// Consumer retail price.
    Retail,
}

impl ChainLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Farmgate => "farmgate",
            Self::Wholesale => "wholesale",
            Self::Retail => "retail",
        }
    }
}

impl fmt::Display for ChainLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ChainLevel {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "farmgate" => Ok(Self::Farmgate),
            "wholesale" => Ok(Self::Wholesale),
            "retail" => Ok(Self::Retail),
            _ => Err(DomainError::invalid("chain level", s)),
        }
    }
}
