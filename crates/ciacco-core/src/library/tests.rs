use std::cmp::Ordering;

use crate::contracts::CoreError;
use crate::models::{CustomPlaylist, Folder, Playlist, Track};

use super::{
    fold_text, folder_path_is_within, folder_paths_equal, natural_cmp, normalized_folder_path,
    playlist_path_key, search_match_score, CatalogTrack, CustomPlaylistSnapshot, GenreSelection,
    LibraryCatalog, LibraryRequestTracker, TrackIdentity, TrackListScope, ALL_GENRES_LABEL,
    UNTAGGED_GENRE_LABEL,
};

fn track(id: i64, title: &str, artist: &str, album: &str, genre: &str) -> Track {
    Track {
        id,
        path: format!("C:/Music/{artist}/{album}/{title}_{id}.flac"),
        file_name: format!("{title}.flac"),
        title: title.into(),
        artists: vec![artist.into()],
        album_title: album.into(),
        album_key: format!("{artist}|{album}"),
        genres: vec![genre.into()],
        duration_ms: 180_000,
        year: 2020,
        ..Track::default()
    }
}

fn row(track: Track, artwork_path: Option<&str>) -> CatalogTrack {
    CatalogTrack::new(track, artwork_path.map(str::to_owned))
}

fn playlist(name: &str, folder: &str) -> Playlist {
    Playlist {
        name: name.into(),
        path: format!("C:/Playlists/{folder}/{name}.m3u8"),
        folder_name: folder.into(),
        track_count: 3,
    }
}

#[test]
fn groups_search_and_favorites_are_projection_only() {
    let mut night = track(2, "Noche", "Beto", "Dos", "Rock");
    night.love = 1;
    let rows = vec![
        row(track(1, "Flores", "Ana", "Uno", "Pop"), Some("cover-1")),
        row(night, None),
        row(track(3, "Otra", "Ana", "Tres", "Pop"), Some("cover-3")),
    ];
    let library = LibraryCatalog::from_library(rows, Vec::new());

    assert_eq!(library.track_count(), 3);
    assert_eq!(library.album_count(), 3);
    assert_eq!(library.artist_count(), 2);
    let ana = library
        .artists
        .iter()
        .find(|artist| artist.name == "Ana")
        .expect("Ana group");
    assert_eq!(ana.track_indices, vec![0, 2]);
    assert_eq!(ana.album_count, 2);
    assert_eq!(ana.artwork_path.as_deref(), Some("cover-1"));
    assert_eq!(library.favorite_indices(), vec![1]);
    assert_eq!(library.search("ana"), vec![0, 2]);
    assert_eq!(library.search("rock"), vec![1]);
    assert_eq!(library.search("  ").len(), 3);
    assert_eq!(library.recent_indices.len(), 3);
    assert!(!library.has_listening_history);
}

#[test]
fn natural_order_handles_numbers_case_and_diacritics() {
    assert_eq!(fold_text("Canción Ñandú"), "cancion nandu");
    assert_eq!(fold_text("Cafe\u{0301}"), "cafe");
    assert_eq!(natural_cmp("Pista 2", "Pista 10"), Ordering::Less);
    assert_eq!(natural_cmp("Pista 2", "Pista 02"), Ordering::Less);
    assert_eq!(natural_cmp("Canción 2", "cancion 10"), Ordering::Less);

    let rows = vec![
        row(track(1, "Pista 11", "B", "Álbum 10", "Pop"), None),
        row(track(2, "Pista 2", "A", "album 2", "Pop"), None),
        row(track(3, "pista 02", "C", "Álbum 02", "Pop"), None),
        row(track(4, "Pista 10", "D", "Album 10", "Pop"), None),
        row(track(5, "pista 1", "E", "Álbum 1", "Pop"), None),
    ];
    let library = LibraryCatalog::from_library(rows, Vec::new());
    assert_eq!(library.song_order, vec![4, 1, 2, 3, 0]);
    let album_titles: Vec<&str> = library
        .album_order
        .iter()
        .map(|&index| library.albums[index].title.as_str())
        .collect();
    assert_eq!(
        album_titles,
        vec!["Álbum 1", "album 2", "Álbum 02", "Álbum 10", "Album 10"]
    );
    assert_eq!(library.tracks[library.song_order[0]].track.id, 5);
}

