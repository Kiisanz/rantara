//! Strongly typed configuration sections (bound from appsettings / environment).

use std::collections::BTreeMap;

use engine::GradeModel;
use rustnx::openapi::JsonSchema;
use serde::Deserialize;

/// `Server` section.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ServerOptions {
    pub host: String,
    pub port: u16,
    /// Networks (CIDR) of reverse proxies trusted to set `X-Forwarded-For`/`-Proto`, in addition
    /// to loopback. In Docker, the Compose network the proxy connects through.
    pub known_networks: Vec<String>,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 3000,
            known_networks: Vec::new(),
        }
    }
}

/// `Simulation` section: defaults applied when a request leaves a parameter out.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SimulationOptions {
    /// Tenant whose commodity profiles are used (`""` = shared defaults). Will come from the
    /// authenticated principal once multi-tenancy lands; never from the request body.
    pub tenant_id: String,
    pub freight_rate_per_km_ton: f64,
    pub reject_rate: f64,
    pub queue_cost: f64,
    pub handling_cost: f64,
    pub day_temp_c: f64,
    pub night_temp_c: f64,
    /// Local hour (0..=23) at which night-time ambient temperature starts.
    pub night_start_hour: u8,
    /// Local hour (0..=23) at which night-time ambient temperature ends.
    pub night_end_hour: u8,
    pub grade_model: GradeModelSettings,
    /// Variant priced when a request names none, per commodity code.
    pub default_variants: BTreeMap<String, String>,
    /// Published prices older than this, counted back from the pricing day, are not used.
    pub max_price_age_days: u32,
    /// Extra fuel for climbing, Rupiah per 100 m of ascent per tonne carried. Lifting 1 t by
    /// 100 m is ~1 MJ, ~0.1 l of diesel at engine efficiency, about Rp 1,000.
    pub ascent_cost_per_100m_per_ton: f64,
    pub rain: RainSettings,
    pub peak_penalty: PeakPenaltySettings,
    pub price_check: PriceCheckSettings,
    pub point_access: PointAccessSettings,
    /// Departures whose best net value per kg is within this percentage of the best hour form
    /// the "best departure window".
    pub best_window_tolerance_pct: f64,
}

impl Default for SimulationOptions {
    fn default() -> Self {
        Self {
            tenant_id: String::new(),
            freight_rate_per_km_ton: 5_000.0,
            reject_rate: 0.05,
            queue_cost: 150_000.0,
            handling_cost: 100_000.0,
            day_temp_c: 32.0,
            night_temp_c: 22.0,
            night_start_hour: 18,
            night_end_hour: 6,
            grade_model: GradeModelSettings::default(),
            default_variants: BTreeMap::new(),
            max_price_age_days: 14,
            ascent_cost_per_100m_per_ton: 1_000.0,
            rain: RainSettings::default(),
            peak_penalty: PeakPenaltySettings::default(),
            price_check: PriceCheckSettings::default(),
            point_access: PointAccessSettings::default(),
            best_window_tolerance_pct: 0.5,
        }
    }
}

impl SimulationOptions {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=1.0).contains(&self.reject_rate) {
            return Err("Simulation:RejectRate must be within 0..=1".to_string());
        }
        if self.night_start_hour > 23 || self.night_end_hour > 23 {
            return Err("Simulation:NightStartHour/NightEndHour must be within 0..=23".to_string());
        }
        if self.freight_rate_per_km_ton < 0.0
            || self.queue_cost < 0.0
            || self.handling_cost < 0.0
            || self.ascent_cost_per_100m_per_ton < 0.0
        {
            return Err("Simulation cost settings must not be negative".to_string());
        }
        if !(1..=90).contains(&self.max_price_age_days) {
            return Err("Simulation:MaxPriceAgeDays must be within 1..=90".to_string());
        }
        if !(0.0..=10.0).contains(&self.best_window_tolerance_pct) {
            return Err("Simulation:BestWindowTolerancePct must be within 0..=10".to_string());
        }
        self.peak_penalty.validate()?;
        self.price_check.validate()?;
        self.point_access.validate()?;
        self.rain.validate()
    }

    pub fn is_night(&self, hour: u8) -> bool {
        if self.night_start_hour > self.night_end_hour {
            hour >= self.night_start_hour || hour < self.night_end_hour
        } else {
            hour >= self.night_start_hour && hour < self.night_end_hour
        }
    }
}

