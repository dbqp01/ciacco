//! Optional, versioned Home snapshots over the existing generic sidecar contract.
//! Consumers still receive only a complete `PluginHomeFeed`; no partial event
//! is promoted into a library or UI snapshot by this synchronous interface.

use super::{error, HttpPluginAdapter};
use crate::contracts::{CoreError, CoreResult};
use crate::network::run_optional;
use crate::plugins::{
    plugin_http_client_for, run_plugin_async, PluginCapability, PluginHomeFeed, PluginHomeShelf,
    PluginSearchItem,
};
use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

const MAX_RECORD: usize = 1024 * 1024;
const MAX_TOTAL: usize = 2 * MAX_RECORD;
const MAX_SHELVES: usize = 32;
const MAX_ROWS: usize = 256;
// The optional path must not add two full ordinary HTTP timeouts before
// falling back to v1. Health is cheap and the progress attempt is bounded.
const PROBE_TIMEOUT: Duration = Duration::from_secs(1);
const PROGRESS_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_HEALTH_BYTES: usize = 64 * 1024;
const PROTOCOL_HEADER: &str = "x-ciacco-home-protocol";
const GENERATION_HEADER: &str = "x-ciacco-home-generation";

#[derive(Deserialize)]
struct Record {
    phase: Phase,
    feed: Feed,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Preview,
    Complete,
}

#[derive(Deserialize)]
struct Feed {
    shelves: Vec<PluginHomeShelf>,
}

#[derive(Default)]
struct Parser {
    total: usize,
    pending: Vec<u8>,
    preview: Option<PluginHomeFeed>,
    complete: Option<PluginHomeFeed>,
}

impl Parser {
    fn push(&mut self, bytes: &[u8]) -> Result<(), ()> {
        self.total = self.total.checked_add(bytes.len()).ok_or(())?;
        if self.total > MAX_TOTAL {
            return Err(());
        }
        for chunk in bytes.split_inclusive(|byte| *byte == b'\n') {
            if self.complete.is_some()
                || self.pending.len() + chunk.len() > MAX_RECORD
                || (!chunk.ends_with(b"\n") && self.pending.len() + chunk.len() == MAX_RECORD)
            {
                return Err(());
            }
            self.pending.extend_from_slice(chunk);
            if chunk.ends_with(b"\n") {
                let record: Record = serde_json::from_slice(&self.pending).map_err(|_| ())?;
                self.pending.clear();
                let feed = PluginHomeFeed {
                    shelves: record.feed.shelves,
                };
                validate_feed(&feed)?;
                match record.phase {
                    Phase::Preview if self.preview.is_none() => self.preview = Some(feed),
                    Phase::Complete => {
                        if self
                            .preview
                            .as_ref()
                            .is_some_and(|preview| !same_layout(preview, &feed))
                        {
                            return Err(());
                        }
                        self.complete = Some(feed);
                    }
                    Phase::Preview => return Err(()),
                }
            }
        }
        Ok(())
    }

    fn finish(self) -> Option<PluginHomeFeed> {
        if self.pending.is_empty() {
            self.complete
        } else {
            None
        }
    }
}

fn identity(item: &PluginSearchItem) -> (u8, &str) {
    match item {
        PluginSearchItem::Track(track) => (0, &track.remote_id),
        PluginSearchItem::Album(album) => (1, &album.remote_id),
        PluginSearchItem::Playlist(playlist) => (2, &playlist.remote_id),
        PluginSearchItem::Artist(artist) => (3, &artist.remote_id),
    }
}

fn validate_feed(feed: &PluginHomeFeed) -> Result<(), ()> {
    if feed.shelves.len() > MAX_SHELVES
        || feed.shelves.iter().map(|s| s.items.len()).sum::<usize>() > MAX_ROWS
        || feed
            .shelves
            .iter()
            .flat_map(|s| &s.items)
            .any(|item| identity(item).1.trim().is_empty())
    {
        return Err(());
    }
    Ok(())
}

