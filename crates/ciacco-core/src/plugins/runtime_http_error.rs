//! Private HTTP error adapter. Only the generic wire contract is recognized;
//! arbitrary response messages are never surfaced across the CoreError boundary.

use std::collections::{hash_map::RandomState, HashMap};
use std::hash::BuildHasher;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::{header::RETRY_AFTER, StatusCode};
use serde_json::Value;

use crate::contracts::CoreError;

const MAX_ERROR_BYTES: usize = 16 * 1024;
const ERROR_BODY_TIMEOUT: Duration = Duration::from_millis(350);
const MAX_RETRY_MS: u64 = 24 * 60 * 60 * 1000;
const DEFAULT_RETRY_MS: u64 = 30_000;
const MAX_RATE_SCOPES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ErrorCode {
    AuthRequired,
    Forbidden,
    AuthUnavailable,
    RateLimited,
    StaleStream,
    UpstreamUnavailable,
    InvalidRequest,
    NotFound,
}

impl ErrorCode {
    fn parse(status: StatusCode, raw: &str) -> Option<Self> {
        match (status.as_u16(), raw) {
            (401, "authRequired") => Some(Self::AuthRequired),
            (403, "forbidden") => Some(Self::Forbidden),
            (503, "authUnavailable") => Some(Self::AuthUnavailable),
            (429, "rateLimited") => Some(Self::RateLimited),
            (410, "staleStream") => Some(Self::StaleStream),
            (502 | 503, "upstreamUnavailable") => Some(Self::UpstreamUnavailable),
            (400 | 409 | 422, "invalidRequest") => Some(Self::InvalidRequest),
            (404, "notFound") => Some(Self::NotFound),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::AuthRequired => "authRequired",
            Self::Forbidden => "forbidden",
            Self::AuthUnavailable => "authUnavailable",
            Self::RateLimited => "rateLimited",
            Self::StaleStream => "staleStream",
            Self::UpstreamUnavailable => "upstreamUnavailable",
            Self::InvalidRequest => "invalidRequest",
            Self::NotFound => "notFound",
        }
    }
}

#[derive(Debug)]
pub(super) struct HttpFailure {
    pub(super) status: StatusCode,
    pub(super) code: Option<ErrorCode>,
    pub(super) retry_after_ms: Option<u64>,
}

impl HttpFailure {
    pub(super) fn blocks_fallback(&self) -> bool {
        matches!(self.status.as_u16(), 401 | 403 | 429)
            || self.code == Some(ErrorCode::AuthUnavailable)
            || (self.status == StatusCode::SERVICE_UNAVAILABLE
                && self.code == Some(ErrorCode::UpstreamUnavailable)
                && self.retry_after_ms.is_some())
    }

    fn into_core(self, plugin_id: &str) -> CoreError {
        let mut message = format!(
            "HTTP plugin '{plugin_id}' returned HTTP {}",
            self.status.as_u16()
        );
        if let Some(code) = self.code {
            message.push_str(&format!(" ({})", code.as_str()));
        }
        if let Some(ms) = self.retry_after_ms {
            message.push_str(&format!(" retryAfterMs={ms}"));
        }
        CoreError::Internal(message)
    }
}

#[derive(Debug)]
pub(super) enum HttpRequestError {
    Core(CoreError),
    Status(HttpFailure),
}

impl From<CoreError> for HttpRequestError {
    fn from(error: CoreError) -> Self {
        Self::Core(error)
    }
}

impl HttpRequestError {
    pub(super) fn into_core(self, plugin_id: &str) -> CoreError {
        match self {
            Self::Core(error) => error,
            Self::Status(error) => error.into_core(plugin_id),
        }
    }
}

fn retry_header_ms(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // HTTP delta-seconds only. An overflowing numeric hint is still bounded.
    let seconds = raw.bytes().fold(0u64, |n, b| {
        n.saturating_mul(10).saturating_add(u64::from(b - b'0'))
    });
    Some(seconds.saturating_mul(1000).min(MAX_RETRY_MS))
}

