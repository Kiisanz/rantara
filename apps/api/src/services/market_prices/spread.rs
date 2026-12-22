//! The farmgate, wholesale and retail spread in a province and the margins between them.

use domain::{ChainLevel, CommodityCode};
use store::LevelSummary;

use crate::dto::{LevelPriceDto, MarginDto, SpreadDto};

/// Build the spread view from per-level summaries (already ordered farmgate first).
pub fn spread(
    commodity: &CommodityCode,
    variant: &str,
    province: &str,
    as_of: chrono::NaiveDate,
    summaries: &[LevelSummary],
) -> SpreadDto {
    let find = |level: ChainLevel| summaries.iter().find(|s| s.chain_level == level);
    let pairs = [
        (ChainLevel::Farmgate, ChainLevel::Wholesale),
        (ChainLevel::Wholesale, ChainLevel::Retail),
        (ChainLevel::Farmgate, ChainLevel::Retail),
    ];
    let margins = pairs
        .iter()
        .filter_map(|(from, to)| {
            let (from, to) = (find(*from)?, find(*to)?);
            (from.avg > 0.0).then(|| MarginDto {
                from_level: from.chain_level.to_string(),
                to_level: to.chain_level.to_string(),
                amount: to.avg - from.avg,
                percent: (to.avg - from.avg) / from.avg * 100.0,
            })
        })
        .collect();

    let first = summaries.iter().map(|s| s.observed_on).min();
    let last = summaries.iter().map(|s| s.observed_on).max();
    let mut warnings = Vec::new();
    if let (Some(first), Some(last)) = (first, last)
        && first != last
    {
        warnings.push(format!(
            "levels were last reported on different days ({first} to {last})"
        ));
    }
    let levels: std::collections::HashSet<_> = summaries.iter().map(|s| s.location_level).collect();
    if levels.len() > 1 {
        warnings
            .push("some levels use the province figure instead of regency averages".to_string());
    }
    let warning = (!warnings.is_empty()).then(|| warnings.join("; "));

    SpreadDto {
        commodity: commodity.as_str().to_string(),
        variant: variant.to_string(),
        province: province.to_string(),
        as_of,
        levels: summaries.iter().map(LevelPriceDto::from).collect(),
        margins,
        warning,
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn summary(level: ChainLevel, day: u32, avg: f64) -> LevelSummary {
        LevelSummary {
            chain_level: level,
            location_level: domain::LocationLevel::Regency,
            observed_on: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
            avg,
            min: avg,
            max: avg,
            locations: 1,
        }
    }

    #[test]
    fn computes_margins_between_levels() {
        let code: CommodityCode = "red_chili".parse().unwrap();
        let summaries = [
            summary(ChainLevel::Farmgate, 22, 50_000.0),
            summary(ChainLevel::Wholesale, 22, 80_000.0),
            summary(ChainLevel::Retail, 22, 100_000.0),
        ];
        let day = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        let dto = spread(&code, "curly", "Jawa Barat", day, &summaries);
        assert_eq!(dto.margins.len(), 3);
        assert!((dto.margins[0].amount - 30_000.0).abs() < 1e-9);
        assert!((dto.margins[0].percent - 60.0).abs() < 1e-9);
        assert!((dto.margins[2].percent - 100.0).abs() < 1e-9);
        assert!(dto.warning.is_none());
    }

    #[test]
    fn warns_when_levels_come_from_different_days() {
        let code: CommodityCode = "red_chili".parse().unwrap();
        let summaries = [
            summary(ChainLevel::Wholesale, 18, 80_000.0),
            summary(ChainLevel::Retail, 22, 100_000.0),
        ];
        let day = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        let dto = spread(&code, "curly", "Jawa Barat", day, &summaries);
        assert_eq!(dto.margins.len(), 1);
        assert!(dto.warning.is_some());
    }
}