/// How hard it rains over an hour, in BMKG's hourly bands (mm/hour).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, JsonSchema)]
#[schemars(crate = "rustnx::openapi::schemars")]
#[serde(rename_all = "snake_case")]
pub enum RainBand {
    None,
    Light,
    Moderate,
    Heavy,
}

/// Discount on the destination price for a lot sold after the market's main trading hours
/// (`Simulation:PeakPenalty`), by hours late: up to `short_h`, up to `medium_h`, then beyond.
/// General estimates until traders' reports calibrate them.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct PeakPenaltySettings {
    pub short_h: f64,
    pub short_pct: f64,
    pub medium_h: f64,
    pub medium_pct: f64,
    pub long_pct: f64,
}

impl Default for PeakPenaltySettings {
    fn default() -> Self {
        Self {
            short_h: 2.0,
            short_pct: 2.0,
            medium_h: 6.0,
            medium_pct: 5.0,
            long_pct: 8.0,
        }
    }
}

impl PeakPenaltySettings {
    pub fn validate(&self) -> Result<(), String> {
        let ordered = 0.0 < self.short_h && self.short_h < self.medium_h;
        let rising = 0.0 <= self.short_pct
            && self.short_pct <= self.medium_pct
            && self.medium_pct <= self.long_pct
            && self.long_pct < 100.0;
        if ordered && rising {
            Ok(())
        } else {
            Err("Simulation:PeakPenalty needs 0 < ShortH < MediumH and \
                 0 <= ShortPct <= MediumPct <= LongPct < 100"
                .to_string())
        }
    }

    /// Percent off the price for a lot `hours_late` past the trading hours.
    pub fn discount_pct(&self, hours_late: f64) -> f64 {
        if hours_late <= 0.0 {
            0.0
        } else if hours_late <= self.short_h {
            self.short_pct
        } else if hours_late <= self.medium_h {
            self.medium_pct
        } else {
            self.long_pct
        }
    }
}

/// `Simulation:PointAccess`: the stretch between a point someone picks (a factory, a farm) and
/// the network. Its road is not routed: distance is the straight line times `detour_factor`,
/// driven at `speed_kmh`. Estimates.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct PointAccessSettings {
    pub detour_factor: f64,
    pub speed_kmh: f64,
    /// Network nodes within this straight-line distance are tried as the way in or out.
    pub snap_radius_km: f64,
    /// At most this many of them, nearest first (the nearest is always tried).
    pub max_candidates: usize,
}

impl Default for PointAccessSettings {
    fn default() -> Self {
        Self {
            detour_factor: 1.3,
            speed_kmh: 35.0,
            snap_radius_km: 30.0,
            max_candidates: 6,
        }
    }
}

impl PointAccessSettings {
    pub fn validate(&self) -> Result<(), String> {
        let ok = (1.0..=3.0).contains(&self.detour_factor)
            && (5.0..=100.0).contains(&self.speed_kmh)
            && (1.0..=200.0).contains(&self.snap_radius_km)
            && (1..=50).contains(&self.max_candidates);
        if ok {
            Ok(())
        } else {
            Err(
                "Simulation:PointAccess needs DetourFactor 1..=3, SpeedKmh 5..=100, \
                 SnapRadiusKm 1..=200 and MaxCandidates 1..=50"
                    .to_string(),
            )
        }
    }
}

/// `Simulation:PriceCheck`: destination prices held back from rankings as "to be checked".
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct PriceCheckSettings {
    /// Days a price may stay unchanged before it is treated as stale.
    pub stale_days: u32,
    /// Percent away from the median of all destination markets that marks an outlier.
    pub outlier_pct: f64,
}

impl Default for PriceCheckSettings {
    fn default() -> Self {
        Self {
            stale_days: 10,
            outlier_pct: 35.0,
        }
    }
}

impl PriceCheckSettings {
    pub fn validate(&self) -> Result<(), String> {
        if (2..=90).contains(&self.stale_days) && (5.0..=200.0).contains(&self.outlier_pct) {
            Ok(())
        } else {
            Err(
                "Simulation:PriceCheck needs StaleDays within 2..=90 and OutlierPct within 5..=200"
                    .to_string(),
            )
        }
    }
}