#[test]
fn homonymous_albums_keep_their_own_identity() {
    let mut first = track(1, "Uno", "Ana", "Hits", "Pop");
    first.album_key = "artist-a|hits".into();
    let mut second = track(2, "Dos", "Beto", "Hits", "Pop");
    second.album_key = "artist-b|hits".into();
    let mut third = track(3, "Tres", "Ana", "Hits", "Pop");
    third.album_key = "artist-a|hits".into();
    let mut unnamed = track(4, "Cuatro", "Carla", "Hits", "Pop");
    unnamed.album_key.clear();
    let library = LibraryCatalog::from_library(
        vec![
            row(first, None),
            row(second, None),
            row(third, None),
            row(unnamed, None),
        ],
        Vec::new(),
    );

    assert_eq!(library.albums.len(), 3);
    let keys: Vec<&str> = library
        .albums
        .iter()
        .map(|album| album.key.as_str())
        .collect();
    assert_eq!(keys, vec!["Hits", "artist-a|hits", "artist-b|hits"]);
    let detail = library.album_detail("artist-a|hits").expect("album detail");
    assert_eq!(detail.tracks.len(), 2);
    assert_eq!(detail.tracks.indices, vec![0, 2]);
    assert_eq!(library.album_track_list("Hits").unwrap().indices, vec![3]);
    assert_eq!(
        library.album_track_list("artist-b|hits").unwrap().indices,
        vec![1]
    );
}

#[test]
fn unknown_album_groups_are_merged_only_by_their_fallback_identity() {
    let mut one = track(1, "Uno", "Ana", "", "Pop");
    one.album_key.clear();
    let mut two = track(2, "Dos", "Beto", "", "Pop");
    two.album_key.clear();
    let mut other = track(3, "Tres", "Ana", "Otro", "Pop");
    other.album_key.clear();
    let library = LibraryCatalog::from_library(
        vec![row(one, None), row(two, None), row(other, None)],
        Vec::new(),
    );

    let unknown = library
        .albums
        .iter()
        .find(|album| album.key.is_empty())
        .expect("unknown album");
    assert_eq!(unknown.title, "Álbum desconocido");
    assert_eq!(unknown.track_indices, vec![0, 1]);
    assert!(library.albums.iter().any(|album| album.key == "Otro"));
    assert_eq!(library.album_track_list("Otro").unwrap().indices, vec![2]);
}

#[test]
fn artists_genres_and_artwork_are_deduplicated_per_track() {
    let mut first = track(1, "Uno", "Ana", "Compartido", "Pop");
    first.artists = vec!["Ana".into(), "Ana".into(), " ".into(), "Beto".into()];
    first.genres = vec!["Pop".into(), "Pop".into(), " ".into(), "Rock".into()];
    let second = track(2, "Dos", "Ana", "Compartido", "Pop");
    let library = LibraryCatalog::from_library(
        vec![row(first, None), row(second, Some("cover-2"))],
        Vec::new(),
    );

    let ana = library
        .artists
        .iter()
        .find(|artist| artist.name == "Ana")
        .unwrap();
    assert_eq!(ana.track_indices, vec![0, 1]);
    assert_eq!(ana.album_count, 1);
    assert_eq!(ana.artwork_path.as_deref(), Some("cover-2"));
    assert!(library
        .artists
        .iter()
        .all(|artist| !artist.name.trim().is_empty()));
    let pop = library
        .genres
        .iter()
        .find(|genre| genre.name == "Pop")
        .unwrap();
    assert_eq!(pop.track_indices, vec![0, 1]);
    assert_eq!(pop.artwork_path.as_deref(), Some("cover-2"));
    assert_eq!(library.albums[0].artwork_path.as_deref(), Some("cover-2"));
    let artist_detail = library.artist_detail("Ana").expect("artist detail");
    assert_eq!(artist_detail.album_keys, vec!["Ana|Compartido"]);
    assert_eq!(artist_detail.album_count, 1);
}

#[test]
fn artist_key_merges_homonyms_and_resolves_detail_without_catalog_indices() {
    let mut first = track(1, "Uno", "Ana", "Primero", "Pop");
    first.artists = vec!["Ana".into()];
    first.path = "C:/Music/A/001.flac".into();
    let mut second = track(2, "Dos", "ANA", "Segundo", "Rock");
    second.artists = vec![" ANA ".into(), "Beto".into()];
    second.path = "C:/Music/B/002.flac".into();
    let library =
        LibraryCatalog::from_library(vec![row(first, None), row(second, None)], Vec::new());

    assert_eq!(library.artists.len(), 2);
    let ana = library
        .artists
        .iter()
        .find(|artist| artist.key == "ana")
        .expect("merged artist");
    assert_eq!(ana.name, "Ana");
    assert_eq!(ana.track_indices, vec![0, 1]);
    assert_eq!(ana.album_count, 2);

    let detail = library.artist_detail_by_key("ana").expect("detail by key");
    assert_eq!(detail.key, "ana");
    assert_eq!(detail.name, "Ana");
    assert_eq!(detail.tracks.identities.len(), 2);
    assert_eq!(detail.tracks.identities[1].path, "C:/Music/B/002.flac");
    assert_eq!(library.artist_detail("ANA").unwrap().key, "ana");
    assert_eq!(
        library.artist_track_list_by_key("ana").unwrap().indices,
        vec![0, 1]
    );
    assert!(library.artist_detail_by_key("missing").is_none());
    assert_eq!(library.artists[1].key, "beto");
}

