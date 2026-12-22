use http::StatusCode;
use rustnx::openapi::{OpenApiRouteExt, OpenApiRouteGroupExt};
use rustnx::web::{FromQuery, FromServices, Results, WebApplication, WebResponse, WebResult};

use super::protected_group;
use crate::dto::{AnomaliesDto, AnomalyQuery};
use crate::services::AnomalyService;

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    let mut group = protected_group(app, "/anomalies", "Anomalies");
    group
        .api_get("", anomalies)?
        .with_name("ListAnomalies")?
        .with_summary(
            "Price spikes, stale values, inverted chain levels and late sources, most severe first",
        )
        .produces_json::<AnomaliesDto>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);
    Ok(())
}

async fn anomalies(
    FromServices(service): FromServices<AnomalyService>,
    FromQuery(query): FromQuery<AnomalyQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.list(query).await?)
}