fn parse_error(status: StatusCode, header: Option<&str>, bytes: Option<&[u8]>) -> HttpFailure {
    let body = bytes.and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
    let code = body
        .as_ref()
        .and_then(|value| ErrorCode::parse(status, value.get("code")?.as_str()?));
    let local_saturation =
        status == StatusCode::SERVICE_UNAVAILABLE && code == Some(ErrorCode::UpstreamUnavailable);
    let retry_after_ms = if status == StatusCode::TOO_MANY_REQUESTS || local_saturation {
        let from_header = header.and_then(retry_header_ms);
        let from_body = (code == Some(ErrorCode::RateLimited) || local_saturation)
            .then(|| body.as_ref()?.get("retryAfterMs")?.as_u64())
            .flatten()
            .map(|ms| ms.min(MAX_RETRY_MS));
        from_header.max(from_body)
    } else {
        None
    };
    HttpFailure {
        status,
        code,
        retry_after_ms,
    }
}

pub(super) async fn classify_response(response: reqwest::Response) -> HttpFailure {
    let status = response.status();
    let header = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    // A slow or oversized failure body must not lengthen the normal request
    // timeout; discard it and rely on the status / validated numeric header.
    let body = tokio::time::timeout(
        ERROR_BODY_TIMEOUT,
        crate::http_util::body_limited(response, MAX_ERROR_BYTES),
    )
    .await
    .ok()
    .flatten();
    parse_error(status, header.as_deref(), body.as_deref())
}

/// Profile, provider, configured origin/path and credential scope are hashed
/// in memory with a process-random seed. No raw credential or URL is retained.
pub(super) fn rate_scope(
    plugin_id: &str,
    url: &reqwest::Url,
    profile: Option<&Path>,
    bearer: Option<&str>,
) -> u64 {
    static SEED: OnceLock<RandomState> = OnceLock::new();
    SEED.get_or_init(RandomState::new)
        .hash_one((plugin_id, url.as_str(), profile, bearer))
}

fn rate_limits() -> &'static Mutex<HashMap<u64, Instant>> {
    static RATE_LIMITS: OnceLock<Mutex<HashMap<u64, Instant>>> = OnceLock::new();
    RATE_LIMITS.get_or_init(|| Mutex::new(HashMap::new()))
}

// Speculation cannot impose a provider-wide cooldown on actual playback.
fn warmup_rate_limits() -> &'static Mutex<HashMap<u64, Instant>> {
    static RATE_LIMITS: OnceLock<Mutex<HashMap<u64, Instant>>> = OnceLock::new();
    RATE_LIMITS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn active_rate_limit(scope: u64) -> Option<HttpFailure> {
    active_rate_limit_in(rate_limits(), scope)
}

pub(super) fn active_warmup_rate_limit(scope: u64) -> Option<HttpFailure> {
    active_rate_limit_in(warmup_rate_limits(), scope)
}

fn active_rate_limit_in(limits: &Mutex<HashMap<u64, Instant>>, scope: u64) -> Option<HttpFailure> {
    let mut limits = limits.lock().unwrap_or_else(|p| p.into_inner());
    let now = Instant::now();
    limits.retain(|_, deadline| *deadline > now);
    let deadline = limits.get(&scope)?;
    let remaining = deadline.saturating_duration_since(now).as_millis() as u64;
    Some(HttpFailure {
        status: StatusCode::TOO_MANY_REQUESTS,
        code: Some(ErrorCode::RateLimited),
        retry_after_ms: Some(remaining),
    })
}

pub(super) fn note_rate_limit(scope: u64, failure: &HttpFailure) {
    note_rate_limit_in(rate_limits(), scope, failure);
}

pub(super) fn note_warmup_rate_limit(scope: u64, failure: &HttpFailure) {
    note_rate_limit_in(warmup_rate_limits(), scope, failure);
}

