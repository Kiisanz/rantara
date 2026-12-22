//! SP2KP (Ministry of Trade) daily per-market prices from the public `average-price-public`
//! report. Rows embed the reporting officer's personal data, so payloads go through
//! [`sanitize`] before anything is parsed, hashed or stored.

mod market_type;
mod parse;
mod sanitize;

pub use parse::{Sp2kpPage, parse};
pub use sanitize::sanitize;

/// Source name stored with every record.
pub const SOURCE: &str = "sp2kp";
