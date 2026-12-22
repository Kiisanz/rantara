//! Embedded sample payloads so the pipeline runs without network access.
//! Values are illustrative, not observed prices.

pub const BAPANAS_FARMGATE: &str = include_str!("../fixtures/bapanas_farmgate.csv");
pub const PIHPS_WHOLESALE: &str = include_str!("../fixtures/pihps_wholesale.csv");
/// Real SP2KP response (West Java, curly red chili, 22 Dec 2026) after `sp2kp::sanitize`.
pub const SP2KP_WEST_JAVA_CURLY_CHILI: &str =
    include_str!("../fixtures/sp2kp_west_java_curly_chili.json");
/// Real PIHPS wholesale grid for Bandung City, 15-22 Dec 2026.
pub const PIHPS_BANDUNG_WHOLESALE: &str = include_str!("../fixtures/pihps_bandung_wholesale.json");
