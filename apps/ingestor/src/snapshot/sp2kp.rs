use chrono::{NaiveDate, Utc};
use ingest::{content_hash, sp2kp};

use super::{Context, Period, Report, fetch};

pub async fn run(ctx: &Context<'_>, period: &Period, report: &mut Report) {
    let options = &ctx.options.sp2kp;
    for day in period.days() {
        for province in &options.province_codes {
            for variant in &options.variant_ids {
                record(ctx, day, province, *variant, report).await;
            }
        }
    }
}

/// One `(day, province, variant)` query, following pages until the reported total is read.
async fn record(
    ctx: &Context<'_>,
    day: NaiveDate,
    province: &str,
    variant: u32,
    report: &mut Report,
) {
    let options = &ctx.options.sp2kp;
    let mut offset = 0usize;
    loop {
        let url = format!(
            "{}/average-price-public?tanggal={day}&kode_provinsi={province}&variant_id={variant}&take={}&skip={offset}",
            options.base_url.trim_end_matches('/'),
            options.page_size,
        );
        let what = format!("sp2kp {day} province {province} variant {variant}");
        report.requests += 1;
        let body = match fetch::get_text(ctx, &url).await {
            Ok(body) => body,
            Err(error) => return report.fail(&what, error),
        };
        // Sanitize first: nothing with the reporting officer's personal data is hashed or stored.
        let payload = match sp2kp::sanitize(&body) {
            Ok(payload) => payload,
            Err(error) => return report.fail(&what, error),
        };
        let page = match sp2kp::parse(&payload, ctx.mappings) {
            Ok(page) => page,
            Err(error) => return report.fail(&what, error),
        };
        let rows_on_page = page.prices.len() + page.skipped;

        let fetched_at = Utc::now();
        let hash = content_hash(payload.to_string().as_bytes());
        let key = fetch::request_key(&options.base_url, &url);
        let raw_id = match ctx
            .raw_payloads
            .save(sp2kp::SOURCE, key, &hash, &payload, fetched_at)
            .await
        {
            Ok(id) => id,
            Err(error) => return report.fail(&what, error),
        };
        report.skipped_rows += page.skipped;
        for price in &page.prices {
            match ctx
                .market_prices
                .upsert(price, Some(raw_id), fetched_at)
                .await
            {
                Ok(outcome) => report.record(outcome),
                Err(error) => return report.fail(&what, error),
            }
        }

        offset += rows_on_page;
        if rows_on_page == 0 || offset >= page.total {
            return;
        }
    }
}
