//! A point off the network (a factory, a farm): the nodes it can join the network at, and
//! the unrouted stretch between them.

use domain::{RoadClass, Segment};
use store::{CorridorRoute, CorridorSummary, NodePoint, RouteSegment};

use crate::dto::{AccessDto, PointDto};
use crate::error::ApiError;
use crate::settings::PointAccessSettings;

/// Node id standing for the picked point in plans and paths.
pub(crate) const POINT_NODE: &str = "point";
const POINT_NAME: &str = "Selected point";
/// Road factor of the access stretch: an ordinary non-toll road.
const ACCESS_ROAD_FACTOR: f64 = 1.3;

/// A way between the point and one network node.
#[derive(Debug, Clone)]
pub(super) struct Access {
    pub(super) node: NodePoint,
    pub(super) straight_km: f64,
    pub(super) road_km: f64,
    pub(super) drive_h: f64,
}

impl Access {
    pub(super) fn dto(&self) -> AccessDto {
        AccessDto {
            node_id: self.node.id.clone(),
            node_name: self.node.name.clone(),
            node_type: self.node.node_type.clone(),
            straight_km: round1(self.straight_km),
            road_km: round1(self.road_km),
            drive_h: self.drive_h,
        }
    }

    /// The stretch as a segment: from the node to the point (`inbound`) or the other way.
    pub(super) fn segment(&self, corridor_id: &str, inbound: bool) -> RouteSegment {
        let (from, from_name, to, to_name) = if inbound {
            (&*self.node.id, &*self.node.name, POINT_NODE, POINT_NAME)
        } else {
            (POINT_NODE, POINT_NAME, &*self.node.id, &*self.node.name)
        };
        RouteSegment {
            segment: Segment {
                corridor_id: corridor_id.to_string(),
                seq: 0,
                from_node: from.to_string(),
                to_node: to.to_string(),
                distance_km: self.road_km,
                baseline_min: self.drive_h * 60.0,
                road_class: RoadClass::NonToll,
                road_factor: ACCESS_ROAD_FACTOR,
                elev_m: None,
                toll_cost: 0.0,
                ascent_m: 0.0,
            },
            from_node_name: from_name.to_string(),
            to_node_name: to_name.to_string(),
        }
    }
}

/// Checks the point is a position on Earth.
pub(super) fn validate(point: &PointDto) -> Result<(), ApiError> {
    if point.lat.is_finite()
        && point.lon.is_finite()
        && (-90.0..=90.0).contains(&point.lat)
        && (-180.0..=180.0).contains(&point.lon)
    {
        Ok(())
    } else {
        Err(ApiError::BadRequest(
            "point must have lat within -90..=90 and lon within -180..=180".into(),
        ))
    }
}

/// Nodes the point can join the network at, nearest first: those `allowed` within the snap
/// radius, at most `max_candidates`. The nearest allowed node is always kept unless it is
/// beyond the radius, in which case the point is off the network (400).
pub(super) fn candidates(
    nodes: &[NodePoint],
    point: &PointDto,
    allowed: impl Fn(&NodePoint) -> bool,
    settings: &PointAccessSettings,
) -> Result<Vec<Access>, ApiError> {
    let mut near: Vec<Access> = nodes
        .iter()
        .filter(|node| allowed(node))
        .map(|node| access(node, point, settings))
        .collect();
    near.sort_by(|a, b| a.straight_km.total_cmp(&b.straight_km));
    let Some(nearest) = near.first() else {
        return Err(ApiError::NotFound("the network has no nodes".into()));
    };
    if nearest.straight_km > settings.snap_radius_km {
        return Err(ApiError::BadRequest(format!(
            "the point is {:.0} km from the network (nearest: {}); the limit is {:.0} km",
            nearest.straight_km, nearest.node.name, settings.snap_radius_km
        )));
    }
    near.retain(|candidate| candidate.straight_km <= settings.snap_radius_km);
    near.truncate(settings.max_candidates);
    Ok(near)
}

