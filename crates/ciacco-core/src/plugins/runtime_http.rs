//! HTTP/JSON adapter for external plugin daemons or sidecars (`"runtime": "http"`).
//!
//! Speaking the generic `/v1/*` contract over HTTP keeps process/license boundaries
//! clean so external connectors never link into `ciacco-core`.

use std::collections::HashMap;

use reqwest::header::CONTENT_TYPE;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::contracts::{CoreError, CoreResult};

use super::manifest::{is_safe_stream_url, is_url_allowed, PluginManifest};
use super::{
    plugin_http_client, run_plugin_async, PluginAlbumDetail, PluginPlaylistDetail,
    PluginPlaylistsPage, PluginProvider, PluginSearchResult, PluginTracksPage, ResolvedStream,
};

/// JSON responses from a plugin sidecar are metadata only; cap the buffered body.
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub struct HttpPluginAdapter {
    manifest: PluginManifest,
    base_url: reqwest::Url,
    bearer_token: Option<String>,
}

impl HttpPluginAdapter {
    pub fn new(manifest: PluginManifest, config: HashMap<String, Value>) -> CoreResult<Self> {
        let raw_base = config
            .get("baseUrl")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                manifest
                    .endpoint
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .ok_or_else(|| {
                CoreError::InvalidArgument(format!(
                    "HTTP plugin '{}' requires 'baseUrl' in config or 'endpoint' in manifest",
                    manifest.id
                ))
            })?;

        if !is_url_allowed(
            raw_base,
            &manifest.allowed_domains,
            manifest.allow_localhost,
        ) {
            return Err(CoreError::InvalidArgument(format!(
                "HTTP plugin '{}' baseUrl is outside allowedDomains / allowLocalhost",
                manifest.id
            )));
        }

        let base_url = reqwest::Url::parse(raw_base).map_err(|err| {
            CoreError::InvalidArgument(format!(
                "Invalid baseUrl for HTTP plugin '{}': {err}",
                manifest.id
            ))
        })?;

        let bearer_token = config
            .get("token")
            .or_else(|| config.get("bearerToken"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        Ok(Self {
            manifest,
            base_url,
            bearer_token,
        })
    }

    fn endpoint(&self, segments: &[&str], query: &[(&str, &str)]) -> CoreResult<String> {
        let mut url = self.base_url.clone();
        {
            let mut path = url.path_segments_mut().map_err(|_| {
                CoreError::InvalidArgument("Plugin baseUrl cannot be a base".into())
            })?;
            path.pop_if_empty();
            for seg in segments {
                path.push(seg);
            }
        }
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in query {
                pairs.append_pair(k, v);
            }
        }
        Ok(url.into())
    }

    fn send_json<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        url: String,
        body: Option<Value>,
    ) -> CoreResult<T> {
        let result = self.send_json_inner(method, url, body);
        if self.manifest.session_only {
            result.map_err(|_| {
                CoreError::Internal(format!(
                    "No se pudo consultar la fuente '{}'.",
                    self.manifest.id
                ))
            })
        } else {
            result
        }
    }

    fn send_json_inner<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        url: String,
        body: Option<Value>,
    ) -> CoreResult<T> {
        let token = self.bearer_token.clone();
        let plugin_id = self.manifest.id.clone();
        let payload = body
            .map(|v| {
                serde_json::to_vec(&v).map_err(|err| {
                    CoreError::Internal(format!(
                        "HTTP plugin '{plugin_id}' JSON encode error: {err}"
                    ))
                })
            })
            .transpose()?;

        let bytes = run_plugin_async(async move {
            let client = plugin_http_client()?;
            let mut req = client.request(method, &url);
            if let Some(tok) = token {
                req = req.bearer_auth(tok);
            }
            if let Some(raw) = payload {
                req = req.header(CONTENT_TYPE, "application/json").body(raw);
            }
            let resp = req.send().await.map_err(|err| {
                CoreError::Internal(format!("HTTP plugin '{plugin_id}' failed: {err}"))
            })?;
            let status = resp.status();
            if !status.is_success() {
                return Err(CoreError::Internal(format!(
                    "HTTP plugin '{plugin_id}' returned HTTP {}",
                    status.as_u16()
                )));
            }
            crate::http_util::body_limited(resp, MAX_RESPONSE_BYTES)
                .await
                .ok_or_else(|| {
                    CoreError::Internal(format!(
                        "HTTP plugin '{plugin_id}' response exceeded 4 MiB cap"
                    ))
                })
        })?;

        serde_json::from_slice::<T>(&bytes).map_err(|err| {
            CoreError::Internal(format!(
                "HTTP plugin '{}' returned invalid JSON: {err}",
                self.manifest.id
            ))
        })
    }
}

impl PluginProvider for HttpPluginAdapter {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn search(&self, query: &str, kind: &str, page: u32) -> CoreResult<PluginSearchResult> {
        let page_str = page.to_string();
        let url = self.endpoint(
            &["v1", "search"],
            &[("q", query), ("kind", kind), ("page", &page_str)],
        )?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn resolve_stream(&self, remote_id: &str, quality: Option<&str>) -> CoreResult<ResolvedStream> {
        let url = self.endpoint(&["v1", "streams", "resolve"], &[])?;
        let resolved: ResolvedStream = self.send_json(
            reqwest::Method::POST,
            url,
            Some(json!({ "remoteId": remote_id, "quality": quality })),
        )?;
        if !is_safe_stream_url(&resolved.url, self.manifest.allow_localhost) {
            return Err(CoreError::InvalidArgument(format!(
                "HTTP plugin '{}' resolved disallowed stream URL",
                self.manifest.id
            )));
        }
        Ok(resolved)
    }

    fn get_album(&self, remote_id: &str) -> CoreResult<PluginAlbumDetail> {
        let url = self.endpoint(&["v1", "albums", remote_id], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_playlist(&self, remote_id: &str) -> CoreResult<PluginPlaylistDetail> {
        let url = self.endpoint(&["v1", "playlists", remote_id], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn list_user_playlists(&self, page: u32) -> CoreResult<PluginPlaylistsPage> {
        let page_str = page.to_string();
        let url = self.endpoint(&["v1", "user", "playlists"], &[("page", &page_str)])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_likes(&self, page: u32) -> CoreResult<PluginTracksPage> {
        let page_str = page.to_string();
        let url = self.endpoint(&["v1", "user", "likes"], &[("page", &page_str)])?;
        self.send_json(reqwest::Method::GET, url, None)
    }
}
