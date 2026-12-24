//! Management-only, versioned sidecar warmup. No media URL/body is fetched by
//! this adapter; the response is an untrusted bounded metadata receipt.
use super::{error, HttpPluginAdapter};
use crate::contracts::CoreResult;
use crate::network::run_optional;
use crate::plugins::{
    plugin_http_client_for, run_plugin_async, stream_warmup::while_current, PluginCapability,
    PluginWarmupCurrent, PluginWarmupOutcome,
};
use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

const PROBE_TIMEOUT: Duration = Duration::from_secs(1);
const WARMUP_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HEALTH: usize = 64 * 1024;
const MAX_RECEIPT: usize = 8 * 1024;
const MAX_WARMED_BYTES: u64 = 256 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Receipt {
    ok: bool,
    warmed_bytes: u64,
}

fn supports_warmup(health: &Value) -> bool {
    health.get("status").and_then(Value::as_str) == Some("ok")
        && health
            .pointer("/extensions/streamWarmup")
            .and_then(Value::as_u64)
            == Some(1)
}

pub(super) fn warmup(
    adapter: &HttpPluginAdapter,
    remote_id: &str,
    quality: Option<&str>,
    current: PluginWarmupCurrent,
) -> CoreResult<PluginWarmupOutcome> {
    use PluginWarmupOutcome::{Skipped, Unavailable, Unsupported, Warmed};
    if !current() {
        return Ok(Skipped);
    }
    if adapter.manifest.session_only
        || adapter.bearer_token.is_none()
        || !adapter
            .manifest
            .capabilities
            .contains(&PluginCapability::Stream)
        || !adapter
            .manifest
            .capabilities
            .contains(&PluginCapability::Health)
    {
        return Ok(Unsupported);
    }
    let url = adapter.endpoint(&["v1", "streams", "warmup"], &[])?;
    if let Err(err) = adapter.check_cooldown_for(&url) {
        return match err {
            error::HttpRequestError::Status(_) => Ok(Unavailable),
            err => Err(adapter.public_error(err)),
        };
    }
    if error::active_warmup_rate_limit(adapter.cooldown_scope).is_some() {
        return Ok(Unavailable);
    }
    let health_url = adapter.endpoint(&["v1", "health"], &[])?;
    let Some(token) = adapter.bearer_token.clone() else {
        return Ok(Unsupported);
    };
    let local = matches!(adapter.base_url.host_str(), Some("127.0.0.1" | "[::1]"));
    let scope = adapter.cooldown_scope;
    let mut body = json!({ "remoteId": remote_id });
    if let Some(quality) = quality {
        body["quality"] = quality.into();
    }
    let body = body.to_string();
    let request_current = current.clone();
    let result = run_plugin_async(run_optional(adapter.internet.clone(), async move {
        let operation = async move {
            let client = plugin_http_client_for(local)?;
            let health = match client
                .get(health_url)
                .bearer_auth(&token)
                .timeout(PROBE_TIMEOUT)
                .send()
                .await
            {
                Ok(response) => response,
                Err(_) => return Ok(Ok(Unavailable)),
            };
            if !health.status().is_success() {
                return Ok(Err(error::classify_response(health).await));
            }
            let available = crate::http_util::body_limited(health, MAX_HEALTH)
                .await
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .is_some_and(|health| supports_warmup(&health));
            if !available {
                return Ok(Ok(Unsupported));
            }
            if !request_current() {
                return Ok(Ok(Skipped));
            }
            if error::active_rate_limit(scope).is_some()
                || error::active_warmup_rate_limit(scope).is_some()
            {
                return Ok(Ok(Unavailable));
            }
            let response = match client
                .post(url)
                .bearer_auth(&token)
                .header(CONTENT_TYPE, "application/json")
                .body(body)
                .timeout(WARMUP_TIMEOUT)
                .send()
                .await
            {
                Ok(response) => response,
                Err(_) => return Ok(Ok(Unavailable)),
            };
            if !response.status().is_success() {
                return Ok(Err(error::classify_response(response).await));
            }
            let receipt = crate::http_util::body_limited(response, MAX_RECEIPT)
                .await
                .and_then(|bytes| serde_json::from_slice::<Receipt>(&bytes).ok());
            Ok(Ok(match receipt {
                Some(receipt) if receipt.ok && receipt.warmed_bytes <= MAX_WARMED_BYTES => Warmed {
                    warmed_bytes: receipt.warmed_bytes,
                },
                _ => Unavailable,
            }))
        };
        while_current(&current, operation)
            .await
            .unwrap_or(Ok(Ok(Skipped)))
    }))?;
    match result {
        Ok(outcome) => Ok(outcome),
        Err(failure) => {
            error::note_warmup_rate_limit(scope, &failure);
            Ok(if matches!(failure.status.as_u16(), 404 | 405 | 501) {
                Unsupported
            } else {
                Unavailable
            })
        }
    }
}
