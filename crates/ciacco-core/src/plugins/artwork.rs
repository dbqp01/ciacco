//! Core-owned public remote artwork cache. Presentation clients receive a
//! local image file, not an HTTP endpoint, token or remote response body.
//!
//! Keys for the YT Music public artwork proxy are based on its content ID
//! and format version, not its ephemeral loopback port. Other public images
//! use the canonical HTTPS URI. No signed URL, authorization header or
//! private metadata is persisted. The directory is scoped to one app profile.

use std::collections::HashMap;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{Cursor, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE};
use reqwest::{Client, Url};
use sha2::{Digest, Sha256};

use crate::contracts::{CoreError, CoreResult};
use crate::http_util::body_limited;
use crate::network::InternetLease;
use crate::CiaccoCore;

use super::{
    allowed_public_origin, catalog_artwork_for, is_url_allowed, PluginCapability, PluginManager,
    PluginRuntimeKind,
};

const MAX_ENTRIES: usize = 2048;
const MAX_DISK_BYTES: u64 = 256 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(6);
const FAIL_COOLDOWN: Duration = Duration::from_secs(2);
const STRIPES: usize = 32;
const DOWNLOAD_SLOTS: usize = 4;
const BRIDGE: &str = "yt-music";

fn invalid() -> CoreError {
    CoreError::InvalidArgument("Origen de portada no permitido".into())
}

fn unavailable() -> CoreError {
    CoreError::NotFound("Portada remota no disponible".into())
}

#[derive(Clone, Debug)]
enum Source {
    Bridge(String),
    Public(Url),
}

#[derive(Clone)]
struct ArtworkRequest {
    source: Source,
    provider: Option<String>,
    key: String,
}

fn strict_origin(raw: &str) -> Option<(&str, &str)> {
    let prefix = ["http://127.0.0.1:", "http://[::1]:"]
        .into_iter()
        .find(|prefix| raw.starts_with(prefix))?;
    let rest = raw.strip_prefix(prefix)?;
    let (port, route) = rest.split_once('/').unwrap_or((rest, ""));
    let parsed: u16 = port.parse().ok()?;
    if parsed == 0 || port != parsed.to_string() {
        return None;
    }
    Some((&raw[..prefix.len() + port.len()], route))
}

/// Exact public artwork route, never an arbitrary loopback path. Retain the
/// path/version only; accepting alternate textual IPs, fragments, escaped
/// IDs or arbitrary query parameters could turn this into a localhost probe.
pub(super) fn bridge_route(raw: &str) -> Option<&str> {
    let (origin, route) = strict_origin(raw)?;
    let tail = route.strip_prefix("v1/artwork/")?;
    let (id, query) = tail
        .split_once('?')
        .map_or((tail, None), |(a, b)| (a, Some(b)));
    if id.len() != 17
        || !id.starts_with('a')
        || !id.as_bytes()[1..]
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
    {
        return None;
    }
    if let Some(query) = query {
        let version = query.strip_prefix("v=")?;
        if version.len() > 4
            || version.is_empty()
            || version.starts_with('0')
            || !version.as_bytes().iter().all(u8::is_ascii_digit)
        {
            return None;
        }
    }
    Some(&raw[origin.len()..])
}

pub(super) fn rebind_bridge_artwork(raw: &str, configured_origin: &Url) -> Option<String> {
    let route = bridge_route(raw)?;
    let base = configured_origin.as_str().trim_end_matches('/');
    let (origin, path) = strict_origin(base)?;
    if origin != base || !path.is_empty() {
        return None;
    }
    Some(format!("{origin}{route}"))
}

fn digest(source: &str) -> String {
    format!("{:x}", Sha256::digest(source.as_bytes()))
}

fn bridge_key(route: &str) -> String {
    digest(&format!("public-art-v1:{BRIDGE}:{route}"))
}

fn https_key(url: &Url) -> String {
    digest(&format!("public-https-v1:{url}"))
}

/// Pure normalization shared by active playback and the artwork resolver.
/// This is only a logical key: domain/provider authorization and DNS checks
/// still occur inside the cache resolver before any network activity.
pub(crate) fn logical_remote_artwork_key(raw: &str) -> Option<String> {
    if raw.len() > 4096 || raw.is_empty() || raw.chars().any(char::is_control) {
        return None;
    }
    if let Some(route) = bridge_route(raw) {
        return Some(bridge_key(route));
    }
    public_https(raw).as_ref().map(https_key)
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    // Reject non-public, multicast, documentation, special-use, link-local,
    // carrier and transition ranges rather than relying on a hostname only.
    !(a == 0
        || a == 10
        || a == 127
        || a >= 224
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && (b == 168 || (b == 0 && matches!(c, 0 | 2)) || (b == 88 && c == 99)))
        || (a == 198 && (matches!(b, 18 | 19) || (b == 51 && c == 100)))
        || (a == 203 && b == 0 && c == 113))
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return public_v4(mapped);
    }
    let [a, b, _, _, _, _, _, _] = ip.segments();
    (a & 0xe000) == 0x2000
        && a != 0x2002
        && a != 0x3fff
        && !(a == 0x2001 && (b < 0x0200 || b == 0x0db8))
}

fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

fn public_https(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() != Some(443)
        || url.query_pairs().any(|(key, value)| {
            !matches!(
                key.as_ref(),
                "w" | "h"
                    | "width"
                    | "height"
                    | "size"
                    | "quality"
                    | "fit"
                    | "format"
                    | "crop"
                    | "v"
            ) || value.len() > 64
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    {
        return None;
    }
    let host = url.host_str()?;
    if host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() {
        return None;
    }
    Some(url)
}

impl ArtworkRequest {
    fn classify(plugins: &PluginManager, raw: &str) -> CoreResult<Self> {
        if raw.len() > 4096 || raw.is_empty() || raw.chars().any(char::is_control) {
            return Err(invalid());
        }
        if let Some(route) = bridge_route(raw) {
            let info = plugins.get_plugin(BRIDGE)?;
            if info.manifest.session_only
                || !info.manifest.allow_localhost
                || info.manifest.runtime != PluginRuntimeKind::Http
                || !info
                    .manifest
                    .capabilities
                    .contains(&PluginCapability::Search)
            {
                return Err(invalid());
            }
            return Ok(Self {
                source: Source::Bridge(route.to_string()),
                provider: Some(BRIDGE.into()),
                key: bridge_key(route),
            });
        }
        let url = public_https(raw).ok_or_else(invalid)?;
        // The built-in artist evidence service already authorizes these
        // exact public portrait routes; do not regress them when no plugin
        // is installed. The same strict HTTPS/DNS and image bounds apply.
        if crate::integrations::artist_info::public_portrait_url(url.as_str()) {
            return Ok(Self {
                key: https_key(&url),
                source: Source::Public(url),
                provider: None,
            });
        }

        // A URL-only renderer contract cannot distinguish session-only
        // provenance for shared CDN origins. Fail closed if any installed
        // session-only provider claims this origin. Installed providers can
        // identify a previously cached public image, even during offline
        // sidecar shutdown; target() independently authorizes a network miss.
        let mut provider = None;
        let mut enabled_provider = None;
        for info in plugins.list_plugins()? {
            if !is_url_allowed(url.as_str(), &info.manifest.allowed_domains, false) {
                continue;
            }
            if info.manifest.session_only {
                return Err(invalid());
            }
            let mut candidate = Some(url.to_string());
            catalog_artwork_for(&info.manifest, None, &mut candidate);
            if candidate.is_some() && catalogue_capability(&info.manifest).is_some() {
                if info.enabled && enabled_provider.is_none() {
                    enabled_provider = Some(info.manifest.id.clone());
                }
                if provider.is_none() {
                    provider = Some(info.manifest.id);
                }
            }
        }
        let provider = enabled_provider.or(provider).ok_or_else(invalid)?;
        Ok(Self {
            key: https_key(&url),
            source: Source::Public(url),
            provider: Some(provider),
        })
    }

    fn target(&self, plugins: &PluginManager) -> CoreResult<(Url, bool)> {
        let Some(provider) = self.provider.as_deref() else {
            if let Source::Public(url) = &self.source {
                if crate::integrations::artist_info::public_portrait_url(url.as_str()) {
                    return Ok((url.clone(), false));
                }
            }
            return Err(invalid());
        };
        let current = plugins.get_plugin(provider)?;
        let capability = catalogue_capability(&current.manifest).ok_or_else(invalid)?;
        // Do not start an otherwise stopped managed service for a card
        // thumbnail; provider lifecycle remains owned by the host settings.
        let authorized = plugins.authorize_operation(provider, capability, false)?;
        let manifest = &authorized.manifest;
        if manifest.session_only {
            return Err(invalid());
        }
        match &self.source {
            Source::Bridge(route) => {
                let origin =
                    allowed_public_origin(manifest, authorized.configured_base_url().as_deref())
                        .ok_or_else(invalid)?;
                let fake = format!("http://127.0.0.1:1{route}");
                let current_url = rebind_bridge_artwork(&fake, &origin).ok_or_else(invalid)?;
                // On Android the adapter verifies the published descriptor +
                // matching sidecar credential, and rejects stale/explicit
                // connections. It never sends that credential to the art route.
                #[cfg(target_os = "android")]
                {
                    let config = authorized
                        .state
                        .as_ref()
                        .and_then(|state| serde_json::from_str(&state.config_json).ok())
                        .unwrap_or_default();
                    super::runtime_http::HttpPluginAdapter::new(manifest.clone(), config)?
                        .with_token_root(authorized.token_root.clone())
                        .check_bundled_credential()?;
                }
                Ok((Url::parse(&current_url).map_err(|_| invalid())?, true))
            }
            Source::Public(url) => {
                let mut candidate = Some(url.to_string());
                catalog_artwork_for(manifest, None, &mut candidate);
                if candidate.is_none()
                    || !is_url_allowed(url.as_str(), &manifest.allowed_domains, false)
                {
                    return Err(invalid());
                }
                Ok((
                    url.clone(),
                    manifest.capabilities.contains(&PluginCapability::Auth),
                ))
            }
        }
    }
}

fn catalogue_capability(manifest: &super::PluginManifest) -> Option<PluginCapability> {
    [PluginCapability::Search, PluginCapability::Home]
        .into_iter()
        .find(|c| manifest.capabilities.contains(c))
}

struct PublicDns;
impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses: Vec<_> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            if addresses.is_empty() || addresses.iter().any(|a| !public_ip(a.ip())) {
                return Err(std::io::Error::other("Non-public artwork host").into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn artwork_client(loopback: bool) -> CoreResult<&'static Client> {
    static PUBLIC: OnceLock<Result<Client, String>> = OnceLock::new();
    static LOOPBACK: OnceLock<Result<Client, String>> = OnceLock::new();
    let slot = if loopback { &LOOPBACK } else { &PUBLIC };
    slot.get_or_init(|| {
        let builder = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(FETCH_TIMEOUT)
            .pool_max_idle_per_host(4)
            .user_agent(concat!(
                "Ciacco/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/dbqp01/ciacco)"
            ));
        let builder = if loopback {
            builder
        } else {
            builder.dns_resolver(Arc::new(PublicDns))
        };
        builder
            .build()
            .map_err(|_| "Cliente de portadas no disponible".into())
    })
    .as_ref()
    .map_err(|s| CoreError::Internal(s.clone()))
}

struct ImageBytes {
    data: Vec<u8>,
    extension: &'static str,
}

enum FetchFailure {
    Retry,
    Unavailable,
}

async fn fetch_image(url: Url, require_public: bool) -> Result<ImageBytes, FetchFailure> {
    let loopback = url.scheme() == "http";
    let client = artwork_client(loopback).map_err(|_| FetchFailure::Unavailable)?;
    let response = client
        .get(url)
        .header(
            ACCEPT,
            "image/jpeg,image/png,image/webp,image/gif,image/bmp",
        )
        .send()
        .await
        .map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                FetchFailure::Retry
            } else {
                FetchFailure::Unavailable
            }
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(if matches!(status.as_u16(), 502..=504) {
            FetchFailure::Retry
        } else {
            FetchFailure::Unavailable
        });
    }
    if status != reqwest::StatusCode::OK {
        return Err(FetchFailure::Unavailable);
    }
    let mut public = false;
    for value in response.headers().get_all(CACHE_CONTROL) {
        let value = value.to_str().map_err(|_| FetchFailure::Unavailable)?;
        for directive in value.split(',') {
            let name = directive.trim().split('=').next().unwrap_or("");
            if name.eq_ignore_ascii_case("private")
                || name.eq_ignore_ascii_case("no-store")
                || name.eq_ignore_ascii_case("no-cache")
            {
                return Err(FetchFailure::Unavailable);
            }
            public |= name.eq_ignore_ascii_case("public");
        }
    }
    if require_public && !public {
        return Err(FetchFailure::Unavailable);
    }
    let mime = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let data = body_limited(response, MAX_IMAGE_BYTES)
        .await
        .ok_or(FetchFailure::Unavailable)?;
    // Validate full compressed payload, not merely the dimensions. Only one
    // complete decode is admitted at a time per process and it runs outside
    // the shared plugin I/O runtime. Preserve the original image bytes.
    static VALIDATOR: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
    let slot = VALIDATOR
        .get_or_init(|| Arc::new(tokio::sync::Semaphore::new(1)))
        .clone();
    let permit = slot
        .acquire_owned()
        .await
        .map_err(|_| FetchFailure::Unavailable)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let extension = validate_image(&data, &mime).ok_or(FetchFailure::Unavailable)?;
        Ok(ImageBytes { data, extension })
    })
    .await
    .map_err(|_| FetchFailure::Unavailable)?
}