#[test]
fn album_artists_join_the_shared_artist_catalog_like_qt() {
    let mut track = track(7, "Colaboración", "Invitado", "Juntos", "Pop");
    track.artists = vec!["Invitado".into()];
    track.album_artists = vec!["Anfitrión".into()];
    let library = LibraryCatalog::from_tracks(vec![track], Vec::new());

    let host = library
        .artists
        .iter()
        .find(|artist| artist.key == "anfitrión")
        .expect("album artist is listed");
    assert_eq!(host.track_indices, vec![0]);
    assert_eq!(host.album_count, 1);
    assert_eq!(
        library
            .artist_track_list_by_key("anfitrión")
            .expect("album artist detail")
            .indices,
        vec![0]
    );
    assert!(library
        .artists
        .iter()
        .any(|artist| artist.key == "invitado"));
}

#[test]
fn folders_playlists_and_search_categories_keep_snapshot_indices() {
    let mut first = track(1, "Alba", "Ana", "Uno", "Pop");
    first.path = "C:/Music/Ana/Alba.flac".into();
    first.file_name = "Alba.flac".into();
    let mut second = track(2, "Noche", "Beto", "Dos", "Rock");
    second.path = "C:/Music/Beto/Noche.flac".into();
    second.file_name = "Noche.flac".into();
    let playlists = vec![
        playlist("Mix viaje", "Favoritas"),
        playlist("Estudio", "Tarde"),
    ];
    let library =
        LibraryCatalog::from_library(vec![row(first, None), row(second, None)], playlists);

    let folders: Vec<&str> = library
        .folders
        .iter()
        .map(|folder| folder.name.as_str())
        .collect();
    assert_eq!(folders, vec!["Ana", "Beto"]);
    assert_eq!(
        library.folder_track_list("C:/Music/Ana").unwrap().indices,
        vec![0]
    );
    assert_eq!(library.genre_track_list("Rock").unwrap().indices, vec![1]);
    assert_eq!(library.artist_track_list("Beto").unwrap().indices, vec![1]);
    assert_eq!(
        library.playlist_identity(0),
        Some("C:/Playlists/Favoritas/Mix viaje.m3u8")
    );
    let results = library.search_results("viaje");
    assert!(results.tracks.is_empty());
    assert_eq!(results.playlists, vec![0]);
    assert_eq!(
        library.search_results("tarde").playlists,
        vec![1],
        "playlist folder participates in matching"
    );
    assert_eq!(library.search_results("beat").artists, Vec::<usize>::new());
}

#[test]
fn ranked_search_is_folded_stable_and_separate_from_collection_order() {
    let rows = vec![
        row(track(1, "Pista 001", "Artista 1", "Álbum 1", "Pop"), None),
        row(
            track(2, "Pista 001 en vivo", "Artista 1", "Álbum 1", "Pop"),
            None,
        ),
        row(
            track(3, "Otra pista", "Artista 1", "Pista 001", "Pop"),
            None,
        ),
        row(track(4, "Sin relación", "Nada", "Nada", "Canción"), None),
    ];
    let library = LibraryCatalog::from_library(rows, Vec::new());
    let song_order = library.song_order.clone();
    let album_order = library.album_order.clone();

    let results = library.search_results("pista 001");
    assert_eq!(results.track_indices(), vec![0, 1, 2]);
    assert!(results.tracks[0].score > results.tracks[1].score);
    assert!(results.tracks[1].score >= results.tracks[2].score);
    assert_eq!(library.song_order, song_order);
    assert_eq!(library.album_order, album_order);

    let folded = library.search_results("cancion");
    assert_eq!(folded.track_indices(), vec![3]);
    assert_eq!(
        folded.tracks[0].score, 0,
        "genre-only matches are not promoted"
    );
    assert_eq!(library.search("cancion"), vec![3]);

    let ties = LibraryCatalog::from_library(
        vec![
            row(track(1, "Mismo", "A", "Uno", "Pop"), None),
            row(track(2, "Mismo", "B", "Dos", "Pop"), None),
        ],
        Vec::new(),
    );
    assert_eq!(ties.search_results("mismo").track_indices(), vec![0, 1]);
    assert!(search_match_score("Pista 001", "A", "B", "pista 001") > 0);
}

