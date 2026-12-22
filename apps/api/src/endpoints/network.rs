use http::StatusCode;
use rustnx::openapi::{OpenApiRouteExt, OpenApiRouteGroupExt};
use rustnx::web::{FromRoute, FromServices, Results, WebApplication, WebResponse, WebResult};

use super::protected_group;
use crate::dto::{CorridorDto, CorridorGeometryDto, NodeDto, SegmentGeometryDto};
use crate::services::NetworkService;

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    let mut group = protected_group(app, "", "Network");

    group
        .api_get("/corridors", list_corridors)?
        .with_name("ListCorridors")?
        .with_summary("List corridors with total distance and baseline duration")
        .produces_json::<Vec<CorridorDto>>(StatusCode::OK);

    group
        .api_get("/corridors/geometry", corridor_geometries)?
        .with_name("ListCorridorGeometries")?
        .with_summary("Corridor routes as GeoJSON features following the roads")
        .produces_json::<Vec<CorridorGeometryDto>>(StatusCode::OK);

    group
        .api_get("/corridors/{id}/segments", corridor_segments)?
        .with_name("ListCorridorSegments")?
        .with_summary("One corridor's own road, segment by segment, as GeoJSON features")
        .produces_json::<Vec<SegmentGeometryDto>>(StatusCode::OK);

    group
        .api_get("/segments/geometry", segment_geometries)?
        .with_name("ListSegmentGeometries")?
        .with_summary("Road segments (shared by corridors) as GeoJSON features, keyed from|to")
        .produces_json::<Vec<SegmentGeometryDto>>(StatusCode::OK);

    group
        .api_get("/nodes", list_nodes)?
        .with_name("ListNodes")?
        .with_summary("List network nodes with GeoJSON geometry")
        .produces_json::<Vec<NodeDto>>(StatusCode::OK);
    Ok(())
}

async fn list_corridors(
    FromServices(service): FromServices<NetworkService>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.corridors().await?)
}

async fn list_nodes(FromServices(service): FromServices<NetworkService>) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.nodes().await?)
}

async fn corridor_geometries(
    FromServices(service): FromServices<NetworkService>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.corridor_geometries().await?)
}

async fn segment_geometries(
    FromServices(service): FromServices<NetworkService>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.segment_geometries().await?)
}

async fn corridor_segments(
    FromServices(service): FromServices<NetworkService>,
    FromRoute(id): FromRoute<String>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.corridor_segments(&id).await?)
}
