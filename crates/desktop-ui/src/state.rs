use std::collections::BTreeMap;

use ciacco_core::models::{Playlist, Track};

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

#[derive(Clone, Debug)]
pub struct TrackRow {
    pub track: Track,
    pub artist_label: String,
    pub artwork_path: Option<String>,
}

impl TrackRow {
    pub fn new(track: Track, artwork_path: Option<String>) -> Self {
        let artist_label = track.artists.join(", ");
        Self {
            track,
            artist_label,
            artwork_path,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AlbumGroup {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub year: u32,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ArtistGroup {
    pub name: String,
    pub album_count: usize,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct GenreGroup {
    pub name: String,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct FolderGroup {
    pub name: String,
    pub path: String,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct LibraryData {
    pub tracks: Vec<TrackRow>,
    pub albums: Vec<AlbumGroup>,
    pub album_order: Vec<usize>,
    pub song_order: Vec<usize>,
    pub artists: Vec<ArtistGroup>,
    pub genres: Vec<GenreGroup>,
    pub folders: Vec<FolderGroup>,
    pub playlists: Vec<Playlist>,
    pub recent_indices: Vec<usize>,
    pub home_artist_indices: Vec<usize>,
    pub has_listening_history: bool,
}

fn title_key(title: &str) -> (String, usize, String) {
    let prefix = title.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = title[prefix.len()..].trim_start_matches('0');
    (prefix.to_lowercase(), number.len(), number.to_owned())
}

impl LibraryData {
    pub fn from_library(tracks: Vec<TrackRow>, playlists: Vec<Playlist>) -> Self {
        let mut albums: BTreeMap<String, AlbumGroup> = BTreeMap::new();
        let mut artists: BTreeMap<String, ArtistGroup> = BTreeMap::new();
        let mut genres: BTreeMap<String, GenreGroup> = BTreeMap::new();
        let mut folders: BTreeMap<String, FolderGroup> = BTreeMap::new();

        for (index, row) in tracks.iter().enumerate() {
            let album_key = if row.track.album_key.is_empty() {
                row.track.album_title.clone()
            } else {
                row.track.album_key.clone()
            };
            let album_title = if row.track.album_title.is_empty() {
                "Álbum desconocido".to_owned()
            } else {
                row.track.album_title.clone()
            };
            let album = albums
                .entry(album_key.clone())
                .or_insert_with(|| AlbumGroup {
                    key: album_key,
                    title: album_title,
                    artist: row.artist_label.clone(),
                    year: row.track.year,
                    track_indices: Vec::new(),
                    artwork_path: row.artwork_path.clone(),
                });
            album.track_indices.push(index);
            if album.artwork_path.is_none() {
                album.artwork_path = row.artwork_path.clone();
            }

            for artist_name in &row.track.artists {
                let artist = artists
                    .entry(artist_name.clone())
                    .or_insert_with(|| ArtistGroup {
                        name: artist_name.clone(),
                        album_count: 0,
                        track_indices: Vec::new(),
                        artwork_path: row.artwork_path.clone(),
                    });
                artist.track_indices.push(index);
                if artist.artwork_path.is_none() {
                    artist.artwork_path = row.artwork_path.clone();
                }
            }

            for genre_name in &row.track.genres {
                let genre = genres
                    .entry(genre_name.clone())
                    .or_insert_with(|| GenreGroup {
                        name: genre_name.clone(),
                        track_indices: Vec::new(),
                        artwork_path: row.artwork_path.clone(),
                    });
                genre.track_indices.push(index);
                if genre.artwork_path.is_none() {
                    genre.artwork_path = row.artwork_path.clone();
                }
            }

            let folder_path = std::path::Path::new(&row.track.path)
                .parent()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !folder_path.is_empty() {
                let name = std::path::Path::new(&folder_path)
                    .file_name()
                    .map(|value| value.to_string_lossy().into_owned())
                    .unwrap_or_else(|| folder_path.clone());
                let folder = folders
                    .entry(folder_path.clone())
                    .or_insert_with(|| FolderGroup {
                        name,
                        path: folder_path,
                        track_indices: Vec::new(),
                        artwork_path: row.artwork_path.clone(),
                    });
                folder.track_indices.push(index);
                if folder.artwork_path.is_none() {
                    folder.artwork_path = row.artwork_path.clone();
                }
            }
        }

        for artist in artists.values_mut() {
            let mut album_keys = std::collections::BTreeSet::new();
            for index in &artist.track_indices {
                if let Some(row) = tracks.get(*index) {
                    album_keys.insert(row.track.album_key.as_str());
                }
            }
            artist.album_count = album_keys.len();
        }

        let mut albums: Vec<_> = albums.into_values().collect();
        albums.sort_by(|left, right| {
            left.title
                .to_lowercase()
                .cmp(&right.title.to_lowercase())
                .then_with(|| left.key.cmp(&right.key))
        });
        let artists = artists.into_values().collect();
        let genres = genres.into_values().collect();
        let folders = folders.into_values().collect();

        // Keep the original indices for playback and the Home shelves. The
        // library grids have their own title ordering, including numeric suffixes.
        let mut album_order: Vec<_> = (0..albums.len()).collect();
        album_order.sort_by_cached_key(|&i| title_key(&albums[i].title));
        let mut song_order: Vec<_> = (0..tracks.len()).collect();
        song_order.sort_by_cached_key(|&i| title_key(&tracks[i].track.title));
        let mut data = Self {
            album_order,
            song_order,
            tracks,
            albums,
            artists,
            genres,
            folders,
            playlists,
            recent_indices: Vec::new(),
            home_artist_indices: Vec::new(),
            has_listening_history: false,
        };
        data.refresh_home_shelves();
        data
    }

    /// Recomputes the small Home previews once per library/history update
    /// instead of sorting the complete catalogue on every repaint.
    pub fn refresh_home_shelves(&mut self) {
        // TrackCatalog::keep preserves source order for equal scores.
        let ranked = |limit: usize, score: fn(&Track) -> i64, positive: bool| {
            let mut best = Vec::with_capacity(limit + 1);
            for (index, row) in self.tracks.iter().enumerate() {
                let value = score(&row.track);
                if positive && value <= 0 {
                    continue;
                }
                let pos = best.partition_point(|&(previous, _)| previous >= value);
                if pos < limit {
                    best.insert(pos, (value, index));
                    best.truncate(limit);
                }
            }
            best.into_iter().map(|(_, index)| index).collect::<Vec<_>>()
        };
        let mut recent = ranked(8, |track| track.date_last_played, true);
        self.has_listening_history = !recent.is_empty();
        if self.has_listening_history && recent.len() < 6 {
            for i in ranked(8, |track| i64::from(track.play_count), true) {
                if !recent.contains(&i) {
                    recent.push(i);
                }
            }
        }
        if recent.len() < 6 {
            for i in ranked(12, |track| track.date_added, false) {
                if !recent.contains(&i) {
                    recent.push(i);
                }
            }
        }
        self.recent_indices = recent;

        let mut artists: Vec<usize> = (0..self.artists.len()).collect();
        artists.sort_by_key(|index| std::cmp::Reverse(self.artists[*index].track_indices.len()));
        artists.truncate(8);
        self.home_artist_indices = artists;
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn album_count(&self) -> usize {
        self.albums.len()
    }

    pub fn artist_count(&self) -> usize {
        self.artists.len()
    }

    pub fn favorite_indices(&self) -> Vec<usize> {
        self.tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| (row.track.love > 0).then_some(index))
            .collect()
    }

    pub fn search(&self, query: &str) -> Vec<usize> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return (0..self.tracks.len()).collect();
        }
        self.tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let haystack = format!(
                    "{} {} {} {}",
                    row.track.title,
                    row.artist_label,
                    row.track.album_title,
                    row.track.genres.join(" ")
                )
                .to_lowercase();
                haystack.contains(&needle).then_some(index)
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiState {
    pub route: Route,
    pub previous_route: Route,
    pub search_open: bool,
    pub search_query: String,
    pub search_tab: usize,
    pub selected_album: Option<usize>,
    pub collection_filter: String,
    pub settings_query: String,
    pub sleep_anchor: Option<(i32, i32)>,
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
            collection_filter: String::new(),
            settings_query: String::new(),
            sleep_anchor: None,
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
        }
    }
}

impl UiState {
    pub fn navigate(&mut self, route: Route) {
        if self.search_open {
            self.search_open = false;
            self.search_query.clear();
        }
        if route != self.route {
            self.collection_filter.clear();
            self.settings_query.clear();
            self.previous_route = self.route;
            self.route = route;
        }
        self.now_playing_open = false;
        self.queue_open = false;
        self.queue_save_open = false;
        self.queue_save_name.clear();
        self.close_custom_colors();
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
    }

    pub fn escape(&mut self) -> bool {
        if self.sleep_anchor.take().is_some() {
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
        assert_eq!(library.recent_indices, vec![0, 1]);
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
}