#[test]
fn visible_tracks_follow_scope_filter_and_natural_order() {
    let mut first = track(1, "Zeta 2", "Ana", "Uno", "Pop");
    first.love = 1;
    let mut second = track(2, "Alba 10", "Ana", "Dos", "Canción");
    second.file_name = "edicion especial.flac".into();
    let mut third = track(3, "Alba 2", "Beto", "Tres", "Rock");
    third.love = 1;
    let library = LibraryCatalog::from_library(
        vec![row(first, None), row(second, None), row(third, None)],
        Vec::new(),
    );

    let songs = library.visible_tracks(TrackListScope::Songs, "");
    assert_eq!(songs.indices, vec![2, 1, 0]);
    assert_eq!(songs.identities.len(), 3);
    assert_eq!(songs.identities[0], library.tracks[2].identity);
    assert_eq!(songs.position_of(&library.tracks[0].identity), Some(2));

    let favorites = library.visible_tracks(TrackListScope::Favorites, "");
    assert_eq!(favorites.indices, vec![2, 0]);
    let filtered = library.visible_tracks(TrackListScope::Songs, "EDICION");
    assert_eq!(filtered.indices, vec![1]);
    let folded = library.visible_tracks(TrackListScope::Songs, "cancion");
    assert_eq!(folded.indices, vec![1]);
    let filtered_favorite = library.visible_tracks(TrackListScope::Favorites, "beto");
    assert_eq!(filtered_favorite.indices, vec![2]);
    let none = library.visible_tracks(TrackListScope::Favorites, "carla");
    assert!(none.is_empty());
}

#[test]
fn duplicate_rows_and_zero_ids_resolve_to_exact_occurrences() {
    let mut duplicate_a = track(7, "Uno", "Ana", "Uno", "Pop");
    duplicate_a.path = "C:/Music/Ana/duplicada.flac".into();
    let mut duplicate_b = track(7, "Dos", "Ana", "Uno", "Pop");
    duplicate_b.path = "C:/Music/Ana/duplicada.flac".into();
    let first_duplicate_identity = TrackIdentity {
        track_id: 7,
        path: "C:/Music/Ana/duplicada.flac".into(),
        occurrence: 0,
    };
    let second_duplicate_identity = TrackIdentity {
        track_id: 7,
        path: "C:/Music/Ana/duplicada.flac".into(),
        occurrence: 1,
    };
    let mut remote_a = track(0, "Remota A", "Fuente", "Sesión", "Pop");
    remote_a.path = "plugin://one/session/a".into();
    let mut remote_b = track(0, "Remota B", "Fuente", "Sesión", "Pop");
    remote_b.path = "plugin://two/session/b".into();

    let library = LibraryCatalog::from_library(
        vec![
            row(duplicate_a, None),
            row(duplicate_b, None),
            row(remote_a, None),
            row(remote_b, None),
        ],
        Vec::new(),
    );
    assert_eq!(library.tracks[0].identity, first_duplicate_identity);
    assert_eq!(library.tracks[1].identity, second_duplicate_identity);
    assert_ne!(library.tracks[2].identity, library.tracks[3].identity);
    assert_eq!(library.tracks[2].identity.occurrence, 0);
    assert_eq!(library.tracks[3].identity.occurrence, 0);

    let visible = library.visible_tracks(TrackListScope::Songs, "");
    assert_eq!(
        visible.identities,
        vec![
            library.tracks[1].identity.clone(),
            library.tracks[2].identity.clone(),
            library.tracks[3].identity.clone(),
            library.tracks[0].identity.clone(),
        ]
    );
    let requested = vec![
        library.tracks[1].identity.clone(),
        library.tracks[3].identity.clone(),
        library.tracks[0].identity.clone(),
    ];
    let resolved = library
        .resolve_playback(&requested)
        .expect("identities resolve in requested order");
    let titles: Vec<&str> = resolved.iter().map(|track| track.title.as_str()).collect();
    assert_eq!(titles, vec!["Dos", "Remota B", "Uno"]);

    let mut rebuilt = library.clone();
    rebuilt.tracks.remove(1);
    let stale = rebuilt.resolve_playback(&[second_duplicate_identity]);
    assert!(matches!(stale, Err(CoreError::Conflict(_))));
    let wrong_path = rebuilt.resolve_playback(&[TrackIdentity {
        track_id: 7,
        path: "C:/Music/Ana/otra.flac".into(),
        occurrence: 0,
    }]);
    assert!(matches!(wrong_path, Err(CoreError::Conflict(_))));
    assert!(rebuilt.resolve_playback(&[]).unwrap().is_empty());
}

