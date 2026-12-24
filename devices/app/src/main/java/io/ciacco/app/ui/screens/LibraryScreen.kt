package io.ciacco.app.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.GridView
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SwapVert
import androidx.compose.material.icons.rounded.Tag
import androidx.compose.material.icons.rounded.ViewList
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.Album
import io.ciacco.app.core.Track
import io.ciacco.app.ui.components.AlbumCard
import io.ciacco.app.ui.components.ArtistCard
import io.ciacco.app.ui.components.ArtworkImage
import io.ciacco.app.ui.components.CiaccoBadge
import io.ciacco.app.ui.components.CiaccoEmptyState
import io.ciacco.app.ui.components.CiaccoGlassIconButton
import io.ciacco.app.ui.components.CiaccoSearchBar
import io.ciacco.app.ui.components.CiaccoSectionHeader
import io.ciacco.app.ui.components.CiaccoTonalButton
import io.ciacco.app.ui.components.GlassCard
import io.ciacco.app.ui.components.LocalLibraryAccess
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.components.TrackRow
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import kotlinx.coroutines.launch

private enum class LibrarySection(val label: String, val icon: ImageVector) {
    FAVORITES("Favoritas", Icons.Rounded.Favorite),
    PLAYLISTS("Listas", Icons.Rounded.QueueMusic),
    ALBUMS("Álbumes", Icons.Rounded.Album),
    ARTISTS("Artistas", Icons.Rounded.Person),
    SONGS("Canciones", Icons.Rounded.MusicNote),
    GENRES("Géneros", Icons.Rounded.Tag),
    FOLDERS("Carpetas", Icons.Rounded.Folder),
}

