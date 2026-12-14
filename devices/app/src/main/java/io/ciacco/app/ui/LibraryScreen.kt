package io.ciacco.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.GridView
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Sort
import androidx.compose.material.icons.rounded.ViewList
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.Album
import io.ciacco.app.core.Artist
import io.ciacco.app.core.Genre
import io.ciacco.app.core.Track
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
fun LibraryScreen(
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenGenre: (String) -> Unit,
    onOpenCustomPlaylist: (String) -> Unit,
    onOpenM3uPlaylist: (String) -> Unit,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val access = LocalLibraryAccess.current
    val scope = rememberCoroutineScope()

    var tab by rememberSaveable { mutableStateOf(0) }
    var query by rememberSaveable { mutableStateOf("") }
    var trackSort by rememberSaveable { mutableStateOf("title") }
    var favoritesOnly by rememberSaveable { mutableStateOf(false) }
    var albumSort by rememberSaveable { mutableStateOf("title") }
    var albumsGrid by rememberSaveable { mutableStateOf(true) }
    var selectedIds by remember(library.tracks, query, favoritesOnly) { mutableStateOf(emptySet<Long>()) }
    var menuOpen by remember { mutableStateOf(false) }
    var sortOpen by remember { mutableStateOf(false) }
    var playlistsOpen by remember { mutableStateOf(false) }
    var createPlaylist by remember { mutableStateOf(false) }
    var addSelection by remember { mutableStateOf<List<Track>?>(null) }
    val canDelegate = pairing != null
    val tabs = listOf(
        stringResource(R.string.tab_songs),
        stringResource(R.string.tab_albums),
        stringResource(R.string.tab_artists),
        stringResource(R.string.tab_genres),
    )

    val focus = LocalFocusManager.current
    val currentTab = tab
    val sort = if (currentTab == 1) albumSort else trackSort
    val onlyLoved = currentTab == 0 && favoritesOnly
    // Use remember/effect equality instead of a composition key: hashing a snapshot walks every track.
    var sorted by remember(library, currentTab, sort, onlyLoved) { mutableStateOf<LibraryRows?>(null) }
    LaunchedEffect(library, currentTab, sort, onlyLoved) {
        sorted = withContext(Dispatchers.Default) { library.sortedTab(currentTab, sort, onlyLoved) }
    }
    val source = sorted
    val term = query.trim()
    var matches by remember(source, term) { mutableStateOf<LibraryRows?>(null) }
    LaunchedEffect(source, term) {
        if (source == null || term.isBlank()) return@LaunchedEffect
        delay(120)
        matches = withContext(Dispatchers.Default) { source.matching(term) }
    }
    val rows = if (term.isBlank()) source else matches
    val filteredTracks = rows?.tracks.orEmpty()
    val filteredAlbums = rows?.albums.orEmpty()
    val filteredArtists = rows?.artists.orEmpty()
    val filteredGenres = rows?.genres.orEmpty()

    // A tab switch restores its position; a different query or sort starts at the first result.
    val trackPosition = key(query, trackSort, favoritesOnly) { rememberLazyListState() }
    val albumPosition = key(query, albumSort) { rememberLazyListState() }
    val gridPosition = key(query, albumSort) { rememberLazyGridState() }
    val artistPosition = key(query) { rememberLazyListState() }
    val genrePosition = key(query) { rememberLazyListState() }
    fun selectedTracks() = filteredTracks.filter { it.id in selectedIds }
    BackHandler(enabled = selectedIds.isNotEmpty()) { selectedIds = emptySet() }

    Column(Modifier.fillMaxSize()) {
        if (selectedIds.isNotEmpty()) {
            TrackSelectionBar(
                count = selectedIds.size,
                onPlay = {
                    repository.playTracks(selectedTracks().map(Track::id))
                    selectedIds = emptySet()
                },
                onQueue = {
                    repository.enqueue(selectedTracks().map(Track::id))
                    selectedIds = emptySet()
                },
                onPlaylist = { addSelection = selectedTracks() },
                onDone = { selectedIds = emptySet() },
            )
        } else {
            CiaccoTopBar(
                title = stringResource(R.string.nav_library),
                actions = {
                    IconButton(onClick = { playlistsOpen = true }) {
                        Icon(
                            imageVector = Icons.Rounded.QueueMusic,
                            contentDescription = stringResource(R.string.playlists),
                        )
                    }
                    IconButton(onClick = { menuOpen = true }) {
                        Icon(
                            imageVector = Icons.Rounded.MoreVert,
                            contentDescription = stringResource(R.string.action_more),
                        )
                    }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_add_music_folder)) },
                            onClick = {
                                menuOpen = false
                                access.requestAndScan()
                            },
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_scan_library)) },
                            onClick = {
                                menuOpen = false
                                scope.launch {
                                    repository.scanLibrary().onFailure {
                                        repository.notify(it.message ?: "No se pudo escanear")
                                    }
                                }
                            },
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_analyze_library)) },
                            onClick = {
                                menuOpen = false
                                scope.launch {
                                    repository.analyzeLibrary(force = true)
                                        .onFailure { repository.notify(it.message ?: "Análisis no iniciado") }
                                        .onSuccess { repository.notify("Análisis DSP en curso") }
                                }
                            },
                        )
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_create_playlist)) },
                            onClick = {
                                menuOpen = false
                                createPlaylist = true
                            },
                        )
                    }
                },
            )
        }
        CiaccoSearchField(query, "Filtrar biblioteca") { query = it }
        LibraryTabs(tabs, tab) { index ->
            focus.clearFocus()
            tab = index
            selectedIds = emptySet()
        }
        if (rows == null) {
            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
            return@Column
        }

        Box(Modifier.fillMaxSize().arrive(tab)) {
            when (tab) {
                0 -> Column(Modifier.fillMaxSize()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = pluralStringResource(
                                R.plurals.track_count_plural,
                                filteredTracks.size,
                                filteredTracks.size,
                            ),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(Modifier.weight(1f))
                        IconToggleButton(
                            checked = favoritesOnly,
                            onCheckedChange = { favoritesOnly = it },
                        ) {
                            Icon(
                                imageVector = if (favoritesOnly) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                contentDescription = stringResource(R.string.action_filter_favorites),
                            )
                        }
                        if (filteredTracks.isNotEmpty() && selectedIds.isEmpty()) {
                            IconButton(onClick = {
                                repository.playTracks(filteredTracks.map(Track::id))
                            }) {
                                Icon(
                                    Icons.Rounded.PlayArrow,
                                    contentDescription = stringResource(R.string.action_play_all),
                                )
                            }
                        }
                        Box {
                            IconButton(onClick = { sortOpen = true }) {
                                Icon(
                                    Icons.Rounded.Sort,
                                    contentDescription = stringResource(R.string.action_sort),
                                )
                            }
                            DropdownMenu(expanded = sortOpen, onDismissRequest = { sortOpen = false }) {
                                listOf(
                                    "title" to "Título",
                                    "artist" to "Artista",
                                    "album" to "Álbum",
                                    "added" to "Añadidas",
                                    "duration" to "Duración",
                                ).forEach { (key, label) ->
                                    DropdownMenuItem(
                                        text = { Text(label) },
                                        trailingIcon = {
                                            if (trackSort == key) Text("•", color = MaterialTheme.colorScheme.primary)
                                        },
                                        onClick = {
                                            trackSort = key
                                            sortOpen = false
                                        },
                                    )
                                }
                            }
                        }
                    }
                    if (filteredTracks.isEmpty()) {
                        EmptyPane(
                            icon = Icons.Outlined.LibraryMusic,
                            title = when {
                                favoritesOnly -> "Sin favoritas"
                                query.isNotBlank() -> stringResource(R.string.empty_search)
                                else -> stringResource(R.string.empty_library)
                            },
                            body = when {
                                favoritesOnly -> "Quita el filtro de favoritas para ver las demás pistas."
                                query.isNotBlank() -> "Prueba con otro título o artista."
                                access.granted -> "Escanea la carpeta Música para ver tus pistas."
                                else -> "Concede acceso al audio para ver tus pistas."
                            },
                            actionLabel = when {
                                favoritesOnly -> "Mostrar todas"
                                query.isNotBlank() -> "Borrar filtro"
                                access.granted -> stringResource(R.string.action_scan_library)
                                else -> stringResource(R.string.permission_grant)
                            },
                            onAction = {
                                when {
                                    favoritesOnly -> favoritesOnly = false
                                    query.isNotBlank() -> query = ""
                                    else -> access.requestAndScan()
                                }
                            },
                        )
                    } else {
                        LazyColumn(
                            state = trackPosition,
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            items(filteredTracks, key = { it.id }) { track ->
                                val isSelected = track.id in selectedIds
                                TrackRow(
                                    track = track,
                                    current = player.trackId == track.id,
                                    selected = isSelected,
                                    selectionMode = selectedIds.isNotEmpty(),
                                    canDelegate = canDelegate,
                                    onPlay = {
                                        if (selectedIds.isNotEmpty()) {
                                            selectedIds = if (isSelected) selectedIds - track.id
                                            else selectedIds + track.id
                                        } else {
                                            val ids = filteredTracks.map(Track::id)
                                            repository.playTracks(ids, ids.indexOf(track.id))
                                        }
                                    },
                                    onLongClick = {
                                        focus.clearFocus()
                                        selectedIds = if (isSelected) selectedIds - track.id
                                        else selectedIds + track.id
                                    },
                                )
                            }
                        }
                    }
                }
                1 -> Column(Modifier.fillMaxSize()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = pluralStringResource(
                                R.plurals.album_count_plural,
                                filteredAlbums.size,
                                filteredAlbums.size,
                            ),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(Modifier.weight(1f))
                        Box {
                            IconButton(onClick = { sortOpen = true }) {
                                Icon(Icons.Rounded.Sort, contentDescription = stringResource(R.string.action_sort))
                            }
                            DropdownMenu(expanded = sortOpen, onDismissRequest = { sortOpen = false }) {
                                listOf("title" to "Título", "year" to "Año", "added" to "Añadidos").forEach {
                                    (key, label) ->
                                    DropdownMenuItem(
                                        text = { Text(label) },
                                        trailingIcon = {
                                            if (albumSort == key) Text("•", color = MaterialTheme.colorScheme.primary)
                                        },
                                        onClick = {
                                            albumSort = key
                                            sortOpen = false
                                        },
                                    )
                                }
                            }
                        }
                        IconButton(onClick = { albumsGrid = !albumsGrid }) {
                            Icon(
                                imageVector = if (albumsGrid) Icons.Rounded.ViewList else Icons.Rounded.GridView,
                                contentDescription = stringResource(
                                    if (albumsGrid) R.string.action_list_view else R.string.action_grid_view,
                                ),
                            )
                        }
                    }
                    if (filteredAlbums.isEmpty()) {
                        EmptyPane(
                            icon = Icons.Rounded.Album,
                            title = if (query.isBlank()) "Sin álbumes" else stringResource(R.string.empty_search),
                            body = "Los álbumes aparecen al indexar /Music.",
                        )
                    } else if (albumsGrid) {
                        LazyVerticalGrid(
                            columns = GridCells.Adaptive(132.dp),
                            state = gridPosition,
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 20.dp),
                            horizontalArrangement = Arrangement.spacedBy(14.dp),
                            verticalArrangement = Arrangement.spacedBy(18.dp),
                        ) {
                            gridItems(filteredAlbums, key = { it.albumKey }) { album ->
                                AlbumGridCard(album = album, onClick = { onOpenAlbum(album.albumKey) })
                            }
                        }
                    } else {
                        LazyColumn(
                            state = albumPosition,
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            items(filteredAlbums, key = { it.albumKey }) { album ->
                                AlbumListRow(album = album, onClick = { onOpenAlbum(album.albumKey) })
                            }
                        }
                    }
                }
                2 -> {
                    if (filteredArtists.isEmpty()) {
                        EmptyPane(
                            icon = Icons.Rounded.Person,
                            title = if (query.isBlank()) "Sin artistas" else stringResource(R.string.empty_search),
                            body = "Los artistas se agrupan a partir de los metadatos.",
                        )
                    } else {
                        LazyColumn(
                            state = artistPosition,
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            items(filteredArtists, key = { it.name }) { artist ->
                                ArtistRow(artist = artist, onClick = { onOpenArtist(artist.name) })
                            }
                        }
                    }
                }
                else -> {
                    if (filteredGenres.isEmpty()) {
                        EmptyPane(
                            icon = Icons.Rounded.Album,
                            title = if (query.isBlank()) "Sin géneros" else stringResource(R.string.empty_search),
                            body = "Los géneros salen de las etiquetas de cada archivo.",
                        )
                    } else {
                        LazyColumn(
                            state = genrePosition,
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            items(filteredGenres, key = { it.name }) { genre ->
                                GenreRow(genre = genre, onClick = { onOpenGenre(genre.name) })
                            }
                        }
                    }
                }
            }
        }
    }

    if (playlistsOpen) {
        PlaylistsSheet(
            onDismiss = { playlistsOpen = false },
            onOpenCustom = {
                playlistsOpen = false
                onOpenCustomPlaylist(it.id)
            },
            onOpenM3u = {
                playlistsOpen = false
                onOpenM3uPlaylist(it.path)
            },
        )
    }
    if (createPlaylist) {
        CreatePlaylistDialog(
            onDismiss = { createPlaylist = false },
            onCreate = { name ->
                createPlaylist = false
                scope.launch {
                    repository.createPlaylist(name, emptyList())
                        .onFailure { repository.notify(it.message ?: "No se pudo crear la playlist") }
                }
            },
        )
    }
    addSelection?.let { tracks ->
        AddToPlaylistSheet(tracks = tracks, onDismiss = {
            addSelection = null
            selectedIds = emptySet()
        })
    }
}