fn same_layout(a: &PluginHomeFeed, b: &PluginHomeFeed) -> bool {
    a.shelves.len() == b.shelves.len()
        && a.shelves.iter().zip(&b.shelves).all(|(a, b)| {
            a.id == b.id
                && a.library == b.library
                && a.items.len() == b.items.len()
                && a.items
                    .iter()
                    .zip(&b.items)
                    .all(|(a, b)| identity(a) == identity(b))
        })
}

/// A generation token is ephemeral protocol data, not a credential. Avoid Debug/logging it.
#[derive(Clone, PartialEq, Eq)]
enum Negotiated {
    Classic,
    V1,
    V2(String),
}

impl Negotiated {
    fn generation(&self) -> Option<&str> {
        match self {
            Self::V2(token) => Some(token),
            _ => None,
        }
    }
}

fn generation_conflict() -> CoreError {
    CoreError::Conflict("Home progress session is no longer available".into())
}

fn valid_generation(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn negotiate(health: &Value) -> CoreResult<Negotiated> {
    let version = health
        .pointer("/extensions/homeProgress")
        .and_then(Value::as_u64);
    let healthy = health.get("status").and_then(Value::as_str) == Some("ok");
    let authenticated = health.get("authenticated").and_then(Value::as_bool);
    if version != Some(2)
        && (health.get("homeGeneration").is_some()
            || health
                .pointer("/extensions/homeProgress")
                .and_then(Value::as_str)
                == Some("2"))
    {
        return Err(generation_conflict());
    }
    match version {
        Some(2) => {
            if !healthy || authenticated != Some(false) {
                return Err(generation_conflict());
            }
            let generation = health
                .get("homeGeneration")
                .and_then(Value::as_str)
                .filter(|token| valid_generation(token))
                .ok_or_else(generation_conflict)?;
            Ok(Negotiated::V2(generation.to_owned()))
        }
        Some(1) if healthy && authenticated != Some(true) => Ok(Negotiated::V1),
        _ => Ok(Negotiated::Classic),
    }
}

fn echoed_generation(response: &reqwest::Response, expected: &str) -> bool {
    let values = response.headers().get_all(GENERATION_HEADER);
    let mut values = values.iter();
    values.next().and_then(|value| value.to_str().ok()) == Some(expected) && values.next().is_none()
}

fn ndjson(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(';')
                .next()
                .is_some_and(|media| media.trim().eq_ignore_ascii_case("application/x-ndjson"))
        })
}

fn probe(adapter: &HttpPluginAdapter) -> CoreResult<Negotiated> {
    let url = adapter.endpoint(&["v1", "health"], &[])?;
    adapter
        .check_cooldown_for(&url)
        .map_err(|err| adapter.public_error(err))?;
    let token = adapter.bearer_token.clone();
    let local = matches!(adapter.base_url.host_str(), Some("127.0.0.1" | "[::1]"));
    let negotiated = run_plugin_async(run_optional(adapter.internet.clone(), async move {
        let client = plugin_http_client_for(local)?;
        let mut request = client
            .get(url)
            .timeout(PROBE_TIMEOUT)
            .header(PROTOCOL_HEADER, "2");
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let response = match request.send().await {
            Ok(response) => response,
            Err(_) => return Ok(Ok(Negotiated::Classic)),
        };
        if !response.status().is_success() {
            return Ok(Err(error::classify_response(response).await));
        }
        let health = crate::http_util::body_limited(response, MAX_HEALTH_BYTES)
            .await
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let negotiated = health
            .as_ref()
            .map(negotiate)
            .transpose()?
            .unwrap_or(Negotiated::Classic);
        Ok(Ok(negotiated))
    }))?;
    match negotiated {
        Ok(negotiated) => Ok(negotiated),
        Err(failure)
            if failure.blocks_fallback() || failure.status == reqwest::StatusCode::CONFLICT =>
        {
            adapter.note_http_failure(&failure);
            Err(adapter.public_error(error::HttpRequestError::Status(failure)))
        }
        Err(_) => Ok(Negotiated::Classic),
    }
}

