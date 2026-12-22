use domain::ChainLevel;

use crate::IngestError;

/// PIHPS `price_type_id`: which part of the chain a grid reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceType {
    TraditionalMarket,
    ModernMarket,
    Wholesale,
    Producer,
}

impl PriceType {
    pub const fn id(self) -> u8 {
        match self {
            Self::TraditionalMarket => 1,
            Self::ModernMarket => 2,
            Self::Wholesale => 3,
            Self::Producer => 4,
        }
    }

    pub fn from_id(id: u8) -> Result<Self, IngestError> {
        match id {
            1 => Ok(Self::TraditionalMarket),
            2 => Ok(Self::ModernMarket),
            3 => Ok(Self::Wholesale),
            4 => Ok(Self::Producer),
            other => Err(IngestError::new(format!(
                "pihps: unknown price type {other} (expected 1-4)"
            ))),
        }
    }

    pub const fn chain_level(self) -> ChainLevel {
        match self {
            Self::TraditionalMarket | Self::ModernMarket => ChainLevel::Retail,
            Self::Wholesale => ChainLevel::Wholesale,
            Self::Producer => ChainLevel::Farmgate,
        }
    }

    /// Channel recorded as the location's market type.
    pub const fn channel(self) -> &'static str {
        match self {
            Self::TraditionalMarket => "traditional",
            Self::ModernMarket => "modern",
            Self::Wholesale => "wholesale",
            Self::Producer => "producer",
        }
    }
}
