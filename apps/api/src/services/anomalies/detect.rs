//! Things in the recorded prices that look wrong or unusual, as opposed to merely large moves
//! (see `feed`): outliers against a series' own recent behaviour that its peers do not share,
//! values carried forward for days, chain levels in the wrong order, and sources that stopped
//! reporting.

use std::collections::HashMap;

use chrono::NaiveDate;
use store::{SourceFreshness, StoredMarketPrice};

use super::model::{Anomaly, AnomalyKind, Severity};
use crate::services::series::SeriesKey;

/// Fewest earlier observations needed to judge a spike.
const MIN_BASELINE: usize = 8;
/// Robust z-score (median and MAD) from which a value is a spike…
const SPIKE_Z: f64 = 3.5;
/// …and the smallest move against the median that is worth reporting…
const SPIKE_MIN_CHANGE_PCT: f64 = 15.0;
/// …beyond the typical move of its peers (same commodity, variant and chain level), so a
/// market-wide rally is not reported series by series.
const SPIKE_MIN_EXCESS_PCT: f64 = 25.0;
/// Identical values on this many consecutive observation days look carried forward.
const STALE_DAYS: usize = 7;
/// Calendar days without new data before a source counts as late (weekends included).
const LATE_SOURCE_DAYS: i64 = 3;

/// Every anomaly in `prices` (several days of many series) and `sources`, most severe first,
/// then newest.
pub fn detect(
    prices: Vec<StoredMarketPrice>,
    sources: &[SourceFreshness],
    as_of: NaiveDate,
) -> Vec<Anomaly> {
    let mut series: HashMap<SeriesKey, Vec<StoredMarketPrice>> = HashMap::new();
    for stored in prices {
        series
            .entry(SeriesKey::of(&stored))
            .or_default()
            .push(stored);
    }
    let mut anomalies = Vec::new();
    let mut latest = Vec::new();
    let mut moves = Vec::new();
    for mut history in series.into_values() {
        history.sort_by_key(|stored| stored.price.observed_on);
        moves.extend(baseline_move(&history));
        anomalies.extend(stale(&history));
        if let Some(newest) = history.pop() {
            latest.push(newest);
        }
    }
    anomalies.extend(spikes(moves));
    anomalies.extend(inverted_chain(&latest));
    anomalies.extend(late_sources(sources, as_of));

    anomalies.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then(observed_on(b).cmp(&observed_on(a)))
    });
    anomalies
}

fn observed_on(anomaly: &Anomaly) -> Option<NaiveDate> {
    match &anomaly.kind {
        AnomalyKind::LateSource {
            latest_observed_on, ..
        } => Some(*latest_observed_on),
        _ => anomaly.price.as_ref().map(|p| p.price.observed_on),
    }
}

/// A series' newest value against the median of its earlier values.
struct BaselineMove {
    current: StoredMarketPrice,
    median: f64,
    change_pct: f64,
    robust_z: f64,
}

fn baseline_move(history: &[StoredMarketPrice]) -> Option<BaselineMove> {
    let (current, earlier) = history.split_last()?;
    if earlier.len() < MIN_BASELINE {
        return None;
    }
    let values: Vec<f64> = earlier.iter().map(|s| s.price.price).collect();
    let median = median(&values)?;
    if median <= 0.0 {
        return None;
    }
    let mad = median_of(values.iter().map(|v| (v - median).abs()).collect())?;
    let value = current.price.price;
    // A flat baseline has MAD 0: any real move is then infinitely "unusual"; rely on size alone.
    let robust_z = if mad > 0.0 {
        0.6745 * (value - median) / mad
    } else if value == median {
        0.0
    } else {
        f64::INFINITY.copysign(value - median)
    };
    Some(BaselineMove {
        current: current.clone(),
        median,
        change_pct: (value / median - 1.0) * 100.0,
        robust_z,
    })
}

