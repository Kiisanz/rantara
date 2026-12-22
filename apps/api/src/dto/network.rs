use rustnx::openapi::JsonSchema;
use serde::Serialize;
use store::{CorridorGeometry, CorridorSummary, NodeRecord, SegmentGeometry};

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct CorridorDto {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub segment_count: i64,
    pub distance_km: f64,
    pub baseline_min: f64,
}

impl From<CorridorSummary> for CorridorDto {
    fn from(corridor: CorridorSummary) -> Self {
        Self {
            id: corridor.id,
            name: corridor.name,
            description: corridor.description,
            segment_count: corridor.segment_count,
            distance_km: corridor.distance_km,
            baseline_min: corridor.baseline_min,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct NodeDto {
    pub id: String,
    pub name: String,
    pub node_type: String,
    pub region_code: Option<String>,
    /// GeoJSON geometry (Point, EPSG:4326).
    pub geometry: serde_json::Value,
}

impl TryFrom<NodeRecord> for NodeDto {
    type Error = serde_json::Error;

    fn try_from(node: NodeRecord) -> Result<Self, Self::Error> {
        Ok(Self {
            geometry: serde_json::from_str(&node.geojson)?,
            id: node.id,
            name: node.name,
            node_type: node.node_type,
            region_code: node.region_code,
        })
    }
}

/// A corridor's route as a GeoJSON Feature (properties: id, name, distance_km, baseline_min).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct CorridorGeometryDto {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub properties: serde_json::Value,
    /// GeoJSON LineString (EPSG:4326) following the roads.
    pub geometry: serde_json::Value,
}

/// A road segment as a GeoJSON Feature; `id` is `<from_node>|<to_node>`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
pub struct SegmentGeometryDto {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub properties: serde_json::Value,
    pub geometry: serde_json::Value,
}

impl TryFrom<SegmentGeometry> for SegmentGeometryDto {
    type Error = serde_json::Error;

    fn try_from(segment: SegmentGeometry) -> Result<Self, Self::Error> {
        Ok(Self {
            kind: "Feature".to_string(),
            id: format!("{}|{}", segment.from_node, segment.to_node),
            geometry: serde_json::from_str(&segment.geojson)?,
            properties: serde_json::json!({
                "from_node": segment.from_node,
                "to_node": segment.to_node,
                "road_class": segment.road_class,
                "distance_km": segment.distance_km,
                "toll_cost": segment.toll_cost,
                "ascent_m": segment.ascent_m,
            }),
        })
    }
}

impl TryFrom<CorridorGeometry> for CorridorGeometryDto {
    type Error = serde_json::Error;

    fn try_from(corridor: CorridorGeometry) -> Result<Self, Self::Error> {
        Ok(Self {
            kind: "Feature".to_string(),
            geometry: serde_json::from_str(&corridor.geojson)?,
            properties: serde_json::json!({
                "id": corridor.id,
                "name": corridor.name,
                "distance_km": corridor.distance_km,
                "baseline_min": corridor.baseline_min,
            }),
            id: corridor.id,
        })
    }
}