impl From<PriceCheckSettings> for engine::PriceCheck {
    fn from(settings: PriceCheckSettings) -> Self {
        Self {
            stale_days: i64::from(settings.stale_days),
            outlier_pct: settings.outlier_pct,
        }
    }
}

/// `Simulation:Rain` section: how much rain slows driving, by intensity. Thresholds follow
/// BMKG's hourly bands (light 1-5, moderate 5-10, heavy 10+ mm/hour); the slowdowns are
/// conservative estimates of lower speeds and longer gaps on wet roads.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct RainSettings {
    pub light_mm_per_h: f64,
    pub moderate_mm_per_h: f64,
    pub heavy_mm_per_h: f64,
    /// Driving time multipliers per band.
    pub light_slowdown: f64,
    pub moderate_slowdown: f64,
    pub heavy_slowdown: f64,
}

impl Default for RainSettings {
    fn default() -> Self {
        Self {
            light_mm_per_h: 1.0,
            moderate_mm_per_h: 5.0,
            heavy_mm_per_h: 10.0,
            light_slowdown: 1.10,
            moderate_slowdown: 1.20,
            heavy_slowdown: 1.35,
        }
    }
}

impl RainSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0 < self.light_mm_per_h
            && self.light_mm_per_h < self.moderate_mm_per_h
            && self.moderate_mm_per_h < self.heavy_mm_per_h)
        {
            return Err(
                "Simulation:Rain thresholds must increase: 0 < light < moderate < heavy".into(),
            );
        }
        if !(1.0 <= self.light_slowdown
            && self.light_slowdown <= self.moderate_slowdown
            && self.moderate_slowdown <= self.heavy_slowdown
            && self.heavy_slowdown <= 3.0)
        {
            return Err(
                "Simulation:Rain slowdowns must be 1..=3 and not decrease with intensity".into(),
            );
        }
        Ok(())
    }

    /// The band for `mm_per_h` of rain, and the driving time multiplier it brings.
    pub fn classify(&self, mm_per_h: f64) -> (RainBand, f64) {
        if mm_per_h >= self.heavy_mm_per_h {
            (RainBand::Heavy, self.heavy_slowdown)
        } else if mm_per_h >= self.moderate_mm_per_h {
            (RainBand::Moderate, self.moderate_slowdown)
        } else if mm_per_h >= self.light_mm_per_h {
            (RainBand::Light, self.light_slowdown)
        } else {
            (RainBand::None, 1.0)
        }
    }
}

/// `Simulation:GradeModel` section; mirrors [`engine::GradeModel`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct GradeModelSettings {
    pub a_factor: f64,
    pub b_factor: f64,
    pub c_factor: f64,
    pub a_to_b_spoilage_pct: f64,
    pub b_to_c_spoilage_pct: f64,
}

impl Default for GradeModelSettings {
    fn default() -> Self {
        let model = GradeModel::default();
        Self {
            a_factor: model.a_factor,
            b_factor: model.b_factor,
            c_factor: model.c_factor,
            a_to_b_spoilage_pct: model.a_to_b_spoilage_pct,
            b_to_c_spoilage_pct: model.b_to_c_spoilage_pct,
        }
    }
}

impl From<GradeModelSettings> for GradeModel {
    fn from(settings: GradeModelSettings) -> Self {
        Self {
            a_factor: settings.a_factor,
            b_factor: settings.b_factor,
            c_factor: settings.c_factor,
            a_to_b_spoilage_pct: settings.a_to_b_spoilage_pct,
            b_to_c_spoilage_pct: settings.b_to_c_spoilage_pct,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_window_wraps_midnight() {
        let options = SimulationOptions::default();
        assert!(options.is_night(18));
        assert!(options.is_night(2));
        assert!(!options.is_night(6));
        assert!(!options.is_night(12));
    }

    #[test]
    fn peak_penalty_grows_with_lateness() {
        let penalty = PeakPenaltySettings::default();
        assert!(penalty.validate().is_ok());
        assert_eq!(penalty.discount_pct(0.0), 0.0);
        assert_eq!(penalty.discount_pct(0.5), 2.0);
        assert_eq!(penalty.discount_pct(2.0), 2.0);
        assert_eq!(penalty.discount_pct(4.0), 5.0);
        assert_eq!(penalty.discount_pct(9.0), 8.0);
        let unordered = PeakPenaltySettings {
            medium_pct: 1.0,
            ..penalty
        };
        assert!(unordered.validate().is_err());
    }
}
