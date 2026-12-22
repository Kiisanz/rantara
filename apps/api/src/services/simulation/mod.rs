//! Route & market arbitrage simulation: rank corridors for a lot by net value on arrival,
//! valued with the newest published prices (PIHPS, SP2KP) standing for each node; and, for a
//! point off the network, its sources (supply mode) and markets (sell mode).

mod departure_window;
mod departures;
mod inputs;
mod markets;
mod point;
mod rank;
mod resolve;
mod route_plan;
mod selling;
mod service;
mod sourcing;
mod trip;

pub use route_plan::{Leg, LegKind, RoutePlan, TempSource};
pub use service::SimulationService;
