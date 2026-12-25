/// Keep the shell's public library surface as aliases of the core catalogue.
pub use ciacco_core::library::{
    AlbumGroup, ArtistGroup, CatalogTrack as TrackRow, FolderGroup, GenreGroup,
    LibraryCatalog as LibraryData,
};

pub const SIDEBAR_ROUTES: [Route; 8] = [
    Route::Home,
    Route::Albums,
    Route::Artists,
    Route::Songs,
    Route::Playlists,
    Route::Favorites,
    Route::Genres,
    Route::Folders,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Route {
    #[default]
    Home,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favorites,
    Genres,
    Folders,
    Plugins,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaylistDialogKind {
    Create,
    Rename { path: String },
    Delete { path: String, name: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaylistDialogFocus {
    #[default]
    Field,
    Submit,
    Cancel,
}

impl PlaylistDialogKind {
    pub const fn has_field(&self) -> bool {
        !matches!(self, Self::Delete { .. })
    }

    pub const fn initial_focus(&self) -> PlaylistDialogFocus {
        if self.has_field() {
            PlaylistDialogFocus::Field
        } else {
            PlaylistDialogFocus::Cancel
        }
    }

    pub fn cycle_focus(&self, current: PlaylistDialogFocus, reverse: bool) -> PlaylistDialogFocus {
        if self.has_field() {
            match (current, reverse) {
                (PlaylistDialogFocus::Field, false) => PlaylistDialogFocus::Submit,
                (PlaylistDialogFocus::Submit, false) => PlaylistDialogFocus::Cancel,
                (PlaylistDialogFocus::Cancel, false) => PlaylistDialogFocus::Field,
                (PlaylistDialogFocus::Field, true) => PlaylistDialogFocus::Cancel,
                (PlaylistDialogFocus::Cancel, true) => PlaylistDialogFocus::Submit,
                (PlaylistDialogFocus::Submit, true) => PlaylistDialogFocus::Field,
            }
        } else if current == PlaylistDialogFocus::Submit {
            PlaylistDialogFocus::Cancel
        } else {
            PlaylistDialogFocus::Submit
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingPluginInstall {
    Bundled {
        manifest: ciacco_core::plugins::PluginManifest,
    },
    Catalogue {
        entry: ciacco_core::plugins::RegistryEntry,
    },
    Path {
        path: String,
        sha256: String,
        manifest: ciacco_core::plugins::PluginManifest,
    },
    Url {
        url: String,
        sha256: String,
        manifest: ciacco_core::plugins::PluginManifest,
    },
}

impl PendingPluginInstall {
    pub fn manifest(&self) -> Option<&ciacco_core::plugins::PluginManifest> {
        match self {
            Self::Bundled { manifest }
            | Self::Path { manifest, .. }
            | Self::Url { manifest, .. } => Some(manifest),
            Self::Catalogue { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PluginBrowserTab {
    #[default]
    Home,
    Search,
    Account,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginCatalogueReport {
    pub address: String,
    pub title: String,
    pub state: String,
    pub count: usize,
    pub issue: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PluginSearchKind {
    #[default]
    Track,
    Album,
    Artist,
    Playlist,
}

impl PluginSearchKind {
    pub const ALL: [Self; 4] = [Self::Track, Self::Album, Self::Artist, Self::Playlist];

    pub const fn index(self) -> usize {
        match self {
            Self::Track => 0,
            Self::Album => 1,
            Self::Artist => 2,
            Self::Playlist => 3,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Track,
            1 => Self::Album,
            2 => Self::Artist,
            _ => Self::Playlist,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Track => "Canciones",
            Self::Album => "Álbumes",
            Self::Artist => "Artistas",
            Self::Playlist => "Listas",
        }
    }

    pub const fn api_value(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Playlist => "playlist",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PluginDetailKind {
    #[default]
    Album,
    Artist,
    Playlist,
    Related,
    Radio,
}

impl PluginDetailKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Album => "Álbum",
            Self::Artist => "Artista",
            Self::Playlist => "Lista",
            Self::Related => "Relacionados",
            Self::Radio => "Radio",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PluginBrowserRetry {
    Home,
    Search {
        query: String,
        kind: PluginSearchKind,
        page: u32,
        append: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginDetailState {
    pub kind: PluginDetailKind,
    pub remote_id: String,
    pub radio_kind: String,
    pub title: String,
    pub subtitle: String,
    pub items: Vec<ciacco_core::plugins::PluginSearchItem>,
    pub next_page: Option<u32>,
    pub partial: bool,
    pub loading: bool,
    pub loading_more: bool,
    pub error: Option<String>,
    pub retry_page: Option<u32>,
    pub retry_append: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PluginDownloadStatus {
    #[default]
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginDownloadState {
    pub request: u64,
    pub label: String,
    pub job_id: Option<String>,
    pub progress_permille: u16,
    pub message: String,
    pub status: PluginDownloadStatus,
    pub error: Option<String>,
}

impl PluginDownloadState {
    pub fn progress(&self) -> f32 {
        f32::from(self.progress_permille) / 1000.0
    }

    pub fn is_active(&self) -> bool {
        self.status == PluginDownloadStatus::Running
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginBrowserState {
    pub plugin_id: String,
    pub tab: PluginBrowserTab,
    pub query: String,
    pub submitted_query: String,
    pub search_kind: PluginSearchKind,
    pub page: u32,
    pub query_focused: bool,
    pub loading: bool,
    pub loading_more: bool,
    pub busy: Option<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub scroll: usize,
    pub items: Vec<ciacco_core::plugins::PluginSearchItem>,
    pub next_page: Option<u32>,
    pub retry: Option<PluginBrowserRetry>,
    pub detail: Option<PluginDetailState>,
    pub detail_history: Vec<PluginDetailState>,
    pub download: Option<PluginDownloadState>,
    pub auth: Option<ciacco_core::plugins::PluginAuthStatus>,
}

impl Route {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Inicio",
            Self::Albums => "Álbumes",
            Self::Artists => "Artistas",
            Self::Songs => "Canciones",
            Self::Playlists => "Listas",
            Self::Favorites => "Favoritas",
            Self::Genres => "Géneros",
            Self::Folders => "Carpetas",
            Self::Plugins => "Plugins",
            Self::Settings => "Ajustes",
        }
    }

    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Albums => "album",
            Self::Artists => "artists",
            Self::Songs => "music",
            Self::Playlists => "list",
            Self::Favorites => "heart",
            Self::Genres => "genres",
            Self::Folders => "folder",
            Self::Plugins => "plugin",
            Self::Settings => "settings",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct UiState {
    pub route: Route,
    pub previous_route: Route,
    pub search_open: bool,
    pub search_query: String,
    pub search_tab: usize,
    pub selected_album: Option<usize>,
    pub selected_album_key: Option<String>,
    pub selected_artist: Option<String>,
    pub selected_genre: Option<ciacco_core::library::GenreSelection>,
    pub selected_genre_album: Option<String>,
    pub selected_folder: Option<String>,
    pub folder_remove_confirm: Option<i64>,
    pub songs_root_scope: Option<String>,
    pub folder_include_subfolders: bool,
    pub collection_filter: String,
    pub settings_query: String,
    pub sleep_anchor: Option<(i32, i32)>,
    pub sleep_index: usize,
    pub queue_open: bool,
    pub queue_save_open: bool,
    pub queue_save_name: String,
    pub now_playing_open: bool,
    pub settings_section: usize,
    pub settings_colors_open: bool,
    pub settings_hex_focus: Option<usize>,
    pub settings_hex_accent: String,
    pub settings_hex_fallback: String,
    pub settings_hex_error: Option<usize>,
    pub settings_error: Option<String>,
    pub settings_error_retry: Option<usize>,
    pub lyrics_editor_open: bool,
    pub lyrics_editor_track: Option<(i64, String)>,
    pub lyrics_editor_draft: String,
    pub lyrics_editor_error: Option<String>,
    pub lyrics_editor_export_notice: Option<String>,
    pub lyrics_editor_discard_confirm: bool,
    pub lyrics_editor_generated: bool,
    pub lyrics_editor_restore_available: bool,
    pub lyrics_editor_cursor: usize,
    pub lyrics_editor_selection: Option<std::ops::Range<usize>>,
    pub lyrics_editor_scroll: usize,
    pub lyrics_restore_confirm: Option<(i64, String)>,
    pub lyrics_alignment_active: bool,
    pub lyrics_restore_notice: Option<String>,
    pub lyrics_review_open: bool,
    pub playlist_dialog: Option<PlaylistDialogKind>,
    pub playlist_draft: String,
    pub playlist_dialog_focus: PlaylistDialogFocus,
    pub playlist_cursor: usize,
    pub playlist_selection_anchor: Option<usize>,
    pub playlist_error: Option<String>,
    pub selected_playlist_path: Option<String>,
    pub playlist_entries: Vec<String>,
    pub playlist_add_open: bool,
    pub playlist_add_query: String,
    pub playlist_add_focused: bool,
    pub playlist_track_scroll: f32,
    pub playlist_add_scroll: f32,
    pub managed_playlist_error: Option<String>,
    pub plugin_catalogue_loading: bool,
    pub plugin_catalogue_error: Option<String>,
    pub plugin_catalogue_reports: Vec<PluginCatalogueReport>,
    pub plugin_uninstall_confirm: Option<String>,
    pub plugin_operation_error: Option<String>,
    pub plugin_consent: Option<PendingPluginInstall>,
    pub plugin_consent_accept_focused: bool,
    pub plugin_install_url_open: bool,
    pub plugin_install_url: String,
    pub plugin_install_sha: String,
    pub plugin_install_url_focus: Option<usize>,
    pub plugin_install_error: Option<String>,
    pub plugin_browser: Option<PluginBrowserState>,
    pub sync_server_busy: Option<bool>,
    pub sync_server_running: bool,
    pub sync_server_status: Option<String>,
    pub sync_server_error: Option<String>,
    pub sync_server_info: Option<ciacco_core::models::SyncServerInfo>,
    pub sync_pairing_visible: bool,
    pub sync_advanced_open: bool,
    pub sync_port_draft: String,
    pub sync_port_focused: bool,
    pub update_check_busy: bool,
    pub update_check_status: Option<String>,
    pub update_check_error: Option<String>,
    pub update_available_version: Option<String>,
    pub update_release_notes: Option<String>,
    pub update_release_url: Option<String>,
    pub library_scan_active: bool,
    pub library_scan_status: String,
    pub library_folder_count: usize,
    pub custom_playlist_paths: std::collections::HashSet<String>,
    pub library_error: Option<String>,
    /// Se incrementa cuando cambia una fuente que Inicio pinta fuera de su
    /// geometría, foco o desplazamiento (biblioteca, tema, portadas, carga).
    pub visual_revision: u64,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            route: Route::Home,
            previous_route: Route::Home,
            search_open: false,
            search_query: String::new(),
            search_tab: 0,
            selected_album: None,
            selected_album_key: None,
            selected_artist: None,
            selected_genre: None,
            selected_genre_album: None,
            selected_folder: None,
            folder_remove_confirm: None,
            songs_root_scope: None,
            folder_include_subfolders: true,
            collection_filter: String::new(),
            settings_query: String::new(),
            sleep_anchor: None,
            sleep_index: 0,
            queue_open: false,
            queue_save_open: false,
            queue_save_name: String::new(),
            now_playing_open: false,
            settings_section: 0,
            settings_colors_open: false,
            settings_hex_focus: None,
            settings_hex_accent: String::new(),
            settings_hex_fallback: String::new(),
            settings_hex_error: None,
            settings_error: None,
            settings_error_retry: None,
            lyrics_editor_open: false,
            lyrics_editor_track: None,
            lyrics_editor_draft: String::new(),
            lyrics_editor_error: None,
            lyrics_editor_export_notice: None,
            lyrics_editor_discard_confirm: false,
            lyrics_editor_generated: false,
            lyrics_editor_restore_available: false,
            lyrics_editor_cursor: 0,
            lyrics_editor_selection: None,
            lyrics_editor_scroll: 0,
            lyrics_restore_confirm: None,
            lyrics_alignment_active: false,
            lyrics_restore_notice: None,
            lyrics_review_open: false,
            playlist_dialog: None,
            playlist_draft: String::new(),
            playlist_dialog_focus: PlaylistDialogFocus::Field,
            playlist_cursor: 0,
            playlist_selection_anchor: None,
            playlist_error: None,
            selected_playlist_path: None,
            playlist_entries: Vec::new(),
            playlist_add_open: false,
            playlist_add_query: String::new(),
            playlist_add_focused: false,
            playlist_track_scroll: 0.0,
            playlist_add_scroll: 0.0,
            managed_playlist_error: None,
            plugin_catalogue_loading: false,
            plugin_catalogue_error: None,
            plugin_catalogue_reports: Vec::new(),
            plugin_uninstall_confirm: None,
            plugin_operation_error: None,
            plugin_consent: None,
            plugin_consent_accept_focused: true,
            plugin_install_url_open: false,
            plugin_install_url: String::new(),
            plugin_install_sha: String::new(),
            plugin_install_url_focus: None,
            plugin_install_error: None,
            plugin_browser: None,
            sync_server_busy: None,
            sync_server_running: false,
            sync_server_status: None,
            sync_server_error: None,
            sync_server_info: None,
            sync_pairing_visible: false,
            sync_advanced_open: false,
            sync_port_draft: String::new(),
            sync_port_focused: false,
            update_check_busy: false,
            update_check_status: None,
            update_check_error: None,
            update_available_version: None,
            update_release_notes: None,
            update_release_url: None,
            library_scan_active: false,
            library_scan_status: String::new(),
            library_folder_count: 0,
            custom_playlist_paths: std::collections::HashSet::new(),
            library_error: None,
            visual_revision: 0,
        }
    }
}

impl UiState {
    pub fn select_album(&mut self, library: &LibraryData, index: usize) {
        self.selected_album = Some(index);
        self.selected_album_key = library.albums.get(index).map(|album| album.key.clone());
    }

    pub fn navigate(&mut self, route: Route) {
        if self.search_open {
            self.search_open = false;
            self.search_query.clear();
        }
        if route != self.route {
            self.collection_filter.clear();
            self.selected_genre = None;
            self.selected_genre_album = None;
            self.selected_folder = None;
            self.folder_remove_confirm = None;
            self.songs_root_scope = None;
            if self.route == Route::Playlists {
                self.selected_playlist_path = None;
                self.playlist_entries.clear();
                self.playlist_add_open = false;
                self.playlist_add_query.clear();
                self.playlist_add_focused = false;
                self.playlist_track_scroll = 0.0;
                self.playlist_add_scroll = 0.0;
                self.managed_playlist_error = None;
            }
            self.settings_query.clear();
            self.sync_pairing_visible = false;
            self.sync_advanced_open = false;
            self.sync_port_focused = false;
            self.previous_route = self.route;
            self.route = route;
        }
        self.now_playing_open = false;
        self.queue_open = false;
        self.queue_save_open = false;
        self.queue_save_name.clear();
        self.close_custom_colors();
        self.close_lyrics_editor();
        self.close_playlist_dialog();
        self.lyrics_review_open = false;
        self.playlist_add_open = false;
        self.playlist_add_query.clear();
        self.playlist_add_focused = false;
        self.playlist_track_scroll = 0.0;
        self.playlist_add_scroll = 0.0;
        self.managed_playlist_error = None;
        self.plugin_consent = None;
        self.plugin_consent_accept_focused = true;
        self.plugin_install_url_open = false;
        self.plugin_install_url_focus = None;
        self.plugin_install_error = None;
        self.plugin_browser = None;
        if route == Route::Settings && self.settings_section >= 6 {
            self.settings_section = 0;
        }
    }

    pub fn open_search(&mut self) {
        if !self.search_open {
            self.now_playing_open = false;
            self.search_open = true;
            self.search_tab = 0;
            self.close_custom_colors();
            self.close_lyrics_editor();
            self.close_playlist_dialog();
        }
    }

    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_query.clear();
        self.close_custom_colors();
    }

    pub fn close_custom_colors(&mut self) {
        self.settings_colors_open = false;
        self.settings_hex_focus = None;
        self.settings_hex_error = None;
    }

    pub fn close_lyrics_editor(&mut self) {
        self.lyrics_editor_open = false;
        self.lyrics_editor_track = None;
        self.lyrics_editor_draft.clear();
        self.lyrics_editor_error = None;
        self.lyrics_editor_export_notice = None;
        self.lyrics_editor_discard_confirm = false;
        self.lyrics_editor_generated = false;
        self.lyrics_editor_restore_available = false;
        self.lyrics_editor_cursor = 0;
        self.lyrics_editor_selection = None;
        self.lyrics_editor_scroll = 0;
        self.lyrics_restore_confirm = None;
    }

    pub fn close_playlist_dialog(&mut self) {
        self.playlist_dialog = None;
        self.playlist_draft.clear();
        self.playlist_dialog_focus = PlaylistDialogFocus::Field;
        self.playlist_cursor = 0;
        self.playlist_selection_anchor = None;
        self.playlist_error = None;
    }

    pub fn playlist_selection(&self) -> Option<std::ops::Range<usize>> {
        let anchor = self.playlist_selection_anchor?;
        let len = self.playlist_draft.len();
        let cursor = self.playlist_cursor.min(len);
        let anchor = anchor.min(len);
        if anchor == cursor {
            return None;
        }
        Some(anchor.min(cursor)..anchor.max(cursor))
    }

    pub fn close_plugin_install_url(&mut self) {
        self.plugin_install_url_open = false;
        self.plugin_install_url.clear();
        self.plugin_install_sha.clear();
        self.plugin_install_url_focus = None;
        self.plugin_install_error = None;
    }

    pub fn open_create_playlist(&mut self) {
        self.close_lyrics_editor();
        self.playlist_dialog = Some(PlaylistDialogKind::Create);
        self.playlist_draft.clear();
        self.playlist_dialog_focus = PlaylistDialogFocus::Field;
        self.playlist_cursor = 0;
        self.playlist_selection_anchor = None;
        self.playlist_error = None;
    }

    pub fn open_rename_playlist(&mut self, path: String, name: String) {
        self.close_lyrics_editor();
        self.playlist_dialog = Some(PlaylistDialogKind::Rename { path });
        self.playlist_dialog_focus = PlaylistDialogFocus::Field;
        self.playlist_cursor = name.len();
        self.playlist_selection_anchor = None;
        self.playlist_draft = name;
        self.playlist_error = None;
    }

    pub fn open_delete_playlist(&mut self, path: String, name: String) {
        self.close_lyrics_editor();
        self.playlist_dialog = Some(PlaylistDialogKind::Delete { path, name });
        self.playlist_draft.clear();
        self.playlist_dialog_focus = PlaylistDialogFocus::Cancel;
        self.playlist_cursor = 0;
        self.playlist_selection_anchor = None;
        self.playlist_error = None;
    }

    pub fn open_now_playing(&mut self) {
        self.search_open = false;
        self.queue_open = false;
        self.queue_save_open = false;
        self.queue_save_name.clear();
        self.now_playing_open = true;
    }

    pub fn open_queue(&mut self) {
        self.queue_open = true;
        self.queue_save_open = false;
        self.queue_save_name.clear();
    }

    pub fn close_queue(&mut self) {
        self.queue_open = false;
        self.queue_save_open = false;
        self.queue_save_name.clear();
    }

    pub fn open_settings(&mut self, section: usize) {
        self.navigate(Route::Settings);
        self.settings_section = section.min(5);
        self.settings_error = None;
        self.settings_error_retry = None;
    }

    pub fn escape(&mut self) -> bool {
        if self.folder_remove_confirm.take().is_some() {
            return true;
        }
        if self.lyrics_restore_confirm.take().is_some() {
            return true;
        }
        if self.lyrics_editor_open {
            self.close_lyrics_editor();
            return true;
        }
        if self.lyrics_review_open {
            self.lyrics_review_open = false;
            return true;
        }
        if self.playlist_dialog.is_some() {
            self.close_playlist_dialog();
            return true;
        }
        if self.route == Route::Playlists && self.playlist_add_open {
            self.playlist_add_open = false;
            self.playlist_add_scroll = 0.0;
            self.playlist_add_query.clear();
            self.playlist_add_focused = false;
            return true;
        }
        if self.route == Route::Playlists && self.selected_playlist_path.take().is_some() {
            self.playlist_entries.clear();
            self.playlist_track_scroll = 0.0;
            self.playlist_add_query.clear();
            self.playlist_add_focused = false;
            self.managed_playlist_error = None;
            return true;
        }
        if self.plugin_consent.take().is_some() {
            self.plugin_consent_accept_focused = true;
            return true;
        }
        if self.plugin_install_url_open {
            self.close_plugin_install_url();
            return true;
        }
        if self.plugin_browser.take().is_some() {
            return true;
        }
        if self.route == Route::Genres && self.selected_genre_album.take().is_some() {
            return true;
        }
        if self.route == Route::Genres && self.selected_genre.take().is_some() {
            self.collection_filter.clear();
            return true;
        }
        if self.route == Route::Folders && self.selected_folder.take().is_some() {
            self.collection_filter.clear();
            return true;
        }
        if self.sleep_anchor.take().is_some() {
            self.sleep_index = 0;
            return true;
        }
        if self.queue_open {
            self.close_queue();
            return true;
        }
        if self.search_open {
            self.close_search();
            return true;
        }
        if self.now_playing_open {
            self.now_playing_open = false;
            return true;
        }
        if self.route == Route::Artists && self.selected_artist.take().is_some() {
            return true;
        }
        if self.route == Route::Albums
            && self.previous_route == Route::Artists
            && self.selected_artist.is_some()
        {
            self.route = Route::Artists;
            self.previous_route = Route::Albums;
            return true;
        }
        if self.route != Route::Home {
            self.navigate(Route::Home);
            return true;
        }
        false
    }

    pub fn section_label(&self) -> &'static str {
        if self.search_open {
            "Buscar"
        } else if self.now_playing_open {
            "En reproducción"
        } else {
            self.route.label()
        }
    }

    pub fn is_library_route(&self) -> bool {
        matches!(
            self.route,
            Route::Albums
                | Route::Artists
                | Route::Songs
                | Route::Playlists
                | Route::Favorites
                | Route::Genres
                | Route::Folders
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ciacco_core::library::TrackListScope;
    use ciacco_core::models::Track;

    fn track(id: i64, title: &str, artist: &str, album: &str, genre: &str) -> Track {
        Track {
            id,
            path: format!(r"C:\Music\{artist}\{title}.flac"),
            file_name: format!("{title}.flac"),
            title: title.into(),
            artists: vec![artist.into()],
            album_title: album.into(),
            album_key: format!("{artist}|{album}"),
            genres: vec![genre.into()],
            duration_ms: 180_000,
            love: if id == 2 { 1 } else { 0 },
            ..Track::default()
        }
    }

    #[test]
    fn navigation_tracks_previous_and_closes_overlays() {
        let mut state = UiState::default();
        state.open_now_playing();
        assert!(state.now_playing_open);
        state.navigate(Route::Artists);
        assert_eq!(state.route, Route::Artists);
        assert_eq!(state.previous_route, Route::Home);
        assert!(!state.now_playing_open);
        assert!(!state.queue_open);
    }

    #[test]
    fn custom_colors_editor_closes_on_search_and_navigation() {
        let mut state = UiState::default();
        state.open_settings(0);
        state.settings_colors_open = true;
        state.settings_hex_focus = Some(0);
        state.settings_hex_error = Some(1);
        state.open_search();
        assert!(!state.settings_colors_open);
        assert!(state.settings_hex_focus.is_none());
        assert!(state.settings_hex_error.is_none());

        state.close_search();
        state.settings_colors_open = true;
        state.settings_hex_focus = Some(1);
        state.navigate(Route::Home);
        assert!(!state.settings_colors_open);
        assert!(state.settings_hex_focus.is_none());
        assert!(state.settings_hex_error.is_none());
    }

    #[test]
    fn search_keeps_return_route_and_clears_query_on_close() {
        let mut state = UiState::default();
        state.navigate(Route::Albums);
        state.open_search();
        state.search_query = "flores".into();
        assert_eq!(state.section_label(), "Buscar");
        state.escape();
        assert!(!state.search_open);
        assert!(state.search_query.is_empty());
        assert_eq!(state.route, Route::Albums);
    }

    #[test]
    fn escape_closes_in_visual_stack_order() {
        let mut state = UiState::default();
        state.navigate(Route::Songs);
        state.open_now_playing();
        state.open_queue();
        state.sleep_anchor = Some((90, 100));
        assert!(state.escape());
        assert!(state.queue_open);
        assert!(state.escape());
        assert!(!state.queue_open);
        assert!(state.now_playing_open);
        assert!(state.escape());
        assert!(!state.now_playing_open);
        assert!(state.escape());
        assert_eq!(state.route, Route::Home);
        assert!(!state.escape());
    }

    #[test]
    fn library_groups_search_and_favorites_are_derived_once() {
        let rows = vec![
            TrackRow::new(
                track(1, "Flores", "Ana", "Uno", "Pop"),
                Some("cover-1".into()),
            ),
            TrackRow::new(track(2, "Noche", "Beto", "Dos", "Rock"), None),
            TrackRow::new(
                track(3, "Otra", "Ana", "Tres", "Pop"),
                Some("cover-3".into()),
            ),
        ];
        let library = LibraryData::from_library(rows, Vec::new());
        assert_eq!(library.track_count(), 3);
        assert_eq!(library.album_count(), 3);
        assert_eq!(library.artist_count(), 2);
        let ana = library
            .artists
            .iter()
            .find(|artist| artist.name == "Ana")
            .unwrap();
        assert_eq!(ana.track_indices, vec![0, 2]);
        assert_eq!(ana.album_count, 2);
        assert_eq!(library.favorite_indices(), vec![1]);
        assert_eq!(library.search("ana"), vec![0, 2]);
        assert_eq!(library.search("rock"), vec![1]);
        assert_eq!(library.search("  ").len(), 3);
        assert_eq!(library.recent_indices.len(), 3);
        assert!(!library.has_listening_history);
    }

    #[test]
    fn library_title_order_preserves_playback_identity() {
        let rows = vec![
            TrackRow::new(track(1, "Pista 11", "B", "Album 10", "Pop"), None),
            TrackRow::new(track(2, "Pista 2", "A", "Album 2", "Pop"), None),
        ];
        let library = LibraryData::from_library(rows, vec![]);
        assert_eq!(library.song_order, vec![1, 0]);
        assert_eq!(library.albums[library.album_order[0]].title, "Album 2");
        assert_eq!(library.tracks[library.song_order[0]].track.id, 2);
        let visible = library.visible_tracks(TrackListScope::Songs, "pista");
        assert_eq!(
            visible.identities,
            vec![
                library.tracks[1].identity.clone(),
                library.tracks[0].identity.clone()
            ]
        );
        let resolved = library.resolve_playback(&visible.identities).unwrap();
        assert_eq!(
            resolved.iter().map(|track| track.id).collect::<Vec<_>>(),
            vec![2, 1]
        );
        assert_eq!(library.recent_indices, vec![0, 1]);
    }

    #[test]
    fn library_facade_preserves_occurrence_identity_and_folded_filter() {
        let mut first = track(7, "Alba 10", "Ana", "Uno", "Canción");
        first.path = r"C:\Music\same.flac".into();
        first.love = 1;
        let mut duplicate = first.clone();
        duplicate.title = "Alba 2".into();
        duplicate.genres = vec!["Rock".into()];
        let mut remote = track(0, "Remota", "Beto", "Sesión", "Rock");
        remote.path = "plugin://source/session/remote".into();
        let rows = vec![
            TrackRow::new(first, None),
            TrackRow::new(duplicate, None),
            TrackRow::new(remote, None),
        ];
        let library = LibraryData::from_library(rows, Vec::new());

        assert_eq!(library.tracks[0].identity.occurrence, 0);
        assert_eq!(library.tracks[1].identity.occurrence, 1);
        assert_eq!(library.tracks[2].identity.track_id, 0);
        assert_eq!(
            library
                .visible_tracks(TrackListScope::Songs, "alba")
                .indices,
            vec![1, 0]
        );
        assert_eq!(
            library
                .visible_tracks(TrackListScope::Songs, "cancion")
                .indices,
            vec![0]
        );
        assert_eq!(
            library
                .visible_tracks(TrackListScope::Favorites, "2")
                .indices,
            vec![1]
        );
        assert_eq!(library.favorite_indices(), vec![0, 1]);
        let requested = vec![
            library.tracks[1].identity.clone(),
            library.tracks[2].identity.clone(),
            library.tracks[0].identity.clone(),
        ];
        let resolved = library.resolve_playback(&requested).unwrap();
        assert_eq!(
            resolved
                .iter()
                .map(|track| track.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Alba 2", "Remota", "Alba 10"]
        );
    }

    #[test]
    fn opening_settings_clears_the_previous_visible_error() {
        let mut state = UiState::default();
        assert!(state.settings_error.is_none());
        state.settings_error = Some("fallo previo".into());
        state.open_settings(2);
        assert!(state.settings_error.is_none());
    }

    #[test]
    fn home_shelves_keep_source_order_and_pad_short_history_once() {
        let rows = (1..=14)
            .rev()
            .map(|id| TrackRow::new(track(id, "Song", "Ana", "A", "Pop"), None))
            .collect();
        let mut library = LibraryData::from_library(rows, Vec::new());
        assert_eq!(library.recent_indices, (0..12).collect::<Vec<_>>());
        library.tracks[9].track.date_last_played = 10;
        library.tracks[9].track.play_count = 5;
        library.tracks[13].track.play_count = 4;
        library.refresh_home_shelves();
        assert_eq!(&library.recent_indices[..4], &[9, 13, 0, 1]);
        assert_eq!(
            library.recent_indices.iter().filter(|&&i| i == 9).count(),
            1
        );
    }

    #[test]
    fn home_shelves_cache_history_and_artist_prominence() {
        let mut first = track(1, "Uno", "Ana", "A", "Pop");
        first.date_last_played = 100;
        let second = track(2, "Dos", "Beto", "B", "Rock");
        let mut third = track(3, "Tres", "Ana", "C", "Pop");
        third.date_last_played = 300;
        let rows = vec![
            TrackRow::new(first, None),
            TrackRow::new(second, None),
            TrackRow::new(third, None),
        ];
        let library = LibraryData::from_library(rows, Vec::new());
        assert!(library.has_listening_history);
        assert_eq!(library.recent_indices, vec![2, 0, 1]);
        assert_eq!(library.home_artist_indices[0], 0);
    }

    #[test]
    fn lyrics_and_playlist_modals_own_escape_and_close_on_navigation() {
        let mut state = UiState::default();
        state.open_now_playing();
        state.lyrics_editor_open = true;
        state.lyrics_editor_draft = "[00:01.00]Hola".into();
        assert!(state.escape());
        assert!(!state.lyrics_editor_open);
        assert!(state.lyrics_editor_draft.is_empty());
        assert!(state.now_playing_open);

        state.open_create_playlist();
        state.playlist_draft = "Nueva".into();
        assert!(state.escape());
        assert!(state.playlist_dialog.is_none());
        assert!(state.playlist_draft.is_empty());

        state.open_rename_playlist("lista.m3u8".into(), "Antigua".into());
        assert_eq!(state.playlist_draft, "Antigua");
        assert_eq!(state.playlist_cursor, "Antigua".len());
        assert_eq!(state.playlist_dialog_focus, PlaylistDialogFocus::Field);
        state.navigate(Route::Songs);
        assert!(state.playlist_dialog.is_none());
    }

    #[test]
    fn delete_dialog_starts_on_cancel_and_only_tabs_between_buttons() {
        let mut state = UiState::default();
        state.open_delete_playlist("lista.m3u8".into(), "Lista".into());
        let kind = state.playlist_dialog.clone().expect("diálogo de borrado");
        assert_eq!(state.playlist_dialog_focus, PlaylistDialogFocus::Cancel);
        assert!(!kind.has_field());
        assert_eq!(
            kind.cycle_focus(PlaylistDialogFocus::Cancel, false),
            PlaylistDialogFocus::Submit
        );
        assert_eq!(
            kind.cycle_focus(PlaylistDialogFocus::Submit, true),
            PlaylistDialogFocus::Cancel
        );
        assert_eq!(
            kind.cycle_focus(PlaylistDialogFocus::Field, false),
            PlaylistDialogFocus::Submit
        );
        state.close_playlist_dialog();
        assert_eq!(state.playlist_dialog_focus, PlaylistDialogFocus::Field);
    }

    #[test]
    fn playlist_dialog_focus_cycle_covers_field_and_buttons() {
        let kind = PlaylistDialogKind::Create;
        assert_eq!(
            kind.cycle_focus(PlaylistDialogFocus::Field, false),
            PlaylistDialogFocus::Submit
        );
        assert_eq!(
            kind.cycle_focus(PlaylistDialogFocus::Submit, false),
            PlaylistDialogFocus::Cancel
        );
        assert_eq!(
            kind.cycle_focus(PlaylistDialogFocus::Cancel, false),
            PlaylistDialogFocus::Field
        );
        assert_eq!(
            kind.cycle_focus(PlaylistDialogFocus::Field, true),
            PlaylistDialogFocus::Cancel
        );
        let mut state = UiState::default();
        state.open_rename_playlist("lista.m3u8".into(), "Hoja ñ".into());
        state.playlist_cursor = "Hoja".len();
        state.playlist_selection_anchor = Some("Hoja ñ".len());
        assert_eq!(
            state.playlist_selection(),
            Some("Hoja".len().."Hoja ñ".len())
        );
        state.playlist_selection_anchor = Some(state.playlist_cursor);
        assert!(state.playlist_selection().is_none());
    }
}
