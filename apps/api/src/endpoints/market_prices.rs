use http::StatusCode;
use rustnx::openapi::{OpenApiRouteExt, OpenApiRouteGroupExt};
use rustnx::web::{FromQuery, FromServices, Results, WebApplication, WebResponse, WebResult};

use super::protected_group;
use crate::dto::{
    DailyPriceDto, LatestMarketPriceDto, MarketPriceDto, MarketPriceQuery, SpreadQuery,
};
use crate::services::MarketPriceService;

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    let mut group = protected_group(app, "/market-prices", "Market prices");

    group
        .api_get("", list)?
        .with_name("ListMarketPrices")?
        .with_summary("Published prices per market, regency or province, newest day first")
        .produces_json::<Vec<MarketPriceDto>>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);

    group
        .api_get("/latest", latest)?
        .with_name("GetLatestMarketPrices")?
        .with_summary("Newest price of every matching series, with freshness")
        .produces_json::<Vec<LatestMarketPriceDto>>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);

    group
        .api_get("/daily", daily)?
        .with_name("GetDailyMarketPrices")?
        .with_summary(
            "Daily average, minimum and maximum over matching series (last 30 days by default)",
        )
        .produces_json::<Vec<DailyPriceDto>>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);

    group
        .api_get("/spread", spread_view)?
        .with_name("GetMarketPriceSpread")?
        .with_summary(
            "Farmgate, wholesale and retail prices in a province and the margins between them",
        )
        .produces_json::<crate::dto::SpreadDto>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);
    Ok(())
}

async fn list(
    FromServices(service): FromServices<MarketPriceService>,
    FromQuery(query): FromQuery<MarketPriceQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.list(query).await?)
}

async fn latest(
    FromServices(service): FromServices<MarketPriceService>,
    FromQuery(query): FromQuery<MarketPriceQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.latest(query).await?)
}

async fn daily(
    FromServices(service): FromServices<MarketPriceService>,
    FromQuery(query): FromQuery<MarketPriceQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.daily(query).await?)
}

async fn spread_view(
    FromServices(service): FromServices<MarketPriceService>,
    FromQuery(query): FromQuery<SpreadQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.spread(query).await?)
}
