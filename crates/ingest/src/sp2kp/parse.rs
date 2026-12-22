use chrono::NaiveDate;
use domain::{ChainLevel, LocationLevel, MarketPrice, PriceLocation};
use serde_json::Value;

use super::{SOURCE, market_type};
use crate::{IngestError, SourceMappings};

/// One page of a sanitized SP2KP response.
#[derive(Debug, Clone, PartialEq)]
pub struct Sp2kpPage {
    pub prices: Vec<MarketPrice>,
    /// Rows the source reports for the whole query (all pages).
    pub total: usize,
    /// Rows on this page that could not be mapped (unknown commodity, no price, unknown level).
    pub skipped: usize,
}

/// Parse a payload produced by [`super::sanitize`].
pub fn parse(payload: &Value, mappings: &SourceMappings) -> Result<Sp2kpPage, IngestError> {
    let rows = payload
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| IngestError::new("sp2kp: payload has no 'data' array"))?;
    let total = payload
        .get("totalCount")
        .and_then(Value::as_u64)
        .map_or(rows.len(), |count| count as usize);

    let mut prices = Vec::with_capacity(rows.len());
    let mut skipped = 0;
    for row in rows {
        match parse_row(row, mappings)? {
            Some(price) => prices.push(price),
            None => skipped += 1,
        }
    }
    Ok(Sp2kpPage {
        prices,
        total,
        skipped,
    })
}

fn parse_row(row: &Value, mappings: &SourceMappings) -> Result<Option<MarketPrice>, IngestError> {
    let label = text(row.pointer("/variant/nama"));
    let Some(commodity) = mappings.commodity(&label) else {
        return Ok(None);
    };
    let price = row.get("harga").and_then(Value::as_f64).unwrap_or(0.0);
    if !price.is_finite() || price <= 0.0 {
        return Ok(None);
    }
    let Some((location, chain_level)) = location(row) else {
        return Ok(None);
    };
    let date = text(row.get("tanggal"));
    let observed_on = NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| IngestError::new(format!("sp2kp: invalid date '{date}'")))?;

    Ok(Some(MarketPrice {
        source: SOURCE.to_string(),
        location,
        commodity,
        variant: mappings.variant(&label),
        source_label: label,
        chain_level,
        price,
        unit: "IDR/kg".to_string(),
        observed_on,
    }))
}

/// `level` 3 is a single market, 2 a regency/city average, 1 the province average.
fn location(row: &Value) -> Option<(PriceLocation, ChainLevel)> {
    let province = non_empty(text(row.get("nama_provinsi")));
    let regency_code = non_empty(text(row.get("kode_kab_kota")));
    match row.get("level").and_then(Value::as_i64)? {
        3 => {
            let market_id = row.get("pasar_id").and_then(Value::as_i64)?;
            let (market_type, chain_level) =
                market_type::classify(row.pointer("/pasar/tipe_pasar_id").and_then(Value::as_i64));
            Some((
                PriceLocation {
                    level: LocationLevel::Market,
                    source_ref: market_id.to_string(),
                    name: non_empty(text(row.pointer("/pasar/nama")))
                        .unwrap_or_else(|| format!("SP2KP market {market_id}")),
                    region_code: regency_code,
                    province,
                    market_type,
                },
                chain_level,
            ))
        }
        2 => {
            let code = regency_code?;
            Some((
                PriceLocation {
                    level: LocationLevel::Regency,
                    name: non_empty(text(row.get("nama_kab_kota"))).unwrap_or_else(|| code.clone()),
                    source_ref: code.clone(),
                    region_code: Some(code),
                    province,
                    market_type: None,
                },
                ChainLevel::Retail,
            ))
        }
        1 => {
            let code = non_empty(text(row.get("kode_provinsi")))?;
            Some((
                PriceLocation {
                    level: LocationLevel::Province,
                    name: province.clone().unwrap_or_else(|| code.clone()),
                    source_ref: code.clone(),
                    region_code: Some(code),
                    province,
                    market_type: None,
                },
                ChainLevel::Retail,
            ))
        }
        _ => None,
    }
}

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn non_empty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sp2kp::sanitize;

    fn page() -> Sp2kpPage {
        let payload = sanitize(fixtures::SP2KP_WEST_JAVA_CURLY_CHILI).unwrap();
        parse(&payload, &SourceMappings::embedded_default()).unwrap()
    }

    #[test]
    fn parses_markets_regencies_and_province() {
        let page = page();
        assert_eq!(page.total, 22);
        assert_eq!(page.skipped, 0);
        assert_eq!(page.prices.len(), 22);
        let count = |level| {
            page.prices
                .iter()
                .filter(|p| p.location.level == level)
                .count()
        };
        assert_eq!(count(LocationLevel::Market), 11);
        assert_eq!(count(LocationLevel::Regency), 10);
        assert_eq!(count(LocationLevel::Province), 1);
    }

    #[test]
    fn market_row_is_canonical() {
        let page = page();
        let astana = page
            .prices
            .iter()
            .find(|p| p.location.source_ref == "204")
            .expect("Pasar Astana Anyar");
        assert_eq!(astana.location.level, LocationLevel::Market);
        assert_eq!(astana.location.region_code.as_deref(), Some("3273"));
        assert_eq!(astana.location.market_type.as_deref(), Some("traditional"));
        assert_eq!(astana.chain_level, ChainLevel::Retail);
        assert_eq!(astana.commodity.as_str(), "red_chili");
        assert_eq!(astana.variant, "curly");
        assert_eq!(
            astana.observed_on,
            NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()
        );
        assert!(astana.price > 0.0);
    }
}
