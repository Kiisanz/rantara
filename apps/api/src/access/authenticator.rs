use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rustnx::auth::{API_KEY_SCHEME, Claim, ClaimsPrincipal};
use rustnx::data::{DbContext, DbPool};
use store::{ApiClientRepository, api_keys};

use super::{ApiAccessOptions, PLAN_CLAIM};

/// Validates presented API keys against `api_clients`, caching successful lookups briefly so
/// most requests do not touch the database. Only key digests are held in memory.
pub struct ApiKeyAuthenticator {
    pool: DbPool,
    ttl: Duration,
    max_entries: usize,
    cache: Mutex<HashMap<String, (ClaimsPrincipal, Instant)>>,
}

impl ApiKeyAuthenticator {
    pub fn new(pool: DbPool, options: &ApiAccessOptions) -> Self {
        Self {
            pool,
            ttl: Duration::from_secs(options.cache_seconds),
            max_entries: options.cache_max_entries,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// The principal for a valid, non-revoked key; `None` otherwise.
    pub async fn validate(&self, key: &str) -> Option<ClaimsPrincipal> {
        let prefix = api_keys::key_prefix(key)?;
        let digest = api_keys::digest(key);
        if let Some(principal) = self.cached(&digest) {
            return Some(principal);
        }

        let repository = ApiClientRepository::new(DbContext::new(self.pool.clone()));
        let credential = match repository.find_active_by_prefix(prefix).await {
            Ok(credential) => credential?,
            Err(error) => {
                eprintln!("api access: key lookup failed: {error}");
                return None;
            }
        };
        if !api_keys::matches(key, &credential.key_sha256) {
            return None;
        }

        let client = credential.client;
        let principal = ClaimsPrincipal::authenticated(
            API_KEY_SCHEME,
            vec![
                Claim::new("sub", client.id.to_string()),
                Claim::new("name", client.name),
                Claim::new(PLAN_CLAIM, client.plan),
                Claim::new("key_prefix", client.key_prefix),
            ],
        );
        self.remember(digest, principal.clone());
        Some(principal)
    }

    fn cached(&self, digest: &str) -> Option<ClaimsPrincipal> {
        let cache = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache
            .get(digest)
            .filter(|(_, at)| at.elapsed() < self.ttl)
            .map(|(principal, _)| principal.clone())
    }

    fn remember(&self, digest: String, principal: ClaimsPrincipal) {
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if cache.len() >= self.max_entries {
            let ttl = self.ttl;
            cache.retain(|_, (_, at)| at.elapsed() < ttl);
            if cache.len() >= self.max_entries {
                cache.clear();
            }
        }
        cache.insert(digest, (principal, Instant::now()));
    }
}
