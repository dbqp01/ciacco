//! Plugin manifest parsing, validation, host allowlist, and secret redaction helpers.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::contracts::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginRuntimeKind {
    #[default]
    Js,
    Http,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginServiceArtifact {
    pub url: String,
    pub sha256: String,
    /// Path relative to the installed service directory.
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginServiceSpec {
    pub artifacts: Vec<PluginServiceArtifact>,
    /// Relative path inside the installed service directory, or a bare
    /// executable name resolved through PATH.
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_service_startup_timeout_ms")]
    pub startup_timeout_ms: u64,
}

fn default_service_startup_timeout_ms() -> u64 {
    15_000
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginCapability {
    Home,
    Health,
    Lyrics,
    Search,
    ArtistTracks,
    Stream,
    Download,
    ImportPlaylists,
    ImportLikes,
    ImportSubscriptions,
    Auth,
}

impl PluginCapability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Health => "health",
            Self::Lyrics => "lyrics",
            Self::Search => "search",
            Self::ArtistTracks => "artist_tracks",
            Self::Stream => "stream",
            Self::Download => "download",
            Self::ImportPlaylists => "import_playlists",
            Self::ImportLikes => "import_likes",
            Self::ImportSubscriptions => "import_subscriptions",
            Self::Auth => "auth",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginConfigField {
    pub key: String,
    pub label: String,
    #[serde(rename = "type", default = "default_field_type")]
    pub field_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub secret: bool,
}

fn default_field_type() -> String {
    "string".to_string()
}

/// Presentation-only account requirements reviewed with the catalogue entry.
/// The host displays these strings but never interprets them as authorization.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginAccountRequirements {
    #[serde(default)]
    pub catalog: Option<String>,
    #[serde(default)]
    pub audio: Option<String>,
    #[serde(default)]
    pub lossless: Option<String>,
    #[serde(default)]
    pub import: Option<String>,
}

impl PluginAccountRequirements {
    fn validate(&self) -> CoreResult<()> {
        for (label, value) in [
            ("catalog", self.catalog.as_deref()),
            ("audio", self.audio.as_deref()),
            ("lossless", self.lossless.as_deref()),
            ("import", self.import.as_deref()),
        ] {
            if let Some(value) = value {
                let trimmed = value.trim();
                if trimmed.is_empty()
                    || trimmed.chars().count() > 240
                    || trimmed.chars().any(char::is_control)
                {
                    return Err(CoreError::InvalidArgument(format!(
                        "Plugin accountRequirements.{label} must be 1..=240 printable characters"
                    )));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    #[serde(default)]
    pub runtime: PluginRuntimeKind,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub capabilities: Vec<PluginCapability>,
    /// Optional presentation hint: the provider can deliver lossless audio.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lossless: bool,
    /// Provider content can be used only in the current app session.
    #[serde(default)]
    pub session_only: bool,
    #[serde(default)]
    pub allowed_domains: Vec<String>,
    #[serde(default)]
    pub allow_localhost: bool,
    #[serde(default)]
    pub config_schema: Vec<PluginConfigField>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    /// Optional presentation identity for source cards; never executable logic.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
    /// Reviewed account and plan requirements shown before installation.
    #[serde(default)]
    pub account_requirements: Option<PluginAccountRequirements>,
    /// External executable downloaded separately from the descriptor package.
    #[serde(default)]
    pub service: Option<PluginServiceSpec>,
    /// Experimental/opt-in plugins install disabled until the user enables them.
    #[serde(default = "default_true")]
    pub default_enabled: bool,
}

fn default_true() -> bool {
    true
}

impl PluginManifest {
    /// A temporary source must never become active just because it was installed
    /// or because its settings row is missing.
    pub(super) fn initially_enabled(&self) -> bool {
        self.default_enabled && !self.session_only
    }

    pub(super) fn same_access_as(&self, other: &Self) -> bool {
        fn domains(m: &PluginManifest) -> HashSet<String> {
            m.allowed_domains
                .iter()
                .map(|d| d.trim().to_ascii_lowercase())
                .collect()
        }
        self.id == other.id
            && self.runtime == other.runtime
            && self.api_version == other.api_version
            && self.endpoint == other.endpoint
            && self.session_only == other.session_only
            && self.allow_localhost == other.allow_localhost
            && self.service == other.service
            && self.secret_keys() == other.secret_keys()
            && domains(self) == domains(other)
            && self.capabilities.iter().collect::<HashSet<_>>()
                == other.capabilities.iter().collect::<HashSet<_>>()
    }

    pub fn validate(&self) -> CoreResult<()> {
        validate_plugin_id(&self.id)?;
        if self.name.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "Plugin manifest 'name' cannot be empty".into(),
            ));
        }
        if self.version.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "Plugin manifest 'version' cannot be empty".into(),
            ));
        }
        if self.api_version != 1 {
            return Err(CoreError::InvalidArgument(format!(
                "Unsupported plugin apiVersion {} (expected 1)",
                self.api_version
            )));
        }
        if self.runtime == PluginRuntimeKind::Js {
            validate_relative_entry(&self.entry)?;
        }
        if let Some(icon) = &self.icon {
            if icon.is_empty()
                || icon.len() > 32
                || !icon
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            {
                return Err(CoreError::InvalidArgument(
                    "Plugin icon must use 1..=32 lowercase letters, digits or '-'".into(),
                ));
            }
        }
        if let Some(color) = &self.accent_color {
            let hex = color.strip_prefix('#');
            if !hex.is_some_and(|h| {
                (h.len() == 6 || h.len() == 8) && h.bytes().all(|b| b.is_ascii_hexdigit())
            }) {
                return Err(CoreError::InvalidArgument(
                    "Plugin accentColor must be #RRGGBB or #RRGGBBAA".into(),
                ));
            }
        }
        if let Some(service) = &self.service {
            validate_service_spec(service)?;
        }
        if let Some(requirements) = &self.account_requirements {
            requirements.validate()?;
        }
        for domain in &self.allowed_domains {
            let trimmed = domain.trim();
            if trimmed.is_empty() || trimmed == "*" {
                return Err(CoreError::InvalidArgument(
                    "Plugin allowedDomains cannot contain empty entries or bare '*'".into(),
                ));
            }
            if let Some(rest) = trimmed.strip_prefix("*.") {
                if rest.is_empty() || rest.contains('*') {
                    return Err(CoreError::InvalidArgument(format!(
                        "Invalid wildcard domain '{domain}' in allowedDomains"
                    )));
                }
            } else if trimmed.contains('*') {
                return Err(CoreError::InvalidArgument(format!(
                    "Wildcards in allowedDomains must use '*.domain': '{domain}'"
                )));
            }
        }
        Ok(())
    }

    pub fn secret_keys(&self) -> HashSet<&str> {
        self.config_schema
            .iter()
            .filter(|f| f.secret)
            .map(|f| f.key.as_str())
            .collect()
    }
}