enum Progress {
    Classic,
    Revalidate,
    Complete(PluginHomeFeed),
}

fn revalidate(adapter: &HttpPluginAdapter, negotiated: &Negotiated) -> CoreResult<()> {
    if &probe(adapter)? == negotiated {
        Ok(())
    } else {
        Err(generation_conflict())
    }
}

fn classic(adapter: &HttpPluginAdapter, negotiated: &Negotiated) -> CoreResult<PluginHomeFeed> {
    let url = adapter.endpoint(&["v1", "home"], &[])?;
    let Some(generation) = negotiated.generation().map(str::to_owned) else {
        return adapter.send_json(reqwest::Method::GET, url, None);
    };
    adapter
        .check_cooldown_for(&url)
        .map_err(|err| adapter.public_error(err))?;
    let token = adapter.bearer_token.clone();
    let plugin_id = adapter.manifest.id.clone();
    let local = matches!(adapter.base_url.host_str(), Some("127.0.0.1" | "[::1]"));
    let response = run_plugin_async(run_optional(adapter.internet.clone(), async move {
        let client = plugin_http_client_for(local)?;
        let mut request = client
            .get(url)
            .header(GENERATION_HEADER, generation.as_str());
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .await
            .map_err(|err| error::transport_error(&plugin_id, &err))?;
        if !response.status().is_success() {
            return Ok(Err(error::classify_response(response).await));
        }
        if response.status() != reqwest::StatusCode::OK
            || !echoed_generation(&response, &generation)
        {
            return Err(generation_conflict());
        }
        let bytes = crate::http_util::body_limited(response, super::MAX_RESPONSE_BYTES)
            .await
            .ok_or_else(|| {
                CoreError::Internal(
                    "Conditional Home response exceeded cap or was interrupted".into(),
                )
            })?;
        let feed = serde_json::from_slice::<PluginHomeFeed>(&bytes)
            .map_err(|_| CoreError::Internal("Conditional Home returned invalid JSON".into()))?;
        Ok(Ok(feed))
    }))?;
    let feed = match response {
        Ok(feed) => feed,
        Err(failure) => {
            adapter.note_http_failure(&failure);
            return Err(adapter.public_error(error::HttpRequestError::Status(failure)));
        }
    };
    // The conditional request protects the fallback on the server; this last
    // probe also rejects an observed epoch change after that response.
    revalidate(adapter, negotiated)?;
    Ok(feed)
}

