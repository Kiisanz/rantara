use std::collections::HashMap;

use domain::Segment;
use rustnx::data::DbContext;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use super::postgres;
use crate::StoreError;
use crate::entities::{CorridorRow, NodeRow, SegmentRow};

/// Node with its geometry rendered as GeoJSON text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeRecord {
    pub id: String,
    pub name: String,
    pub node_type: String,
    pub region_code: Option<String>,
    pub geojson: String,
}

/// Corridor with aggregates over its segments.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorridorSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub segment_count: i64,
    pub distance_km: f64,
    pub baseline_min: f64,
}

/// A segment plus the display name of the node it ends at.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteSegment {
    pub segment: Segment,
    pub from_node_name: String,
    pub to_node_name: String,
}

/// A corridor with its ordered segments; the destination is the last segment's `to_node`.
#[derive(Debug, Clone)]
pub struct CorridorRoute {
    pub summary: CorridorSummary,
    pub segments: Vec<RouteSegment>,
}

impl CorridorRoute {
    /// The first segment's `from_node`: where the lot is loaded.
    pub fn origin(&self) -> Option<(&str, &str)> {
        self.segments.first().map(|first| {
            (
                first.segment.from_node.as_str(),
                first.from_node_name.as_str(),
            )
        })
    }

    pub fn destination(&self) -> Option<(&str, &str)> {
        self.segments
            .last()
            .map(|last| (last.segment.to_node.as_str(), last.to_node_name.as_str()))
    }

    /// The part of the route from its origin up to `node`, when the route reaches it after
    /// the origin.
    pub fn up_to(&self, node: &str) -> Option<CorridorRoute> {
        let end = self
            .segments
            .iter()
            .position(|item| item.segment.to_node == node)?;
        Some(self.slice(0, end + 1))
    }

    /// The part of the route from `node` to its destination, when `node` is on it before the
    /// destination (the origin included).
    pub fn from_node(&self, node: &str) -> Option<CorridorRoute> {
        let start = self
            .segments
            .iter()
            .position(|item| item.segment.from_node == node)?;
        Some(self.slice(start, self.segments.len()))
    }

    /// Segments `start..end` as a route of their own, with the summary's totals redone.
    fn slice(&self, start: usize, end: usize) -> CorridorRoute {
        let segments = self.segments[start..end].to_vec();
        CorridorRoute {
            summary: CorridorSummary {
                segment_count: segments.len() as i64,
                distance_km: segments.iter().map(|s| s.segment.distance_km).sum(),
                baseline_min: segments.iter().map(|s| s.segment.baseline_min).sum(),
                ..self.summary.clone()
            },
            segments,
        }
    }
}

/// A node's position, for finding the network nearest a point.
#[derive(Debug, Clone, PartialEq)]
pub struct NodePoint {
    pub id: String,
    pub name: String,
    pub node_type: String,
    pub lon: f64,
    pub lat: f64,
}

/// One road segment between two nodes, once even when several corridors share it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentGeometry {
    pub from_node: String,
    pub to_node: String,
    pub road_class: String,
    pub distance_km: f64,
    pub toll_cost: f64,
    pub ascent_m: f64,
    /// GeoJSON LineString following the road.
    pub geojson: String,
}

/// A corridor's full route as one GeoJSON geometry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorridorGeometry {
    pub id: String,
    pub name: String,
    pub distance_km: f64,
    pub baseline_min: f64,
    /// GeoJSON LineString (MultiLineString if consecutive segments do not touch).
    pub geojson: String,
}

/// Segment within a search radius of a point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentNearby {
    pub corridor_id: String,
    pub seq: i32,
    pub from_node: String,
    pub to_node: String,
    pub distance_m: f64,
    pub geojson: String,
}

/// Nodes, corridors, and segments of the logistics network (PostGIS-backed).
#[derive(Clone)]
pub struct NetworkRepository {
    db: DbContext,
}

impl NetworkRepository {
    pub fn new(db: DbContext) -> Self {
        Self { db }
    }

