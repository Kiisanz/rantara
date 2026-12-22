//! The road network: nodes, corridors and their geometry.

use rustnx::hosting::{DiError, ResolveContext};
use store::NetworkRepository;

use crate::dto::{CorridorDto, CorridorGeometryDto, NodeDto, SegmentGeometryDto};
use crate::error::ApiError;

pub struct NetworkService {
    network: NetworkRepository,
}

impl NetworkService {
    /// DI factory.
    pub fn from_services(ctx: &mut ResolveContext<'_>) -> Result<Self, DiError> {
        Ok(Self {
            network: (*ctx.get::<NetworkRepository>()?).clone(),
        })
    }

    pub async fn corridors(&self) -> Result<Vec<CorridorDto>, ApiError> {
        Ok(self
            .network
            .list_corridors()
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub async fn nodes(&self) -> Result<Vec<NodeDto>, ApiError> {
        Ok(self
            .network
            .list_nodes()
            .await?
            .into_iter()
            .map(NodeDto::try_from)
            .collect::<Result<Vec<_>, _>>()?)
    }

    pub async fn corridor_geometries(&self) -> Result<Vec<CorridorGeometryDto>, ApiError> {
        Ok(self
            .network
            .corridor_geometries()
            .await?
            .into_iter()
            .map(CorridorGeometryDto::try_from)
            .collect::<Result<Vec<_>, _>>()?)
    }

    /// The road one corridor takes, segment by segment; 404 for an unknown corridor.
    pub async fn corridor_segments(
        &self,
        corridor_id: &str,
    ) -> Result<Vec<SegmentGeometryDto>, ApiError> {
        let segments = self
            .network
            .corridor_segment_geometries(corridor_id)
            .await?;
        if segments.is_empty() {
            return Err(ApiError::NotFound(format!(
                "unknown corridor '{corridor_id}'"
            )));
        }
        Ok(segments
            .into_iter()
            .map(SegmentGeometryDto::try_from)
            .collect::<Result<Vec<_>, _>>()?)
    }

    pub async fn segment_geometries(&self) -> Result<Vec<SegmentGeometryDto>, ApiError> {
        Ok(self
            .network
            .segment_geometries()
            .await?
            .into_iter()
            .map(SegmentGeometryDto::try_from)
            .collect::<Result<Vec<_>, _>>()?)
    }
}
