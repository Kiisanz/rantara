use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Quality grade of a lot. Lower rank is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Grade {
    A,
    B,
    C,
}

impl Grade {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }

    /// A = 0, B = 1, C = 2.
    pub const fn rank(self) -> u8 {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
        }
    }

    /// Inverse of [`Grade::rank`]; ranks above 2 saturate to `C`.
    pub const fn from_rank(rank: u8) -> Self {
        match rank {
            0 => Self::A,
            1 => Self::B,
            _ => Self::C,
        }
    }
}

impl fmt::Display for Grade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Grade {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "A" | "a" => Ok(Self::A),
            "B" | "b" => Ok(Self::B),
            "C" | "c" => Ok(Self::C),
            _ => Err(DomainError::invalid("grade", s)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_orders_a_b_c() {
        assert!(Grade::A.rank() < Grade::B.rank());
        assert!(Grade::B.rank() < Grade::C.rank());
        assert_eq!(Grade::from_rank(2), Grade::C);
    }

    #[test]
    fn parses_case_insensitively() {
        assert_eq!("b".parse::<Grade>(), Ok(Grade::B));
        assert!("D".parse::<Grade>().is_err());
    }
}
