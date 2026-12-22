//! The change feed: notable price moves and how current each source is.

mod moves;
mod service;

pub use moves::PriceMove;
pub use service::FeedService;
