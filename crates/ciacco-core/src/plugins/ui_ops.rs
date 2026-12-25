//! UI-facing plugin operations on `CiaccoCore`.
//!
//! Presentation shells call these methods instead of composing capability,
//! input and secret-handling rules on their own. Every call keeps validation,
//! enabled-state checks and provider access inside the existing plugin host.

use std::path::Path;

use serde_json::Value;

use super::{
    parse_plugin_uri, validate_plugin_id, PluginAlbumDetail, PluginArtistDetail,
    PluginArtistTracksPage, PluginAuthStatus, PluginCapability, PluginHealth, PluginHomeFeed,
    PluginInfo, PluginInstallUrlPreview, PluginLyricDocument, PluginPlaylistDetail, PluginRelated,
    PluginSearchResult, PluginTracksPage, PluginUserLibraryKind, PluginUserLibraryPage,
    RegistryEntry, ResolvedStream,
};
use crate::contracts::{CoreError, CoreEvent, CoreResult};
use crate::CiaccoCore;

const MAX_SEARCH_QUERY_BYTES: usize = 512;
const MAX_SEARCH_PAGE: u32 = 1000;
const MAX_REMOTE_ID_BYTES: usize = 1024;
const MAX_TRACK_ID_BYTES: usize = 512;
const MAX_QUALITY_BYTES: usize = 64;

fn validate_remote_id(remote_id: &str) -> CoreResult<&str> {
    if remote_id.is_empty()
        || remote_id.trim() != remote_id
        || remote_id.len() > MAX_REMOTE_ID_BYTES
        || remote_id.chars().any(char::is_control)
    {
        return Err(CoreError::InvalidArgument(
            "Identificador remoto no válido".into(),
        ));
    }
    Ok(remote_id)
}

fn validate_track_id(remote_id: &str) -> CoreResult<&str> {
    if remote_id.is_empty()
        || remote_id.trim() != remote_id
        || remote_id.len() > MAX_TRACK_ID_BYTES
        || remote_id.chars().any(char::is_control)
    {
        return Err(CoreError::InvalidArgument(
            "Identificador remoto de pista no válido".into(),
        ));
    }
    Ok(remote_id)
}

fn normalize_search_kind(kind: &str) -> CoreResult<String> {
    let normalized = kind.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Ok("track".to_string());
    }
    if matches!(
        normalized.as_str(),
        "track" | "album" | "artist" | "playlist" | "all"
    ) {
        Ok(normalized)
    } else {
        Err(CoreError::InvalidArgument(
            "Tipo de búsqueda de fuente no válido".into(),
        ))
    }
}

fn normalize_quality(quality: Option<&str>) -> CoreResult<Option<&str>> {
    match quality.map(str::trim) {
        None | Some("") => Ok(None),
        Some(value) if value.len() <= MAX_QUALITY_BYTES && !value.chars().any(char::is_control) => {
            Ok(Some(value))
        }
        _ => Err(CoreError::InvalidArgument(
            "Calidad de audio de la fuente no válida".into(),
        )),
    }
}

impl CiaccoCore {
    /// Returns an installed plugin descriptor with secret configuration redacted.
    pub fn plugin_info(&self, plugin_id: &str) -> CoreResult<PluginInfo> {
        self.plugins.get_plugin(plugin_id)
    }