#[test]
fn empty_catalog_is_safe_and_rejects_nonempty_stale_selection() {
    let library = LibraryCatalog::from_library(Vec::new(), Vec::new());
    assert_eq!(library.track_count(), 0);
    assert_eq!(library.album_count(), 0);
    assert_eq!(library.artist_count(), 0);
    assert!(library.favorite_indices().is_empty());
    assert!(library.search("").is_empty());
    assert!(library.search_results("cualquiera").is_empty());
    assert!(library.visible_tracks(TrackListScope::Songs, "").is_empty());
    assert!(library.album_detail("nada").is_none());
    assert!(library.artist_detail("nadie").is_none());
    assert_eq!(
        library.normalize_genre_selection(&GenreSelection::All),
        None
    );
    assert!(!library.has_listening_history);
    assert!(library.recent_identities.is_empty());
    assert!(library.resolve_playback(&[]).unwrap().is_empty());
    let stale = library.resolve_playback(&[TrackIdentity {
        track_id: 1,
        path: "C:/Music/a.flac".into(),
        occurrence: 0,
    }]);
    assert!(matches!(stale, Err(CoreError::Conflict(_))));
}

#[test]
fn home_shelves_preserve_source_order_and_history_padding() {
    let rows: Vec<CatalogTrack> = (1..=14)
        .rev()
        .map(|id| row(track(id, "Song", "Ana", "A", "Pop"), None))
        .collect();
    let mut library = LibraryCatalog::from_library(rows, Vec::new());
    assert_eq!(library.recent_indices, (0..12).collect::<Vec<_>>());
    assert_eq!(library.recent_identities.len(), 12);
    assert_eq!(library.recent_identities[0], library.tracks[0].identity);
    assert!(!library.has_listening_history);

    library.tracks[9].track.date_last_played = 10;
    library.tracks[9].track.play_count = 5;
    library.tracks[13].track.play_count = 4;
    library.refresh_home_shelves();
    assert!(library.has_listening_history);
    assert_eq!(&library.recent_indices[..4], &[9, 13, 0, 1]);
    let unique: std::collections::HashSet<_> = library.recent_indices.iter().copied().collect();
    assert_eq!(unique.len(), library.recent_indices.len());
    assert_eq!(
        library.recent_identities.len(),
        library.recent_indices.len()
    );
    assert_eq!(library.recent_identities[0], library.tracks[9].identity);
    assert_eq!(library.home_artist_indices, vec![0]);
}

#[test]
fn home_shelves_pick_most_played_prominent_artists_deterministically() {
    let mut first = track(1, "Uno", "Ana", "A", "Pop");
    first.date_last_played = 100;
    let mut second = track(2, "Dos", "Beto", "B", "Rock");
    second.play_count = 7;
    let mut third = track(3, "Tres", "Ana", "C", "Pop");
    third.date_last_played = 300;
    let mut fourth = track(4, "Cuatro", "Carla", "D", "Pop");
    fourth.date_last_played = 200;
    let mut fifth = track(5, "Cinco", "Carla", "E", "Pop");
    fifth.date_last_played = 50;
    let library = LibraryCatalog::from_library(
        vec![
            row(first, None),
            row(second, None),
            row(third, None),
            row(fourth, None),
            row(fifth, None),
        ],
        Vec::new(),
    );
    assert_eq!(library.recent_indices[0], 2);
    assert_eq!(library.recent_indices[1], 3);
    assert_eq!(library.home_artist_indices[0], 0, "Ana has two tracks");
    let carla_position = library
        .artists
        .iter()
        .position(|artist| artist.name == "Carla")
        .unwrap();
    assert_eq!(library.home_artist_indices[1], carla_position);
}

#[test]
fn request_tracker_rejects_superseded_and_duplicate_responses() {
    let mut tracker = LibraryRequestTracker::default();
    let first = tracker.begin();
    let second = tracker.begin();
    assert_eq!(tracker.current(), Some(second));
    assert!(!tracker.is_current(first));
    assert!(!tracker.accept(first));
    assert!(tracker.accept(second));
    assert!(!tracker.accept(second));
    let third = tracker.begin();
    tracker.cancel();
    assert!(!tracker.accept(third));
    assert_eq!(tracker.current(), None);
}

