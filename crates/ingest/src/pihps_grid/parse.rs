use chrono::NaiveDate;
use domain::{MarketPrice, PriceLocation};
use serde_json::Value;

use super::{PriceType, SOURCE};
use crate::{IngestError, SourceMappings};

/// Parse one grid for `location`. Category rows (level 1) are aggregates of whatever
/// commodities were requested and are skipped; empty cells (`-`, blank) are skipped.
pub fn parse(
    raw: &str,
    location: &PriceLocation,
    price_type: PriceType,
    mappings: &SourceMappings,
) -> Result<Vec<MarketPrice>, IngestError> {
    let payload: Value = serde_json::from_str(raw)
        .map_err(|error| IngestError::new(format!("pihps: invalid JSON: {error}")))?;
    let rows = payload
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| IngestError::new("pihps: response has no 'data' array"))?;

    let mut location = location.clone();
    location.market_type = Some(price_type.channel().to_string());

    let mut prices = Vec::new();
    for row in rows {
        if row.get("level").and_then(Value::as_i64) != Some(2) {
            continue;
        }
        let label = row
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let Some(commodity) = mappings.commodity(&label) else {
            continue;
        };
        let Some(cells) = row.as_object() else {
            continue;
        };
        for (key, cell) in cells {
            let Ok(observed_on) = NaiveDate::parse_from_str(key, "%d/%m/%Y") else {
                continue;
            };
            let Some(price) = parse_price(cell)? else {
                continue;
            };
            prices.push(MarketPrice {
                source: SOURCE.to_string(),
                location: location.clone(),
                commodity: commodity.clone(),
                variant: mappings.variant(&label),
                source_label: label.clone(),
                chain_level: price_type.chain_level(),
                price,
                unit: "IDR/kg".to_string(),
                observed_on,
            });
        }
    }
    Ok(prices)
}

/// Cells look like `"40,200"` (comma thousands separator); `-` or blank means no report.
fn parse_price(cell: &Value) -> Result<Option<f64>, IngestError> {
    let text = match cell {
        Value::String(s) => s.trim().replace(',', ""),
        Value::Number(n) => n.to_string(),
        Value::Null => return Ok(None),
        other => return Err(IngestError::new(format!("pihps: unexpected cell {other}"))),
    };
    if text.is_empty() || text == "-" {
        return Ok(None);
    }
    let price: f64 = text
        .parse()
        .map_err(|_| IngestError::new(format!("pihps: invalid price '{text}'")))?;
    Ok((price.is_finite() && price > 0.0).then_some(price))
}

#[cfg(test)]
mod tests {
    use domain::{ChainLevel, LocationLevel};

    use super::*;
    use crate::fixtures;

    fn bandung() -> PriceLocation {
        PriceLocation {
            level: LocationLevel::Regency,
            source_ref: "27".to_string(),
            name: "Kota Bandung".to_string(),
            region_code: None,
            province: Some("Jawa Barat".to_string()),
            market_type: None,
        }
    }

    #[test]
    fn parses_commodity_rows_per_day() {
        let prices = parse(
            fixtures::PIHPS_BANDUNG_WHOLESALE,
            &bandung(),
            PriceType::Wholesale,
            &SourceMappings::embedded_default(),
        )
        .unwrap();
        // 5 commodities x 6 reporting days, category rows excluded.
        assert_eq!(prices.len(), 30);
        assert!(
            prices
                .iter()
                .all(|p| p.chain_level == ChainLevel::Wholesale)
        );
        assert!(
            prices
                .iter()
                .all(|p| p.location.market_type.as_deref() == Some("wholesale"))
        );
        let curly = prices
            .iter()
            .find(|p| {
                p.variant == "curly"
                    && p.observed_on == NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()
            })
            .expect("curly chili on 22 Dec");
        assert_eq!(curly.commodity.as_str(), "red_chili");
        assert!((curly.price - 80_000.0).abs() < f64::EPSILON);
        let variants: std::collections::BTreeSet<_> =
            prices.iter().map(|p| p.variant.as_str()).collect();
        assert_eq!(
            variants.into_iter().collect::<Vec<_>>(),
            ["curly", "green", "large", "medium", "red"]
        );
    }

    #[test]
    fn blank_and_dash_cells_are_skipped() {
        assert_eq!(parse_price(&Value::String("-".into())).unwrap(), None);
        assert_eq!(parse_price(&Value::String(" ".into())).unwrap(), None);
        assert_eq!(
            parse_price(&Value::String("102,500".into())).unwrap(),
            Some(102_500.0)
        );
        assert!(parse_price(&Value::String("n/a".into())).is_err());
    }
}
