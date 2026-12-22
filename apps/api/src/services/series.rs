use store::StoredMarketPrice;

/// Identity of one price series (mirrors the natural key of `market_prices` without the day).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct SeriesKey {
    source: String,
    location_level: String,
    location_ref: String,
    market_type: Option<String>,
    commodity: String,
    variant: String,
    chain_level: String,
}

impl SeriesKey {
    pub(crate) fn of(stored: &StoredMarketPrice) -> Self {
        let price = &stored.price;
        Self {
            source: price.source.clone(),
            location_level: price.location.level.to_string(),
            location_ref: price.location.source_ref.clone(),
            market_type: price.location.market_type.clone(),
            commodity: price.commodity.as_str().to_string(),
            variant: price.variant.clone(),
            chain_level: price.chain_level.to_string(),
        }
    }
}