#[test]
fn genre_choices_include_all_and_untagged_and_preserve_qt_grouping() {
    let mut untagged = track(15, "Bruma", "Dani", "Sin etiqueta", "");
    untagged.path = "C:/Music/Dani/bruma.flac".into();
    untagged.genres.clear();
    let rows = vec![
        row(track(10, "Canción 10", "Ana", "Álbum B", "Rock"), None),
        row(track(11, "Canción 2", "Ana", "Álbum B", "rock"), None),
        row(track(12, "Zeta", "Beto", "Álbum A", "Rock"), None),
        row(track(13, "Música", "Carla", "Música", "Música"), None),
        row(track(14, "Música dos", "Carla", "Música", "Música "), None),
        row(untagged, None),
        row(track(16, "Alfa", "Beto", "Álbum A", "Rock"), None),
        row(track(17, "Etiqueta", "Eva", "Etiqueta", "Sin género"), None),
    ];
    let library = LibraryCatalog::from_library(rows, Vec::new());

    let rock = library
        .genres
        .iter()
        .find(|group| group.name == "Rock")
        .expect("Rock group");
    assert_eq!(rock.track_indices, vec![0, 1, 2, 6]);
    assert_eq!(
        library
            .genres
            .iter()
            .filter(|group| group.name.to_lowercase() == "rock")
            .count(),
        1
    );
    assert!(library.genres.iter().any(|group| group.name == "Música"));
    assert!(library.genres.iter().any(|group| group.name == "Música "));
    assert_eq!(
        library
            .genres
            .iter()
            .filter(|group| group.name == "Sin género")
            .count(),
        1
    );

    let choices = library.genre_choices("");
    assert_eq!(choices[0].selection, GenreSelection::All);
    assert_eq!(choices[0].label, ALL_GENRES_LABEL);
    assert_eq!(choices[0].track_count, 8);
    let untagged_choice = choices
        .iter()
        .find(|choice| choice.selection == GenreSelection::Untagged)
        .expect("untagged choice");
    assert_eq!(untagged_choice.label, UNTAGGED_GENRE_LABEL);
    assert_eq!(untagged_choice.track_count, 1);
    let literal = choices
        .iter()
        .find(|choice| choice.selection == GenreSelection::tagged("Sin género"))
        .expect("literal tag choice");
    assert_eq!(literal.label, "Sin género (etiqueta)");
    assert_ne!(literal.selection, untagged_choice.selection);

    let music_filtered = library.genre_choices("musica");
    assert_eq!(music_filtered.len(), 3);
    assert_eq!(
        music_filtered
            .iter()
            .filter(|choice| {
                matches!(&choice.selection, GenreSelection::Tagged(name)
                    if name.starts_with("Música"))
            })
            .count(),
        2
    );
    let untagged_filtered = library.genre_choices("sin genero");
    assert!(untagged_filtered
        .iter()
        .any(|choice| choice.selection == GenreSelection::Untagged));
    assert!(untagged_filtered.iter().any(|choice| {
        choice.selection == GenreSelection::tagged("Sin género")
            && choice.label == "Sin género (etiqueta)"
    }));
}

#[test]
fn genre_queries_filter_by_album_and_order_by_record_identity() {
    let mut first = track(10, "Canción 10", "Ana", "Álbum B", "Rock");
    first.album_key = "ana|album-b".into();
    first.disc_number = 2;
    first.track_number = 1;
    let mut second = track(11, "Canción 2", "Ana", "Álbum B", "rock");
    second.album_key = "ana|album-b".into();
    second.disc_number = 1;
    second.track_number = 2;
    let mut third = track(12, "Zeta", "Beto", "Álbum A", "Rock");
    third.album_key = "beto|album-a".into();
    third.disc_number = 1;
    third.track_number = 2;
    let mut fourth = track(16, "Alfa", "Beto", "Álbum A", "Rock");
    fourth.album_key = "beto|album-a".into();
    fourth.disc_number = 1;
    fourth.track_number = 1;
    let mut untagged = track(15, "Bruma", "Dani", "Suelto", "");
    untagged.genres.clear();
    let library = LibraryCatalog::from_library(
        vec![
            row(first, None),
            row(second, None),
            row(third, None),
            row(fourth, None),
            row(untagged, None),
        ],
        Vec::new(),
    );

    let rock = GenreSelection::tagged("Rock");
    let songs = library.genre_track_list_for(&rock, None, "");
    assert_eq!(songs.indices, vec![3, 2, 1, 0]);
    assert_eq!(songs.identities.len(), 4);
    assert_eq!(library.untagged_genre_track_list().indices, vec![4]);
    assert_eq!(library.all_genres_track_list().indices.len(), 5);

    let albums = library.genre_album_indices(&rock, "");
    let titles: Vec<&str> = albums
        .iter()
        .map(|&index| library.albums[index].title.as_str())
        .collect();
    assert_eq!(titles, vec!["Álbum A", "Álbum B"]);
    let filtered = library.genre_album_indices(&rock, "beto");
    assert_eq!(filtered.len(), 1);
    assert_eq!(library.albums[filtered[0]].title, "Álbum A");

    let album_b = library
        .genre_album_track_list(&rock, "ana|album-b", "")
        .expect("album B");
    assert_eq!(album_b.indices, vec![1, 0]);
    assert!(library
        .genre_album_track_list(&rock, "missing", "")
        .is_none());
    assert_eq!(
        library.normalize_genre_selection(&GenreSelection::tagged("rock")),
        Some(GenreSelection::tagged("Rock"))
    );
    assert_eq!(
        library.normalize_genre_selection(&GenreSelection::tagged("missing")),
        None
    );
}

