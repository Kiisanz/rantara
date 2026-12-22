use domain::ChainLevel;

/// SP2KP `tipe_pasar_id` of a traditional (people's) market.
const TRADITIONAL: i64 = 8;
/// SP2KP `tipe_pasar_id` of a wholesale market (pasar induk).
const WHOLESALE: i64 = 18;

/// Canonical market type and the chain level its prices belong to.
pub fn classify(market_type_id: Option<i64>) -> (Option<String>, ChainLevel) {
    match market_type_id {
        Some(TRADITIONAL) => (Some("traditional".to_string()), ChainLevel::Retail),
        Some(WHOLESALE) => (Some("wholesale".to_string()), ChainLevel::Wholesale),
        Some(other) => (Some(format!("sp2kp_type_{other}")), ChainLevel::Retail),
        None => (None, ChainLevel::Retail),
    }
}
