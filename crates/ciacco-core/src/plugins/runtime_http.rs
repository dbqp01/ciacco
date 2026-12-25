//! HTTP/JSON adapter for external plugin daemons or sidecars (`"runtime": "http"`).
//!
//! Speaking the generic `/v1/*` contract over HTTP keeps process/license boundaries
//! clean so external connectors never link into `ciacco-core`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use reqwest::header::CONTENT_TYPE;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::contracts::{CoreError, CoreResult};
use crate::network::{run_optional, InternetLease};

#[path = "runtime_http_error.rs"]
mod error;
use error::{HttpFailure, HttpRequestError};

use super::manifest::{is_safe_stream_url, is_url_allowed, validate_plugin_id, PluginManifest};
use super::{
    plugin_http_client_for, run_plugin_async, PluginAlbumDetail, PluginArtistDetail,
    PluginArtistTracksPage, PluginAuthStatus, PluginHealth, PluginHomeFeed, PluginLyrics,
    PluginPlaylistDetail, PluginPlaylistsPage, PluginProvider, PluginRelated, PluginSearchResult,
    PluginSubscriptionsPage, PluginTracksPage, ResolvedStream,
};

/// JSON responses from a plugin sidecar are metadata only; cap the buffered body.
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub struct HttpPluginAdapter {
    manifest: PluginManifest,
    base_url: reqwest::Url,
    bearer_token: Option<String>,
    explicit_token: Option<String>,
    bundled_local_only: bool,
    bundled_token_root: Option<PathBuf>,
    internet: Option<InternetLease>,
    cooldown_scope: u64,
}

impl HttpPluginAdapter {
    pub fn new(manifest: PluginManifest, config: HashMap<String, Value>) -> CoreResult<Self> {
        Self::new_for_platform(manifest, config, cfg!(target_os = "android"))
    }