/// The nearest node of all, for reporting where the point is.
pub(super) fn nearest(
    nodes: &[NodePoint],
    point: &PointDto,
    settings: &PointAccessSettings,
) -> Option<Access> {
    nodes
        .iter()
        .map(|node| access(node, point, settings))
        .min_by(|a, b| a.straight_km.total_cmp(&b.straight_km))
}

fn access(node: &NodePoint, point: &PointDto, settings: &PointAccessSettings) -> Access {
    let straight_km = haversine_km(point.lon, point.lat, node.lon, node.lat);
    let road_km = straight_km * settings.detour_factor;
    Access {
        node: node.clone(),
        straight_km,
        road_km,
        drive_h: road_km / settings.speed_kmh,
    }
}

/// `route` (or nothing) followed or preceded by the access stretch, as one route.
pub(super) fn with_access(
    route: Option<CorridorRoute>,
    access: &Access,
    inbound: bool,
    id: &str,
    name: &str,
) -> CorridorRoute {
    let mut segments = route.map(|r| r.segments).unwrap_or_default();
    let stretch = access.segment(id, inbound);
    if inbound {
        segments.push(stretch);
    } else {
        segments.insert(0, stretch);
    }
    CorridorRoute {
        summary: CorridorSummary {
            id: id.to_string(),
            name: name.to_string(),
            description: None,
            segment_count: segments.len() as i64,
            distance_km: segments.iter().map(|s| s.segment.distance_km).sum(),
            baseline_min: segments.iter().map(|s| s.segment.baseline_min).sum(),
        },
        segments,
    }
}

fn haversine_km(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    6371.0 * 2.0 * h.sqrt().asin()
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, node_type: &str, lon: f64, lat: f64) -> NodePoint {
        NodePoint {
            id: id.into(),
            name: id.into(),
            node_type: node_type.into(),
            lon,
            lat,
        }
    }

    #[test]
    fn haversine_matches_a_known_distance() {
        // Bandung to Jakarta, about 120 km in a straight line.
        let km = haversine_km(107.61, -6.91, 106.85, -6.21);
        assert!((km - 114.0).abs() < 5.0, "{km}");
    }

    #[test]
    fn candidates_are_the_nearest_allowed_nodes_within_the_radius() {
        let nodes = [
            node("far", "market", 108.5, -7.0),
            node("near", "market", 107.61, -6.92),
            node("farm", "producer", 107.60, -6.91),
            node("mid", "waypoint", 107.75, -6.95),
        ];
        let point = PointDto {
            lon: 107.60,
            lat: -6.90,
        };
        let settings = PointAccessSettings::default();
        let found = candidates(&nodes, &point, |n| n.node_type != "producer", &settings).unwrap();
        let ids: Vec<&str> = found.iter().map(|a| a.node.id.as_str()).collect();
        assert_eq!(ids, ["near", "mid"]);
        assert!((found[0].road_km - found[0].straight_km * 1.3).abs() < 1e-9);
    }

    #[test]
    fn a_point_far_from_the_network_is_refused() {
        let nodes = [node("near", "market", 107.61, -6.92)];
        let point = PointDto {
            lon: 110.0,
            lat: -6.0,
        };
        assert!(matches!(
            candidates(&nodes, &point, |_| true, &PointAccessSettings::default()),
            Err(ApiError::BadRequest(_))
        ));
    }

    #[test]
    fn the_access_stretch_goes_on_the_right_end() {
        let access = Access {
            node: node("hub", "waypoint", 107.0, -7.0),
            straight_km: 10.0,
            road_km: 13.0,
            drive_h: 13.0 / 35.0,
        };
        let inbound = with_access(None, &access, true, "x", "X");
        assert_eq!(inbound.origin().map(|o| o.0), Some("hub"));
        assert_eq!(inbound.destination().map(|d| d.0), Some(POINT_NODE));
        let outbound = with_access(None, &access, false, "x", "X");
        assert_eq!(outbound.origin().map(|o| o.0), Some(POINT_NODE));
        assert!((outbound.summary.distance_km - 13.0).abs() < 1e-9);
    }
}