fn note_rate_limit_in(limits: &Mutex<HashMap<u64, Instant>>, scope: u64, failure: &HttpFailure) {
    if failure.status != StatusCode::TOO_MANY_REQUESTS {
        return;
    }
    let now = Instant::now();
    let ms = failure
        .retry_after_ms
        .unwrap_or(DEFAULT_RETRY_MS)
        .min(MAX_RETRY_MS);
    let deadline = now + Duration::from_millis(ms);
    let mut limits = limits.lock().unwrap_or_else(|p| p.into_inner());
    limits.retain(|_, previous| *previous > now);
    if let Some(previous) = limits.get_mut(&scope) {
        *previous = (*previous).max(deadline);
        return;
    }
    // Fixed process-local bound, even when many plugins/profiles are opened.
    if deadline <= now {
        return;
    }
    if limits.len() >= MAX_RATE_SCOPES {
        if let Some(victim) = limits
            .iter()
            .min_by_key(|(_, until)| *until)
            .map(|(key, _)| *key)
        {
            limits.remove(&victim);
        }
    }
    limits.insert(scope, deadline);
}

pub(super) fn transport_error(plugin_id: &str, error: &reqwest::Error) -> CoreError {
    let reason = if error.is_timeout() {
        "request timed out"
    } else if error.is_connect() {
        "connection failed"
    } else {
        "request failed"
    };
    CoreError::Internal(format!("HTTP plugin '{plugin_id}' {reason}"))
}

#[cfg(test)]
mod tests {
    use super::super::HttpPluginAdapter;
    use super::*;
    use crate::plugins::{manifest::PluginManifest, spawn_test_server, PluginProvider};
    use serde_json::json;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    fn adapter(base: &str, profile: &str, token: &str) -> HttpPluginAdapter {
        let manifest: PluginManifest = serde_json::from_value(json!({
            "id":"error-fixture", "name":"Synthetic", "version":"1.0.0", "apiVersion":1,
            "runtime":"http", "endpoint":base, "capabilities":["search","auth"], "allowLocalhost":true
        })).unwrap();
        HttpPluginAdapter::new(
            manifest,
            HashMap::from([("bearerToken".into(), json!(token))]),
        )
        .unwrap()
        .with_token_root(Path::new(profile).to_path_buf())
    }

    #[test]
    fn generic_wire_errors_match_shared_contract_and_never_publish_body() {
        let fixture: Value =
            serde_json::from_str(include_str!("fixtures/bridge-v1-contract.json")).unwrap();
        for row in fixture["errorResponses"].as_array().unwrap() {
            let status = StatusCode::from_u16(row["status"].as_u64().unwrap() as u16).unwrap();
            let bytes = serde_json::to_vec(&row["body"]).unwrap();
            let failure = parse_error(status, row["headers"]["retry-after"].as_str(), Some(&bytes));
            assert_eq!(
                failure.code.map(ErrorCode::as_str),
                row["body"]["code"].as_str(),
                "{}",
                row["name"]
            );
            assert_eq!(
                failure.retry_after_ms,
                match row["name"].as_str() {
                    Some("rate-limited") => Some(2000),
                    Some("proxy-saturated") => Some(1000),
                    _ => None,
                }
            );
            let message = failure.into_core("fixture").to_string();
            assert!(!message.contains(row["body"]["error"].as_str().unwrap()));
        }
        for row in fixture["consumerErrors"].as_array().unwrap() {
            let status = StatusCode::from_u16(row["status"].as_u64().unwrap() as u16).unwrap();
            let bytes = serde_json::to_vec(&row["body"]).unwrap();
            let failure = parse_error(status, row["headers"]["retry-after"].as_str(), Some(&bytes));
            assert_eq!(
                failure.code.map(ErrorCode::as_str),
                row["expectedCode"].as_str(),
                "{}",
                row["name"]
            );
            assert_eq!(
                failure.retry_after_ms,
                row["expectedRetryAfterMs"].as_u64(),
                "{}",
                row["name"]
            );
            assert!(!failure
                .into_core("fixture")
                .to_string()
                .contains(row["body"]["error"].as_str().unwrap()));
        }
    }