#[test]
fn folder_roots_navigation_crumbs_up_subfolders_and_filters() {
    fn path_track(id: i64, title: &str, artist: &str, album: &str, path: &str) -> CatalogTrack {
        let mut value = track(id, title, artist, album, "Pop");
        value.path = path.into();
        row(value, None)
    }

    let roots = vec![
        Folder {
            id: 1,
            path: r"C:\Musica\".into(),
            show_in_collection: true,
        },
        Folder {
            id: 2,
            path: "C:/Musica2".into(),
            show_in_collection: true,
        },
    ];
    let rows = vec![
        path_track(1, "Raíz", "Ana", "Uno", r"C:\Musica\Raiz.flac"),
        path_track(2, "Vivo", "Beto", "Vivos", "c:/musica/Vivos/Uno.flac"),
        path_track(3, "Sala", "Carla", "Sala", "C:/Musica/Vivos/Sala/Dos.flac"),
        path_track(
            4,
            "Extra",
            "Dani",
            "Extra",
            "C:/Musica/Vivos extra/Tres.flac",
        ),
        path_track(5, "Fuera", "Eva", "Otra", "C:/Musica2/Fuera.flac"),
    ];
    let mut library = LibraryCatalog::from_library_with_roots(rows, Vec::new(), roots);

    assert_eq!(library.folder_roots.len(), 2);
    assert_eq!(library.folders[0].name, "Musica");
    assert_eq!(library.folders[0].track_indices, vec![0, 1, 2, 3]);
    assert_eq!(library.folders[1].name, "Musica2");
    assert_eq!(library.folders[1].track_indices, vec![4]);
    assert_eq!(
        library.folder_track_list(r"C:\Musica").unwrap().indices,
        vec![0, 1, 2, 3]
    );

    let root = library
        .folder_browser(None, "", true, "")
        .expect("root browser");
    assert_eq!(root.root_index, 0);
    assert_eq!(root.crumbs.len(), 1);
    assert_eq!(root.crumbs[0].name, "Musica");
    assert!(root.up.is_none());
    assert_eq!(root.tracks.indices, vec![0, 3, 2, 1]);
    let children: Vec<(&str, usize)> = root
        .subfolders
        .iter()
        .map(|child| (child.name.as_str(), child.track_count))
        .collect();
    assert_eq!(children, vec![("Vivos", 2), ("Vivos extra", 1)]);

    let root_direct = library
        .folder_browser(Some(r"C:\Musica"), "", false, "")
        .expect("root direct only");
    assert_eq!(root_direct.tracks.indices, vec![0]);
    assert_eq!(root_direct.subfolders.len(), 2);

    let vivos = library
        .folder_browser(Some("c:/musica"), "Vivos", false, "")
        .expect("Vivos direct");
    assert_eq!(vivos.tracks.indices, vec![1]);
    assert_eq!(vivos.subfolders.len(), 1);
    assert_eq!(vivos.subfolders[0].name, "Sala");
    assert_eq!(vivos.subfolders[0].track_count, 1);
    assert_eq!(vivos.crumbs[1].name, "Vivos");
    let up = vivos.up.expect("parent crumb");
    assert_eq!(up.relative_path, "");

    let sala = library
        .folder_browser(Some("C:/Musica"), "Vivos/Sala", true, "")
        .expect("Sala");
    assert_eq!(sala.tracks.indices, vec![2]);
    assert_eq!(
        sala.crumbs
            .iter()
            .map(|crumb| crumb.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Musica", "Vivos", "Sala"]
    );
    assert_eq!(sala.up.expect("up to Vivos").relative_path, "Vivos");

    let filtered = library
        .folder_browser(Some("C:/Musica"), "Vivos", true, "carla")
        .expect("filtered");
    assert_eq!(filtered.tracks.indices, vec![2]);
    assert_eq!(filtered.subfolders.len(), 1);
    assert_eq!(filtered.subfolders[0].track_count, 1);

    let from_path = library
        .folder_browser_at("c:/MUSICA/vivos/Sala/", true, "")
        .expect("browser from absolute path");
    assert_eq!(from_path.root_index, 0);
    assert_eq!(from_path.tracks.indices, vec![2]);

    library.set_folder_roots(vec![Folder {
        id: 9,
        path: "C:/Musica/Vivos".into(),
        show_in_collection: true,
    }]);
    assert_eq!(library.folder_roots.len(), 1);
    assert_eq!(library.folders[0].track_indices, vec![1, 2]);
}

#[test]
fn folder_choices_filter_roots_and_keep_catalog_indices() {
    let roots = vec![
        Folder {
            id: 1,
            path: r"C:\Musica".into(),
            show_in_collection: true,
        },
        Folder {
            id: 2,
            path: "C:/Musica2".into(),
            show_in_collection: true,
        },
    ];
    let rows = vec![
        row(
            Track {
                id: 1,
                title: "Uno".into(),
                path: r"C:\Musica\uno.flac".into(),
                ..Track::default()
            },
            None,
        ),
        row(
            Track {
                id: 2,
                title: "Dos".into(),
                path: r"C:\Musica2\dos.flac".into(),
                ..Track::default()
            },
            None,
        ),
    ];
    let library = LibraryCatalog::from_library_with_roots(rows, Vec::new(), roots);
    let all = library.folder_choices("");
    assert_eq!(
        all.iter()
            .map(|choice| (choice.index, choice.name.as_str(), choice.track_count))
            .collect::<Vec<_>>(),
        vec![(0, "Musica", 1), (1, "Musica2", 1)]
    );
    let filtered = library.folder_choices("MUSICA2");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].index, 1);
    assert_eq!(filtered[0].path, "C:/Musica2");
    assert!(library.folder_choices("no existe").is_empty());
}