    fn new_for_platform(
        manifest: PluginManifest,
        config: HashMap<String, Value>,
        android: bool,
    ) -> CoreResult<Self> {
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

        let explicit_token = config
            .get("token")
            .or_else(|| config.get("bearerToken"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        // The Android application supervises its bundled bridge process and
        // publishes an exact-origin descriptor and credential in its private
        // profile. Never fall back to an old desktop endpoint/token.
        let bundled_local_only = android && manifest.id == "yt-music";
        if bundled_local_only
            && (manifest.service.is_some()
                || config.get("token").is_some_and(|v| !v.is_null())
                || config.get("bearerToken").is_some_and(|v| !v.is_null())
                || !sidecar_origin(&manifest, raw_base).is_some_and(|origin| {
                    origin == raw_base && origin.starts_with("http://127.0.0.1:")
                }))
        {
            return Err(bundled_bridge_unavailable());
        }
        // Never discover credentials using an untrusted plugin id alone.
        // Explicitly configured credentials retain precedence.
        // Bundled Android credentials must come from the explicit app profile
        // supplied by PluginManager, never an environment/home fallback.
        let token_root = (!bundled_local_only).then(auto_token_root).flatten();
        let bearer_token = discover_token(
            &manifest,
            raw_base,
            explicit_token.as_deref(),
            token_root.as_deref(),
        );
        let cooldown_scope = error::rate_scope(
            &manifest.id,
            &base_url,
            token_root.as_deref(),
            bearer_token.as_deref(),
        );

        Ok(Self {
            manifest,
            base_url,
            bearer_token,
            explicit_token,
            bundled_local_only,
            bundled_token_root: None,
            internet: None,
            cooldown_scope,
        })
    }

    pub(super) fn with_internet(mut self, internet: InternetLease) -> Self {
        self.internet = Some(internet);
        self
    }

    pub(super) fn with_token_root(mut self, root: PathBuf) -> Self {
        self.bearer_token = discover_token(
            &self.manifest,
            self.base_url.as_str(),
            self.explicit_token.as_deref(),
            Some(root.as_path()),
        );
        self.cooldown_scope = error::rate_scope(
            &self.manifest.id,
            &self.base_url,
            Some(&root),
            self.bearer_token.as_deref(),
        );
        if self.bundled_local_only {
            self.bundled_token_root = Some(root);
        }
        self
    }

    pub(super) fn check_bundled_credential(&self) -> CoreResult<()> {
        if !self.bundled_local_only {
            return Ok(());
        }
        let current = self.bundled_token_root.as_deref().and_then(|root| {
            discover_token(&self.manifest, self.base_url.as_str(), None, Some(root))
        });
        // Revalidate the mirror before each operation: removal or replacement
        // revokes an adapter created before shutdown or process restart.
        if current.is_none() || current != self.bearer_token {
            return Err(bundled_bridge_unavailable());
        }
        Ok(())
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
        self.send_json_inner(method, url, body)
            .map_err(|err| self.public_error(err))
    }

    fn public_error(&self, error: HttpRequestError) -> CoreError {
        if self.manifest.session_only {
            CoreError::Internal(format!(
                "No se pudo consultar la fuente '{}'.",
                self.manifest.id
            ))
        } else {
            error.into_core(&self.manifest.id)
        }
    }

    fn check_cooldown_for(&self, url: &str) -> Result<(), HttpRequestError> {
        // The public offline/cancellation contract has precedence over cached
        // rate limits; no existing InternetLease is revived by this guard.
        if let Some(lease) = &self.internet {
            lease.check()?;
        }
        self.check_bundled_credential()?;
        let control = reqwest::Url::parse(url).is_ok_and(|url| {
            [
                "/v1/health",
                "/v1/auth/status",
                "/v1/auth/device",
                "/v1/auth/logout",
            ]
            .iter()
            .any(|suffix| url.path().ends_with(suffix))
        });
        // Health and authentication are control-plane calls (often entirely
        // loopback/local); users must be able to inspect or disconnect them.
        if !control {
            if let Some(failure) = error::active_rate_limit(self.cooldown_scope) {
                return Err(HttpRequestError::Status(failure));
            }
        }
        Ok(())
    }

    fn note_http_failure(&self, failure: &HttpFailure) {
        error::note_rate_limit(self.cooldown_scope, failure);
    }

    fn send_json_inner<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        url: String,
        body: Option<Value>,
    ) -> Result<T, HttpRequestError> {
        self.check_cooldown_for(&url)?;
        let token = self.bearer_token.clone();
        let plugin_id = self.manifest.id.clone();
        let payload = body
            .map(|v| {
                serde_json::to_vec(&v).map_err(|_| {
                    CoreError::Internal(format!("HTTP plugin '{plugin_id}' JSON encode error"))
                })
            })
            .transpose()?;

        let local = matches!(self.base_url.host_str(), Some("127.0.0.1" | "[::1]"));
        let response = run_plugin_async(run_optional(self.internet.clone(), async move {
            let client = plugin_http_client_for(local)?;
            let mut req = client.request(method, &url);
            if let Some(tok) = token {
                req = req.bearer_auth(tok);
            }
            if let Some(raw) = payload {
                req = req.header(CONTENT_TYPE, "application/json").body(raw);
            }
            let resp = req
                .send()
                .await
                .map_err(|err| error::transport_error(&plugin_id, &err))?;
            let status = resp.status();
            if !status.is_success() {
                return Ok(Err(error::classify_response(resp).await));
            }
            let bytes = crate::http_util::body_limited(resp, MAX_RESPONSE_BYTES)
                .await
                .ok_or_else(|| {
                    CoreError::Internal(format!(
                        "HTTP plugin '{plugin_id}' response exceeded 4 MiB cap"
                    ))
                })?;
            Ok(Ok(bytes))
        }))?;
        let bytes = match response {
            Ok(bytes) => bytes,
            Err(failure) => {
                self.note_http_failure(&failure);
                return Err(HttpRequestError::Status(failure));
            }
        };

        serde_json::from_slice::<T>(&bytes).map_err(|_| {
            CoreError::Internal(format!(
                "HTTP plugin '{}' returned invalid JSON",
                self.manifest.id
            ))
            .into()
        })
    }
}

fn bundled_bridge_unavailable() -> CoreError {
    CoreError::Conflict(
        "El servicio local incluido no está disponible. Activa la fuente en Plugins.".into(),
    )
}

fn discover_token(
    manifest: &PluginManifest,
    raw_base: &str,
    explicit: Option<&str>,
    token_root: Option<&Path>,
) -> Option<String> {
    explicit.map(ToOwned::to_owned).or_else(|| {
        let origin = sidecar_origin(manifest, raw_base)?;
        read_sidecar_token_in(token_root?, &manifest.id, origin)
    })
}

impl HttpPluginAdapter {
    fn resolve_media(
        &self,
        remote_id: &str,
        quality: Option<&str>,
        fresh: bool,
    ) -> CoreResult<ResolvedStream> {
        let url = self.endpoint(&["v1", "streams", "resolve"], &[])?;
        let mut args = json!({ "remoteId": remote_id, "quality": quality });
        if fresh {
            args["forceRefresh"] = true.into();
        }
        let timing = crate::playback_timing::start();
        crate::playback_timing::mark(timing, "http_resolve_begin");
        let result = self.send_json(reqwest::Method::POST, url, Some(args));
        crate::playback_timing::mark(timing, "http_resolve_returned");
        let resolved: ResolvedStream = result?;
        if !is_safe_stream_url(&resolved.url, self.manifest.allow_localhost) {
            return Err(CoreError::InvalidArgument(format!(
                "HTTP plugin '{}' resolved disallowed stream URL",
                self.manifest.id
            )));
        }
        Ok(resolved)
    }
}

#[path = "runtime_http_home.rs"]
mod home;
#[path = "runtime_http_warmup.rs"]
mod warmup;

impl PluginProvider for HttpPluginAdapter {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn public_base_url(&self) -> Option<&str> {
        Some(self.base_url.as_str())
    }

