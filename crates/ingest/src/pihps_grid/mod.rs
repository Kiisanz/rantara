//! Bank Indonesia PIHPS price grid (`GetGridDataDaerah`): one location per request, one column
//! per reporting day. Wholesale values are often carried forward between weekly updates.

mod parse;
mod price_type;

pub use parse::parse;
pub use price_type::PriceType;

/// Source name stored with every record.
pub const SOURCE: &str = "pihps";