fn validate_image(data: &[u8], mime: &str) -> Option<&'static str> {
    use image::ImageFormat;
    let format = image::guess_format(data).ok()?;
    let ext = match (format, mime) {
        (ImageFormat::Jpeg, "image/jpeg" | "image/jpg") => "jpg",
        (ImageFormat::Png, "image/png") => "png",
        (ImageFormat::WebP, "image/webp") => "webp",
        (ImageFormat::Gif, "image/gif") => "gif",
        (ImageFormat::Bmp, "image/bmp") => "bmp",
        _ => return None,
    };
    let (w, h) = image::ImageReader::with_format(Cursor::new(data), format)
        .into_dimensions()
        .ok()?;
    if w == 0 || h == 0 || w > 8192 || h > 8192 || u64::from(w) * u64::from(h) > 16_777_216 {
        return None;
    }
    // Strict width/height and pixel-area bounds, plus the image library's
    // best-effort allocation ceiling. This uncached validation discards its
    // pixels immediately, never resizing or re-encoding the valid source.
    let mut reader = image::ImageReader::with_format(Cursor::new(data), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()?;
    Some(ext)
}

#[derive(Clone)]
struct DiskEntry {
    path: PathBuf,
    bytes: u64,
    used: SystemTime,
}

#[derive(Default)]
struct DiskIndex {
    entries: HashMap<String, DiskEntry>,
    bytes: u64,
}

