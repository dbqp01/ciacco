package io.ciacco.app.ui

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
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.rounded.Album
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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.Album
import io.ciacco.app.core.Artist
import io.ciacco.app.core.Genre
import io.ciacco.app.core.Track
import java.text.Normalizer
import java.util.Locale
import kotlinx.coroutines.launch

fun normalizeQuery(value: String): String =
    Normalizer.normalize(value, Normalizer.Form.NFD)
        .replace(Regex("\\p{M}+"), "")
        .lowercase(Locale.ROOT)
        .trim()

private fun matches(track: Track, query: String): Boolean {
    if (query.isBlank()) return true
    val q = normalizeQuery(query)
    return normalizeQuery(track.title).contains(q) ||
        track.artists.any { normalizeQuery(it).contains(q) } ||
        normalizeQuery(track.albumTitle).contains(q) ||
        track.genres.any { normalizeQuery(it).contains(q) }
}

private sealed interface TrackSort {
    data object Title : TrackSort
    data object Artist : TrackSort
    data object Album : TrackSort
    data object Added : TrackSort
    data object Duration : TrackSort
}

private enum class AlbumSort { TITLE, YEAR, ADDED }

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
    var selectedIds by remember { mutableStateOf(emptySet<Long>()) }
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

    val filteredTracks = remember(library.tracks, query, favoritesOnly, trackSort) {
        val base = library.tracks
            .filter { matches(it, query) }
            .filter { !favoritesOnly || it.love > 0 }
        when (trackSort) {
            "artist" -> base.sortedWith(
                compareBy<Track> { it.artistLine.lowercase() }.thenBy { it.albumTitle.lowercase() }
                    .thenBy { it.discNumber }.thenBy { it.trackNumber },
            )
            "album" -> base.sortedWith(
                compareBy<Track> { it.albumTitle.lowercase() }.thenBy { it.discNumber }
                    .thenBy { it.trackNumber }.thenBy { it.title.lowercase() },
            )
            "added" -> base.sortedByDescending { it.dateAdded }
            "duration" -> base.sortedBy { it.durationMs }
            else -> base.sortedBy { it.title.lowercase() }
        }
    }
    val filteredAlbums = remember(library.albums, query, albumSort) {
        val base = library.albums.filter {
            query.isBlank() || normalizeQuery(it.title).contains(normalizeQuery(query)) ||
                it.artistLine.let { artist -> normalizeQuery(artist).contains(normalizeQuery(query)) }
        }
        when (albumSort) {
            "year" -> base.sortedWith(
                compareByDescending<Album> { it.year }.thenBy { it.title.lowercase() },
            )
            "added" -> base.sortedByDescending { it.dateAdded }
            else -> base.sortedBy { it.title.lowercase() }
        }
    }
    val filteredArtists = remember(library.artists, query) {
        library.artists
            .filter { query.isBlank() || normalizeQuery(it.name).contains(normalizeQuery(query)) }
            .sortedBy { it.name.lowercase() }
    }
    val filteredGenres = remember(library.genres, query) {
        library.genres
            .filter { query.isBlank() || normalizeQuery(it.name).contains(normalizeQuery(query)) }
            .sortedBy { it.name.lowercase() }
    }

    Column(Modifier.fillMaxSize()) {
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

        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 6.dp),
            placeholder = { Text("Filtrar biblioteca") },
            leadingIcon = { Icon(Icons.Outlined.Search, contentDescription = null) },
            trailingIcon = {
                if (query.isNotEmpty()) {
                    IconButton(onClick = { query = "" }) {
                        Icon(Icons.Outlined.Close, contentDescription = stringResource(R.string.action_clear))
                    }
                }
            },
            singleLine = true,
            shape = RoundedCornerShape(6.dp),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = {}),
        )

        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
            tabs.forEachIndexed { index, label ->
                val active = tab == index
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .selectable(
                            selected = active,
                            role = Role.Tab,
                            onClick = {
                                tab = index
                                selectedIds = emptySet()
                            },
                        )
                        .padding(vertical = 10.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelLarge,
                        color = if (active) MaterialTheme.colorScheme.primary
                        else MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                    )
                    Spacer(Modifier.height(6.dp))
                    SelectionLine(active, 30.dp)
                }
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

        if (selectedIds.isNotEmpty() && tab == 0) {
            Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.select_tracks, selectedIds.size),
                        style = MaterialTheme.typography.labelLarge,
                        modifier = Modifier.padding(start = 8.dp),
                    )
                    Spacer(Modifier.weight(1f))
                    TextButton(onClick = {
                        val ids = filteredTracks.map(Track::id).filter { it in selectedIds }
                        if (ids.isNotEmpty()) repository.playTracks(ids)
                        selectedIds = emptySet()
                    }) {
                        Text("Reproducir")
                    }
                    TextButton(onClick = {
                        repository.enqueue(selectedIds.toList())
                        selectedIds = emptySet()
                    }) {
                        Text("Cola")
                    }
                    TextButton(onClick = {
                        addSelection = filteredTracks.filter { it.id in selectedIds }
                    }) {
                        Text(stringResource(R.string.action_list))
                    }
                    TextButton(onClick = { selectedIds = emptySet() }) {
                        Text(stringResource(R.string.action_done))
                    }
                }
            }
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
                        if (filteredTracks.isNotEmpty()) {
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
                                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                DropdownMenuItem(
                                    text = { Text(stringResource(R.string.action_filter_favorites)) },
                                    trailingIcon = {
                                        if (favoritesOnly) Text("•", color = MaterialTheme.colorScheme.primary)
                                    },
                                    onClick = {
                                        favoritesOnly = !favoritesOnly
                                        sortOpen = false
                                    },
                                )
                            }
                        }
                    }
                    if (filteredTracks.isEmpty()) {
                        EmptyPane(
                            icon = Icons.Outlined.LibraryMusic,
                            title = if (query.isBlank()) stringResource(R.string.empty_library)
                            else stringResource(R.string.empty_search),
                            body = if (query.isNotBlank()) {
                                "Prueba con otro título o artista."
                            } else if (access.granted) {
                                "Escanea la carpeta Música desde el menú de Biblioteca."
                            } else {
                                "Concede acceso a audio para ver tus pistas."
                            },
                            actionLabel = if (!access.granted) stringResource(R.string.permission_grant) else null,
                            onAction = if (!access.granted) access.requestAndScan else null,
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        ) {
                            items(filteredTracks, key = { it.id }) { track ->
                                val isSelected = track.id in selectedIds
                                TrackRow(
                                    track = track,
                                    current = player.trackId == track.id,
                                    selected = isSelected,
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
                            columns = GridCells.Fixed(2),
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
