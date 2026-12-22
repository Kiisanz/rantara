use std::time::Duration;

use rustnx::http::HttpClient;

use super::Context;

/// GET `url` and return the body as text, retrying transient failures with exponential
/// backoff, then pause so public services are not hammered.
pub async fn get_text(ctx: &Context<'_>, url: &str) -> Result<String, String> {
    let options = ctx.options;
    let mut attempt = 0;
    let result = loop {
        match request(ctx.http, url).await {
            Err(Failure::Transient(error)) if attempt < options.retries => {
                let wait = options.retry_backoff_ms.saturating_mul(1 << attempt);
                attempt += 1;
                eprintln!(
                    "snapshot: {error}; retry {attempt}/{} in {wait} ms",
                    options.retries
                );
                tokio::time::sleep(Duration::from_millis(wait)).await;
            }
            Err(Failure::Transient(error) | Failure::Permanent(error)) => break Err(error),
            Ok(body) => break Ok(body),
        }
    };
    tokio::time::sleep(Duration::from_millis(options.request_delay_ms)).await;
    result
}

enum Failure {
    /// Worth retrying: timeouts, connection problems, 5xx and 429.
    Transient(String),
    Permanent(String),
}

async fn request(http: &HttpClient, url: &str) -> Result<String, Failure> {
    let response = http
        .get(url)
        .await
        .map_err(|error| Failure::Transient(error.to_string()))?;
    let status = response.status();
    if status.is_server_error() || status.as_u16() == 429 {
        return Err(Failure::Transient(format!("HTTP {status}")));
    }
    if !status.is_success() {
        return Err(Failure::Permanent(format!("HTTP {status}")));
    }
    String::from_utf8(response.into_body().to_vec())
        .map_err(|_| Failure::Permanent("response body is not UTF-8".to_string()))
}

/// The part of `url` after `base`, used as the stable request key of a stored payload.
pub fn request_key<'a>(base: &str, url: &'a str) -> &'a str {
    url.strip_prefix(base.trim_end_matches('/'))
        .map(|rest| rest.trim_start_matches('/'))
        .unwrap_or(url)
}
