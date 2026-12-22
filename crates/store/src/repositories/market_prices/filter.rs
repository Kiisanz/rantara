use chrono::NaiveDate;
use domain::{ChainLevel, CommodityCode, LocationLevel};
use rustnx::data::{DbQuery, Expr};
use sqlx::Postgres;
use sqlx::postgres::PgArguments;
use sqlx::query::Query;

use crate::entities::MarketPriceRow;

/// Optional filters shared by the `market_prices` read queries.
#[derive(Debug, Clone, Default)]
pub struct MarketPriceFilter {
    pub commodity: Option<CommodityCode>,
    pub variant: Option<String>,
    pub chain_level: Option<ChainLevel>,
    pub source: Option<String>,
    pub location_level: Option<LocationLevel>,
    /// Province name, case-insensitive (e.g. `Jawa Barat`).
    pub province: Option<String>,
    /// BPS regency/city code (SP2KP rows only).
    pub region_code: Option<String>,
    /// Substring of the location name, case-insensitive.
    pub location: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

impl MarketPriceFilter {
    /// Apply the filter to a fluent query (used by every read except `latest`).
    pub(super) fn apply(&self, mut query: DbQuery<MarketPriceRow>) -> DbQuery<MarketPriceRow> {
        let text = |value: &str| value.to_string();
        if let Some(commodity) = &self.commodity {
            query = query.filter(MarketPriceRow::COMMODITY.eq(text(commodity.as_str())));
        }
        if let Some(variant) = &self.variant {
            query = query.filter(MarketPriceRow::VARIANT.eq(variant.clone()));
        }
        if let Some(level) = self.chain_level {
            query = query.filter(MarketPriceRow::CHAIN_LEVEL.eq(text(level.as_str())));
        }
        if let Some(source) = &self.source {
            query = query.filter(MarketPriceRow::SOURCE.eq(source.clone()));
        }
        if let Some(level) = self.location_level {
            query = query.filter(MarketPriceRow::LOCATION_LEVEL.eq(text(level.as_str())));
        }
        if let Some(region_code) = &self.region_code {
            query = query.filter(MarketPriceRow::REGION_CODE.eq(region_code.clone()));
        }
        if let Some(from) = self.from {
            query = query.filter(MarketPriceRow::OBSERVED_ON.ge(from));
        }
        if let Some(to) = self.to {
            query = query.filter(MarketPriceRow::OBSERVED_ON.le(to));
        }
        // Case-insensitive matches have no typed column operator; these are parameterized
        // custom expressions, not string-built SQL.
        if let Some(province) = &self.province {
            query = query.filter(Expr::cust_with_values(
                "lower(province) = lower($1)",
                [province.clone()],
            ));
        }
        if let Some(location) = &self.location {
            query = query.filter(Expr::cust_with_values(
                "location_name ILIKE $1 ESCAPE '\\'",
                [like_pattern(location)],
            ));
        }
        query
    }
}

/// Raw-SQL form of the same filter, for [`super::MarketPriceRepository::latest`] only.
/// Keep it in step with [`MarketPriceFilter::apply`].
///
/// SQL predicate over `market_prices` (alias-free) using parameters `$1..=$10`.
pub(super) const WHERE: &str = "\
    ($1::text IS NULL OR commodity = $1) \
    AND ($2::text IS NULL OR variant = $2) \
    AND ($3::text IS NULL OR chain_level = $3) \
    AND ($4::text IS NULL OR source = $4) \
    AND ($5::text IS NULL OR location_level = $5) \
    AND ($6::text IS NULL OR lower(province) = lower($6)) \
    AND ($7::text IS NULL OR region_code = $7) \
    AND ($8::text IS NULL OR location_name ILIKE $8 ESCAPE '\\') \
    AND ($9::date IS NULL OR observed_on >= $9) \
    AND ($10::date IS NULL OR observed_on <= $10)";

/// Number of parameters [`WHERE`] uses; further parameters start after it.
pub(super) const WHERE_PARAMS: usize = 10;

impl MarketPriceFilter {
    pub(super) fn bind<'q>(
        &self,
        query: Query<'q, Postgres, PgArguments>,
    ) -> Query<'q, Postgres, PgArguments> {
        query
            .bind(self.commodity.as_ref().map(|c| c.as_str().to_string()))
            .bind(self.variant.clone())
            .bind(self.chain_level.map(|level| level.as_str()))
            .bind(self.source.clone())
            .bind(self.location_level.map(|level| level.as_str()))
            .bind(self.province.clone())
            .bind(self.region_code.clone())
            .bind(self.location.as_deref().map(like_pattern))
            .bind(self.from)
            .bind(self.to)
    }
}

/// `%value%` with LIKE wildcards in the user's text escaped.
fn like_pattern(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("Pasar_50%"), "%Pasar\\_50\\%%");
    }

    #[test]
    fn where_clause_uses_declared_parameter_count() {
        assert!(WHERE.contains(&format!("${WHERE_PARAMS}")));
        assert!(!WHERE.contains(&format!("${}", WHERE_PARAMS + 1)));
    }
}