    #[test]
    fn legacy_text_or_adversarial_messages_are_status_only() {
        let secret = "https://example.invalid/private?token=synthetic-secret";
        for body in [
            secret.as_bytes().to_vec(),
            serde_json::to_vec(
                &json!({"error":secret,"code":"token=synthetic-secret","retryAfterMs": 900000}),
            )
            .unwrap(),
        ] {
            let failure = parse_error(StatusCode::BAD_GATEWAY, Some("5"), Some(&body));
            assert_eq!(failure.code, None);
            assert_eq!(failure.retry_after_ms, None);
            assert_eq!(
                failure.into_core("fixture").to_string(),
                "HTTP plugin 'fixture' returned HTTP 502"
            );
        }
        let oversized_hint = parse_error(
            StatusCode::TOO_MANY_REQUESTS,
            Some("99999999999999999999999999"),
            None,
        );
        assert_eq!(oversized_hint.retry_after_ms, Some(MAX_RETRY_MS));
        assert!(oversized_hint.blocks_fallback());
        let malformed = parse_error(StatusCode::TOO_MANY_REQUESTS, Some("-1"), None);
        assert_eq!(malformed.retry_after_ms, None);
        assert!(malformed.blocks_fallback());
    }

    #[test]
    fn typed_local_saturation_preserves_hint_without_provider_cooldown() {
        let body = br#"{"error":"synthetic busy signal","code":"upstreamUnavailable","retryAfterMs":1000}"#;
        let failure = parse_error(StatusCode::SERVICE_UNAVAILABLE, Some("1"), Some(body));
        assert_eq!(failure.code, Some(ErrorCode::UpstreamUnavailable));
        assert_eq!(failure.retry_after_ms, Some(1000));
        assert!(failure.blocks_fallback());
        let url = reqwest::Url::parse("http://127.0.0.1:12345").unwrap();
        let scope = rate_scope("saturation-fixture", &url, None, None);
        note_rate_limit(scope, &failure);
        assert!(active_rate_limit(scope).is_none());
        assert_eq!(
            failure.into_core("fixture").to_string(),
            "HTTP plugin 'fixture' returned HTTP 503 (upstreamUnavailable) retryAfterMs=1000"
        );
        let ordinary = parse_error(StatusCode::SERVICE_UNAVAILABLE, Some("1"), None);
        assert_eq!(ordinary.retry_after_ms, None);
        assert!(!ordinary.blocks_fallback());
    }

    #[test]
    fn cooldown_hash_partitions_profile_provider_origin_and_credential() {
        let url = reqwest::Url::parse("http://127.0.0.1:12345").unwrap();
        let other = reqwest::Url::parse("http://127.0.0.1:12346").unwrap();
        let scope = rate_scope(
            "synthetic",
            &url,
            Some(Path::new("profile1")),
            Some("synthetic-a"),
        );
        let failure = parse_error(StatusCode::TOO_MANY_REQUESTS, None, None);
        note_rate_limit(scope, &failure);
        assert!(active_rate_limit(scope).unwrap().retry_after_ms.unwrap() <= DEFAULT_RETRY_MS);
        for other_scope in [
            rate_scope(
                "synthetic",
                &url,
                Some(Path::new("profile2")),
                Some("synthetic-a"),
            ),
            rate_scope(
                "other",
                &url,
                Some(Path::new("profile1")),
                Some("synthetic-a"),
            ),
            rate_scope(
                "synthetic",
                &other,
                Some(Path::new("profile1")),
                Some("synthetic-a"),
            ),
            rate_scope(
                "synthetic",
                &url,
                Some(Path::new("profile1")),
                Some("synthetic-b"),
            ),
        ] {
            assert!(active_rate_limit(other_scope).is_none());
        }
        rate_limits().lock().unwrap().remove(&scope);
    }

