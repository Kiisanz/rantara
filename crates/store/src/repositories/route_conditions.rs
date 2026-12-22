//! What happens along a route besides distance: market unloading hours and the hourly
//! weather forecast (air temperature, rain) per segment.

use std::collections::HashMap;

use chrono::{DateTime, NaiveTime, Utc};
use rustnx::data::DbContext;
use sqlx::Row;

use super::postgres;
use crate::StoreError;
use crate::entities::{MarketHoursRow, SegmentWeatherRow};

/// Rows per `upsert_forecasts` statement.
const FORECAST_BATCH: usize = 5_000;

/// When a market accepts unloading and its main trading hours, local time (WIB). Both may wrap
/// midnight.
#[derive(Debug, Clone, PartialEq)]
pub struct MarketHours {
    pub node_id: String,
    pub opens: NaiveTime,
    pub closes: NaiveTime,
    pub note: String,
    /// `(starts, ends)`, when known.
    pub peak: Option<(NaiveTime, NaiveTime)>,
}

/// A segment's midpoint, where its weather is sampled.
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentMidpoint {
    pub from_node: String,
    pub to_node: String,
    pub lon: f64,
    pub lat: f64,
}

/// The weather forecast for one hour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForecastHour {
    pub valid_at: DateTime<Utc>,
    pub temp_c: f64,
    /// Precipitation over the preceding hour, mm.
    pub precip_mm: Option<f64>,
    /// Chance of any precipitation, percent; absent for past hours.
    pub precip_prob_pct: Option<f64>,
}

/// One forecast hour for a segment, as written by the weather job.
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentForecast {
    pub from_node: String,
    pub to_node: String,
    pub hour: ForecastHour,
}

/// Hourly forecasts per `(from_node, to_node)`, oldest first.
pub type WeatherSeries = HashMap<(String, String), Vec<ForecastHour>>;

#[derive(Clone)]
pub struct RouteConditionsRepository {
    db: DbContext,
}

impl RouteConditionsRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }

    /// Unloading windows keyed by market node id.
    pub async fn market_hours(&self) -> Result<HashMap<String, MarketHours>, StoreError> {
        Ok(self
            .db
            .set::<MarketHoursRow>()
            .query()
            .as_no_tracking()
            .to_list()
            .await?
            .into_iter()
            .map(|row| {
                (
                    row.node_id.clone(),
                    MarketHours {
                        node_id: row.node_id,
                        opens: row.unloading_opens,
                        closes: row.unloading_closes,
                        note: row.note,
                        peak: row.peak_starts.zip(row.peak_ends),
                    },
                )
            })
            .collect())
    }

    /// Forecasts valid within `from..=to`, per segment.
    pub async fn forecasts(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<WeatherSeries, StoreError> {
        let rows = self
            .db
            .set::<SegmentWeatherRow>()
            .query()
            .filter(SegmentWeatherRow::VALID_AT.ge(from))
            .filter(SegmentWeatherRow::VALID_AT.le(to))
            .order_by(SegmentWeatherRow::VALID_AT)
            .as_no_tracking()
            .to_list()
            .await?;
        let mut series = WeatherSeries::new();
        for row in rows {
            series
                .entry((row.from_node, row.to_node))
                .or_default()
                .push(ForecastHour {
                    valid_at: row.valid_at,
                    temp_c: row.temp_c,
                    precip_mm: row.precip_mm,
                    precip_prob_pct: row.precip_prob_pct,
                });
        }
        Ok(series)
    }

    /// The midpoint of every distinct segment (segments shared by corridors appear once).
    ///
    /// Raw SQL: PostGIS `ST_LineInterpolatePoint`.
    pub async fn segment_midpoints(&self) -> Result<Vec<SegmentMidpoint>, StoreError> {
        let rows = sqlx::query(
            "SELECT DISTINCT ON (from_node, to_node) from_node, to_node, \
                ST_X(ST_LineInterpolatePoint(geom, 0.5)) AS lon, \
                ST_Y(ST_LineInterpolatePoint(geom, 0.5)) AS lat \
             FROM segments ORDER BY from_node, to_node",
        )
        .fetch_all(postgres(&self.db)?)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(SegmentMidpoint {
                    from_node: row.try_get("from_node")?,
                    to_node: row.try_get("to_node")?,
                    lon: row.try_get("lon")?,
                    lat: row.try_get("lat")?,
                })
            })
            .collect()
    }

    /// Insert or refresh forecast values; returns the number of rows written.
    ///
    /// Raw SQL: `ON CONFLICT` on the natural key `(from_node, to_node, valid_at)`, so a newer
    /// forecast replaces an older one for the same hour.
    pub async fn upsert_forecasts(
        &self,
        values: &[SegmentForecast],
        source: &str,
        fetched_at: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let pg = postgres(&self.db)?;
        let mut written = 0;
        // A Java run is ~40,000 rows: send them in batches of arrays, not one statement each.
        for chunk in values.chunks(FORECAST_BATCH) {
            let from_nodes: Vec<&str> = chunk.iter().map(|v| v.from_node.as_str()).collect();
            let to_nodes: Vec<&str> = chunk.iter().map(|v| v.to_node.as_str()).collect();
            let valid_at: Vec<DateTime<Utc>> = chunk.iter().map(|v| v.hour.valid_at).collect();
            let temps: Vec<f64> = chunk.iter().map(|v| v.hour.temp_c).collect();
            let precip: Vec<Option<f64>> = chunk.iter().map(|v| v.hour.precip_mm).collect();
            let precip_prob: Vec<Option<f64>> =
                chunk.iter().map(|v| v.hour.precip_prob_pct).collect();
            written += sqlx::query(
                "INSERT INTO segment_weather \
                    (from_node, to_node, valid_at, temp_c, precip_mm, precip_prob_pct, \
                     source, fetched_at) \
                 SELECT f, t, v, c, p, q, $7, $8 \
                 FROM UNNEST($1::text[], $2::text[], $3::timestamptz[], $4::float8[], \
                             $5::float8[], $6::float8[]) AS u(f, t, v, c, p, q) \
                 ON CONFLICT (from_node, to_node, valid_at) DO UPDATE \
                 SET temp_c = EXCLUDED.temp_c, precip_mm = EXCLUDED.precip_mm, \
                     precip_prob_pct = EXCLUDED.precip_prob_pct, source = EXCLUDED.source, \
                     fetched_at = EXCLUDED.fetched_at",
            )
            .bind(&from_nodes)
            .bind(&to_nodes)
            .bind(&valid_at)
            .bind(&temps)
            .bind(&precip)
            .bind(&precip_prob)
            .bind(source)
            .bind(fetched_at)
            .execute(pg)
            .await?
            .rows_affected();
        }
        Ok(written)
    }
}