    fn get_health(&self) -> CoreResult<PluginHealth> {
        let url = self.endpoint(&["v1", "health"], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_home(&self) -> CoreResult<PluginHomeFeed> {
        home::get_home(self)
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
        self.resolve_media(remote_id, quality, false)
    }

    fn warmup_stream(
        &self,
        remote_id: &str,
        quality: Option<&str>,
        current: super::PluginWarmupCurrent,
    ) -> CoreResult<super::PluginWarmupOutcome> {
        warmup::warmup(self, remote_id, quality, current)
    }

    fn resolve_stream_fresh(
        &self,
        remote_id: &str,
        quality: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        self.resolve_media(remote_id, quality, true)
    }

    fn get_album(&self, remote_id: &str) -> CoreResult<PluginAlbumDetail> {
        let url = self.endpoint(&["v1", "albums", remote_id], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_playlist(&self, remote_id: &str) -> CoreResult<PluginPlaylistDetail> {
        let url = self.endpoint(&["v1", "playlists", remote_id], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_artist(&self, remote_id: &str) -> CoreResult<PluginArtistDetail> {
        let url = self.endpoint(&["v1", "artists", remote_id], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_artist_tracks(&self, remote_id: &str, page: u32) -> CoreResult<PluginArtistTracksPage> {
        let page_str = page.to_string();
        let url = self.endpoint(
            &["v1", "artists", remote_id, "tracks"],
            &[("page", &page_str)],
        )?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_radio(&self, kind: &str, remote_id: &str, page: u32) -> CoreResult<PluginTracksPage> {
        let page_str = page.to_string();
        let url = self.endpoint(&["v1", "radio", kind, remote_id], &[("page", &page_str)])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_related(&self, remote_id: &str) -> CoreResult<PluginRelated> {
        let url = self.endpoint(&["v1", "related", remote_id], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_lyrics(&self, remote_id: &str) -> CoreResult<PluginLyrics> {
        let url = self.endpoint(&["v1", "lyrics", remote_id], &[])?;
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

    fn get_subscriptions(&self, page: u32) -> CoreResult<PluginSubscriptionsPage> {
        let page_str = page.to_string();
        let url = self.endpoint(&["v1", "user", "subscriptions"], &[("page", &page_str)])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn get_auth_status(&self) -> CoreResult<PluginAuthStatus> {
        let url = self.endpoint(&["v1", "auth", "status"], &[])?;
        self.send_json(reqwest::Method::GET, url, None)
    }

    fn begin_auth(&self) -> CoreResult<PluginAuthStatus> {
        let url = self.endpoint(&["v1", "auth", "device"], &[])?;
        self.send_json(reqwest::Method::POST, url, Some(json!({})))
    }

    fn logout_auth(&self) -> CoreResult<PluginAuthStatus> {
        let url = self.endpoint(&["v1", "auth", "logout"], &[])?;
        self.send_json(reqwest::Method::POST, url, Some(json!({})))
    }
}

/// Fallback root for local sidecars when no per-profile token root is supplied.
/// The profile normally uses `<app_data>/plugins`; `CIACCO_PLUGIN_TOKEN_DIR`
/// overrides the fallback for tests and custom installs.
fn auto_token_root() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("CIACCO_PLUGIN_TOKEN_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(local).join("ciacco").join("plugins"));
        }
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local").join("share"))
        })?;
    Some(base.join("ciacco").join("plugins"))
}

// Only a manifest explicitly declaring auth and a literal loopback origin
// (including the port) may discover a local credential. The configured base
// cannot redirect discovery to another host, port, scheme or path.
fn sidecar_origin<'a>(manifest: &'a PluginManifest, base: &str) -> Option<&'a str> {
    if !manifest.allow_localhost
        || !manifest
            .capabilities
            .contains(&super::PluginCapability::Auth)
    {
        return None;
    }
    let origin = manifest.endpoint.as_deref()?.trim().trim_end_matches('/');
    if origin != base.trim_end_matches('/') {
        return None;
    }
    let authority = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))?;
    let (host, port) = authority.rsplit_once(':')?;
    let number: u16 = port.parse().ok()?;
    if !matches!(host, "127.0.0.1" | "[::1]") || number == 0 || port != number.to_string() {
        return None;
    }
    Some(origin)
}

fn read_sidecar_token_in(root: &Path, plugin_id: &str, origin: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SidecarCredential {
        plugin_id: String,
        origin: String,
        token: String,
    }
    validate_plugin_id(plugin_id).ok()?;
    // A legacy unscoped 'token' file is never read or migrated.
    let path = root.join(plugin_id).join("sidecar.json");
    let metadata = std::fs::symlink_metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > 16 * 1024 {
        return None;
    }
    let record: SidecarCredential = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if record.plugin_id != plugin_id || record.origin != origin {
        return None;
    }
    let token = record.token.trim();
    (!token.is_empty() && !token.chars().any(char::is_control)).then(|| token.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_bundled_bridge_rejects_remote_or_stale_credentials_before_requests() {
        let origin = "http://127.0.0.1:47910";
        let manifest: PluginManifest = serde_json::from_value(json!({
            "id": "yt-music", "name": "Synthetic bundled fixture", "version": "1.0.0",
            "apiVersion": 1, "runtime": "http", "endpoint": origin,
            "capabilities": ["health", "auth", "search"], "allowLocalhost": true,
            "allowedDomains": ["example.invalid"]
        }))
        .unwrap();
        for config in [
            json!({"baseUrl": "https://example.invalid"}),
            json!({"baseUrl": "http://127.0.0.1:47911"}),
            json!({"baseUrl": "http://127.0.0.1:47910/path"}),
            json!({"baseUrl": "http://localhost:47910"}),
            json!({"token": "old-synthetic"}),
            json!({"bearerToken": "old-synthetic"}),
        ] {
            let config = serde_json::from_value(config).unwrap();
            assert!(HttpPluginAdapter::new_for_platform(manifest.clone(), config, true).is_err());
        }
        let config = HashMap::from([("baseUrl".into(), json!("https://example.invalid"))]);
        assert!(
            HttpPluginAdapter::new_for_platform(manifest.clone(), config.clone(), false).is_ok()
        );
        let mut other = manifest.clone();
        other.id = "other-fixture".into();
        assert!(HttpPluginAdapter::new_for_platform(other, config, true).is_ok());

        let root = std::env::temp_dir().join(format!(
            "ciacco-android-sidecar-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let dir = root.join("yt-music");
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("sidecar.json");
        let adapter = HttpPluginAdapter::new_for_platform(manifest, HashMap::new(), true).unwrap();
        let health = format!("{origin}/v1/health");
        assert!(adapter.check_cooldown_for(&health).is_err());
        let write_token = |token: &str| {
            std::fs::write(
                &path,
                serde_json::to_vec(&json!({
                    "pluginId": "yt-music", "origin": origin, "token": token
                }))
                .unwrap(),
            )
            .unwrap();
        };
        write_token("synthetic-first");
        let adapter = adapter.with_token_root(root.clone());
        assert!(adapter.check_cooldown_for(&health).is_ok());
        write_token("synthetic-replacement");
        assert!(adapter.check_cooldown_for(&health).is_err());
        std::fs::remove_file(&path).unwrap();
        assert!(adapter.check_cooldown_for(&health).is_err());
        std::fs::remove_dir(&dir).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }

    #[test]
    fn sidecar_discovery_needs_an_explicit_matching_loopback_origin() {
        let mut manifest: PluginManifest = serde_json::from_value(json!({
            "id": "fixture",
            "name": "Synthetic fixture",
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "http",
            "endpoint": "http://127.0.0.1:7181",
            "capabilities": ["auth", "search"],
            "allowLocalhost": true
        }))
        .unwrap();
        let origin = "http://127.0.0.1:7181";
        assert_eq!(sidecar_origin(&manifest, origin), Some(origin));
        for alternate in [
            "http://127.0.0.1:7182",
            "https://127.0.0.1:7181",
            "http://localhost:7181",
            "http://192.168.1.2:7181",
            "https://example.invalid:7181",
            "http://127.0.0.1:7181/path",
        ] {
            assert!(sidecar_origin(&manifest, alternate).is_none());
        }
        manifest.endpoint = Some("https://example.invalid:7181".into());
        assert!(sidecar_origin(&manifest, "https://example.invalid:7181").is_none());
        manifest.endpoint = Some(origin.into());
        manifest.allow_localhost = false;
        assert!(sidecar_origin(&manifest, origin).is_none());
        manifest.allow_localhost = true;
        manifest.capabilities.clear();
        assert!(sidecar_origin(&manifest, origin).is_none());
        let explicit = HttpPluginAdapter::new(
            manifest,
            HashMap::from([("bearerToken".to_string(), json!("synthetic"))]),
        )
        .unwrap();
        assert!(explicit.bearer_token.as_deref() == Some("synthetic"));
    }

    #[test]
    fn sidecar_file_must_bind_both_provider_and_origin() {
        let root = std::env::temp_dir().join(format!(
            "ciacco-plugin-credential-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir = root.join("fixture");
        std::fs::create_dir_all(&dir).unwrap();
        let origin = "http://127.0.0.1:7181";
        std::fs::write(dir.join("token"), "unscoped-fixture").unwrap();
        assert!(read_sidecar_token_in(&root, "fixture", origin).is_none());
        for id in ["different", "fixture"] {
            let record = json!({"pluginId": id, "origin": origin, "token": "synthetic"});
            std::fs::write(
                dir.join("sidecar.json"),
                serde_json::to_vec(&record).unwrap(),
            )
            .unwrap();
            assert_eq!(
                read_sidecar_token_in(&root, "fixture", origin).is_some(),
                id == "fixture"
            );
        }
        assert!(read_sidecar_token_in(&root, "fixture", "http://127.0.0.1:7182").is_none());
        assert!(read_sidecar_token_in(&root, "../fixture", origin).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