    #[test]
    fn fresh_adapter_honors_rate_hint_without_sleep_or_network_and_offline_wins() {
        let requests = Arc::new(AtomicUsize::new(0));
        let observed = Arc::clone(&requests);
        let server = spawn_test_server(move |target, _, _| {
            observed.fetch_add(1, Ordering::Relaxed);
            if target.ends_with("/v1/health") {
                (200, vec![], br#"{"status":"ok"}"#.to_vec())
            } else {
                (429, vec![("Retry-After".into(), "10".into())], serde_json::to_vec(&json!({"code":"rateLimited","error":"https://example.invalid/private?token=synthetic-secret","retryAfterMs":1})).unwrap())
            }
        });
        let first = adapter(&server.base_url, "fixture-a", "synthetic");
        let message = first
            .search("synthetic", "track", 0)
            .unwrap_err()
            .to_string();
        assert!(message.contains("HTTP 429 (rateLimited) retryAfterMs=10000"));
        assert!(!message.contains("synthetic-secret"));
        let fresh = adapter(&server.base_url, "fixture-a", "synthetic");
        assert!(fresh
            .search("synthetic", "track", 0)
            .unwrap_err()
            .to_string()
            .contains("HTTP 429"));
        assert_eq!(requests.load(Ordering::Relaxed), 1);
        assert!(fresh.get_health().is_ok()); // Local control-plane remains reachable.
        assert_eq!(requests.load(Ordering::Relaxed), 2);
        let other_profile = adapter(&server.base_url, "fixture-b", "synthetic");
        assert!(other_profile.search("synthetic", "track", 0).is_err());
        assert_eq!(requests.load(Ordering::Relaxed), 3);
        let other_account = adapter(&server.base_url, "fixture-a", "another-synthetic");
        assert!(other_account.search("synthetic", "track", 0).is_err());
        assert_eq!(requests.load(Ordering::Relaxed), 4);
        let access = crate::network::InternetAccess::new(true);
        let offline = adapter(&server.base_url, "fixture-a", "synthetic")
            .with_internet(access.lease().unwrap());
        access.set_enabled(false);
        assert!(matches!(
            offline.search("synthetic", "track", 0),
            Err(CoreError::Conflict(_))
        ));
        assert_eq!(requests.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn oversized_error_body_is_discarded_but_numeric_header_is_used() {
        let server = spawn_test_server(move |_, _, _| {
            (429, vec![("Retry-After".into(), "5".into())], serde_json::to_vec(&json!({"code":"rateLimited","error":"private".repeat(MAX_ERROR_BYTES),"retryAfterMs":60000})).unwrap())
        });
        let result = adapter(&server.base_url, "fixture-oversize", "synthetic")
            .search("synthetic", "track", 0)
            .unwrap_err()
            .to_string();
        assert_eq!(
            result,
            "HTTP plugin 'error-fixture' returned HTTP 429 retryAfterMs=5000"
        );
    }

    #[test]
    fn stalled_error_body_respects_short_independent_budget() {
        use tokio::io::AsyncWriteExt;
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let rt = crate::plugins::plugin_runtime().unwrap();
        let server = rt.handle().spawn(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(format!("http://{}", listener.local_addr().unwrap())).unwrap();
            let (mut stream, _) = listener.accept().await.unwrap();
            stream.write_all(b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 100\r\nRetry-After: 2\r\nConnection: close\r\n\r\n").await.unwrap();
            std::future::pending::<()>().await;
        });
        let base = rx.recv().unwrap();
        let start = Instant::now();
        let failure = adapter(&base, "fixture-stalled", "synthetic")
            .search("synthetic", "track", 0)
            .unwrap_err()
            .to_string();
        server.abort();
        assert_eq!(
            failure,
            "HTTP plugin 'error-fixture' returned HTTP 429 retryAfterMs=2000"
        );
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
