//! Things in the recorded prices that look wrong or unusual.

mod detect;
mod model;
mod service;

pub use model::{Anomaly, AnomalyKind};
pub use service::AnomalyService;
