use chrono::{DateTime, Utc};
use domain::{ChainLevel, PriceObservation};

use crate::csv_prices::parse_price_csv;
use crate::{IngestError, PriceSource, SourceMappings};

/// National Food Agency (Bapanas) price panel: farmgate prices per regency/city (origin side).
#[derive(Debug, Default, Clone, Copy)]
pub struct BapanasSource;

impl PriceSource for BapanasSource {
    fn name(&self) -> &'static str {
        "bapanas"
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
            ChainLevel::Farmgate,
        )
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::fixtures;

    #[test]
    fn fixture_parses_to_farmgate_observations() {
        let observations = BapanasSource
            .parse(
                fixtures::BAPANAS_FARMGATE,
                &SourceMappings::embedded_default(),
                Utc::now(),
            )
            .expect("parse bapanas");
        assert_eq!(observations.len(), 5);
        assert!(observations.iter().all(|o| o.source() == "bapanas"));
        assert!(
            observations
                .iter()
                .all(|o| o.chain_level == ChainLevel::Farmgate)
        );
        assert!(
            observations
                .iter()
                .all(|o| o.node_id == "garut" || o.node_id == "cianjur")
        );
        let chili = observations
            .iter()
            .find(|o| o.commodity.as_str() == "red_chili")
            .expect("red chili row");
        assert!((chili.price - 58_000.0).abs() < 1e-6);
    }
}
