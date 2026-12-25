//! Shared library queries, ordering and projection types.
//!
//! This module owns the catalogue rules that used to live in desktop shells:
//! grouping by album identity, artist/genre/folder buckets, Home shelves,
//! search matching/ranking, natural title order and stable track identities.
//! It is a pure projection over domain values: no SQLite, network, filesystem
//! or windowing access belongs here.

mod catalog;
mod folders;
mod genres;
mod identity;
mod ordering;
mod playlists;
mod query;
mod search;
mod selection;

pub use catalog::{artist_key, AlbumGroup, ArtistGroup, FolderGroup, GenreGroup, LibraryCatalog};
pub use folders::{
    folder_display_name, folder_path_is_within, folder_path_key, folder_paths_equal,
    folder_relative_path, normalized_folder_path, FolderBrowser, FolderChoice, FolderCrumb,
    FolderEntry,
};
pub use genres::{genre_key, GenreChoice, GenreSelection, ALL_GENRES_LABEL, UNTAGGED_GENRE_LABEL};
pub use identity::{CatalogTrack, TrackIdentity};
pub use ordering::{fold_text, natural_cmp, natural_title_key, normalize_nfc, NaturalTitleKey};
pub use playlists::{playlist_path_key, CustomPlaylistSnapshot};
pub use query::LibraryRequestTracker;
pub use search::{search_match_score, LibrarySearchResults, SearchTrackHit};
pub use selection::{AlbumDetail, ArtistDetail, TrackList, TrackListScope};

#[cfg(test)]
mod tests;
