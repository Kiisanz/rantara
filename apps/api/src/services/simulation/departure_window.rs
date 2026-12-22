//! The best departure window: the best hour and its neighbours within a tolerance of it.

use crate::dto::{DepartureOptionDto, DepartureWindowDto};

/// The best departure, widened to the neighbouring hours whose best value stays within
/// `tolerance_pct` of it: leaving any time in the window costs at most that much.
pub(super) fn best_window(
    options: &[DepartureOptionDto],
    tolerance_pct: f64,
) -> Option<DepartureWindowDto> {
    let best_of = |option: &DepartureOptionDto| option.corridors.first().map(|c| c.net_per_kg);
    // On a tie the earlier departure wins.
    let (best_index, best) = options
        .iter()
        .enumerate()
        .filter_map(|(index, option)| option.corridors.first().map(|c| (index, c)))
        .reduce(|kept, next| {
            if next.1.net_per_kg > kept.1.net_per_kg {
                next
            } else {
                kept
            }
        })?;
    let floor = best.net_per_kg - best.net_per_kg.abs() * tolerance_pct / 100.0;
    let within = |index: usize| best_of(&options[index]).is_some_and(|value| value >= floor);
    let mut first = best_index;
    while first > 0 && within(first - 1) {
        first -= 1;
    }
    let mut last = best_index;
    while last + 1 < options.len() && within(last + 1) {
        last += 1;
    }
    Some(DepartureWindowDto {
        starts_at: options[first].departs_at.clone(),
        ends_at: options[last].departs_at.clone(),
        best_departs_at: options[best_index].departs_at.clone(),
        best_corridor_id: best.corridor_id.clone(),
        net_per_kg: best.net_per_kg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::DepartureCorridorDto;

    fn option(hour: u32, values: &[(&str, f64)]) -> DepartureOptionDto {
        DepartureOptionDto {
            departs_at: format!("2026-12-23T{hour:02}:00"),
            corridors: values
                .iter()
                .map(|(id, net)| DepartureCorridorDto {
                    corridor_id: (*id).to_string(),
                    net_per_kg: *net,
                    arrives_at: None,
                    wait_h: 0.0,
                    rain_delay_min: 0.0,
                    peak_discount_pct: 0.0,
                    spoilage_pct: 0.0,
                    effective_grade: "A".into(),
                })
                .collect(),
        }
    }

    #[test]
    fn window_spans_the_hours_close_to_the_best() {
        let options = [
            option(1, &[("a", 70_000.0)]),
            option(2, &[("a", 74_700.0)]),
            option(3, &[("b", 75_000.0), ("a", 74_000.0)]),
            option(4, &[("a", 74_800.0)]),
            option(5, &[("a", 73_000.0)]),
        ];
        let window = best_window(&options, 0.5).unwrap();
        // Floor 75,000 - 375 = 74,625: hours 2 to 4.
        assert_eq!(window.starts_at, "2026-12-23T02:00");
        assert_eq!(window.ends_at, "2026-12-23T04:00");
        assert_eq!(window.best_departs_at, "2026-12-23T03:00");
        assert_eq!(window.best_corridor_id, "b");
        assert_eq!(window.net_per_kg, 75_000.0);
    }

    #[test]
    fn hours_without_a_price_end_the_window() {
        let options = [
            option(1, &[("a", 75_000.0)]),
            option(2, &[]),
            option(3, &[("a", 75_000.0)]),
        ];
        let window = best_window(&options, 0.5).unwrap();
        assert_eq!(window.starts_at, "2026-12-23T01:00");
        assert_eq!(window.ends_at, "2026-12-23T01:00");
        assert!(best_window(&[option(1, &[])], 0.5).is_none());
    }
}
