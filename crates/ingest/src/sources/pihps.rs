use chrono::{DateTime, Utc};
use domain::{ChainLevel, PriceObservation};

use crate::csv_prices::parse_price_csv;
use crate::{IngestError, PriceSource, SourceMappings};

/// Bank Indonesia national strategic food price board (PIHPS): wholesale prices at
/// main markets (destination side).
#[derive(Debug, Default, Clone, Copy)]
pub struct PihpsSource;

impl PriceSource for PihpsSource {
    fn name(&self) -> &'static str {
        "pihps"
    }

    fn parse(
        &self,
        input: &str,
        mappings: &SourceMappings,
        fallback_ts: DateTime<Utc>,
    ) -> Result<Vec<PriceObservation>, IngestError> {
        parse_price_csv(
            input,
            mappings,
            fallback_ts,
            self.name(),
            ChainLevel::Wholesale,
        )
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::fixtures;

    #[test]
    fn fixture_parses_to_wholesale_observations() {
        let observations = PihpsSource
            .parse(
                fixtures::PIHPS_WHOLESALE,
                &SourceMappings::embedded_default(),
                Utc::now(),
            )
            .expect("parse pihps");
        assert_eq!(observations.len(), 9);
        assert!(observations.iter().all(|o| o.source() == "pihps"));
        assert!(
            observations
                .iter()
                .all(|o| o.chain_level == ChainLevel::Wholesale)
        );
        for node in ["kramat_jati", "caringin", "gedebage"] {
            assert!(
                observations.iter().any(|o| o.node_id == node),
                "missing {node}"
            );
        }
    }
}
