use std::collections::HashMap;
use std::time::Duration;

use rustnx::auth::AuthContextExt;
use rustnx::web::{
    RateLimitLease, RateLimiter, RequestContext, TokenBucketLimiter, TokenBucketOptions,
};

use super::{ApiAccessOptions, PLAN_CLAIM, PlanLimits};

const ANONYMOUS: &str = "anonymous";

/// One rustnx token bucket per plan; each caller gets its own bucket within its plan's limiter.
/// Partition keys look like `<plan>|<caller>` (see [`partition_key`]).
pub struct PlanRateLimiter {
    plans: HashMap<String, TokenBucketLimiter>,
    default_plan: String,
}

impl PlanRateLimiter {
    pub fn new(options: &ApiAccessOptions) -> Self {
        let mut plans: HashMap<String, TokenBucketLimiter> = options
            .plans
            .iter()
            .map(|(name, limits)| (name.clone(), bucket(*limits)))
            .collect();
        plans.insert(ANONYMOUS.to_string(), bucket(options.anonymous));
        Self {
            plans,
            default_plan: options.default_plan.clone(),
        }
    }
}

impl RateLimiter for PlanRateLimiter {
    fn acquire(&self, key: &str) -> RateLimitLease {
        let plan = key.split_once('|').map_or(ANONYMOUS, |(plan, _)| plan);
        let limiter = self
            .plans
            .get(plan)
            .or_else(|| self.plans.get(&self.default_plan))
            .expect("default plan is validated to exist");
        limiter.acquire(key)
    }
}

/// Smooth refill: one token every `60 s / requests_per_minute`, up to `burst` tokens.
fn bucket(limits: PlanLimits) -> TokenBucketLimiter {
    let period_ms = (60_000 / limits.requests_per_minute.max(1)).max(1) as u64;
    TokenBucketLimiter::new(TokenBucketOptions::new(
        limits.burst,
        1,
        Duration::from_millis(period_ms),
    ))
}

/// `<plan>|client:<id>` for authenticated callers, `anonymous|ip:<address>` otherwise.
pub fn partition_key(context: &RequestContext) -> String {
    let user = context.user();
    match (user.is_authenticated, user.subject()) {
        (true, Some(client_id)) => {
            let plan = user.find_first(PLAN_CLAIM).unwrap_or_default();
            format!("{plan}|client:{client_id}")
        }
        _ => format!(
            "{ANONYMOUS}|ip:{}",
            context.client_ip().unwrap_or_else(|| "unknown".to_string())
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limiter() -> PlanRateLimiter {
        let mut options = ApiAccessOptions::default();
        options.plans.insert(
            "partner".to_string(),
            PlanLimits {
                requests_per_minute: 600,
                burst: 5,
            },
        );
        options.plans.insert(
            "trial".to_string(),
            PlanLimits {
                requests_per_minute: 60,
                burst: 2,
            },
        );
        options.anonymous = PlanLimits {
            requests_per_minute: 60,
            burst: 1,
        };
        PlanRateLimiter::new(&options)
    }

    fn accepted(limiter: &PlanRateLimiter, key: &str, attempts: usize) -> usize {
        (0..attempts)
            .filter(|_| limiter.acquire(key).is_acquired())
            .count()
    }

    #[test]
    fn each_plan_has_its_own_burst() {
        let limiter = limiter();
        assert_eq!(accepted(&limiter, "trial|client:a", 10), 2);
        assert_eq!(accepted(&limiter, "partner|client:b", 10), 5);
        assert_eq!(accepted(&limiter, "anonymous|ip:1.2.3.4", 10), 1);
    }

    #[test]
    fn callers_do_not_share_buckets() {
        let limiter = limiter();
        assert_eq!(accepted(&limiter, "trial|client:a", 10), 2);
        assert_eq!(accepted(&limiter, "trial|client:c", 10), 2);
    }

    #[test]
    fn unknown_plan_falls_back_to_default() {
        let limiter = limiter();
        assert_eq!(accepted(&limiter, "gold|client:z", 10), 2);
    }
}