struct Stripe {
    failed: Option<(String, u64, Instant)>,
}

pub(crate) struct ArtworkCache {
    root: PathBuf,
    disk: Mutex<()>,
    initialized: AtomicBool,
    stripes: [Mutex<Stripe>; STRIPES],
    budget: Arc<tokio::sync::Semaphore>,
    max_entries: usize,
    max_bytes: u64,
}

impl ArtworkCache {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self::with_limits(root, MAX_ENTRIES, MAX_DISK_BYTES)
    }

    fn with_limits(root: PathBuf, max_entries: usize, max_bytes: u64) -> Self {
        Self {
            root,
            disk: Mutex::new(()),
            initialized: AtomicBool::new(false),
            stripes: std::array::from_fn(|_| Mutex::new(Stripe { failed: None })),
            budget: Arc::new(tokio::sync::Semaphore::new(DOWNLOAD_SLOTS)),
            max_entries,
            max_bytes,
        }
    }

    pub(crate) fn resolve(&self, plugins: &PluginManager, raw: &str) -> CoreResult<PathBuf> {
        let request = ArtworkRequest::classify(plugins, raw)?;
        if let Some(path) = self.hit(&request.key)? {
            return Ok(path);
        }
        let lease = plugins.settings.internet().lease()?;
        let stripe_index = usize::from_str_radix(&request.key[..2], 16).unwrap_or(0) % STRIPES;
        let mut stripe = self.stripes[stripe_index]
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        // Cross-process single-flight as well: fixed lock files, never
        // unbounded lock-per-key state. Disk locks are not held over network.
        lease.check()?;
        let _fetch = self.lock_file(&format!(".fetch-{stripe_index:02}.lock"))?;
        if let Some(path) = self.hit(&request.key)? {
            return Ok(path);
        }
        lease.check()?;
        if stripe.failed.as_ref().is_some_and(|(key, epoch, at)| {
            key == &request.key
                && *epoch == plugins.artist_source_epoch()
                && at.elapsed() < FAIL_COOLDOWN
        }) {
            return Err(unavailable());
        }
        let result = self.fetch_and_store(plugins, &request, &lease);
        if result.is_err() && plugins.settings.internet().enabled() {
            stripe.failed = Some((request.key, plugins.artist_source_epoch(), Instant::now()));
        } else {
            stripe.failed = None;
        }
        result
    }

    fn fetch_and_store(
        &self,
        plugins: &PluginManager,
        request: &ArtworkRequest,
        lease: &InternetLease,
    ) -> CoreResult<PathBuf> {
        // The original lease must remain current across both attempts. Turning
        // Internet off, even briefly, cancels the whole request.
        for attempt in 0..2 {
            let epoch = plugins.artist_source_epoch();
            let (url, public) = request.target(plugins)?;
            if !plugins.artist_source_epoch_current(epoch) {
                continue;
            }
            let governor = self.budget.clone();
            let network_lease = lease.clone();
            let result = super::run_plugin_async(async move {
                network_lease
                    .run(async move {
                        let _permit = governor.acquire().await.map_err(|_| unavailable())?;
                        Ok(fetch_image(url, public).await)
                    })
                    .await?
            })?;
            lease.check()?;
            if !plugins.artist_source_epoch_current(epoch) {
                // Origin/account was replaced while fetching. Resolve a fresh
                // origin, never commit bytes from the obsolete request.
                continue;
            }
            match result {
                Ok(image) => {
                    if !plugins.artist_source_epoch_current(epoch) {
                        return Err(unavailable());
                    }
                    return self.store(&request.key, image, lease, || {
                        plugins.artist_source_epoch_current(epoch)
                    });
                }
                Err(FetchFailure::Retry) if attempt == 0 => {}
                Err(_) => return Err(unavailable()),
            }
        }
        Err(unavailable())
    }

    fn ensure_directory(&self) -> CoreResult<()> {
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        match builder.create(&self.root) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
        let metadata = fs::symlink_metadata(&self.root)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(invalid());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o777 != 0o700 {
                fs::set_permissions(&self.root, fs::Permissions::from_mode(0o700))?;
            }
        }
        // Windows app data inherits the platform-supplied private profile ACL.
        Ok(())
    }

    fn lock_file(&self, name: &str) -> CoreResult<File> {
        let path = self.root.join(name);
        if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file() || m.file_type().is_symlink()) {
            return Err(invalid());
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(path)?;
        file.lock()?;
        Ok(file)
    }

    /// All process instances cooperate on one private disk lock. The actual
    /// directory is rescanned on writes (not hot hits), so independent core
    /// instances cannot each believe they own the entire LRU byte budget.
    fn disk_lock(&self) -> CoreResult<File> {
        self.ensure_directory()?;
        let file = self.lock_file(".artwork.lock")?;
        if !self.initialized.load(Ordering::Relaxed) {
            let mut index = self.load_index()?;
            self.make_room(&mut index, 0, 0)?;
            self.initialized.store(true, Ordering::Relaxed);
        }
        Ok(file)
    }

    fn load_index(&self) -> CoreResult<DiskIndex> {
        let mut loaded = DiskIndex::default();
        for file in fs::read_dir(&self.root)? {
            let file = file?;
            let path = file.path();
            let metadata = fs::symlink_metadata(&path)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                continue;
            }
            if path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| {
                    name.strip_prefix(".artwork-")
                        .and_then(|s| s.strip_suffix(".tmp"))
                        .is_some_and(|hex| {
                            !hex.is_empty()
                                && hex.len() <= 32
                                && hex.bytes().all(|b| b.is_ascii_hexdigit())
                        })
                })
            {
                // Every writer holds the same disk lock from creation to
                // rename. Only abandoned temporary files can be seen here.
                fs::remove_file(path)?;
                continue;
            }
            let Some(key) = cache_filename(&path) else {
                continue;
            };
            if metadata.len() == 0 || metadata.len() > MAX_IMAGE_BYTES as u64 {
                fs::remove_file(path)?;
                continue;
            }
            if loaded.entries.contains_key(key) {
                fs::remove_file(path)?;
                continue;
            }
            loaded.bytes = loaded.bytes.saturating_add(metadata.len());
            loaded.entries.insert(
                key.to_string(),
                DiskEntry {
                    path,
                    bytes: metadata.len(),
                    used: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                },
            );
        }
        Ok(loaded)
    }

    fn hit(&self, key: &str) -> CoreResult<Option<PathBuf>> {
        let _local = self.disk.lock().unwrap_or_else(|p| p.into_inner());
        let _disk = self.disk_lock()?;
        for ext in ["jpg", "png", "webp", "gif", "bmp"] {
            let path = self.root.join(format!("{key}.{ext}"));
            if !fs::symlink_metadata(&path).is_ok_and(|m| {
                m.is_file()
                    && !m.file_type().is_symlink()
                    && m.len() > 0
                    && m.len() <= MAX_IMAGE_BYTES as u64
            }) {
                continue;
            }
            // Persist LRU touch in image mtime instead of rewriting a manifest.
            if let Ok(file) = OpenOptions::new().write(true).open(&path) {
                let _ = file.set_times(FileTimes::new().set_modified(SystemTime::now()));
            }
            return Ok(Some(path));
        }
        Ok(None)
    }

    fn make_room(&self, index: &mut DiskIndex, bytes: u64, entries: usize) -> CoreResult<()> {
        if bytes > self.max_bytes || entries > self.max_entries {
            return Err(unavailable());
        }
        while index.entries.len().saturating_add(entries) > self.max_entries
            || index.bytes.saturating_add(bytes) > self.max_bytes
        {
            let (key, entry) = index
                .entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .ok_or_else(unavailable)?;
            let key = key.clone();
            match fs::remove_file(&entry.path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            index.bytes = index.bytes.saturating_sub(entry.bytes);
            index.entries.remove(&key);
        }
        Ok(())
    }

    fn store(
        &self,
        key: &str,
        image: ImageBytes,
        lease: &InternetLease,
        still_current: impl Fn() -> bool,
    ) -> CoreResult<PathBuf> {
        let _local = self.disk.lock().unwrap_or_else(|p| p.into_inner());
        let _disk = self.disk_lock()?;
        let mut index = self.load_index()?;
        self.make_room(&mut index, 0, 0)?;
        if let Some(entry) = index.entries.get(key) {
            return Ok(entry.path.clone());
        }
        lease.check()?;
        if !still_current() {
            return Err(unavailable());
        }
        let bytes = image.data.len() as u64;
        self.make_room(&mut index, bytes, 1)?;
        let path = self.root.join(format!("{key}.{}", image.extension));
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| unavailable())?;
        let tmp = self
            .root
            .join(format!(".artwork-{:x}.tmp", u128::from_ne_bytes(random)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let result = (|| -> CoreResult<()> {
            let mut file: File = options.open(&tmp)?;
            file.write_all(&image.data)?;
            file.sync_all()?;
            drop(file);
            lease.check()?;
            if !still_current() {
                return Err(unavailable());
            }
            fs::rename(&tmp, &path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
        if !still_current() || lease.check().is_err() {
            let _ = fs::remove_file(&path);
            return Err(unavailable());
        }
        Ok(path)
    }
}

fn cache_filename(path: &Path) -> Option<&str> {
    let stem = path.file_stem()?.to_str()?;
    let extension = path.extension()?.to_str()?;
    (stem.len() == 64
        && stem
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && matches!(extension, "jpg" | "png" | "webp" | "gif" | "bmp"))
    .then_some(stem)
}

impl CiaccoCore {
    /// Remote public artwork, resolved into the profile's bounded disk cache.
    /// Call from a worker, not a UI or real-time audio thread; cache misses
    /// may block for bounded network I/O. Hits need no Internet permission.
    pub fn remote_artwork_path(&self, artwork_url: &str) -> CoreResult<PathBuf> {
        self.remote_artwork.resolve(&self.plugins, artwork_url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::{AppPaths, CoreBootConfig, NullEventSink, SettingsPatch};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Barrier;

    struct TempCleanup(PathBuf);
    impl Drop for TempCleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Fixture {
        core: Arc<CiaccoCore>,
        root: PathBuf,
        _cleanup: TempCleanup,
    }
    impl Fixture {
        fn new() -> Self {
            let mut nonce = [0u8; 8];
            getrandom::fill(&mut nonce).unwrap();
            let root = std::env::temp_dir()
                .join(format!("ciacco-artwork-{:x}", u64::from_ne_bytes(nonce)));
            let core = CiaccoCore::boot(
                AppPaths::from_root(root.join("data"), root.join("lists")),
                CoreBootConfig {
                    enable_audio: false,
                    enable_agent_api: false,
                    enable_sync: false,
                },
                Arc::new(NullEventSink),
            )
            .unwrap();
            Self {
                core,
                _cleanup: TempCleanup(root.clone()),
                root,
            }
        }
        fn activate(&self, origin: &str) {
            let plugin = self.root.join("fixture-manifest");
            fs::create_dir_all(&plugin).unwrap();
            let manifest = serde_json::json!({
                "id":"yt-music", "name":"Synthetic public artwork fixture",
                "version":"1.0.0","apiVersion":1,"runtime":"http",
                "endpoint":origin, "capabilities":["health","search","auth"],
                "allowLocalhost":true,"defaultEnabled":true
            });
            fs::write(
                plugin.join("manifest.json"),
                serde_json::to_vec(&manifest).unwrap(),
            )
            .unwrap();
            self.core.plugins.install_from_dir(&plugin).unwrap();
            fs::write(self.core.paths.plugins_dir().join(BRIDGE).join("sidecar.json"),
                serde_json::to_vec(&serde_json::json!({"pluginId":BRIDGE,"origin":origin,"token":"synthetic-fixture"})).unwrap()).unwrap();
            self.core
                .plugins
                .set_config(BRIDGE, serde_json::json!({"baseUrl":origin}), Some(true))
                .unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            self.core.shutdown();
        }
    }

    fn png(color: u8) -> Vec<u8> {
        let mut data = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            2,
            2,
            image::Rgb([color, 1, 2]),
        ))
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
        data.into_inner()
    }
    fn image_headers() -> Vec<(String, String)> {
        vec![
            ("Content-Type".into(), "image/png".into()),
            (
                "Cache-Control".into(),
                "public, max-age=604800, immutable".into(),
            ),
        ]
    }

    const ROUTE: &str = "/v1/artwork/a0123456789abcdef?v=2";
    const ROUTE_B: &str = "/v1/artwork/affffffffffffffff?v=2";
    fn prior_url() -> String {
        format!("http://127.0.0.1:9{ROUTE}")
    }

    #[test]
    fn art_cache_single_flight_port_restart_and_offline_disk_hit() {
        let f = Fixture::new();
        let calls = Arc::new(AtomicU64::new(0));
        let count = calls.clone();
        let server = super::super::spawn_test_server(move |target, headers, _| {
            assert_eq!(target, ROUTE);
            assert!(!headers.contains_key("authorization"));
            count.fetch_add(1, Ordering::SeqCst);
            (200, image_headers(), png(10))
        });
        f.activate(&server.base_url);
        let caller = Arc::new(Barrier::new(8));
        let second_cache = Arc::new(ArtworkCache::new(f.core.paths.cache.join("RemoteArtwork")));
        let mut joins = Vec::new();
        for n in 0..8 {
            let c = f.core.clone();
            let other = second_cache.clone();
            let barrier = caller.clone();
            joins.push(std::thread::spawn(move || {
                barrier.wait();
                if n % 2 == 0 {
                    c.remote_artwork_path(&prior_url()).unwrap()
                } else {
                    other.resolve(&c.plugins, &prior_url()).unwrap()
                }
            }));
        }
        let paths: Vec<_> = joins.into_iter().map(|j| j.join().unwrap()).collect();
        assert!(paths.iter().all(|path| path == &paths[0]));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(fs::read(&paths[0]).unwrap(), png(10));
        assert_eq!(
            fs::read_dir(f.core.paths.cache.join("RemoteArtwork"))
                .unwrap()
                .filter(|item| item
                    .as_ref()
                    .is_ok_and(|e| cache_filename(&e.path()).is_some()))
                .count(),
            1
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&paths[0]).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        drop(server);
        let fresh_calls = Arc::new(AtomicU64::new(0));
        let c = fresh_calls.clone();
        let fresh = super::super::spawn_test_server(move |_, _, _| {
            c.fetch_add(1, Ordering::SeqCst);
            (200, image_headers(), png(20))
        });
        f.activate(&fresh.base_url);
        let new_url = format!("{}{ROUTE}", fresh.base_url);
        assert_eq!(f.core.remote_artwork_path(&new_url).unwrap(), paths[0]);
        let reopened = ArtworkCache::new(f.core.paths.cache.join("RemoteArtwork"));
        assert_eq!(
            reopened.resolve(&f.core.plugins, &prior_url()).unwrap(),
            paths[0]
        );
        f.core
            .settings
            .patch(SettingsPatch {
                internet_enabled: Some(false),
                ..Default::default()
            })
            .unwrap();
        f.core.plugins.set_enabled(BRIDGE, false).unwrap();
        assert_eq!(
            reopened.resolve(&f.core.plugins, &new_url).unwrap(),
            paths[0]
        );
        assert!(reopened
            .resolve(&f.core.plugins, &format!("{}{ROUTE_B}", fresh.base_url))
            .is_err());
        assert_eq!(fresh_calls.load(Ordering::SeqCst), 0);
        f.core
            .settings
            .patch(SettingsPatch {
                internet_enabled: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            reopened.resolve(&f.core.plugins, &new_url).unwrap(),
            paths[0]
        );
        assert!(reopened
            .resolve(&f.core.plugins, &format!("{}{ROUTE_B}", fresh.base_url))
            .is_err());
        assert_eq!(fresh_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn bridge_metadata_rebinds_only_exact_public_artwork_route() {
        let f = Fixture::new();
        let origin = "http://127.0.0.1:41000";
        f.activate(origin);
        let manifest = f.core.plugins.get_plugin(BRIDGE).unwrap().manifest;
        let mut old = Some(prior_url());
        catalog_artwork_for(&manifest, Some(origin), &mut old);
        assert_eq!(old, Some(format!("{origin}{ROUTE}")));
        let mut wrong = Some("http://127.0.0.1:9/v1/auth/status".into());
        catalog_artwork_for(&manifest, Some(origin), &mut wrong);
        assert!(wrong.is_none());
        for wrong in [
            "http://localhost:41000/v1/artwork/a0123456789abcdef?v=2",
            "http://127.0.0.1:41000/v1/artwork/a0123456789abcdef?token=x",
            "http://127.0.0.1:41000/v1/artwork/a0123456789abcde%66",
            "http://127.0.0.1:41000/v1/artwork/a0123456789abcdef?v=2&v=3",
            "http://127.0.0.1:41000/v1/artwork/a0123456789abcdef?v=02",
            "http://127.0.0.1:0/v1/artwork/a0123456789abcdef",
            "http://127.0.0.1:41000/v1/artwork/a0123456789abcdef#fragment",
        ] {
            assert!(f.core.remote_artwork_path(wrong).is_err());
        }
    }

    #[test]
    fn public_https_lookup_rejects_private_dns_and_untrusted_uris() {
        for raw in [
            "https://127.0.0.1/cover.png",
            "https://[::ffff:192.168.1.2]/cover.png",
            "https://example.invalid:444/cover.png",
            "https://example.invalid/cover.png?token=secret",
            "https://user:pass@example.invalid/cover.png",
            "http://example.invalid/cover.png",
        ] {
            assert!(public_https(raw).is_none());
        }
        for ip in [
            "127.0.0.1",
            "192.168.2.1",
            "169.254.169.254",
            "100.64.0.1",
            "224.0.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fc00::1",
            "2001:db8::1",
            "2002:7f00:1::1",
            "64:ff9b::7f00:1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()));
        }
        assert!(public_ip("8.8.8.8".parse().unwrap()));
        assert!(public_ip("2606:4700:4700::1111".parse().unwrap()));
        assert!(super::super::run_plugin_async(async {
            Ok(PublicDns
                .resolve("localhost".parse::<Name>().unwrap())
                .await
                .is_err())
        })
        .unwrap());
        let f = Fixture::new();
        assert!(ArtworkRequest::classify(
            &f.core.plugins,
            "https://unknown.example.invalid/cover.png"
        )
        .is_err());
        assert!(matches!(ArtworkRequest::classify(&f.core.plugins,
            "https://upload.wikimedia.org/wikipedia/commons/thumb/a/ab/Portrait.jpg/250px-Portrait.jpg").unwrap().source,Source::Public(_)));
        assert!(ArtworkRequest::classify(
            &f.core.plugins,
            "https://upload.wikimedia.org/other/private.jpg"
        )
        .is_err());
    }

    #[test]
    fn bounded_lru_persists_recency_and_evicts_by_bytes_and_entries() {
        let f = Fixture::new();
        let root = f.core.paths.cache.join("RemoteArtwork");
        let image = png(3);
        let cap = (image.len() * 2) as u64;
        let cache = ArtworkCache::with_limits(root.clone(), 2, cap);
        let lease = f.core.settings.internet().lease().unwrap();
        let put = |cache: &ArtworkCache, key: &str| {
            cache
                .store(
                    &digest(key),
                    ImageBytes {
                        data: image.clone(),
                        extension: "png",
                    },
                    &lease,
                    || true,
                )
                .unwrap()
        };
        let a = put(&cache, "a");
        std::thread::sleep(Duration::from_millis(8));
        let b = put(&cache, "b");
        std::thread::sleep(Duration::from_millis(8));
        assert_eq!(cache.hit(&digest("a")).unwrap().as_ref(), Some(&a));
        let reopened = ArtworkCache::with_limits(root.clone(), 2, cap);
        let c = put(&reopened, "c");
        assert!(a.is_file());
        assert!(!b.exists());
        assert!(c.is_file());
        let bytes: u64 = fs::read_dir(root)
            .unwrap()
            .map(|x| x.unwrap().metadata().unwrap().len())
            .sum();
        assert!(bytes <= cap);
    }

    #[test]
    fn concurrent_independent_disk_caches_share_one_quota() {
        let f = Fixture::new();
        let root = f.core.paths.cache.join("RemoteArtwork");
        let data = png(8);
        let cap = (data.len() * 2) as u64;
        let a = ArtworkCache::with_limits(root.clone(), 2, cap);
        let b = ArtworkCache::with_limits(root.clone(), 2, cap);
        let lease = f.core.settings.internet().lease().unwrap();
        let barrier = Barrier::new(2);
        std::thread::scope(|scope| {
            for (idx, cache) in [&a, &b].into_iter().enumerate() {
                let d = &data;
                let lease = &lease;
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    for row in 0..4 {
                        cache
                            .store(
                                &digest(&format!("{idx}-{row}")),
                                ImageBytes {
                                    data: d.clone(),
                                    extension: "png",
                                },
                                lease,
                                || true,
                            )
                            .unwrap();
                    }
                });
            }
        });
        let files: Vec<_> = fs::read_dir(root).unwrap().map(Result::unwrap).collect();
        let images: Vec<_> = files
            .iter()
            .filter(|e| cache_filename(&e.path()).is_some())
            .collect();
        assert_eq!(images.len(), 2);
        assert_eq!(
            images
                .iter()
                .map(|e| e.metadata().unwrap().len())
                .sum::<u64>(),
            cap
        );
        assert!(!files
            .iter()
            .any(|e| e.path().extension().is_some_and(|x| x == "tmp")));
    }

    #[test]
    fn provider_change_discards_inflight_old_response() {
        let f = Fixture::new();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let release = Mutex::new(release_rx);
        let old = super::super::spawn_test_server(move |_, _, _| {
            started_tx.send(()).unwrap();
            release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(3))
                .unwrap();
            (200, image_headers(), png(1))
        });
        f.activate(&old.base_url);
        let c = f.core.clone();
        let resolve = std::thread::spawn(move || c.remote_artwork_path(&prior_url()));
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let new = super::super::spawn_test_server(move |_, _, _| (200, image_headers(), png(2)));
        f.activate(&new.base_url);
        release_tx.send(()).unwrap();
        let path = resolve.join().unwrap().unwrap();
        assert_eq!(fs::read(path).unwrap(), png(2));
    }

    #[test]
    fn transient_failure_retry_is_bounded_no_redirect_and_bad_image_rejected() {
        let f = Fixture::new();
        let calls = Arc::new(AtomicU64::new(0));
        let count = calls.clone();
        let server = super::super::spawn_test_server(move |target, _, _| {
            let n = count.fetch_add(1, Ordering::SeqCst);
            if target == ROUTE {
                if n == 0 {
                    return (503, vec![], vec![]);
                }
                return (200, image_headers(), png(3));
            }
            if target == ROUTE_B {
                return (
                    302,
                    vec![("Location".into(), "http://127.0.0.1:9/v1/health".into())],
                    vec![],
                );
            }
            (200, image_headers(), b"not an image".to_vec())
        });
        f.activate(&server.base_url);
        assert!(f.core.remote_artwork_path(&prior_url()).is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(f
            .core
            .remote_artwork_path(&format!("{}{ROUTE_B}", server.base_url))
            .is_err());
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        let invalid = format!("{}/v1/artwork/a0000000000000000", server.base_url);
        assert!(f.core.remote_artwork_path(&invalid).is_err());
        assert_eq!(calls.load(Ordering::SeqCst), 4);
        assert!(validate_image(b"bad", "image/png").is_none());
        assert!(validate_image(&png(3), "image/gif").is_none());
        let mut truncated = png(3);
        truncated.truncate(48);
        assert!(
            image::ImageReader::with_format(Cursor::new(&truncated), image::ImageFormat::Png)
                .into_dimensions()
                .is_ok()
        );
        assert!(validate_image(&truncated, "image/png").is_none());
    }
}