@Composable
private fun AlbumListRow(album: Album, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClickLabel = stringResource(R.string.action_open), onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Artwork(
            artworkId = album.artworkId,
            contentDescription = null,
            size = 56.dp,
            corner = 6.dp,
        )
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = album.title,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = listOfNotNull(
                    album.artistLine.takeIf { it.isNotBlank() },
                    album.year.takeIf { it > 0 }?.toString(),
                ).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Text(
            text = album.trackCount.toString(),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.width(6.dp))
    }
}

@Composable
private fun ArtistRow(artist: Artist, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClickLabel = stringResource(R.string.action_open), onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 7.dp)
            .heightIn(min = 56.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Artwork(
            artworkId = artist.artworkId,
            contentDescription = null,
            size = 52.dp,
            corner = 26.dp,
        )
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = artist.name,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = listOf(
                    pluralStringResource(
                        R.plurals.album_count_plural,
                        artist.albumCount,
                        artist.albumCount,
                    ),
                    pluralStringResource(
                        R.plurals.track_count_plural,
                        artist.trackCount,
                        artist.trackCount,
                    ),
                ).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Icon(
            imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun GenreRow(genre: Genre, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClickLabel = stringResource(R.string.action_open), onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 7.dp)
            .heightIn(min = 56.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .size(48.dp)
                .clip(RoundedCornerShape(6.dp))
                .background(MaterialTheme.colorScheme.surfaceContainerHigh),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Rounded.Album,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = genre.name,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = listOf(
                    pluralStringResource(
                        R.plurals.album_count_plural,
                        genre.albumCount,
                        genre.albumCount,
                    ),
                    pluralStringResource(
                        R.plurals.track_count_plural,
                        genre.trackCount,
                        genre.trackCount,
                    ),
                ).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Icon(
            imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