fn spikes(moves: Vec<BaselineMove>) -> Vec<Anomaly> {
    let peer_key = |m: &BaselineMove| {
        let p = &m.current.price;
        (
            p.commodity.as_str().to_string(),
            p.variant.clone(),
            p.chain_level.to_string(),
        )
    };
    let mut peers: HashMap<(String, String, String), Vec<f64>> = HashMap::new();
    for m in &moves {
        peers.entry(peer_key(m)).or_default().push(m.change_pct);
    }
    let round = |v: f64| (v * 10.0).round() / 10.0;
    moves
        .into_iter()
        .filter_map(|m| {
            let peer_change = median(&peers[&peer_key(&m)]).unwrap_or(0.0);
            let excess = m.change_pct - peer_change;
            if m.robust_z.abs() < SPIKE_Z
                || m.change_pct.abs() < SPIKE_MIN_CHANGE_PCT
                || excess.abs() < SPIKE_MIN_EXCESS_PCT
            {
                return None;
            }
            let severity = match excess.abs() {
                e if e >= 75.0 => Severity::High,
                e if e >= 40.0 => Severity::Medium,
                _ => Severity::Low,
            };
            Some(Anomaly {
                kind: AnomalyKind::PriceOutlier {
                    baseline_median: m.median,
                    change_pct: round(m.change_pct),
                    robust_z: if m.robust_z.is_finite() {
                        round(m.robust_z)
                    } else {
                        m.robust_z
                    },
                    peer_change_pct: round(peer_change),
                },
                severity,
                price: Some(m.current),
            })
        })
        .collect()
}

fn stale(history: &[StoredMarketPrice]) -> Option<Anomaly> {
    let current = history.last()?;
    let run = history
        .iter()
        .rev()
        .take_while(|s| s.price.price == current.price.price)
        .count();
    // Only a series that moved before its run is suspicious; a series that never moves is
    // simply a fixed price.
    if run < STALE_DAYS || run == history.len() {
        return None;
    }
    Some(Anomaly {
        kind: AnomalyKind::StaleValue {
            unchanged_days: run,
        },
        severity: if run >= 2 * STALE_DAYS {
            Severity::Medium
        } else {
            Severity::Low
        },
        price: Some(current.clone()),
    })
}

fn inverted_chain(latest: &[StoredMarketPrice]) -> Vec<Anomaly> {
    // Same source, place, variant and day; chain levels in price order.
    type Place = (String, String, String, String, NaiveDate);
    let mut by_place: HashMap<Place, Vec<&StoredMarketPrice>> = HashMap::new();
    for stored in latest {
        let p = &stored.price;
        by_place
            .entry((
                p.source.clone(),
                p.location.level.to_string(),
                p.location.source_ref.clone(),
                p.variant.clone(),
                p.observed_on,
            ))
            .or_default()
            .push(stored);
    }
    let order = ["farmgate", "wholesale", "retail"];
    let mut anomalies = Vec::new();
    for prices in by_place.values() {
        let at = |level: &str| {
            prices
                .iter()
                .find(|s| s.price.chain_level.to_string() == level)
                .copied()
        };
        for pair in order.windows(2) {
            if let (Some(lower), Some(higher)) = (at(pair[0]), at(pair[1]))
                && lower.price.price > higher.price.price
            {
                anomalies.push(Anomaly {
                    kind: AnomalyKind::InvertedChain {
                        higher: Box::new(higher.clone()),
                    },
                    severity: Severity::Medium,
                    price: Some(lower.clone()),
                });
            }
        }
    }
    anomalies
}

fn late_sources(sources: &[SourceFreshness], as_of: NaiveDate) -> Vec<Anomaly> {
    sources
        .iter()
        .filter_map(|source| {
            let age_days = (as_of - source.latest_observed_on).num_days();
            (age_days >= LATE_SOURCE_DAYS).then(|| Anomaly {
                kind: AnomalyKind::LateSource {
                    source: source.source.clone(),
                    latest_observed_on: source.latest_observed_on,
                    age_days,
                },
                severity: if age_days >= 7 {
                    Severity::High
                } else {
                    Severity::Medium
                },
                price: None,
            })
        })
        .collect()
}

fn median(values: &[f64]) -> Option<f64> {
    median_of(values.to_vec())
}

