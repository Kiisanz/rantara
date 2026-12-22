//! Daily snapshot of public price sources into `raw_payloads` and `market_prices`.

mod fetch;
mod period;
mod pihps;
mod report;
mod sp2kp;

pub use period::Period;
pub use report::Report;

use ingest::SourceMappings;
use rustnx::http::HttpClient;
use store::{MarketPriceRepository, RawPayloadRepository};

use crate::settings::SnapshotOptions;

/// What a snapshot run needs, resolved once from the DI scope.
pub struct Context<'a> {
    pub http: &'a HttpClient,
    pub raw_payloads: &'a RawPayloadRepository,
    pub market_prices: &'a MarketPriceRepository,
    pub mappings: &'a SourceMappings,
    pub options: &'a SnapshotOptions,
}

/// Record every enabled source for `period`. Failed requests are reported and skipped so one
/// outage does not lose the other sources' data.
pub async fn run(ctx: &Context<'_>, period: &Period) -> Report {
    let mut report = Report::default();
    if ctx.options.sp2kp.enabled {
        sp2kp::run(ctx, period, &mut report).await;
    }
    if ctx.options.pihps.enabled {
        pihps::run(ctx, period, &mut report).await;
    }
    report
}
