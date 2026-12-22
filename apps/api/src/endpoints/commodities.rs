use http::StatusCode;
use rustnx::openapi::{OpenApiRouteExt, OpenApiRouteGroupExt};
use rustnx::web::{FromServices, Results, WebApplication, WebResponse, WebResult};

use super::protected_group;
use crate::dto::CommodityProfileDto;
use crate::services::CommodityService;

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    let mut group = protected_group(app, "/commodities", "Commodities");

    group
        .api_get("", list_commodities)?
        .with_name("ListCommodities")?
        .with_summary("List commodities and their Q10 spoilage profiles")
        .produces_json::<Vec<CommodityProfileDto>>(StatusCode::OK);
    Ok(())
}

async fn list_commodities(
    FromServices(service): FromServices<CommodityService>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.list().await?)
}
