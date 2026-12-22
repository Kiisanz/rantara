//! `ingestor weather`: hourly air temperature and rain at each segment's midpoint, from
//! Open-Meteo.

use chrono::{NaiveDateTime, Utc};
use rustnx::http::HttpClient;
use serde::Deserialize;
use store::{ForecastHour, RouteConditionsRepository, SegmentForecast, SegmentMidpoint};

use crate::settings::WeatherOptions;

/// Stored as `segment_weather.source`.
const SOURCE: &str = "open-meteo";

#[derive(Debug, Deserialize)]
struct Location {
    hourly: Hourly,
}

#[derive(Debug, Deserialize)]
struct Hourly {
    /// `YYYY-MM-DDTHH:MM` in UTC (`timezone=GMT`).
    time: Vec<String>,
    temperature_2m: Vec<Option<f64>>,
    /// mm over the preceding hour.
    #[serde(default)]
    precipitation: Vec<Option<f64>>,
    /// Percent; null for past hours.
    #[serde(default)]
    precipitation_probability: Vec<Option<f64>>,
}

/// Locations per forecast request: all of them in one URL overflows the server's URI limit.
const LOCATIONS_PER_REQUEST: usize = 200;

/// One location returns an object, several return an array.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Response {
    Many(Vec<Location>),
    One(Location),
}

pub async fn run(
    http: &HttpClient,
    repository: &RouteConditionsRepository,
    options: &WeatherOptions,
) -> Result<u64, String> {
    let midpoints = repository
        .segment_midpoints()
        .await
        .map_err(|error| error.to_string())?;
    if midpoints.is_empty() {
        return Ok(0);
    }
    let mut locations = Vec::with_capacity(midpoints.len());
    for batch in midpoints.chunks(LOCATIONS_PER_REQUEST) {
        locations.extend(fetch(http, options, batch).await?);
    }
    let values = forecasts(&midpoints, &locations)?;
    repository
        .upsert_forecasts(&values, SOURCE, Utc::now())
        .await
        .map_err(|error| error.to_string())
}

async fn fetch(
    http: &HttpClient,
    options: &WeatherOptions,
    midpoints: &[SegmentMidpoint],
) -> Result<Vec<Location>, String> {
    let url = forecast_url(options, midpoints);
    let response = http.get(&url).await.map_err(|error| error.to_string())?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("forecast request failed: HTTP {status}"));
    }
    let body: Response =
        serde_json::from_slice(&response.into_body()).map_err(|error| error.to_string())?;
    let locations = match body {
        Response::Many(locations) => locations,
        Response::One(location) => vec![location],
    };
    if locations.len() != midpoints.len() {
        return Err(format!(
            "expected {} locations, got {}",
            midpoints.len(),
            locations.len()
        ));
    }
    Ok(locations)
}

fn forecast_url(options: &WeatherOptions, midpoints: &[SegmentMidpoint]) -> String {
    let join = |pick: fn(&SegmentMidpoint) -> f64| {
        midpoints
            .iter()
            .map(|m| format!("{:.4}", pick(m)))
            .collect::<Vec<_>>()
            .join(",")
    };
    format!(
        "{}?latitude={}&longitude={}&hourly=temperature_2m,precipitation,precipitation_probability&timezone=GMT&past_days={}&forecast_days={}",
        options.base_url,
        join(|m| m.lat),
        join(|m| m.lon),
        options.past_days,
        options.forecast_days
    )
}

/// Hours without a temperature are skipped; rain values are kept when present.
fn forecasts(
    midpoints: &[SegmentMidpoint],
    locations: &[Location],
) -> Result<Vec<SegmentForecast>, String> {
    let mut values = Vec::new();
    for (midpoint, location) in midpoints.iter().zip(locations) {
        let hourly = &location.hourly;
        let at = |values: &[Option<f64>], index: usize| values.get(index).copied().flatten();
        for (index, (time, temp)) in hourly.time.iter().zip(&hourly.temperature_2m).enumerate() {
            let Some(temp_c) = temp else { continue };
            let valid_at = NaiveDateTime::parse_from_str(time, "%Y-%m-%dT%H:%M")
                .map_err(|error| format!("bad forecast time '{time}': {error}"))?
                .and_utc();
            values.push(SegmentForecast {
                from_node: midpoint.from_node.clone(),
                to_node: midpoint.to_node.clone(),
                hour: ForecastHour {
                    valid_at,
                    temp_c: *temp_c,
                    precip_mm: at(&hourly.precipitation, index),
                    precip_prob_pct: at(&hourly.precipitation_probability, index),
                },
            });
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_several_locations_in_order() {
        let body = r#"[
            {"hourly":{"time":["2026-12-22T06:00","2026-12-22T07:00"],"temperature_2m":[31.2,null],
                "precipitation":[2.4,0.0],"precipitation_probability":[null,40]}},
            {"hourly":{"time":["2026-12-22T06:00"],"temperature_2m":[24.0]}}
        ]"#;
        let Response::Many(locations) = serde_json::from_str(body).unwrap() else {
            panic!("expected an array");
        };
        let midpoints = [
            SegmentMidpoint {
                from_node: "a".into(),
                to_node: "b".into(),
                lon: 107.0,
                lat: -7.0,
            },
            SegmentMidpoint {
                from_node: "b".into(),
                to_node: "c".into(),
                lon: 107.1,
                lat: -6.9,
            },
        ];
        let values = forecasts(&midpoints, &locations).unwrap();
        assert_eq!(values.len(), 2, "hours without a temperature are skipped");
        assert_eq!(values[0].hour.temp_c, 31.2);
        assert_eq!(values[0].hour.precip_mm, Some(2.4));
        assert_eq!(values[0].hour.precip_prob_pct, None);
        assert_eq!(values[1].from_node, "b");
        assert_eq!(values[1].hour.precip_mm, None, "rain is optional");
        assert_eq!(
            values[1].hour.valid_at.to_rfc3339(),
            "2026-12-22T06:00:00+00:00"
        );
    }

    #[test]
    fn url_lists_every_midpoint() {
        let midpoints = [
            SegmentMidpoint {
                from_node: "a".into(),
                to_node: "b".into(),
                lon: 107.12345,
                lat: -6.9,
            },
            SegmentMidpoint {
                from_node: "b".into(),
                to_node: "c".into(),
                lon: 107.5,
                lat: -7.25,
            },
        ];
        let url = forecast_url(&WeatherOptions::default(), &midpoints);
        assert!(url.contains("latitude=-6.9000,-7.2500&longitude=107.1235,107.5000"));
        assert!(url.contains("timezone=GMT"));
    }
}
