use http::StatusCode;
use rustnx::openapi::{OpenApiRouteExt, OpenApiRouteGroupExt};
use rustnx::web::{FromQuery, FromServices, Results, WebApplication, WebResponse, WebResult};

use super::protected_group;
use crate::dto::{LatestPriceQuery, LatestPriceResponse, PriceObservationDto, PricesQuery};
use crate::services::PriceService;

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    let mut group = protected_group(app, "/prices", "Prices");

    group
        .api_get("", list_prices)?
        .with_name("ListPrices")?
        .with_summary("List recent price observations, newest first")
        .produces_json::<Vec<PriceObservationDto>>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);

    group
        .api_get("/latest", latest_price)?
        .with_name("GetLatestPrice")?
        .with_summary("Latest observed price for a node, commodity, chain level and grade")
        .produces_json::<LatestPriceResponse>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);
    Ok(())
}

async fn list_prices(
    FromServices(service): FromServices<PriceService>,
    FromQuery(query): FromQuery<PricesQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.recent(query).await?)
}

async fn latest_price(
    FromServices(service): FromServices<PriceService>,
    FromQuery(query): FromQuery<LatestPriceQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.latest(query).await?)
}