fn validate_service_spec(service: &PluginServiceSpec) -> CoreResult<()> {
    if service.artifacts.is_empty() {
        return Err(CoreError::InvalidArgument(
            "Managed service requires at least one artifact".into(),
        ));
    }
    if service.artifacts.len() > 16 {
        return Err(CoreError::InvalidArgument(
            "Managed service cannot declare more than 16 artifacts".into(),
        ));
    }
    if service.args.len() > 32
        || service
            .args
            .iter()
            .any(|arg| arg.len() > 1024 || arg.chars().any(char::is_control))
    {
        return Err(CoreError::InvalidArgument(
            "Managed service arguments are invalid".into(),
        ));
    }
    if !(500..=120_000).contains(&service.startup_timeout_ms) {
        return Err(CoreError::InvalidArgument(
            "Managed service startupTimeoutMs must be 500..=120000".into(),
        ));
    }
    let mut files = HashSet::new();
    for artifact in &service.artifacts {
        validate_relative_entry(&artifact.file)?;
        if !files.insert(artifact.file.replace('\\', "/")) {
            return Err(CoreError::InvalidArgument(format!(
                "Duplicate managed service artifact '{}'",
                artifact.file
            )));
        }
        if artifact.sha256.len() != 64 || !artifact.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(CoreError::InvalidArgument(
                "Managed service artifact requires a 64-character SHA-256".into(),
            ));
        }
        validate_artifact_url(&artifact.url)?;
    }
    let executable = service.executable.as_str();
    if executable.is_empty() {
        return Err(CoreError::InvalidArgument(
            "Managed service requires an executable".into(),
        ));
    }
    if executable.contains(['/', '\\', ':']) {
        validate_relative_entry(executable)?;
        let normalized = executable.replace('\\', "/");
        if !files.contains(&normalized) {
            return Err(CoreError::InvalidArgument(format!(
                "Managed service executable '{executable}' is not one of its artifacts"
            )));
        }
    } else if !executable
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(CoreError::InvalidArgument(
            "Managed service executable name is invalid".into(),
        ));
    }
    if !files.contains(&executable.replace('\\', "/")) {
        return Err(CoreError::InvalidArgument(format!(
            "Managed service executable '{executable}' must be one of its SHA-256-pinned artifacts"
        )));
    }
    Ok(())
}