#[test]
fn folder_path_helpers_normalize_nfc_windows_unc_and_posix_boundaries() {
    assert_eq!(
        normalized_folder_path(" C:/Mu\u{0301}sica\\Sub/ "),
        " C:/Música/Sub/ "
    );
    assert!(folder_paths_equal(
        "C:/Mu\u{0301}sica/Sub/",
        "c:\\Música\\sub"
    ));
    assert!(folder_path_is_within(r"\\NAS\Archivo\Sub", "//nas/archivo"));
    assert!(folder_path_is_within("/Music/Sub", "/Music"));
    assert!(!folder_path_is_within("/music/Sub", "/Music"));
    assert!(!folder_path_is_within(r"C:\Musica2\Sub", r"C:\Musica"));
}

#[test]
fn native_playlist_snapshot_and_entry_resolution_are_consistent() {
    fn custom(name: &str, path: &str, created_at: i64) -> CustomPlaylist {
        CustomPlaylist {
            name: name.into(),
            path: path.into(),
            track_paths: vec!["C:/Music/Canción.flac".into()],
            created_at,
        }
    }

    let old_path = "C:/Playlists/Ciacco/Mix.m3u8";
    let new_path = "C:/Playlists/Ciacco/mix.m3u8";
    let mut snapshot = CustomPlaylistSnapshot::from_loaded(
        vec![
            custom("Vieja", old_path, 10),
            custom("Nueva", "C:/Playlists/Ciacco/Nueva.m3u8", 20),
        ],
        Some(old_path.into()),
    );
    assert_eq!(snapshot.playlists[0].name, "Nueva");
    assert_eq!(snapshot.selected_path.as_deref(), Some(old_path));

    snapshot.apply_rename(old_path, custom("mix", new_path, 10));
    assert_eq!(snapshot.selected_path.as_deref(), Some(new_path));
    assert!(snapshot
        .playlists
        .iter()
        .all(|playlist| playlist.path != old_path));
    assert_eq!(snapshot.record(new_path).unwrap().name, "mix");
    assert_eq!(snapshot.playlists.len(), 2);

    snapshot.apply_delete(new_path);
    assert!(snapshot.selected_path.is_none());
    assert!(snapshot.record(new_path).is_none());
    snapshot.apply_delete(new_path);
    assert_eq!(snapshot.playlists.len(), 1);

    snapshot.select("C:/Playlists/Ciacco/Nueva.m3u8");
    assert!(snapshot.selected().is_some());
    assert!(!snapshot.select("C:/Playlists/Ciacco/No existe.m3u8"));
    snapshot.replace_loaded(vec![custom("Otra", "C:/Playlists/Ciacco/Otra.m3u8", 30)]);
    assert!(snapshot.selected_path.is_none());

    assert_eq!(
        playlist_path_key(r"C:\Music\.\A\..\Canción.flac"),
        playlist_path_key("c:/music/cancio\u{0301}n.flac")
    );
    assert_eq!(
        playlist_path_key("plugin://Provider/Track A"),
        "plugin://Provider/Track A"
    );

    let mut nfc_track = track(1, "Canción", "Ana", "Uno", "Pop");
    nfc_track.path = "C:/Music/Canción.flac".into();
    let mut other_track = track(2, "Otra", "Ana", "Uno", "Pop");
    other_track.path = "C:/Music/Otra.flac".into();
    let library = LibraryCatalog::from_library(
        vec![row(nfc_track, None), row(other_track, None)],
        Vec::new(),
    );
    let entries = vec![
        "c:/music/cancio\u{0301}n.flac".to_string(),
        "plugin://missing".to_string(),
        "C:\\Music\\Canción.flac".to_string(),
    ];
    assert_eq!(
        library.playlist_track_lookup(&entries),
        vec![Some(0), None, Some(0)]
    );
    let resolved = library.resolve_playlist_tracks(&entries);
    assert_eq!(resolved.indices, vec![0, 0]);
    assert_eq!(resolved.identities.len(), 2);
    assert_eq!(resolved.identities[0], resolved.identities[1]);
}
