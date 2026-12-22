use domain::{DomainError, Segment};
use rustnx::data::Entity;

/// Read model of `segments` without the `geom` column; key `(corridor_id, seq)`.
#[derive(Debug, Clone, PartialEq, Entity)]
#[entity(table = "segments")]
pub(crate) struct SegmentRow {
    #[key]
    pub corridor_id: String,
    #[key]
    pub seq: i32,
    pub from_node: String,
    pub to_node: String,
    pub distance_km: f64,
    pub baseline_min: f64,
    pub road_class: String,
    pub road_factor: f64,
    pub elev_m: Option<f64>,
    pub toll_cost: f64,
    pub ascent_m: f64,
}

impl TryFrom<SegmentRow> for Segment {
    type Error = DomainError;

    fn try_from(row: SegmentRow) -> Result<Self, Self::Error> {
        Ok(Self {
            corridor_id: row.corridor_id,
            seq: row.seq,
            from_node: row.from_node,
            to_node: row.to_node,
            distance_km: row.distance_km,
            baseline_min: row.baseline_min,
            road_class: row.road_class.parse()?,
            road_factor: row.road_factor,
            elev_m: row.elev_m,
            toll_cost: row.toll_cost,
            ascent_m: row.ascent_m,
        })
    }
}
