use std::collections::BTreeMap;

use serde::Deserialize;

/// Request allowance of one plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PlanLimits {
    /// Sustained rate.
    pub requests_per_minute: usize,
    /// Requests allowed in a burst before the sustained rate applies.
    pub burst: usize,
}

impl Default for PlanLimits {
    fn default() -> Self {
        Self {
            requests_per_minute: 30,
            burst: 30,
        }
    }
}

/// `ApiAccess` section.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ApiAccessOptions {
    /// Plan used for clients whose plan is not configured.
    pub default_plan: String,
    pub plans: BTreeMap<String, PlanLimits>,
    /// Requests without a valid key, per client IP (they are rejected with 401, but limiting
    /// them caps the cost of key guessing and misconfigured clients).
    pub anonymous: PlanLimits,
    /// How long a validated key is trusted before the database is asked again. Revocations take
    /// effect within this time.
    pub cache_seconds: u64,
    pub cache_max_entries: usize,
}

impl Default for ApiAccessOptions {
    fn default() -> Self {
        Self {
            default_plan: "trial".to_string(),
            plans: BTreeMap::from([("trial".to_string(), PlanLimits::default())]),
            anonymous: PlanLimits {
                requests_per_minute: 10,
                burst: 10,
            },
            cache_seconds: 60,
            cache_max_entries: 10_000,
        }
    }
}

impl ApiAccessOptions {
    pub fn validate(&self) -> Result<(), String> {
        if self.plans.is_empty() {
            return Err("ApiAccess:Plans must define at least one plan".to_string());
        }
        if !self.plans.contains_key(&self.default_plan) {
            return Err(format!(
                "ApiAccess:DefaultPlan '{}' is not one of ApiAccess:Plans",
                self.default_plan
            ));
        }
        for (name, limits) in self
            .plans
            .iter()
            .map(|(name, limits)| (name.as_str(), limits))
            .chain([("anonymous", &self.anonymous)])
        {
            if !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                || name.is_empty()
            {
                return Err(format!("plan name '{name}' must be a lowercase slug"));
            }
            if limits.requests_per_minute == 0 || limits.burst == 0 {
                return Err(format!(
                    "plan '{name}' needs positive RequestsPerMinute and Burst"
                ));
            }
        }
        if self.plans.contains_key("anonymous") {
            return Err(
                "'anonymous' is reserved; configure it under ApiAccess:Anonymous".to_string(),
            );
        }
        if self.cache_max_entries == 0 {
            return Err("ApiAccess:CacheMaxEntries must be positive".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert_eq!(ApiAccessOptions::default().validate(), Ok(()));
    }

    #[test]
    fn default_plan_must_exist() {
        let options = ApiAccessOptions {
            default_plan: "gold".to_string(),
            ..ApiAccessOptions::default()
        };
        assert!(options.validate().unwrap_err().contains("gold"));
    }

    #[test]
    fn rejects_zero_limits_and_reserved_names() {
        let mut options = ApiAccessOptions::default();
        options.plans.insert(
            "free".to_string(),
            PlanLimits {
                requests_per_minute: 0,
                burst: 1,
            },
        );
        assert!(options.validate().is_err());

        let mut options = ApiAccessOptions::default();
        options
            .plans
            .insert("anonymous".to_string(), PlanLimits::default());
        assert!(options.validate().is_err());
    }
}