@Composable
fun LibraryScreen(
    onOpenSettings: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenGenre: (String) -> Unit,
    onOpenCustomPlaylist: (String) -> Unit,
    onOpenM3uPlaylist: (String) -> Unit,
) {
    val repository = LocalRepository.current
    val access = LocalLibraryAccess.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()

    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val artistPhotos by repository.artistPhotos.collectAsStateWithLifecycle()

    var activeSectionName by rememberSaveable { mutableStateOf<String?>(null) }
    val activeSection = remember(activeSectionName) {
        activeSectionName?.let { n -> LibrarySection.entries.firstOrNull { it.name == n } }
    }
    var searchOpen by rememberSaveable { mutableStateOf(false) }
    var filterQuery by rememberSaveable { mutableStateOf("") }
    var albumGrid by rememberSaveable { mutableStateOf(true) }
    var sortModeName by rememberSaveable { mutableStateOf(LibrarySortMode.TITLE.name) }
    val sortMode = remember(sortModeName) {
        LibrarySortMode.entries.firstOrNull { it.name == sortModeName } ?: LibrarySortMode.TITLE
    }
    var sortMenuOpen by remember { mutableStateOf(false) }
    var selectedIds by remember { mutableStateOf(emptySet<Long>()) }
    var contextTrack by remember { mutableStateOf<Track?>(null) }
    var addBatchTracks by remember { mutableStateOf<List<Track>?>(null) }
    var createPlaylistOpen by remember { mutableStateOf(false) }

    val favoriteCount = remember(library.tracks) { library.tracks.count { it.love > 0 } }
    val playlistCount = library.customPlaylists.size + library.playlists.size
    val recentAlbums = remember(library.albums) {
        library.albums.sortedByDescending { it.dateAdded }.take(8)
    }

    val isTrackView = activeSection == LibrarySection.SONGS || activeSection == LibrarySection.FAVORITES
    val favoritesOnly = activeSection == LibrarySection.FAVORITES
    val supportsFilter = activeSection == null ||
        (activeSection != LibrarySection.FOLDERS && activeSection != LibrarySection.PLAYLISTS)
    val supportsSort = isTrackView || activeSection == LibrarySection.ALBUMS

    val filteredTracks = remember(library.tracks, filterQuery, favoritesOnly, sortMode) {
        filterAndSortTracks(library.tracks, filterQuery, favoritesOnly, sortMode)
    }
    val filteredTrackIds = remember(filteredTracks) { filteredTracks.map(Track::id) }
    val filteredAlbums = remember(library.albums, filterQuery, sortMode) {
        filterAlbums(library.albums, filterQuery, sortMode)
    }
    val filteredArtists = remember(library.artists, filterQuery) {
        filterArtists(library.artists, filterQuery)
    }
    val filteredGenres = remember(library.genres, filterQuery) {
        filterGenres(library.genres, filterQuery)
    }

    BackHandler(enabled = selectedIds.isNotEmpty() || searchOpen || activeSection != null) {
        when {
            selectedIds.isNotEmpty() -> selectedIds = emptySet()
            searchOpen || filterQuery.isNotEmpty() -> {
                searchOpen = false
                filterQuery = ""
            }
            else -> activeSectionName = null
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        if (selectedIds.isNotEmpty()) {
            val chosen = remember(filteredTracks, selectedIds) {
                filteredTracks.filter { it.id in selectedIds }
            }
            val chosenIds = remember(chosen) { chosen.map(Track::id) }
            TrackSelectionBar(
                count = selectedIds.size,
                onPlay = {
                    if (chosenIds.isNotEmpty()) repository.playLocalContext(chosenIds, 0)
                    selectedIds = emptySet()
                },
                onQueue = {
                    if (chosenIds.isNotEmpty()) repository.enqueue(chosenIds)
                    selectedIds = emptySet()
                },
                onPlaylist = { addBatchTracks = chosen },
                onDone = { selectedIds = emptySet() },
            )
        } else {
            // Compact header: clean title on Hub, or back arrow + section name inside a sub-view.
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .statusBarsPadding()
                    .padding(
                        start = if (activeSection == null) 20.dp else 8.dp,
                        end = 8.dp,
                        top = 12.dp,
                        bottom = 6.dp,
                    ),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (activeSection != null) {
                    CiaccoGlassIconButton(
                        icon = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = stringResource(R.string.action_back),
                        onClick = {
                            selectedIds = emptySet()
                            searchOpen = false
                            filterQuery = ""
                            activeSectionName = null
                        },
                        size = 42.dp,
                        iconSize = 22.dp,
                        showSurface = false,
                        tint = tokens.ink,
                    )
                    Spacer(Modifier.width(4.dp))
                }
                Text(
                    text = activeSection?.label ?: stringResource(R.string.nav_library),
                    style = if (activeSection == null) CiaccoType.pageTitle else MaterialTheme.typography.titleLarge,
                    fontWeight = if (activeSection == null) CiaccoType.pageTitle.fontWeight else FontWeight.Bold,
                    color = tokens.ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .weight(1f)
                        .semantics { heading() },
                )

                if (supportsFilter) {
                    CiaccoGlassIconButton(
                        icon = Icons.Rounded.Search,
                        contentDescription = stringResource(R.string.nav_search),
                        onClick = {
                            if (searchOpen) {
                                searchOpen = false
                                filterQuery = ""
                            } else {
                                searchOpen = true
                            }
                        },
                        size = 40.dp,
                        iconSize = 22.dp,
                        showSurface = false,
                        tint = if (searchOpen || filterQuery.isNotEmpty()) bloom.accent else tokens.ink,
                    )
                }

                if (supportsSort) {
                    Box {
                        CiaccoGlassIconButton(
                            icon = Icons.Rounded.SwapVert,
                            contentDescription = stringResource(R.string.action_sort),
                            onClick = { sortMenuOpen = true },
                            size = 40.dp,
                            iconSize = 22.dp,
                            showSurface = false,
                            tint = tokens.ink,
                        )
                        DropdownMenu(
                            expanded = sortMenuOpen,
                            onDismissRequest = { sortMenuOpen = false },
                        ) {
                            LibrarySortMode.entries.forEach { mode ->
                                val active = mode == sortMode
                                DropdownMenuItem(
                                    text = {
                                        Text(
                                            text = mode.label,
                                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                            color = if (active) bloom.accent else tokens.ink,
                                        )
                                    },
                                    trailingIcon = if (active) {
                                        {
                                            Icon(
                                                imageVector = Icons.Rounded.Check,
                                                contentDescription = null,
                                                tint = bloom.accent,
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                    } else null,
                                    onClick = {
                                        sortModeName = mode.name
                                        sortMenuOpen = false
                                    },
                                )
                            }
                        }
                    }
                }

                if (isTrackView && filteredTrackIds.isNotEmpty()) {
                    CiaccoGlassIconButton(
                        icon = Icons.Rounded.Shuffle,
                        contentDescription = stringResource(R.string.action_shuffle_play),
                        onClick = {
                            repository.setShuffle(false)
                            repository.playLocalContext(filteredTrackIds.shuffled(), 0)
                        },
                        size = 40.dp,
                        iconSize = 21.dp,
                        showSurface = false,
                        tint = tokens.ink,
                    )
                } else if (activeSection == LibrarySection.ALBUMS) {
                    CiaccoGlassIconButton(
                        icon = if (albumGrid) Icons.Rounded.ViewList else Icons.Rounded.GridView,
                        contentDescription = if (albumGrid) {
                            stringResource(R.string.action_list_view)
                        } else {
                            stringResource(R.string.action_grid_view)
                        },
                        onClick = { albumGrid = !albumGrid },
                        size = 40.dp,
                        iconSize = 21.dp,
                        showSurface = false,
                        tint = tokens.ink,
                    )
                } else if (activeSection == LibrarySection.PLAYLISTS) {
                    CiaccoGlassIconButton(
                        icon = Icons.Rounded.Add,
                        contentDescription = stringResource(R.string.action_create_playlist),
                        onClick = { createPlaylistOpen = true },
                        size = 40.dp,
                        iconSize = 23.dp,
                        showSurface = false,
                        tint = tokens.ink,
                    )
                }

                if (activeSection == null) {
                    CiaccoGlassIconButton(
                        icon = Icons.Rounded.Settings,
                        contentDescription = stringResource(R.string.nav_settings),
                        onClick = onOpenSettings,
                        size = 40.dp,
                        iconSize = 21.dp,
                        showSurface = false,
                        tint = tokens.ink,
                    )
                }
            }
        }

        // Inline search bar ONLY when toggled; single ✕ (no duplicate close glyph when query is non-empty).
        AnimatedVisibility(
            visible = supportsFilter && (searchOpen || filterQuery.isNotEmpty()),
            enter = expandVertically(expandFrom = Alignment.Top) + fadeIn(),
            exit = shrinkVertically(shrinkTowards = Alignment.Top) + fadeOut(),
        ) {
            CiaccoSearchBar(
                query = filterQuery,
                onQueryChange = { filterQuery = it },
                placeholder = if (activeSection == null) {
                    "Buscar en biblioteca"
                } else {
                    "Filtrar ${activeSection.label.lowercase()}"
                },
                autoFocus = searchOpen,
                trailing = if (filterQuery.isEmpty()) {
                    {
                        CiaccoGlassIconButton(
                            icon = Icons.Rounded.Close,
                            contentDescription = stringResource(R.string.action_cancel),
                            onClick = {
                                filterQuery = ""
                                searchOpen = false
                            },
                            size = 34.dp,
                            iconSize = 18.dp,
                            showSurface = false,
                            tint = tokens.inkSecondary,
                        )
                    }
                } else null,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp)
                    .padding(top = 2.dp, bottom = 10.dp),
            )
        }

        // --- Hub or Sub-view content -----------------------------------------
        when (activeSection) {
            null -> {
                if (filterQuery.isNotBlank()) {
                    // Instant unified search results straight from the Hub.
                    val matchingTracks = remember(filteredTracks) { filteredTracks.take(20) }
                    val matchingAlbums = remember(filteredAlbums) { filteredAlbums.take(6) }
                    val matchingArtists = remember(filteredArtists) { filteredArtists.take(6) }
                    if (matchingTracks.isEmpty() && matchingAlbums.isEmpty() && matchingArtists.isEmpty()) {
                        CiaccoEmptyState(
                            icon = Icons.Rounded.Search,
                            title = "Sin coincidencias",
                            body = "Prueba con otro título, álbum o artista.",
                            actionLabel = "Limpiar",
                            onAction = {
                                filterQuery = ""
                                searchOpen = false
                            },
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(top = 6.dp, bottom = 196.dp),
                        ) {
                            if (matchingTracks.isNotEmpty()) {
                                item(key = "hub_search:tracks_header") {
                                    CiaccoSectionHeader(
                                        title = "Canciones",
                                        count = filteredTracks.size,
                                        modifier = Modifier.padding(horizontal = 20.dp),
                                    )
                                }
                                itemsIndexed(
                                    items = matchingTracks,
                                    key = { _, t -> "hs_t:${t.id}" },
                                ) { idx, track ->
                                    val ids = remember(matchingTracks) { matchingTracks.map(Track::id) }
                                    TrackRow(
                                        track = track,
                                        active = player.trackId == track.id,
                                        playing = player.trackId == track.id && player.playing,
                                        showAlbum = true,
                                        onClick = { repository.playLocalContext(ids, idx) },
                                        onMoreClick = { contextTrack = track },
                                        modifier = Modifier.padding(horizontal = 8.dp),
                                    )
                                }
                            }
                            if (matchingAlbums.isNotEmpty()) {
                                item(key = "hub_search:albums_header") {
                                    Spacer(Modifier.height(10.dp))
                                    CiaccoSectionHeader(
                                        title = "Álbumes",
                                        count = filteredAlbums.size,
                                        modifier = Modifier.padding(horizontal = 20.dp),
                                    )
                                }
                                items(
                                    items = matchingAlbums,
                                    key = { "hs_a:${it.albumKey}" },
                                ) { album ->
                                    TrackRow(
                                        title = album.title,
                                        subtitle = listOfNotNull(
                                            album.artistLine.takeIf { it.isNotBlank() },
                                            album.year.takeIf { it > 0 }?.toString(),
                                        ).joinToString(" · "),
                                        artworkId = album.artworkId,
                                        onClick = { onOpenAlbum(album.albumKey) },
                                        modifier = Modifier.padding(horizontal = 8.dp),
                                    )
                                }
                            }
                            if (matchingArtists.isNotEmpty()) {
                                item(key = "hub_search:artists_header") {
                                    Spacer(Modifier.height(10.dp))
                                    CiaccoSectionHeader(
                                        title = "Artistas",
                                        count = filteredArtists.size,
                                        modifier = Modifier.padding(horizontal = 20.dp),
                                    )
                                }
                                items(
                                    items = matchingArtists,
                                    key = { "hs_ar:${it.name}" },
                                ) { artist ->
                                    val (artId, photoUrl) = resolveArtistAvatar(artist.name, artist.artworkId, artistPhotos)
                                    TrackRow(
                                        title = artist.name,
                                        subtitle = pluralTracks(artist.trackCount),
                                        artworkId = artId,
                                        artworkUrl = photoUrl,
                                        onClick = { onOpenArtist(artist.name) },
                                        modifier = Modifier.padding(horizontal = 8.dp),
                                    )
                                }
                            }
                        }
                    }
                } else {
                    // Clean Apple Music / YT Music Library Hub.
                    val counts = mapOf(
                        LibrarySection.FAVORITES to favoriteCount,
                        LibrarySection.PLAYLISTS to playlistCount,
                        LibrarySection.ALBUMS to library.albums.size,
                        LibrarySection.ARTISTS to library.artists.size,
                        LibrarySection.SONGS to library.tracks.size,
                        LibrarySection.GENRES to library.genres.size,
                        LibrarySection.FOLDERS to library.folders.size,
                    )
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(top = 4.dp, bottom = 196.dp),
                    ) {
                        itemsIndexed(
                            items = LibrarySection.entries,
                            key = { _, sec -> "hub_cat:${sec.name}" },
                        ) { idx, section ->
                            LibraryHubCategoryRow(
                                section = section,
                                count = counts[section] ?: 0,
                                iconTint = if (section == LibrarySection.FAVORITES && favoriteCount > 0) {
                                    tokens.love
                                } else {
                                    bloom.accent
                                },
                                showDivider = idx < LibrarySection.entries.lastIndex,
                                onClick = {
                                    searchOpen = false
                                    filterQuery = ""
                                    selectedIds = emptySet()
                                    activeSectionName = section.name
                                },
                            )
                        }

                        if (recentAlbums.isNotEmpty()) {
                            item(key = "hub:recent_header") {
                                Spacer(Modifier.height(26.dp))
                                CiaccoSectionHeader(
                                    title = "Añadido recientemente",
                                    actionLabel = if (library.albums.size > recentAlbums.size) "Ver todo" else null,
                                    onAction = if (library.albums.size > recentAlbums.size) {
                                        { activeSectionName = LibrarySection.ALBUMS.name }
                                    } else null,
                                    modifier = Modifier.padding(horizontal = 20.dp),
                                )
                                Spacer(Modifier.height(6.dp))
                            }
                            items(
                                items = recentAlbums.chunked(2),
                                key = { pair -> "recent_pair:${pair.first().albumKey}" },
                            ) { pair ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 20.dp)
                                        .padding(bottom = 18.dp),
                                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                                ) {
                                    pair.forEach { album ->
                                        RecentAlbumGridTile(
                                            album = album,
                                            onClick = { onOpenAlbum(album.albumKey) },
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                    if (pair.size == 1) {
                                        Spacer(Modifier.weight(1f))
                                    }
                                }
                            }
                        } else if (library.tracks.isEmpty()) {
                            item(key = "hub:empty_cta") {
                                Spacer(Modifier.height(18.dp))
                                CiaccoEmptyState(
                                    icon = Icons.Rounded.MusicNote,
                                    title = stringResource(R.string.empty_library),
                                    body = stringResource(R.string.empty_home),
                                    actionLabel = stringResource(R.string.action_add_music_folder),
                                    onAction = access.requestAndScan,
                                )
                            }
                        }
                    }
                }
            }

            LibrarySection.SONGS, LibrarySection.FAVORITES -> {
                if (filteredTracks.isEmpty()) {
                    CiaccoEmptyState(
                        icon = if (favoritesOnly) Icons.Rounded.Favorite else Icons.Rounded.MusicNote,
                        title = when {
                            library.tracks.isEmpty() -> stringResource(R.string.empty_library)
                            favoritesOnly && filterQuery.isBlank() -> "Sin favoritas aún"
                            else -> "Sin coincidencias"
                        },
                        body = when {
                            library.tracks.isEmpty() -> stringResource(R.string.empty_home)
                            favoritesOnly && filterQuery.isBlank() -> "Marca canciones con corazón para tenerlas a mano aquí."
                            else -> "Prueba con otro filtro."
                        },
                        actionLabel = when {
                            library.tracks.isEmpty() -> stringResource(R.string.action_add_music_folder)
                            filterQuery.isNotBlank() -> "Limpiar filtro"
                            else -> null
                        },
                        onAction = {
                            if (library.tracks.isEmpty()) access.requestAndScan()
                            else {
                                filterQuery = ""
                                searchOpen = false
                            }
                        },
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 8.dp, end = 8.dp, top = 4.dp, bottom = 196.dp),
                    ) {
                        itemsIndexed(
                            items = filteredTracks,
                            key = { _, track -> track.id },
                            contentType = { _, _ -> "track_row" },
                        ) { index, track ->
                            val isSelected = if (selectedIds.isNotEmpty()) track.id in selectedIds else null
                            TrackRow(
                                track = track,
                                active = player.trackId == track.id,
                                playing = player.trackId == track.id && player.playing,
                                selected = isSelected,
                                showAlbum = true,
                                onClick = {
                                    if (selectedIds.isNotEmpty()) {
                                        selectedIds = if (track.id in selectedIds) selectedIds - track.id else selectedIds + track.id
                                    } else if (settings.infiniteQueue && filterQuery.isBlank() && !favoritesOnly) {
                                        repository.playLocalStation(track.id)
                                    } else {
                                        repository.playLocalContext(filteredTrackIds, index)
                                    }
                                },
                                onLongClick = {
                                    selectedIds = if (track.id in selectedIds) selectedIds - track.id else selectedIds + track.id
                                },
                                onMoreClick = { contextTrack = track },
                            )
                        }
                    }
                }
            }

            LibrarySection.ALBUMS -> {
                if (filteredAlbums.isEmpty()) {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.Album,
                        title = "Sin álbumes",
                        body = "Añade música a /Music y escanea la biblioteca.",
                        actionLabel = stringResource(R.string.action_scan_library),
                        onAction = access.requestAndScan,
                    )
                } else if (albumGrid) {
                    LazyVerticalGrid(
                        columns = GridCells.Adaptive(minSize = 152.dp),
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 10.dp, bottom = 196.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                        verticalArrangement = Arrangement.spacedBy(20.dp),
                    ) {
                        items(
                            items = filteredAlbums,
                            key = { it.albumKey },
                            contentType = { "album_card" },
                        ) { album ->
                            AlbumCard(
                                title = album.title,
                                subtitle = listOfNotNull(
                                    album.artistLine.takeIf { it.isNotBlank() },
                                    album.year.takeIf { it > 0 }?.toString(),
                                ).joinToString(" · "),
                                artworkId = album.artworkId,
                                width = 164.dp,
                                onClick = { onOpenAlbum(album.albumKey) },
                            )
                        }
                    }
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 8.dp, end = 8.dp, top = 4.dp, bottom = 196.dp),
                    ) {
                        items(
                            items = filteredAlbums,
                            key = { it.albumKey },
                            contentType = { "album_row" },
                        ) { album ->
                            TrackRow(
                                title = album.title,
                                subtitle = listOfNotNull(
                                    album.artistLine.takeIf { it.isNotBlank() },
                                    pluralTracks(album.trackCount),
                                    album.year.takeIf { it > 0 }?.toString(),
                                ).joinToString(" · "),
                                artworkId = album.artworkId,
                                onClick = { onOpenAlbum(album.albumKey) },
                            )
                        }
                    }
                }
            }

            LibrarySection.ARTISTS -> {
                if (filteredArtists.isEmpty()) {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.Person,
                        title = "Sin artistas",
                        body = "Los artistas aparecerán al escanear tus archivos.",
                    )
                } else {
                    LazyVerticalGrid(
                        columns = GridCells.Adaptive(minSize = 112.dp),
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 196.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalArrangement = Arrangement.spacedBy(20.dp),
                    ) {
                        items(
                            items = filteredArtists,
                            key = { it.name },
                            contentType = { "artist_card" },
                        ) { artist ->
                            val (artId, photoUrl) = resolveArtistAvatar(artist.name, artist.artworkId, artistPhotos)
                            ArtistCard(
                                name = artist.name,
                                subtitle = pluralTracks(artist.trackCount),
                                artworkId = artId,
                                artworkUrl = photoUrl,
                                size = 96.dp,
                                onClick = { onOpenArtist(artist.name) },
                            )
                        }
                    }
                }
            }

            LibrarySection.GENRES -> {
                if (filteredGenres.isEmpty()) {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.Tag,
                        title = "Sin géneros",
                        body = "Etiqueta tus pistas con género para ver colecciones aquí.",
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 10.dp, bottom = 196.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(
                            items = filteredGenres,
                            key = { it.name },
                            contentType = { "genre_card" },
                        ) { genre ->
                            val rowWash = if (tokens.dark) Color.White.copy(alpha = 0.055f) else Color.Black.copy(alpha = 0.04f)
                            GlassCard(
                                modifier = Modifier.fillMaxWidth(),
                                cornerRadius = tokens.radii.md,
                                containerColor = rowWash,
                                borderColor = Color.Transparent,
                                onClick = { onOpenGenre(genre.name) },
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 15.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(40.dp)
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(bloom.primary.copy(alpha = 0.18f)),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            Icons.Rounded.Tag,
                                            contentDescription = null,
                                            tint = bloom.accent,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                    Spacer(Modifier.width(14.dp))
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            text = genre.name,
                                            style = MaterialTheme.typography.titleMedium,
                                            color = tokens.ink,
                                        )
                                        Text(
                                            text = "${pluralAlbums(genre.albumCount)} · ${pluralTracks(genre.trackCount)}",
                                            style = CiaccoType.trackMeta,
                                            color = tokens.inkSecondary,
                                        )
                                    }
                                    CiaccoBadge(label = genre.trackCount.toString())
                                }
                            }
                        }
                    }
                }
            }

            LibrarySection.PLAYLISTS -> {
                val hasAny = library.customPlaylists.isNotEmpty() || library.playlists.isNotEmpty()
                if (!hasAny) {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.QueueMusic,
                        title = "Sin listas todavía",
                        body = stringResource(R.string.playlist_empty_hint),
                        actionLabel = stringResource(R.string.action_create_playlist),
                        onAction = { createPlaylistOpen = true },
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 196.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(
                            items = library.customPlaylists,
                            key = { "custom:${it.id}" },
                            contentType = { "custom_playlist" },
                        ) { playlist ->
                            val rowWash = if (tokens.dark) Color.White.copy(alpha = 0.055f) else Color.Black.copy(alpha = 0.04f)
                            GlassCard(
                                modifier = Modifier.fillMaxWidth(),
                                cornerRadius = tokens.radii.md,
                                containerColor = rowWash,
                                borderColor = Color.Transparent,
                                onClick = { onOpenCustomPlaylist(playlist.id) },
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(44.dp)
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(bloom.primary.copy(alpha = 0.22f)),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            Icons.Rounded.QueueMusic,
                                            contentDescription = null,
                                            tint = bloom.accent,
                                            modifier = Modifier.size(22.dp),
                                        )
                                    }
                                    Spacer(Modifier.width(14.dp))
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            text = playlist.name,
                                            style = MaterialTheme.typography.titleMedium,
                                            color = tokens.ink,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = pluralStringResource(
                                                R.plurals.track_count_plural,
                                                playlist.trackPaths.size,
                                                playlist.trackPaths.size,
                                            ),
                                            style = CiaccoType.trackMeta,
                                            color = tokens.inkSecondary,
                                        )
                                    }
                                    CiaccoBadge(label = "Ciacco")
                                }
                            }
                        }
                        items(
                            items = library.playlists,
                            key = { "m3u:${it.path}" },
                            contentType = { "m3u_playlist" },
                        ) { playlist ->
                            val rowWash = if (tokens.dark) Color.White.copy(alpha = 0.055f) else Color.Black.copy(alpha = 0.04f)
                            GlassCard(
                                modifier = Modifier.fillMaxWidth(),
                                cornerRadius = tokens.radii.md,
                                containerColor = rowWash,
                                borderColor = Color.Transparent,
                                onClick = { onOpenM3uPlaylist(playlist.path) },
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(44.dp)
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(if (tokens.dark) Color.White.copy(alpha = 0.09f) else Color.Black.copy(alpha = 0.07f)),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            Icons.Rounded.LibraryMusic,
                                            contentDescription = null,
                                            tint = tokens.inkSecondary,
                                            modifier = Modifier.size(22.dp),
                                        )
                                    }
                                    Spacer(Modifier.width(14.dp))
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            text = playlist.name,
                                            style = MaterialTheme.typography.titleMedium,
                                            color = tokens.ink,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = "${playlist.folderName.ifBlank { "M3U" }} · ${pluralTracks(playlist.trackCount)}",
                                            style = CiaccoType.trackMeta,
                                            color = tokens.inkSecondary,
                                        )
                                    }
                                    CiaccoBadge(label = "M3U")
                                }
                            }
                        }
                    }
                }
            }

            LibrarySection.FOLDERS -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 196.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    item(key = "folders:actions", contentType = "actions") {
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            CiaccoTonalButton(
                                label = stringResource(R.string.action_add_music_folder),
                                icon = Icons.Rounded.Add,
                                onClick = access.requestAndScan,
                            )
                            CiaccoTonalButton(
                                label = stringResource(R.string.action_scan_library),
                                icon = Icons.Rounded.Refresh,
                                onClick = {
                                    scope.launch {
                                        repository.scanLibrary()
                                            .onSuccess { repository.notify("Escaneo completado: ${pluralTracks(it)}") }
                                            .onFailure { repository.notify(it.message ?: "Error al escanear") }
                                    }
                                },
                            )
                        }
                    }
                    if (library.folders.isEmpty()) {
                        item(key = "folders:empty", contentType = "empty") {
                            CiaccoEmptyState(
                                icon = Icons.Rounded.Folder,
                                title = "Sin carpetas añadidas",
                                body = "Pulsa «Añadir /Music» para indexar la música de tu teléfono.",
                            )
                        }
                    } else {
                        items(
                            items = library.folders,
                            key = { it.id },
                            contentType = { "folder_row" },
                        ) { folder ->
                            val rowWash = if (tokens.dark) Color.White.copy(alpha = 0.055f) else Color.Black.copy(alpha = 0.04f)
                            GlassCard(
                                modifier = Modifier.fillMaxWidth(),
                                cornerRadius = tokens.radii.md,
                                containerColor = rowWash,
                                borderColor = Color.Transparent,
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 14.dp, vertical = 14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Icon(
                                        Icons.Rounded.Folder,
                                        contentDescription = null,
                                        tint = bloom.accent,
                                        modifier = Modifier.size(22.dp),
                                    )
                                    Spacer(Modifier.width(12.dp))
                                    Text(
                                        text = folder.path,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = tokens.ink,
                                        modifier = Modifier.weight(1f),
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    CiaccoGlassIconButton(
                                        icon = Icons.Rounded.Delete,
                                        contentDescription = stringResource(R.string.action_remove),
                                        onClick = {
                                            scope.launch {
                                                repository.removeFolder(folder.id)
                                                    .onFailure { repository.notify(it.message ?: "No se pudo quitar") }
                                            }
                                        },
                                        size = 38.dp,
                                        iconSize = 18.dp,
                                        showSurface = false,
                                        tint = tokens.inkSecondary,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    contextTrack?.let { track ->
        TrackContextSheet(
            track = track,
            onDismiss = { contextTrack = null },
            onOpenArtist = {
                contextTrack = null
                track.artists.firstOrNull()?.let(onOpenArtist)
            },
            onOpenAlbum = {
                contextTrack = null
                if (track.albumKey.isNotBlank()) onOpenAlbum(track.albumKey)
            },
        )
    }

    addBatchTracks?.let { tracks ->
        AddToPlaylistSheet(
            tracks = tracks,
            onDismiss = {
                addBatchTracks = null
                selectedIds = emptySet()
            },
        )
    }

    if (createPlaylistOpen) {
        var name by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { createPlaylistOpen = false },
            title = { Text(stringResource(R.string.action_create_playlist)) },
            text = {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(stringResource(R.string.playlist_name_hint)) },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    enabled = name.isNotBlank(),
                    onClick = {
                        val trimmed = name.trim()
                        createPlaylistOpen = false
                        scope.launch {
                            repository.createPlaylist(trimmed, emptyList())
                                .onSuccess { repository.notify("Lista «$trimmed» creada") }
                                .onFailure { repository.notify(it.message ?: "No se pudo crear") }
                        }
                    },
                ) {
                    Text(stringResource(R.string.action_create))
                }
            },
            dismissButton = {
                TextButton(onClick = { createPlaylistOpen = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
}

@Composable
private fun LibraryHubCategoryRow(
    section: LibrarySection,
    count: Int,
    iconTint: Color,
    showDivider: Boolean,
    onClick: () -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onClick)
                .padding(horizontal = 20.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = section.icon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(24.dp),
            )
            Spacer(Modifier.width(16.dp))
            Text(
                text = section.label,
                style = MaterialTheme.typography.titleMedium.copy(
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Medium,
                ),
                color = tokens.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (count > 0) {
                Text(
                    text = count.toString(),
                    style = CiaccoType.timecode,
                    color = tokens.inkMuted,
                    modifier = Modifier.padding(end = 4.dp),
                )
            }
            Icon(
                imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                contentDescription = null,
                tint = tokens.inkMuted,
                modifier = Modifier.size(22.dp),
            )
        }
        if (showDivider) {
            HorizontalDivider(
                thickness = 0.6.dp,
                color = tokens.hairline,
                modifier = Modifier.padding(start = 60.dp, end = 20.dp),
            )
        }
    }
}

@Composable
private fun RecentAlbumGridTile(
    album: Album,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val tokens = CiaccoTheme.tokens
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = onClick),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .clip(RoundedCornerShape(10.dp)),
        ) {
            ArtworkImage(
                artworkId = album.artworkId,
                contentDescription = album.title,
                size = 200.dp,
                corner = 10.dp,
                showBorder = false,
                placeholderIcon = Icons.Rounded.Album,
                modifier = Modifier.fillMaxSize(),
            )
        }
        Text(
            text = album.title,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
            color = tokens.ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (album.artistLine.isNotBlank()) {
            Text(
                text = album.artistLine,
                style = CiaccoType.trackMeta,
                color = tokens.inkSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
internal fun TrackSelectionBar(
    count: Int,
    onPlay: () -> Unit,
    onQueue: () -> Unit,
    onPlaylist: () -> Unit,
    onDone: () -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(tokens.surface1)
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CiaccoGlassIconButton(
                icon = Icons.Rounded.Close,
                contentDescription = stringResource(R.string.action_cancel),
                onClick = onDone,
                size = 38.dp,
                iconSize = 18.dp,
            )
            Spacer(Modifier.width(12.dp))
            Text(
                text = pluralStringResource(R.plurals.selection_count_plural, count, count),
                style = MaterialTheme.typography.titleMedium,
                color = tokens.ink,
                modifier = Modifier.weight(1f),
            )
            CiaccoGlassIconButton(
                icon = Icons.Rounded.QueueMusic,
                contentDescription = stringResource(R.string.action_add_to_queue),
                onClick = onQueue,
                size = 38.dp,
                iconSize = 19.dp,
            )
            Spacer(Modifier.width(6.dp))
            CiaccoGlassIconButton(
                icon = Icons.Rounded.PlaylistAdd,
                contentDescription = stringResource(R.string.action_add_to_playlist),
                onClick = onPlaylist,
                size = 38.dp,
                iconSize = 19.dp,
            )
            Spacer(Modifier.width(6.dp))
            Text(
                text = stringResource(R.string.action_play),
                style = MaterialTheme.typography.labelLarge,
                color = bloom.accent,
                modifier = Modifier
                    .clip(RoundedCornerShape(tokens.radii.pill))
                    .clickable(onClick = onPlay)
                    .padding(horizontal = 10.dp, vertical = 8.dp),
            )
        }
        HorizontalDivider(thickness = 0.75.dp, color = tokens.hairline)
    }
}
