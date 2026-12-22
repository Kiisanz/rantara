use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeType {
    Producer,
    Market,
    Hub,
    /// A point on a generated route where legs meet; carries no price.
    Waypoint,
}

impl NodeType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Producer => "producer",
            Self::Market => "market",
            Self::Hub => "hub",
            Self::Waypoint => "waypoint",
        }
    }
}

impl fmt::Display for NodeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for NodeType {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "producer" => Ok(Self::Producer),
            "market" => Ok(Self::Market),
            "hub" => Ok(Self::Hub),
            "waypoint" => Ok(Self::Waypoint),
            _ => Err(DomainError::invalid("node type", s)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadClass {
    Toll,
    NonToll,
    Urban,
}

impl RoadClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Toll => "toll",
            Self::NonToll => "non_toll",
            Self::Urban => "urban",
        }
    }

    /// Default shock/vibration factor `f_road` for the v0 spoilage model.
    pub const fn default_factor(self) -> f64 {
        match self {
            Self::Toll => 1.0,
            Self::NonToll => 1.3,
            Self::Urban => 1.2,
        }
    }
}

impl fmt::Display for RoadClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for RoadClass {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "toll" => Ok(Self::Toll),
            "non_toll" => Ok(Self::NonToll),
            "urban" => Ok(Self::Urban),
            _ => Err(DomainError::invalid("road class", s)),
        }
    }
}

/// A point in the logistics network: producer area, market, or transit hub.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub node_type: NodeType,
    pub region_code: Option<String>,
    pub lat: f64,
    pub lon: f64,
}

/// One ordered leg of a corridor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub corridor_id: String,
    pub seq: i32,
    pub from_node: String,
    pub to_node: String,
    pub distance_km: f64,
    pub baseline_min: f64,
    pub road_class: RoadClass,
    pub road_factor: f64,
    pub elev_m: Option<f64>,
    /// Toll for a class I vehicle, Rupiah (0 off toll roads).
    pub toll_cost: f64,
    /// Total climb along the road, metres.
    pub ascent_m: f64,
}
