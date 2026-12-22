use http::StatusCode;
use rustnx::openapi::{OpenApiRouteExt, OpenApiRouteGroupExt};
use rustnx::web::{FromQuery, FromServices, Results, WebApplication, WebResponse, WebResult};

use super::protected_group;
use crate::dto::{FeedDto, FeedQuery};
use crate::services::FeedService;

pub fn map(app: &mut WebApplication) -> WebResult<()> {
    let mut group = protected_group(app, "/feed", "Feed");
    group
        .api_get("", feed)?
        .with_name("GetFeed")?
        .with_summary("Notable price moves over the last days, and how current each source is")
        .produces_json::<FeedDto>(StatusCode::OK)
        .produces_problem(StatusCode::BAD_REQUEST);
    Ok(())
}

async fn feed(
    FromServices(service): FromServices<FeedService>,
    FromQuery(query): FromQuery<FeedQuery>,
) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &service.feed(query).await?)
}
