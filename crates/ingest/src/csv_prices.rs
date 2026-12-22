//! Shared parser for the normalized price CSV layout:
//! `region,commodity,grade,price,unit,ts` (grade, unit and ts optional).

use chrono::{DateTime, NaiveDate, Utc};
use domain::{ChainLevel, Grade, PriceObservation, Provenance};
use serde::Deserialize;

use crate::{IngestError, SourceMappings};

const DEFAULT_UNIT: &str = "IDR/kg";

#[derive(Debug, Deserialize)]
struct PriceRow {
    region: String,
    commodity: String,
    #[serde(default)]
    grade: Option<String>,
    price: f64,
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    ts: Option<String>,
}

pub(crate) fn parse_price_csv(
    input: &str,
    mappings: &SourceMappings,
    fallback_ts: DateTime<Utc>,
    source: &str,
    chain_level: ChainLevel,
) -> Result<Vec<PriceObservation>, IngestError> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(input.as_bytes());

    let mut observations = Vec::new();
    for (index, record) in reader.deserialize::<PriceRow>().enumerate() {
        let line = index + 2;
        let row =
            record.map_err(|error| IngestError::new(format!("{source}: line {line}: {error}")))?;

        let (Some(commodity), Some(node_id)) = (
            mappings.commodity(&row.commodity),
            mappings.node(&row.region),
        ) else {
            continue;
        };
        let grade = match row.grade.as_deref().filter(|grade| !grade.is_empty()) {
            Some(raw) => raw
                .parse::<Grade>()
                .map_err(|error| IngestError::new(format!("{source}: line {line}: {error}")))?,
            None => Grade::A,
        };
        let ts = match row.ts.as_deref().filter(|ts| !ts.is_empty()) {
            Some(raw) => parse_ts(raw).ok_or_else(|| {
                IngestError::new(format!("{source}: line {line}: invalid timestamp '{raw}'"))
            })?,
            None => fallback_ts,
        };

        observations.push(PriceObservation {
            node_id,
            commodity,
            grade,
            chain_level,
            price: row.price,
            unit: row.unit.unwrap_or_else(|| DEFAULT_UNIT.to_string()),
            ts,
            provenance: Provenance::new(source, "csv_import", fallback_ts),
            confidence: 1.0,
        });
    }
    Ok(observations)
}

fn parse_ts(raw: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Utc));
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .map(|naive| naive.and_utc())
}