fn validate_artifact_url(raw: &str) -> CoreResult<()> {
    let invalid = || {
        CoreError::InvalidArgument(
            "Managed service artifacts require a direct HTTPS URL (HTTP loopback only for local fixtures)"
                .into(),
        )
    };
    if raw.len() > 2048 || raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(invalid());
    }
    let url = reqwest::Url::parse(raw).map_err(|_| invalid())?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(invalid());
    }
    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
        && url.port().is_some()
        && url.scheme() == "http";
    if url.scheme() != "https" && !loopback {
        return Err(invalid());
    }
    Ok(())
}

pub fn validate_plugin_id(id: &str) -> CoreResult<()> {
    if id.is_empty() || id.len() > 64 {
        return Err(CoreError::InvalidArgument(
            "Plugin id must be 1..=64 characters".into(),
        ));
    }
    let valid = id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if !valid {
        return Err(CoreError::InvalidArgument(format!(
            "Invalid plugin id '{id}': only [a-z0-9_-] is permitted"
        )));
    }
    Ok(())
}

pub fn validate_relative_entry(entry: &str) -> CoreResult<()> {
    let trimmed = entry.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidArgument(
            "JS plugin manifest requires a non-empty 'entry' path".into(),
        ));
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
        return Err(CoreError::InvalidArgument(format!(
            "Plugin entry '{entry}' must be a relative path"
        )));
    }
    for segment in trimmed.split(['/', '\\']) {
        if segment == ".." || segment.is_empty() {
            return Err(CoreError::InvalidArgument(format!(
                "Plugin entry '{entry}' contains an invalid path segment"
            )));
        }
    }
    Ok(())
}

/// Validates an outbound plugin URL against scheme, localhost/LAN policy, and `allowedDomains`.
pub fn is_url_allowed(raw_url: &str, allowed_domains: &[String], allow_localhost: bool) -> bool {
    let Ok(parsed) = reqwest::Url::parse(raw_url) else {
        return false;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return false;
    }
    let Some(host_str) = parsed.host_str() else {
        return false;
    };
    let host = host_str
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();

    if is_local_or_private_host(&host) {
        return allow_localhost;
    }

    allowed_domains.iter().any(|pattern| {
        let pat = pattern.trim().to_ascii_lowercase();
        if pat.is_empty() || pat == "*" {
            return false;
        }
        if let Some(suffix) = pat.strip_prefix("*.") {
            host.len() > suffix.len()
                && host.ends_with(suffix)
                && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
        } else {
            host == pat
        }
    })
}

/// Validates a resolved audio stream URL (HTTP/HTTPS only; blocks localhost/private LAN unless allowed).
pub fn is_safe_stream_url(raw_url: &str, allow_localhost: bool) -> bool {
    let Ok(parsed) = reqwest::Url::parse(raw_url) else {
        return false;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return false;
    }
    let Some(host_str) = parsed.host_str() else {
        return false;
    };
    let host = host_str
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if is_local_or_private_host(&host) {
        return allow_localhost;
    }
    true
}

fn is_local_or_private_host(host: &str) -> bool {
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }
    let Ok(ip) = host.parse::<IpAddr>() else {
        return false;
    };
    match ip {
        IpAddr::V4(v4) => is_private_ipv4(v4),
        IpAddr::V6(v6) => is_private_ipv6(v6),
    }
}

fn is_private_ipv4(v4: Ipv4Addr) -> bool {
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_unspecified()
        || v4.is_broadcast()
        || v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1])
}

fn is_private_ipv6(v6: Ipv6Addr) -> bool {
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_private_ipv4(v4);
    }
    let seg0 = v6.segments()[0];
    v6.is_loopback()
        || v6.is_unspecified()
        || (seg0 & 0xfe00) == 0xfc00
        || (seg0 & 0xffc0) == 0xfe80
}

/// Returns a sanitized view of plugin config JSON where declared secrets are masked.
pub fn redact_config(manifest: &PluginManifest, raw_json: &str) -> Map<String, Value> {
    let secret_keys = manifest.secret_keys();
    let parsed: Map<String, Value> = serde_json::from_str(raw_json).unwrap_or_default();
    let mut masked = Map::with_capacity(parsed.len());
    for (k, v) in parsed {
        let lower = k.to_ascii_lowercase();
        let is_secret = secret_keys.contains(k.as_str())
            || lower.contains("token")
            || lower.contains("password")
            || lower.contains("secret")
            || lower.contains("cookie")
            || lower.contains("apikey");
        if is_secret {
            let configured = match &v {
                Value::Null => false,
                Value::String(s) => !s.is_empty(),
                _ => true,
            };
            masked.insert(
                k,
                if configured {
                    Value::String("********".to_string())
                } else {
                    Value::String(String::new())
                },
            );
        } else {
            masked.insert(k, v);
        }
    }
    masked
}
