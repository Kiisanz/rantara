//! Notable price moves: each series' newest price against its price some days earlier.

use std::collections::HashMap;

use chrono::{Duration, NaiveDate};
use store::StoredMarketPrice;

use crate::services::series::SeriesKey;

/// A series whose newest price differs notably from its price about `window_days` earlier.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceMove {
    pub current: StoredMarketPrice,
    pub previous_price: f64,
    pub previous_on: NaiveDate,
    /// Percent change from `previous_price`, rounded to one decimal.
    pub change_pct: f64,
}

/// Price moves of at least `min_change_pct` percent (either way) between each series' newest
/// price and its newest price at least `window_days` older. Newest first, then largest move.
pub fn price_moves(
    prices: Vec<StoredMarketPrice>,
    window_days: u32,
    min_change_pct: f64,
) -> Vec<PriceMove> {
    let mut series: HashMap<SeriesKey, Vec<StoredMarketPrice>> = HashMap::new();
    for stored in prices {
        series
            .entry(SeriesKey::of(&stored))
            .or_default()
            .push(stored);
    }

    let mut moves: Vec<PriceMove> = series
        .into_values()
        .filter_map(|mut history| {
            history.sort_by_key(|stored| stored.price.observed_on);
            let current = history.pop()?;
            let cutoff = current.price.observed_on - Duration::days(i64::from(window_days));
            let previous = history
                .iter()
                .rev()
                .find(|stored| stored.price.observed_on <= cutoff)?;
            if previous.price.price <= 0.0 {
                return None;
            }
            let change_pct =
                ((current.price.price / previous.price.price - 1.0) * 1000.0).round() / 10.0;
            (change_pct.abs() >= min_change_pct).then_some(PriceMove {
                previous_price: previous.price.price,
                previous_on: previous.price.observed_on,
                change_pct,
                current,
            })
        })
        .collect();

    moves.sort_by(|a, b| {
        b.current
            .price
            .observed_on
            .cmp(&a.current.price.observed_on)
            .then(b.change_pct.abs().total_cmp(&a.change_pct.abs()))
            .then(
                a.current
                    .price
                    .location
                    .name
                    .cmp(&b.current.price.location.name),
            )
    });
    moves
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use domain::{ChainLevel, LocationLevel, MarketPrice, PriceLocation};

    use super::*;

    fn stored(location: &str, day: u32, price: f64) -> StoredMarketPrice {
        StoredMarketPrice {
            price: MarketPrice {
                source: "pihps".to_string(),
                location: PriceLocation {
                    level: LocationLevel::Regency,
                    source_ref: location.to_lowercase(),
                    name: location.to_string(),
                    region_code: None,
                    province: Some("Jawa Barat".to_string()),
                    market_type: None,
                },
                commodity: "red_chili".parse().unwrap(),
                variant: "curly".to_string(),
                source_label: "Cabai Merah Keriting".to_string(),
                chain_level: ChainLevel::Wholesale,
                price,
                unit: "kg".to_string(),
                observed_on: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
            },
            first_seen_at: Utc::now(),
            last_seen_at: Utc::now(),
            revisions: 0,
        }
    }

    #[test]
    fn compares_with_the_newest_price_at_least_a_window_older() {
        let prices = vec![
            stored("Bandung", 10, 50_000.0),
            stored("Bandung", 14, 60_000.0),
            stored("Bandung", 15, 70_000.0),
            stored("Bandung", 22, 77_000.0),
        ];
        let moves = price_moves(prices, 7, 5.0);
        assert_eq!(moves.len(), 1);
        assert_eq!(
            moves[0].previous_on,
            NaiveDate::from_ymd_opt(2026, 12, 15).unwrap()
        );
        assert_eq!(moves[0].change_pct, 10.0);
    }

    #[test]
    fn skips_small_moves_and_series_without_history() {
        let prices = vec![
            stored("Bandung", 15, 70_000.0),
            stored("Bandung", 22, 72_000.0),
            stored("Garut", 22, 40_000.0),
        ];
        assert!(price_moves(prices, 7, 5.0).is_empty());
    }

    #[test]
    fn orders_newest_then_largest() {
        let prices = vec![
            stored("Bandung", 15, 70_000.0),
            stored("Bandung", 22, 77_000.0),
            stored("Garut", 15, 40_000.0),
            stored("Garut", 22, 30_000.0),
            stored("Cianjur", 14, 40_000.0),
            stored("Cianjur", 21, 60_000.0),
        ];
        let names: Vec<String> = price_moves(prices, 7, 5.0)
            .into_iter()
            .map(|m| m.current.price.location.name)
            .collect();
        assert_eq!(names, ["Garut", "Bandung", "Cianjur"]);
    }
}