    /// Raw SQL: renders the PostGIS geometry with `ST_AsGeoJSON`.
    pub async fn list_nodes(&self) -> Result<Vec<NodeRecord>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, name, node_type, region_code, ST_AsGeoJSON(geom)::text AS geojson \
             FROM nodes ORDER BY id",
        )
        .fetch_all(postgres(&self.db)?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| NodeRecord {
                id: row.get("id"),
                name: row.get("name"),
                node_type: row.get("node_type"),
                region_code: row.get("region_code"),
                geojson: row.get("geojson"),
            })
            .collect())
    }

    pub async fn list_corridors(&self) -> Result<Vec<CorridorSummary>, StoreError> {
        Ok(self
            .corridor_routes()
            .await?
            .into_iter()
            .map(|route| route.summary)
            .collect())
    }

    pub async fn corridor_segments(
        &self,
        corridor_id: &str,
    ) -> Result<Vec<RouteSegment>, StoreError> {
        let rows = self
            .db
            .set::<SegmentRow>()
            .query()
            .filter(SegmentRow::CORRIDOR_ID.eq(corridor_id.to_string()))
            .order_by(SegmentRow::SEQ)
            .as_no_tracking()
            .to_list()
            .await?;
        let names = self.node_names().await?;
        rows.into_iter()
            .map(|row| route_segment(row, &names))
            .collect()
    }

    /// Every corridor with its ordered segments and totals, loaded in three queries.
    pub async fn corridor_routes(&self) -> Result<Vec<CorridorRoute>, StoreError> {
        let corridors = self
            .db
            .set::<CorridorRow>()
            .query()
            .order_by(CorridorRow::ID)
            .as_no_tracking()
            .to_list()
            .await?;
        let rows = self
            .db
            .set::<SegmentRow>()
            .query()
            .order_by(SegmentRow::CORRIDOR_ID)
            .then_by(SegmentRow::SEQ)
            .as_no_tracking()
            .to_list()
            .await?;
        let names = self.node_names().await?;

        let mut by_corridor: HashMap<String, Vec<RouteSegment>> = HashMap::new();
        for row in rows {
            let segment = route_segment(row, &names)?;
            by_corridor
                .entry(segment.segment.corridor_id.clone())
                .or_default()
                .push(segment);
        }

        Ok(corridors
            .into_iter()
            .map(|corridor| {
                let segments = by_corridor.remove(&corridor.id).unwrap_or_default();
                CorridorRoute {
                    summary: CorridorSummary {
                        segment_count: segments.len() as i64,
                        distance_km: segments.iter().map(|s| s.segment.distance_km).sum(),
                        baseline_min: segments.iter().map(|s| s.segment.baseline_min).sum(),
                        id: corridor.id,
                        name: corridor.name,
                        description: corridor.description,
                    },
                    segments,
                }
            })
            .collect())
    }

    async fn node_names(&self) -> Result<HashMap<String, String>, StoreError> {
        Ok(self
            .db
            .set::<NodeRow>()
            .query()
            .as_no_tracking()
            .to_list()
            .await?
            .into_iter()
            .map(|node| (node.id, node.name))
            .collect())
    }

    /// Every node's coordinates.
    /// Raw SQL: PostGIS `ST_X` / `ST_Y`.
    pub async fn node_points(&self) -> Result<Vec<NodePoint>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, name, node_type, ST_X(geom) AS lon, ST_Y(geom) AS lat FROM nodes",
        )
        .fetch_all(postgres(&self.db)?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| NodePoint {
                id: row.get("id"),
                name: row.get("name"),
                node_type: row.get("node_type"),
                lon: row.get("lon"),
                lat: row.get("lat"),
            })
            .collect())
    }

    /// Every distinct segment's road line.
    /// Raw SQL: PostGIS `ST_AsGeoJSON` and `DISTINCT ON` over segments shared by corridors.
    pub async fn segment_geometries(&self) -> Result<Vec<SegmentGeometry>, StoreError> {
        let rows = sqlx::query(
            "SELECT DISTINCT ON (from_node, to_node) from_node, to_node, road_class, \
                    distance_km, toll_cost, ascent_m, ST_AsGeoJSON(geom, 5)::text AS geojson \
             FROM segments ORDER BY from_node, to_node, corridor_id",
        )
        .fetch_all(postgres(&self.db)?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| SegmentGeometry {
                from_node: row.get("from_node"),
                to_node: row.get("to_node"),
                road_class: row.get("road_class"),
                distance_km: row.get("distance_km"),
                toll_cost: row.get("toll_cost"),
                ascent_m: row.get("ascent_m"),
                geojson: row.get("geojson"),
            })
            .collect())
    }

    /// One corridor's own segments, in order. Waypoint pairs can be driven along different
    /// roads by different corridors, so `segment_geometries` (one line per pair) is only an
    /// overview; this is the road the corridor itself takes. Empty for an unknown corridor.
    /// Raw SQL: PostGIS `ST_AsGeoJSON`.
    pub async fn corridor_segment_geometries(
        &self,
        corridor_id: &str,
    ) -> Result<Vec<SegmentGeometry>, StoreError> {
        let rows = sqlx::query(
            "SELECT from_node, to_node, road_class, distance_km, toll_cost, ascent_m, \
                    ST_AsGeoJSON(geom, 5)::text AS geojson \
             FROM segments WHERE corridor_id = $1 ORDER BY seq",
        )
        .bind(corridor_id)
        .fetch_all(postgres(&self.db)?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| SegmentGeometry {
                from_node: row.get("from_node"),
                to_node: row.get("to_node"),
                road_class: row.get("road_class"),
                distance_km: row.get("distance_km"),
                toll_cost: row.get("toll_cost"),
                ascent_m: row.get("ascent_m"),
                geojson: row.get("geojson"),
            })
            .collect())
    }

    /// Each corridor's segments merged, in order, into one line.
    /// Raw SQL: PostGIS `ST_Collect` (ordered aggregate), `ST_LineMerge` and `ST_AsGeoJSON`.
    pub async fn corridor_geometries(&self) -> Result<Vec<CorridorGeometry>, StoreError> {
        let rows = sqlx::query(
            "SELECT c.id, c.name, \
                    SUM(s.distance_km)::float8 AS distance_km, \
                    SUM(s.baseline_min)::float8 AS baseline_min, \
                    ST_AsGeoJSON(ST_LineMerge(ST_Collect(s.geom ORDER BY s.seq)), 5)::text AS geojson \
             FROM corridors c JOIN segments s ON s.corridor_id = c.id \
             GROUP BY c.id, c.name ORDER BY c.id",
        )
        .fetch_all(postgres(&self.db)?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| CorridorGeometry {
                id: row.get("id"),
                name: row.get("name"),
                distance_km: row.get("distance_km"),
                baseline_min: row.get("baseline_min"),
                geojson: row.get("geojson"),
            })
            .collect())
    }

    /// Segments whose geometry is within `km` of the given point.
    /// Raw SQL: PostGIS `ST_DWithin` / `ST_Distance` on geography.
    pub async fn segments_within_km(
        &self,
        lon: f64,
        lat: f64,
        km: f64,
    ) -> Result<Vec<SegmentNearby>, StoreError> {
        let rows = sqlx::query(
            "SELECT corridor_id, seq, from_node, to_node, \
                    ST_Distance(geom::geography, ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography) AS dist_m, \
                    ST_AsGeoJSON(geom)::text AS geojson \
             FROM segments \
             WHERE ST_DWithin(geom::geography, ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography, $3) \
             ORDER BY dist_m",
        )
        .bind(lon)
        .bind(lat)
        .bind(km * 1000.0)
        .fetch_all(postgres(&self.db)?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| SegmentNearby {
                corridor_id: row.get("corridor_id"),
                seq: row.get("seq"),
                from_node: row.get("from_node"),
                to_node: row.get("to_node"),
                distance_m: row.get("dist_m"),
                geojson: row.get("geojson"),
            })
            .collect())
    }
}

fn route_segment(
    row: SegmentRow,
    names: &HashMap<String, String>,
) -> Result<RouteSegment, StoreError> {
    let name = |id: &str| {
        names.get(id).cloned().ok_or_else(|| {
            StoreError::InvalidData(format!("segment references unknown node '{id}'"))
        })
    };
    let from_node_name = name(&row.from_node)?;
    let to_node_name = name(&row.to_node)?;
    Ok(RouteSegment {
        segment: Segment::try_from(row)?,
        from_node_name,
        to_node_name,
    })
}