pub(super) fn get_home(adapter: &HttpPluginAdapter) -> CoreResult<PluginHomeFeed> {
    // Never probe outside declared permissions or without a credential to
    // negotiate management-only capabilities. Renegotiate every request.
    if adapter.manifest.session_only
        || adapter.bearer_token.is_none()
        || !adapter
            .manifest
            .capabilities
            .contains(&PluginCapability::Home)
        || !adapter
            .manifest
            .capabilities
            .contains(&PluginCapability::Health)
    {
        return classic(adapter, &Negotiated::Classic);
    }
    let negotiated = probe(adapter)?;
    if negotiated == Negotiated::Classic {
        return classic(adapter, &negotiated);
    }

    let url = adapter.endpoint(&["v1", "home", "progress"], &[])?;
    adapter
        .check_cooldown_for(&url)
        .map_err(|err| adapter.public_error(err))?;
    let token = adapter.bearer_token.clone();
    let generation = negotiated.generation().map(str::to_owned);
    let local = matches!(adapter.base_url.host_str(), Some("127.0.0.1" | "[::1]"));
    let result = run_plugin_async(run_optional(adapter.internet.clone(), async move {
        let client = plugin_http_client_for(local)?;
        let mut request = client.get(url).timeout(PROGRESS_TIMEOUT);
        if let Some(generation) = &generation {
            request = request.header(GENERATION_HEADER, generation.as_str());
        }
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let mut response = match request.send().await {
            Ok(response) => response,
            Err(_) => return Ok(Ok(Progress::Revalidate)),
        };
        if !response.status().is_success() {
            let failure = error::classify_response(response).await;
            // Conflict denotes a guest/session generation mismatch in this
            // negotiated operation. Do not cross into the new session via v1.
            if failure.blocks_fallback() || failure.status == reqwest::StatusCode::CONFLICT {
                return Ok(Err(error::HttpRequestError::Status(failure)));
            }
            return Ok(Ok(match failure.status.as_u16() {
                404 | 405 | 501 => Progress::Classic,
                _ => Progress::Revalidate,
            }));
        }
        if generation
            .as_ref()
            .is_some_and(|expected| !echoed_generation(&response, expected))
        {
            return Err(generation_conflict());
        }
        if response.status() != reqwest::StatusCode::OK
            || !ndjson(&response)
            || response
                .content_length()
                .is_some_and(|len| len > MAX_TOTAL as u64)
        {
            return Ok(Ok(Progress::Revalidate));
        }
        let mut parser = Parser::default();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if parser.push(&chunk).is_err() {
                        return Ok(Ok(Progress::Revalidate));
                    }
                }
                Ok(None) => break,
                Err(_) => return Ok(Ok(Progress::Revalidate)),
            }
        }
        Ok(Ok(parser
            .finish()
            .map_or(Progress::Revalidate, Progress::Complete)))
    }))?;
    // InternetLease is checked again by send_json for fallback; a revoked
    // request cannot reconnect under the previous permission generation.
    match result {
        Ok(Progress::Complete(feed)) => {
            if negotiated.generation().is_some() {
                revalidate(adapter, &negotiated)?;
            }
            Ok(feed)
        }
        Ok(Progress::Classic) => classic(adapter, &negotiated),
        // A body failure may be the bridge discarding an old guest response
        // on login. Re-probe the same authorized origin before classic Home.
        // If the extension disappeared, fail closed instead of reading a
        // newly authenticated feed on the stale request.
        Ok(Progress::Revalidate) => {
            revalidate(adapter, &negotiated)?;
            classic(adapter, &negotiated)
        }
        Err(error::HttpRequestError::Status(failure)) => {
            adapter.note_http_failure(&failure);
            Err(adapter.public_error(error::HttpRequestError::Status(failure)))
        }
        Err(error) => Err(adapter.public_error(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::InternetAccess;
    use crate::plugins::{spawn_test_server, PluginManifest};
    use serde_json::json;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    fn record(phase: &str, id: &str, title: &str) -> Vec<u8> {
        let mut bytes = serde_json::to_vec(&json!({
            "phase": phase,
            "feed": {"shelves": [{"id":"shelf", "title":"Home", "library":false,
                "items":[{"kind":"track", "remoteId":id, "title":title}]}]}
        }))
        .unwrap();
        bytes.push(b'\n');
        bytes
    }

    fn title(feed: PluginHomeFeed) -> String {
        match &feed.shelves[0].items[0] {
            PluginSearchItem::Track(track) => track.title.clone(),
            _ => panic!("expected fixture track"),
        }
    }

    #[test]
    fn home_progress_parser_fragmented_exact_identity_and_complete_only() {
        let preview = record("preview", "Track_A", "Original");
        let complete = record("complete", "Track_A", "Enriched");
        let mut parser = Parser::default();
        for chunk in [preview, complete.clone()].concat().chunks(7) {
            parser.push(chunk).unwrap();
        }
        assert_eq!(title(parser.finish().unwrap()), "Enriched");
        let mut parser = Parser::default();
        parser.push(&complete).unwrap();
        assert_eq!(title(parser.finish().unwrap()), "Enriched");
    }

    #[test]
    fn home_progress_shared_contract_sequences() {
        let fixture: Value =
            serde_json::from_str(include_str!("fixtures/bridge-v1-contract.json")).unwrap();
        let progress = &fixture["homeProgress"];
        for sequence in progress["sequences"].as_array().unwrap() {
            let mut parser = Parser::default();
            let mut valid = true;
            for phase in sequence["phases"].as_array().unwrap() {
                let mut line =
                    serde_json::to_vec(&progress["records"][phase.as_str().unwrap()]).unwrap();
                line.push(b'\n');
                if parser.push(&line).is_err() {
                    valid = false;
                    break;
                }
            }
            let result = parser.finish();
            assert_eq!(
                valid && result.is_some(),
                sequence["valid"].as_bool().unwrap(),
                "{}",
                sequence["name"]
            );
            if valid {
                if let Some(feed) = result {
                    assert_eq!(title(feed), "Enriched");
                }
            }
        }
    }

    #[test]
    fn home_progress_parser_rejects_truncated_wrong_id_and_extra_record() {
        let preview = record("preview", "Track_A", "Original");
        let complete = record("complete", "Track_A", "Enriched");
        let mut parser = Parser::default();
        parser.push(&preview).unwrap();
        assert!(parser.finish().is_none());
        let mut parser = Parser::default();
        parser.push(&preview).unwrap();
        parser.push(&complete[..complete.len() - 1]).unwrap();
        assert!(parser.finish().is_none());
        let mut parser = Parser::default();
        parser.push(&preview).unwrap();
        assert!(parser
            .push(&record("complete", "track_a", "Enriched"))
            .is_err());
        let mut parser = Parser::default();
        parser.push(&preview).unwrap();
        assert!(parser.push(&preview).is_err());
        let mut parser = Parser::default();
        parser.push(&complete).unwrap();
        assert!(parser.push(&complete).is_err());
        let mut parser = Parser::default();
        assert!(parser.push(&vec![b'x'; MAX_RECORD]).is_err());
        let mut parser = Parser::default();
        assert!(parser.push(&vec![b'x'; MAX_TOTAL + 1]).is_err());
    }

    fn adapter(base: &str, health: bool, token: bool) -> HttpPluginAdapter {
        let capabilities = if health {
            vec!["home", "health"]
        } else {
            vec!["home"]
        };
        let manifest: PluginManifest = serde_json::from_value(json!({
            "id":"home-progress-fixture", "name":"Home progress fixture", "version":"1.0",
            "apiVersion":1, "runtime":"http", "endpoint":base,
            "capabilities":capabilities, "allowLocalhost":true
        }))
        .unwrap();
        let config = if token {
            HashMap::from([("token".to_string(), json!("fixture-only"))])
        } else {
            HashMap::new()
        };
        let mut adapter = HttpPluginAdapter::new(manifest, config).unwrap();
        // Do not discover any profile token in a fixture without credentials.
        if !token {
            adapter.bearer_token = None;
        }
        adapter
    }

    fn fixture_home() -> Vec<u8> {
        serde_json::to_vec(&json!({"shelves":[{"id":"shelf","title":"Home",
            "library":false,"items":[{"kind":"track","remoteId":"Track_A","title":"Legacy"}]}]}))
        .unwrap()
    }

    fn generation_fixture() -> Value {
        serde_json::from_str::<Value>(include_str!("fixtures/bridge-v1-contract.json")).unwrap()
            ["homeGenerationV2"]
            .clone()
    }

    fn generation_round(
        healths: Vec<Value>,
        progress_status: u16,
        progress_body: Vec<u8>,
        progress_echo: Option<String>,
        classic_status: u16,
        classic_echo: Option<String>,
    ) -> (CoreResult<PluginHomeFeed>, Vec<String>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = calls.clone();
        let healths = Mutex::new(std::collections::VecDeque::from(healths));
        let fixture = generation_fixture();
        let expected = fixture["syntheticTokens"]["first"]
            .as_str()
            .unwrap()
            .to_owned();
        let server = spawn_test_server(move |path, headers, _| {
            observed.lock().unwrap().push(path.clone());
            assert_eq!(
                headers.get("authorization").map(String::as_str),
                Some("Bearer fixture-only")
            );
            match path.as_str() {
                "/v1/health" => {
                    assert_eq!(headers.get(PROTOCOL_HEADER).map(String::as_str), Some("2"));
                    assert!(!headers.contains_key(GENERATION_HEADER));
                    let health = healths
                        .lock()
                        .unwrap()
                        .pop_front()
                        .expect("unexpected health probe");
                    (200, vec![], serde_json::to_vec(&health).unwrap())
                }
                "/v1/home/progress" => {
                    assert_eq!(
                        headers.get(GENERATION_HEADER).map(String::as_str),
                        Some(expected.as_str())
                    );
                    let mut headers = vec![("Content-Type".into(), "application/x-ndjson".into())];
                    if let Some(token) = &progress_echo {
                        headers.push((GENERATION_HEADER.into(), token.clone()));
                    }
                    (progress_status, headers, progress_body.clone())
                }
                "/v1/home" => {
                    assert_eq!(
                        headers.get(GENERATION_HEADER).map(String::as_str),
                        Some(expected.as_str())
                    );
                    let mut headers = vec![("Content-Type".into(), "application/json".into())];
                    if let Some(token) = &classic_echo {
                        headers.push((GENERATION_HEADER.into(), token.clone()));
                    }
                    (classic_status, headers, fixture_home())
                }
                _ => (404, vec![], vec![]),
            }
        });
        let result = get_home(&adapter(&server.base_url, true, true));
        let calls = calls.lock().unwrap().clone();
        (result, calls)
    }

    #[test]
    fn home_v2_validates_echo_and_post_response_epoch_without_legacy_downgrade() {
        let fixture = generation_fixture();
        let first = fixture["managementGuestHealth"].clone();
        let next = fixture["sameGuestNewEpochHealth"].clone();
        let token = fixture["syntheticTokens"]["first"]
            .as_str()
            .unwrap()
            .to_owned();
        let complete = record("complete", "Track_A", "Enriched");
        let (result, calls) = generation_round(
            vec![first.clone(), first.clone()],
            200,
            complete.clone(),
            Some(token.clone()),
            200,
            Some(token.clone()),
        );
        assert_eq!(title(result.unwrap()), "Enriched");
        assert_eq!(calls, ["/v1/health", "/v1/home/progress", "/v1/health"]);

        let (result, calls) = generation_round(
            vec![first.clone(), next.clone()],
            200,
            complete.clone(),
            Some(token.clone()),
            200,
            Some(token.clone()),
        );
        assert!(matches!(result, Err(CoreError::Conflict(_))));
        assert_eq!(calls, ["/v1/health", "/v1/home/progress", "/v1/health"]);

        for echo in [
            None,
            Some(fixture["syntheticTokens"]["next"].as_str().unwrap().into()),
        ] {
            let (result, calls) =
                generation_round(vec![first.clone()], 200, complete.clone(), echo, 200, None);
            assert!(matches!(result, Err(CoreError::Conflict(_))));
            assert_eq!(calls, ["/v1/health", "/v1/home/progress"]);
        }
        for invalid in fixture["invalidHealth"].as_array().unwrap() {
            let (result, calls) =
                generation_round(vec![invalid.clone()], 200, vec![], None, 200, None);
            assert!(matches!(result, Err(CoreError::Conflict(_))));
            assert_eq!(calls, ["/v1/health"]);
        }
    }

    #[test]
    fn home_v2_rejects_aba_and_classic_fallback_stays_conditional() {
        let fixture = generation_fixture();
        let first = fixture["managementGuestHealth"].clone();
        let next = fixture["sameGuestNewEpochHealth"].clone();
        let token = fixture["syntheticTokens"]["first"]
            .as_str()
            .unwrap()
            .to_owned();
        let preview = record("preview", "Track_A", "Original");
        let (result, calls) = generation_round(
            vec![first.clone(), next.clone()],
            200,
            preview.clone(),
            Some(token.clone()),
            200,
            Some(token.clone()),
        );
        assert!(matches!(result, Err(CoreError::Conflict(_))));
        assert_eq!(calls, ["/v1/health", "/v1/home/progress", "/v1/health"]);
        let (result, calls) = generation_round(
            vec![first.clone(), first.clone(), first.clone()],
            200,
            preview.clone(),
            Some(token.clone()),
            200,
            Some(token.clone()),
        );
        assert_eq!(title(result.unwrap()), "Legacy");
        assert_eq!(
            calls,
            [
                "/v1/health",
                "/v1/home/progress",
                "/v1/health",
                "/v1/home",
                "/v1/health"
            ]
        );
        // The account can change between re-probe and the conditional classic request.
        let (result, calls) = generation_round(
            vec![first.clone(), first.clone()],
            200,
            preview.clone(),
            Some(token.clone()),
            409,
            None,
        );
        assert!(result.is_err());
        assert_eq!(
            calls,
            ["/v1/health", "/v1/home/progress", "/v1/health", "/v1/home"]
        );
        // Even a purportedly successful fallback must echo the original token.
        let (result, calls) = generation_round(
            vec![first.clone(), first.clone()],
            200,
            preview,
            Some(token.clone()),
            200,
            None,
        );
        assert!(matches!(result, Err(CoreError::Conflict(_))));
        assert_eq!(
            calls,
            ["/v1/health", "/v1/home/progress", "/v1/health", "/v1/home"]
        );
        let (result, calls) =
            generation_round(vec![first, next], 404, vec![], None, 200, Some(token));
        assert!(matches!(result, Err(CoreError::Conflict(_))));
        assert_eq!(
            calls,
            ["/v1/health", "/v1/home/progress", "/v1/home", "/v1/health"]
        );
    }

    fn fake_round(
        health: Value,
        status: u16,
        content_type: &str,
        data: Vec<u8>,
        health_capability: bool,
        token: bool,
    ) -> (CoreResult<PluginHomeFeed>, Vec<String>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = Arc::clone(&calls);
        let content_type = content_type.to_owned();
        let server = spawn_test_server(move |path, headers, _| {
            observed.lock().unwrap().push(path.clone());
            if token {
                assert_eq!(
                    headers.get("authorization").map(String::as_str),
                    Some("Bearer fixture-only")
                );
            }
            match path.as_str() {
                "/v1/health" => (200, vec![], serde_json::to_vec(&health).unwrap()),
                "/v1/home/progress" => (
                    status,
                    vec![("Content-Type".into(), content_type.clone())],
                    data.clone(),
                ),
                "/v1/home" => (200, vec![], fixture_home()),
                _ => (404, vec![], vec![]),
            }
        });
        let result = get_home(&adapter(&server.base_url, health_capability, token));
        let calls = calls.lock().unwrap().clone();
        (result, calls)
    }

    #[test]
    fn home_progress_negotiated_and_missing_capability_preserves_legacy_contract() {
        let valid = json!({"status":"ok","extensions":{"homeProgress":1}});
        let (result, calls) = fake_round(
            valid.clone(),
            200,
            "application/x-ndjson",
            record("complete", "Track_A", "Enriched"),
            true,
            true,
        );
        assert_eq!(title(result.unwrap()), "Enriched");
        assert_eq!(calls, ["/v1/health", "/v1/home/progress"]);
        for health in [
            json!({"status":"ok"}),
            json!({"status":"ok","extensions":{"homeProgress":3}}),
            json!({"status":"ok","extensions":{"homeProgress":"1"}}),
        ] {
            let (result, calls) =
                fake_round(health, 200, "application/x-ndjson", vec![], true, true);
            assert_eq!(title(result.unwrap()), "Legacy");
            assert_eq!(calls, ["/v1/health", "/v1/home"]);
        }
        for (health_capability, token) in [(false, true), (true, false)] {
            let (result, calls) = fake_round(
                valid.clone(),
                200,
                "application/x-ndjson",
                vec![],
                health_capability,
                token,
            );
            assert_eq!(title(result.unwrap()), "Legacy");
            assert_eq!(calls, ["/v1/home"]);
        }
    }

    #[test]
    fn home_progress_safe_fallback_including_partial_but_no_retry_for_auth_or_rate_limit() {
        let valid = json!({"status":"ok","extensions":{"homeProgress":1}});
        for (status, typ, body) in [
            (404, "application/json", vec![]),
            (200, "application/json", vec![]),
            (200, "application/x-ndjson", b"bad\n".to_vec()),
            (
                200,
                "application/x-ndjson",
                record("preview", "Track_A", "Original"),
            ),
        ] {
            let (res, calls) = fake_round(valid.clone(), status, typ, body, true, true);
            assert_eq!(title(res.unwrap()), "Legacy");
            if status == 200 {
                assert_eq!(
                    calls,
                    ["/v1/health", "/v1/home/progress", "/v1/health", "/v1/home"]
                );
            } else {
                assert_eq!(calls, ["/v1/health", "/v1/home/progress", "/v1/home"]);
            }
        }
        for (status, body) in [
            (429, b"{}".to_vec()),
            (401, vec![]),
            (403, vec![]),
            (409, vec![]),
        ] {
            let (res, calls) = fake_round(
                valid.clone(),
                status,
                "application/x-ndjson",
                body,
                true,
                true,
            );
            assert!(res.is_err());
            assert_eq!(calls, ["/v1/health", "/v1/home/progress"]);
        }
    }

    #[test]
    fn home_progress_session_change_after_preview_never_fetches_new_classic_home() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = Arc::clone(&calls);
        let server = spawn_test_server(move |path, _, _| {
            let mut calls = observed.lock().unwrap();
            calls.push(path.clone());
            match path.as_str() {
                "/v1/health" if calls.len() == 1 => (
                    200,
                    vec![],
                    b"{\"status\":\"ok\",\"extensions\":{\"homeProgress\":1}}".to_vec(),
                ),
                "/v1/health" => (
                    200,
                    vec![],
                    b"{\"status\":\"ok\",\"authenticated\":true}".to_vec(),
                ),
                "/v1/home/progress" => (
                    200,
                    vec![("Content-Type".into(), "application/x-ndjson".into())],
                    record("preview", "Track_A", "Original"),
                ),
                _ => (200, vec![], fixture_home()),
            }
        });
        let result = get_home(&adapter(&server.base_url, true, true));
        assert!(matches!(result, Err(CoreError::Conflict(_))));
        assert_eq!(
            *calls.lock().unwrap(),
            ["/v1/health", "/v1/home/progress", "/v1/health"]
        );
    }

    #[test]
    fn home_progress_internet_revocation_does_not_start_v1_fallback() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = Arc::clone(&calls);
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let server = spawn_test_server(move |path, _, _| {
            observed.lock().unwrap().push(path.clone());
            match path.as_str() {
                "/v1/health" => (
                    200,
                    vec![],
                    b"{\"status\":\"ok\",\"extensions\":{\"homeProgress\":1}}".to_vec(),
                ),
                "/v1/home/progress" => {
                    entered_tx.send(()).unwrap();
                    std::thread::sleep(Duration::from_millis(300));
                    (404, vec![], vec![])
                }
                _ => (200, vec![], fixture_home()),
            }
        });
        let internet = InternetAccess::new(true);
        let adapter =
            adapter(&server.base_url, true, true).with_internet(internet.lease().unwrap());
        let worker = std::thread::spawn(move || get_home(&adapter));
        entered_rx.recv_timeout(Duration::from_secs(4)).unwrap();
        internet.set_enabled(false);
        internet.set_enabled(true);
        assert!(worker.join().unwrap().is_err());
        assert_eq!(*calls.lock().unwrap(), ["/v1/health", "/v1/home/progress"]);
    }
}
