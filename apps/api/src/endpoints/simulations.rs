use http::StatusCode;
use rustnx::openapi::{OpenApiRouteExt, OpenApiRouteGroupExt};
use rustnx::web::{FromBody, FromServices, Results, WebApplication, WebResponse, WebResult};

use super::protected_group;
use crate::dto::{
    DepartureSweepRequest, DepartureSweepResponse, PointTripRequest, SellingResponse,
    SimulateRequest, SimulateResponse, SourcingResponse,
};
use crate::services::SimulationService;

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    let mut group = protected_group(app, "/simulations", "Simulations");

    group
        .api_post("", simulate)?
        .with_name("CreateSimulation")?
        .with_summary("Rank corridors for a lot by net value on arrival (Q10 spoilage model)")
        .produces_json::<SimulateResponse>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST)
        .produces_problem(StatusCode::NOT_FOUND);

    group
        .api_post("/departures", departures)?
        .with_name("SweepDepartures")?
        .with_summary("Value a lot at every hourly departure and find the best departure window")
        .produces_json::<DepartureSweepResponse>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST)
        .produces_problem(StatusCode::NOT_FOUND);

    group
        .api_post("/sourcing", sourcing)?
        .with_name("RankSources")?
        .with_summary("Supply mode: rank producing areas by landed cost per usable kg at a point")
        .produces_json::<SourcingResponse>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST)
        .produces_problem(StatusCode::NOT_FOUND);

    group
        .api_post("/selling", selling)?
        .with_name("RankOutlets")?
        .with_summary("Sell mode: rank markets by net value per kg for a lot leaving a point")
        .produces_json::<SellingResponse>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST)
        .produces_problem(StatusCode::NOT_FOUND);
    Ok(())
}

async fn simulate(
    FromServices(service): FromServices<SimulationService>,
    FromBody(request): FromBody<SimulateRequest>,
) -> WebResult<WebResponse> {
    let response = service.simulate(request).await?;
    Results::json(StatusCode::OK, &response)
}

async fn departures(
    FromServices(service): FromServices<SimulationService>,
    FromBody(request): FromBody<DepartureSweepRequest>,
) -> WebResult<WebResponse> {
    let response = service.departures(request).await?;
    Results::json(StatusCode::OK, &response)
}

async fn sourcing(
    FromServices(service): FromServices<SimulationService>,
    FromBody(request): FromBody<PointTripRequest>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.sourcing(request).await?)
}

async fn selling(
    FromServices(service): FromServices<SimulationService>,
    FromBody(request): FromBody<PointTripRequest>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.selling(request).await?)
}