    /// Installs a local folder or ZIP only when its current SHA-256 matches
    /// `expected_sha256` from `install_preview::inspect_path`. The reviewed
    /// bytes are published from the same immutable snapshot that was hashed;
    /// a mismatch returns `CoreError::Conflict` without modifying anything.
    pub fn install_plugin_from_path_verified(
        &self,
        path: &Path,
        expected_sha256: &str,
    ) -> CoreResult<PluginInfo> {
        let info = self
            .plugins
            .install_from_path_verified(path, expected_sha256)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    /// Installs or updates a reviewed catalogue entry and connects/enables it
    /// only after the pinned package, manifest scope and permissions verify.
    /// If the connection fails after publication, the verified plugin stays
    /// installed disabled; this emits `LibraryUpdated` whenever the plugin is
    /// present so shells can re-read that state.
    pub fn install_catalogue_plugin_and_connect(
        &self,
        entry: &RegistryEntry,
    ) -> CoreResult<PluginInfo> {
        let result = self.plugins.install_catalogue_entry_and_connect(entry);
        if result.is_ok() || self.plugins.get_plugin(&entry.id).is_ok() {
            self.sink.emit(CoreEvent::LibraryUpdated);
        }
        result
    }

    /// Validates, normalizes and persists one catalogue repository, returning
    /// the canonical configured list. Rejected inputs leave settings intact.
    pub fn add_plugin_registry(&self, address: &str) -> CoreResult<Vec<String>> {
        self.plugins.add_plugin_registry(address)
    }

    /// Removes a configured catalogue repository by canonical address or
    /// alias and persists the remaining canonical list.
    pub fn remove_plugin_registry(&self, address: &str) -> CoreResult<Vec<String>> {
        self.plugins.remove_plugin_registry(address)
    }

    /// Merges a JSON object into a plugin's configuration and optionally changes
    /// its enabled state. The returned descriptor always holds redacted config.
    pub fn set_plugin_config(
        &self,
        plugin_id: &str,
        config: Value,
        enabled: Option<bool>,
    ) -> CoreResult<PluginInfo> {
        let info = self.plugins.set_config(plugin_id, config, enabled)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    /// Disables a provider and stops its managed service when applicable.
    pub fn disconnect_plugin(&self, plugin_id: &str) -> CoreResult<PluginInfo> {
        let info = self.plugins.disconnect_plugin(plugin_id)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    /// Checks the provider control plane. This does not prove that a catalogue
    /// item has playable media.
    pub fn plugin_health(&self, plugin_id: &str) -> CoreResult<PluginHealth> {
        self.plugins.get_health(plugin_id)
    }

    /// Loads the provider's remote home shelves, bounded and with artwork
    /// URLs sanitized by the plugin host.
    pub fn plugin_home(&self, plugin_id: &str) -> CoreResult<PluginHomeFeed> {
        self.plugins.get_home(plugin_id)
    }

    /// Searches one enabled provider with validated query, kind and page.
    pub fn plugin_search(
        &self,
        plugin_id: &str,
        query: &str,
        kind: &str,
        page: u32,
    ) -> CoreResult<PluginSearchResult> {
        self.plugins
            .check_capability(plugin_id, PluginCapability::Search)?;
        let query = query.trim();
        if query.len() > MAX_SEARCH_QUERY_BYTES {
            return Err(CoreError::InvalidArgument(
                "La búsqueda de fuente admite hasta 512 bytes".into(),
            ));
        }
        if page > MAX_SEARCH_PAGE {
            return Err(CoreError::InvalidArgument(
                "Página de búsqueda no válida".into(),
            ));
        }
        let kind = normalize_search_kind(kind)?;
        if query.is_empty()
            && self
                .plugins
                .check_capability(plugin_id, PluginCapability::Home)
                .is_ok()
        {
            return Err(CoreError::InvalidArgument(
                "Abre el catálogo de inicio de la fuente o escribe qué buscar".into(),
            ));
        }
        self.plugins.search(plugin_id, query, &kind, page)
    }

    /// Loads one provider artist by opaque remote id.
    pub fn plugin_artist(
        &self,
        plugin_id: &str,
        remote_id: &str,
    ) -> CoreResult<PluginArtistDetail> {
        validate_remote_id(remote_id)?;
        self.plugins.get_artist(plugin_id, remote_id)
    }

    /// Loads one page of an artist's tracks using the provider's declared
    /// coverage policy.
    pub fn plugin_artist_tracks(
        &self,
        plugin_id: &str,
        remote_id: &str,
        page: u32,
    ) -> CoreResult<PluginArtistTracksPage> {
        validate_remote_id(remote_id)?;
        self.plugins.get_artist_tracks(plugin_id, remote_id, page)
    }

    /// Loads one provider album by opaque remote id.
    pub fn plugin_album(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginAlbumDetail> {
        validate_remote_id(remote_id)?;
        self.plugins.get_album(plugin_id, remote_id)
    }

    /// Loads one provider playlist by opaque remote id.
    pub fn plugin_playlist(
        &self,
        plugin_id: &str,
        remote_id: &str,
    ) -> CoreResult<PluginPlaylistDetail> {
        validate_remote_id(remote_id)?;
        self.plugins.get_playlist(plugin_id, remote_id)
    }

    /// Loads related tracks, versions and collections for a remote content id.
    pub fn plugin_related(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginRelated> {
        validate_remote_id(remote_id)?;
        self.plugins.get_related(plugin_id, remote_id)
    }

    /// Loads one page of a provider radio seeded by a track, artist or playlist.
    pub fn plugin_radio(
        &self,
        plugin_id: &str,
        kind: &str,
        remote_id: &str,
        page: u32,
    ) -> CoreResult<PluginTracksPage> {
        validate_remote_id(remote_id)?;
        self.plugins.get_radio(plugin_id, kind, remote_id, page)
    }

    /// Loads provider lyrics for a remote track id with the shared timing and
    /// payload bounds. Provider lyrics are never persisted into the library.
    pub fn plugin_lyrics(
        &self,
        plugin_id: &str,
        remote_id: &str,
    ) -> CoreResult<PluginLyricDocument> {
        validate_track_id(remote_id)?;
        self.plugins.get_lyrics(plugin_id, remote_id)
    }

    /// Reads the sanitized account state of a provider with the `auth`
    /// capability. Only public device-flow material is returned.
    pub fn plugin_auth_status(&self, plugin_id: &str) -> CoreResult<PluginAuthStatus> {
        self.plugins.get_auth_status(plugin_id)
    }

    /// Starts a provider device-flow authorization. Tokens and cookies never
    /// cross this boundary.
    pub fn begin_plugin_auth(&self, plugin_id: &str) -> CoreResult<PluginAuthStatus> {
        self.plugins.begin_auth(plugin_id)
    }

    /// Cancels a pending device flow or signs out of a connected account.
    pub fn logout_plugin_auth(&self, plugin_id: &str) -> CoreResult<PluginAuthStatus> {
        self.plugins.logout_auth(plugin_id)
    }

    /// Reads one page of an authenticated provider library without importing it.
    pub fn plugin_user_library_page(
        &self,
        plugin_id: &str,
        kind: PluginUserLibraryKind,
        page: u32,
    ) -> CoreResult<PluginUserLibraryPage> {
        self.plugins.get_user_library_page(plugin_id, kind, page)
    }

    /// Resolves a `plugin://<id>/<remote>` URI with the shared URI, capability
    /// and stream-URL validation. Provider request headers stay inside core
    /// playback code and are cleared from this UI-facing result.
    pub fn resolve_plugin_uri(
        &self,
        uri: &str,
        quality: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        let uri = uri.trim();
        let (plugin_id, remote_id) = parse_plugin_uri(uri)
            .ok_or_else(|| CoreError::InvalidArgument("URI de plugin no válida".into()))?;
        validate_plugin_id(plugin_id)?;
        validate_track_id(remote_id)?;
        let quality = normalize_quality(quality)?;
        let mut stream = self.plugins.resolve_uri(uri, quality)?;
        stream.headers.clear();
        Ok(stream)
    }

    /// Downloads and validates a plugin package from an explicit URL without
    /// installing it, returning the verified manifest, its computed SHA-256 and
    /// the redacted secret rules are enforced later by the installer.
    pub fn preview_plugin_from_url(
        &self,
        url: &str,
        expected_sha256: Option<&str>,
    ) -> CoreResult<PluginInstallUrlPreview> {
        let internet = self.settings.internet().lease()?;
        let (preview, sha256) =
            super::registry::preview_from_url(url, expected_sha256, Some(internet))?;
        Ok(PluginInstallUrlPreview {
            manifest: preview.manifest,
            sha256,
        })
    }
}
