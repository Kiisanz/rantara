use chrono::Utc;
use domain::{LocationLevel, PriceLocation};
use ingest::{content_hash, pihps_grid};
use pihps_grid::PriceType;
use serde_json::Value;

use super::{Context, Period, Report, fetch};

pub async fn run(ctx: &Context<'_>, period: &Period, report: &mut Report) {
    let options = &ctx.options.pihps;
    let period = period.with_lookback(options.lookback_days);
    let provinces = match reference_list(ctx, "GetRefProvince?price_type_id=1", report).await {
        Some(list) => list,
        None => return,
    };

    for &type_id in &options.price_types {
        let price_type = match PriceType::from_id(type_id) {
            Ok(price_type) => price_type,
            Err(error) => {
                report.fail("pihps price type", error);
                continue;
            }
        };
        for &province_id in &options.province_ids {
            let province_name = provinces
                .iter()
                .find(|(id, _)| *id == province_id)
                .map(|(_, name)| name.clone());

            let province = PriceLocation {
                level: LocationLevel::Province,
                source_ref: province_id.to_string(),
                name: province_name
                    .clone()
                    .unwrap_or_else(|| format!("PIHPS province {province_id}")),
                region_code: None,
                province: province_name.clone(),
                market_type: None,
            };
            record_grid(
                ctx,
                &period,
                price_type,
                province_id,
                None,
                &province,
                report,
            )
            .await;

            let path = format!(
                "GetRefRegency?price_type_id={}&ref_prov_id={province_id}",
                price_type.id()
            );
            let Some(regencies) = reference_list(ctx, &path, report).await else {
                continue;
            };
            for (regency_id, name) in regencies {
                let regency = PriceLocation {
                    level: LocationLevel::Regency,
                    source_ref: regency_id.to_string(),
                    name,
                    region_code: None,
                    province: province_name.clone(),
                    market_type: None,
                };
                record_grid(
                    ctx,
                    &period,
                    price_type,
                    province_id,
                    Some(regency_id),
                    &regency,
                    report,
                )
                .await;
            }
        }
    }
}

async fn record_grid(
    ctx: &Context<'_>,
    period: &Period,
    price_type: PriceType,
    province_id: u32,
    regency_id: Option<u32>,
    location: &PriceLocation,
    report: &mut Report,
) {
    let options = &ctx.options.pihps;
    let url = format!(
        "{}/GetGridDataDaerah?price_type_id={}&comcat_id={}&province_id={province_id}&regency_id={}&market_id=&tipe_laporan=1&start_date={}&end_date={}",
        options.base_url.trim_end_matches('/'),
        price_type.id(),
        options.commodity_ids.join(","),
        regency_id.map(|id| id.to_string()).unwrap_or_default(),
        period.first.format("%Y-%m-%d"),
        period.last.format("%Y-%m-%d"),
    );
    let what = format!("pihps type {} {}", price_type.id(), location.name);
    report.requests += 1;
    let body = match fetch::get_text(ctx, &url).await {
        Ok(body) => body,
        Err(error) => return report.fail(&what, error),
    };
    let prices = match pihps_grid::parse(&body, location, price_type, ctx.mappings) {
        Ok(prices) => prices,
        Err(error) => return report.fail(&what, error),
    };
    let payload: Value = match serde_json::from_str(&body) {
        Ok(payload) => payload,
        Err(error) => return report.fail(&what, error),
    };

    let fetched_at = Utc::now();
    let key = fetch::request_key(&options.base_url, &url);
    let raw_id = match ctx
        .raw_payloads
        .save(
            pihps_grid::SOURCE,
            key,
            &content_hash(body.as_bytes()),
            &payload,
            fetched_at,
        )
        .await
    {
        Ok(id) => id,
        Err(error) => return report.fail(&what, error),
    };
    for price in &prices {
        match ctx
            .market_prices
            .upsert(price, Some(raw_id), fetched_at)
            .await
        {
            Ok(outcome) => report.record(outcome),
            Err(error) => return report.fail(&what, error),
        }
    }
}

/// `[{id, name}]` reference lists (provinces, regencies).
async fn reference_list(
    ctx: &Context<'_>,
    path: &str,
    report: &mut Report,
) -> Option<Vec<(u32, String)>> {
    let url = format!(
        "{}/{path}",
        ctx.options.pihps.base_url.trim_end_matches('/')
    );
    report.requests += 1;
    let body = match fetch::get_text(ctx, &url).await {
        Ok(body) => body,
        Err(error) => {
            report.fail(&format!("pihps {path}"), error);
            return None;
        }
    };
    let parsed = serde_json::from_str::<Value>(&body).ok().and_then(|value| {
        value.get("data")?.as_array().map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let id = u32::try_from(row.get("id")?.as_u64()?).ok()?;
                    let name = row.get("name")?.as_str()?.trim().to_string();
                    Some((id, name))
                })
                .collect::<Vec<_>>()
        })
    });
    if parsed.is_none() {
        report.fail(&format!("pihps {path}"), "unexpected reference list format");
    }
    parsed
}