fn median_of(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2.0
    } else {
        values[mid]
    })
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use domain::{ChainLevel, LocationLevel, MarketPrice, PriceLocation};

    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    fn stored(chain: ChainLevel, d: u32, price: f64) -> StoredMarketPrice {
        StoredMarketPrice {
            price: MarketPrice {
                source: "pihps".into(),
                location: PriceLocation {
                    level: LocationLevel::Regency,
                    source_ref: "27".into(),
                    name: "Kota Bandung".into(),
                    region_code: None,
                    province: Some("Jawa Barat".into()),
                    market_type: None,
                },
                commodity: "red_chili".parse().unwrap(),
                variant: "curly".into(),
                source_label: "Cabai Merah Keriting".into(),
                chain_level: chain,
                price,
                unit: "IDR/kg".into(),
                observed_on: day(d),
            },
            first_seen_at: Utc.with_ymd_and_hms(2026, 12, d, 8, 0, 0).unwrap(),
            last_seen_at: Utc.with_ymd_and_hms(2026, 12, d, 8, 0, 0).unwrap(),
            revisions: 0,
        }
    }

    fn series(chain: ChainLevel, values: &[f64]) -> Vec<StoredMarketPrice> {
        values
            .iter()
            .enumerate()
            .map(|(i, v)| stored(chain, i as u32 + 1, *v))
            .collect()
    }

    fn at(place: &str, chain: ChainLevel, values: &[f64]) -> Vec<StoredMarketPrice> {
        series(chain, values)
            .into_iter()
            .map(|mut s| {
                s.price.location.source_ref = place.into();
                s.price.location.name = place.into();
                s
            })
            .collect()
    }

    const CALM: [f64; 9] = [
        50_000.0, 51_000.0, 49_500.0, 50_500.0, 50_000.0, 49_000.0, 51_500.0, 50_000.0, 50_200.0,
    ];

    #[test]
    fn a_move_its_peers_do_not_share_is_an_outlier() {
        let mut jump = CALM.to_vec();
        jump.push(80_000.0);
        let mut calm = CALM.to_vec();
        calm.push(51_000.0);
        let mut prices = at("a", ChainLevel::Wholesale, &jump);
        prices.extend(at("b", ChainLevel::Wholesale, &calm));
        prices.extend(at("c", ChainLevel::Wholesale, &calm));
        let found = detect(prices, &[], day(10));
        assert_eq!(found.len(), 1, "{found:?}");
        let AnomalyKind::PriceOutlier {
            change_pct,
            peer_change_pct,
            ..
        } = found[0].kind
        else {
            panic!("expected an outlier, got {found:?}");
        };
        assert_eq!(found[0].price.as_ref().unwrap().price.location.name, "a");
        assert!((change_pct - 60.0).abs() < 1.0);
        assert!(peer_change_pct.abs() < 5.0);
        assert_eq!(found[0].severity, Severity::Medium);
    }

    #[test]
    fn a_market_wide_rally_is_not_an_outlier() {
        let mut rally = CALM.to_vec();
        rally.push(80_000.0);
        let mut prices = at("a", ChainLevel::Wholesale, &rally);
        prices.extend(at("b", ChainLevel::Wholesale, &rally));
        prices.extend(at("c", ChainLevel::Wholesale, &rally));
        assert!(detect(prices, &[], day(10)).is_empty());
    }

    #[test]
    fn ordinary_noise_and_short_history_are_not_outliers() {
        let noisy = [
            50_000.0, 52_000.0, 48_000.0, 51_000.0, 49_000.0, 53_000.0, 47_000.0, 50_000.0,
            52_500.0,
        ];
        assert!(detect(series(ChainLevel::Wholesale, &noisy), &[], day(9)).is_empty());
        let short = [50_000.0, 50_000.0, 90_000.0];
        assert!(detect(series(ChainLevel::Wholesale, &short), &[], day(3)).is_empty());
    }

    #[test]
    fn a_long_run_after_movement_is_stale() {
        let mut values = vec![48_000.0, 49_000.0];
        values.extend([50_000.0; 8]);
        let found = detect(series(ChainLevel::Retail, &values), &[], day(10));
        assert_eq!(found[0].kind, AnomalyKind::StaleValue { unchanged_days: 8 });
        // A series that never moved is a fixed price, not stale.
        assert!(detect(series(ChainLevel::Retail, &[50_000.0; 10]), &[], day(10)).is_empty());
    }

    #[test]
    fn farmgate_above_wholesale_is_inverted() {
        let prices = vec![
            stored(ChainLevel::Farmgate, 5, 82_000.0),
            stored(ChainLevel::Wholesale, 5, 80_000.0),
            stored(ChainLevel::Retail, 5, 95_000.0),
        ];
        let found = detect(prices, &[], day(5));
        assert_eq!(found.len(), 1);
        assert!(matches!(found[0].kind, AnomalyKind::InvertedChain { .. }));
        assert_eq!(
            found[0].price.as_ref().unwrap().price.chain_level,
            ChainLevel::Farmgate
        );
    }

    #[test]
    fn a_source_without_new_days_is_late() {
        let sources = [SourceFreshness {
            source: "sp2kp".into(),
            latest_observed_on: day(10),
            last_recorded_at: Utc.with_ymd_and_hms(2026, 12, 10, 8, 0, 0).unwrap(),
        }];
        assert!(detect(vec![], &sources, day(12)).is_empty());
        let found = detect(vec![], &sources, day(18));
        assert_eq!(found[0].severity, Severity::High);
    }
}
