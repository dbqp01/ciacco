package io.ciacco.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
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
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.ArtistInfo
import io.ciacco.app.core.Track
import kotlinx.coroutines.launch

@Composable
private fun DetailHero(
    title: String,
    subtitle: String,
    artworkId: String?,
    round: Boolean,
    onPlayAll: () -> Unit,
    onShuffleAll: () -> Unit,
    extraActions: @Composable RowScope.() -> Unit = {},
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val size = if (round) 156.dp else 204.dp
        Artwork(
            artworkId = artworkId,
            contentDescription = null,
            size = size,
            corner = if (round) size / 2 else io.ciacco.app.ui.theme.CoverRadius,
        )
        Spacer(Modifier.height(16.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.headlineMedium,
            letterSpacing = (-0.4).sp,
            textAlign = TextAlign.Center,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
        if (subtitle.isNotBlank()) {
            Spacer(Modifier.height(5.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.height(16.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                onClick = onPlayAll,
                shape = RoundedCornerShape(6.dp),
                modifier = Modifier.weight(1f),
            ) {
                Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(6.dp))
                Text(stringResource(R.string.action_play_all))
            }
            IconButton(onClick = onShuffleAll) {
                Icon(Icons.Rounded.Shuffle, contentDescription = stringResource(R.string.action_shuffle_play))
            }
            extraActions()
        }
    }
}

@Composable
private fun SelectionBar(
    selected: Set<Long>,
    onPlay: () -> Unit,
    onQueue: () -> Unit,
    onPlaylist: () -> Unit,
    onDone: () -> Unit,
) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.select_tracks, selected.size),
                style = MaterialTheme.typography.labelLarge,
                modifier = Modifier.padding(start = 8.dp),
            )
            Spacer(Modifier.weight(1f))
            TextButton(onClick = onPlay) { Text(stringResource(R.string.action_play)) }
            TextButton(onClick = onQueue) { Text(stringResource(R.string.action_queue)) }
            TextButton(onClick = onPlaylist) { Text(stringResource(R.string.action_list)) }
            TextButton(onClick = onDone) { Text(stringResource(R.string.action_done)) }
        }
    }
}

/**
 * Shared layout for album, artist, genre and M3U screens. Multi-select state
 * lives here so every collection gets the same play/queue/playlist actions.
 */
@Composable
fun CollectionDetailScreen(
    title: String,
    subtitle: String,
    artworkId: String?,
    tracks: List<Track>,
    onBack: () -> Unit,
    onPlay: (List<Track>, Int) -> Unit,
    onShuffle: () -> Unit,
    roundArtwork: Boolean = false,
    topActions: @Composable RowScope.() -> Unit = {},
    headerExtra: (@Composable () -> Unit)? = null,
) {
    val repository = LocalRepository.current
    val player by repository.player.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    var selected by remember(title) { mutableStateOf(emptySet<Long>()) }
    var addTracks by remember { mutableStateOf<List<Track>?>(null) }
    val canDelegate = pairing != null
    val orderedSelection = tracks.filter { it.id in selected }

    Column(Modifier.fillMaxSize()) {
        CiaccoTopBar(
            title = "",
            onBack = onBack,
            actions = {
                if (tracks.isNotEmpty()) {
                    IconButton(onClick = { repository.enqueue(tracks.map(Track::id)) }) {
                        Icon(
                            imageVector = Icons.Rounded.QueueMusic,
                            contentDescription = stringResource(R.string.action_add_to_queue),
                        )
                    }
                }
                topActions()
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 24.dp),
        ) {
            item {
                DetailHero(
                    title = title,
                    subtitle = subtitle,
                    artworkId = artworkId,
                    round = roundArtwork,
                    onPlayAll = { if (tracks.isNotEmpty()) onPlay(tracks, 0) },
                    onShuffleAll = onShuffle,
                )
            }
            if (headerExtra != null) {
                item { headerExtra() }
            }
            if (selected.isNotEmpty()) {
                item {
                    SelectionBar(
                        selected = selected,
                        onPlay = {
                            if (orderedSelection.isNotEmpty()) onPlay(orderedSelection, 0)
                            selected = emptySet()
                        },
                        onQueue = {
                            repository.enqueue(orderedSelection.map(Track::id))
                            selected = emptySet()
                        },
                        onPlaylist = { addTracks = orderedSelection },
                        onDone = { selected = emptySet() },
                    )
                }
            }
            if (tracks.isEmpty()) {
                item {
                    EmptyPane(
                        icon = Icons.Rounded.Album,
                        title = stringResource(R.string.empty_collection),
                        body = "No hay pistas indexadas en esta colección.",
                    )
                }
            } else {
                itemsIndexed(tracks, key = { _, track -> track.id }) { index, track ->
                    TrackRow(
                        track = track,
                        current = player.trackId == track.id,
                        canDelegate = canDelegate,
                        selected = track.id in selected,
                        onPlay = {
                            if (selected.isNotEmpty()) {
                                selected = if (track.id in selected) selected - track.id
                                else selected + track.id
                            } else {
                                onPlay(tracks, index)
                            }
                        },
                        onLongClick = {
                            selected = if (track.id in selected) selected - track.id
                            else selected + track.id
                        },
                    )
                }
            }
        }
    }
    addTracks?.let {
        AddToPlaylistSheet(tracks = it, onDismiss = {
            addTracks = null
            selected = emptySet()
        })
    }
}

@Composable
fun AlbumDetailScreen(
    albumKey: String,
    onBack: () -> Unit,
    onOpenArtist: (String) -> Unit,
) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val album = remember(library.albums, albumKey) { library.albums.firstOrNull { it.albumKey == albumKey } }
    val tracks = remember(library.tracks, albumKey) {
        library.tracks
            .filter { it.albumKey == albumKey }
            .sortedWith(compareBy<Track> { it.discNumber }.thenBy { it.trackNumber }.thenBy { it.title })
    }
    if (album == null) {
        MissingCollection(onBack = onBack, title = "Álbum no encontrado")
        return
    }
    val artist = album.artistLine
    val subtitle = listOfNotNull(
        artist.takeIf { it.isNotBlank() },
        album.year.takeIf { it > 0 }?.toString(),
        pluralStringResource(R.plurals.track_count_plural, tracks.size, tracks.size),
    ).joinToString(" · ")
    CollectionDetailScreen(
        title = album.title,
        subtitle = subtitle,
        artworkId = album.artworkId,
        tracks = tracks,
        onBack = onBack,
        onPlay = { list, index -> repository.playTracks(list.map(Track::id), index) },
        onShuffle = {
            repository.playTracks(tracks.map(Track::id).shuffled())
            repository.setShuffle(true)
        },
        topActions = {
            if (artist.isNotBlank()) {
                val primaryArtist = album.albumArtists.firstOrNull() ?: album.artists.firstOrNull()
                if (primaryArtist != null) {
                    IconButton(onClick = { onOpenArtist(primaryArtist) }) {
                        Icon(Icons.Rounded.Person, contentDescription = stringResource(R.string.action_artist))
                    }
                }
            }
        },
    )
}

@Composable
fun ArtistDetailScreen(
    name: String,
    onBack: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit = {},
) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val tracks = remember(library.tracks, name) {
        library.tracks
            .filter { track -> name in track.artists || name in track.albumArtists }
            .sortedWith(compareBy<Track> { it.albumTitle.lowercase() }.thenBy { it.discNumber }
                .thenBy { it.trackNumber })
    }
    var info by remember(name) { mutableStateOf<ArtistInfo?>(null) }
    var expanded by remember(name) { mutableStateOf(false) }
    var refreshKey by remember(name) { mutableStateOf<Int?>(null) }
    LaunchedEffect(name, refreshKey) {
        repository.artistInfo(name, refreshKey).onSuccess { fetched ->
            if (fetched.biography.isNotBlank() || fetched.similarArtists.isNotEmpty()) info = fetched
        }
    }
    val artist = library.artists.firstOrNull { it.name == name }
    val albums = library.albums.filter { name in it.artists || name in it.albumArtists }
    val subtitle = listOfNotNull(
        artist?.albumCount?.let { pluralStringResource(R.plurals.album_count_plural, it, it) },
        artist?.trackCount?.let { pluralStringResource(R.plurals.track_count_plural, it, it) },
    ).joinToString(" · ")
    CollectionDetailScreen(
        title = name,
        subtitle = subtitle,
        artworkId = artist?.artworkId ?: albums.firstOrNull()?.artworkId,
        roundArtwork = true,
        tracks = tracks,
        onBack = onBack,
        onPlay = { list, index -> repository.playTracks(list.map(Track::id), index) },
        onShuffle = {
            repository.playTracks(tracks.map(Track::id).shuffled())
            repository.setShuffle(true)
        },
        headerExtra = {
            Column(Modifier.padding(horizontal = 20.dp)) {
                val biography = info?.biography.orEmpty()
                if (biography.isNotBlank()) {
                    SectionHeader(
                        title = "Biografía",
                        actionLabel = stringResource(R.string.action_refresh),
                        onAction = { refreshKey = 0 },
                    )
                    Text(
                        text = biography,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = if (expanded) Int.MAX_VALUE else 6,
                        overflow = TextOverflow.Ellipsis,
                    )
                    TextButton(onClick = { expanded = !expanded }) {
                        Text(
                            if (expanded) stringResource(R.string.action_show_less)
                            else stringResource(R.string.action_show_more),
                        )
                    }
                }
                if (albums.isNotEmpty()) {
                    SectionHeader(title = stringResource(R.string.tab_albums))
                    albums.sortedByDescending { it.year }.forEach { album ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(6.dp))
                                .clickable { onOpenAlbum(album.albumKey) }
                                .padding(vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Artwork(
                                artworkId = album.artworkId,
                                contentDescription = null,
                                size = 44.dp,
                                corner = 5.dp,
                            )
                            Spacer(Modifier.width(10.dp))
                            Text(
                                text = album.title,
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = album.year.takeIf { it > 0 }?.toString().orEmpty(),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
                if (info?.similarArtists?.isNotEmpty() == true) {
                    SectionHeader(title = "Similares")
                    info!!.similarArtists.take(6).forEach { similar ->
                        TextButton(onClick = { onOpenArtist(similar.name) }) {
                            Text(similar.name)
                        }
                    }
                }
            }
        },
    )
}

@Composable
fun GenreDetailScreen(
    name: String,
    onBack: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val tracks = remember(library.tracks, name) {
        library.tracks
            .filter { track -> track.genres.any { it.equals(name, ignoreCase = true) } }
            .sortedWith(compareBy<Track> { it.artistLine.lowercase() }.thenBy { it.albumTitle.lowercase() }
                .thenBy { it.trackNumber })
    }
    val albums = library.albums.filter { album -> album.genres.any { it.equals(name, ignoreCase = true) } }
    val genre = library.genres.firstOrNull { it.name == name }
    val subtitle = listOfNotNull(
        genre?.albumCount?.let { pluralStringResource(R.plurals.album_count_plural, it, it) },
        genre?.trackCount?.let { pluralStringResource(R.plurals.track_count_plural, it, it) },
    ).joinToString(" · ")
    CollectionDetailScreen(
        title = name,
        subtitle = subtitle,
        artworkId = albums.firstOrNull()?.artworkId,
        tracks = tracks,
        onBack = onBack,
        onPlay = { list, index -> repository.playTracks(list.map(Track::id), index) },
        onShuffle = {
            repository.playTracks(tracks.map(Track::id).shuffled())
            repository.setShuffle(true)
        },
        headerExtra = if (albums.isEmpty()) null else {
            {
                Column(Modifier.padding(horizontal = 20.dp)) {
                    SectionHeader(title = stringResource(R.string.tab_albums))
                    albums.sortedBy { it.title.lowercase() }.take(12).forEach { album ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Artwork(
                                artworkId = album.artworkId,
                                contentDescription = null,
                                size = 44.dp,
                                corner = 5.dp,
                            )
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.weight(1f)) {
                                Text(
                                    album.title,
                                    style = MaterialTheme.typography.bodyMedium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    album.artistLine,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            TextButton(onClick = { onOpenAlbum(album.albumKey) }) {
                                Text(stringResource(R.string.action_open))
                            }
                        }
                    }
                }
            }
        },
    )
}

@Composable
fun CustomPlaylistScreen(playlistId: String, onBack: () -> Unit) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val playlist = library.customPlaylists.firstOrNull { it.id == playlistId }
    var menuOpen by remember { mutableStateOf(false) }
    var renameOpen by remember { mutableStateOf(false) }
    var deleteOpen by remember { mutableStateOf(false) }
    var newName by remember { mutableStateOf("") }

    if (playlist == null) {
        MissingCollection(onBack = onBack, title = "Playlist no encontrada")
        return
    }
    val byPath = remember(library.tracks) { library.tracks.associateBy { it.path } }
    val tracks = remember(playlist.trackPaths, byPath) { playlist.trackPaths.mapNotNull(byPath::get) }
    val missing = playlist.trackPaths.size - tracks.size
    val trackCountLabel = pluralStringResource(
        R.plurals.track_count_plural,
        playlist.trackPaths.size,
        playlist.trackPaths.size,
    )

    Column(Modifier.fillMaxSize()) {
        CiaccoTopBar(
            title = "",
            onBack = onBack,
            actions = {
                if (playlist.trackPaths.isNotEmpty()) {
                    IconButton(onClick = { repository.enqueue(tracks.map(Track::id)) }) {
                        Icon(
                            Icons.Rounded.QueueMusic,
                            contentDescription = stringResource(R.string.action_add_to_queue),
                        )
                    }
                }
                IconButton(onClick = { menuOpen = true }) {
                    Icon(Icons.Rounded.MoreVert, contentDescription = stringResource(R.string.action_more))
                }
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.action_rename)) },
                        onClick = {
                            menuOpen = false
                            newName = playlist.name
                            renameOpen = true
                        },
                    )
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.action_delete)) },
                        onClick = {
                            menuOpen = false
                            deleteOpen = true
                        },
                    )
                }
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 24.dp),
        ) {
            item {
                DetailHero(
                    title = playlist.name,
                    subtitle = buildString {
                        append(trackCountLabel)
                        if (missing > 0) append(" · $missing no disponibles")
                    },
                    artworkId = tracks.firstOrNull()?.artworkId,
                    round = false,
                    onPlayAll = {
                        if (tracks.isNotEmpty()) repository.playTracks(tracks.map(Track::id))
                    },
                    onShuffleAll = {
                        if (tracks.isNotEmpty()) {
                            repository.playTracks(tracks.map(Track::id).shuffled())
                            repository.setShuffle(true)
                        }
                    },
                )
            }
            if (tracks.isEmpty()) {
                item {
                    EmptyPane(
                        icon = Icons.Rounded.QueueMusic,
                        title = "Playlist vacía",
                        body = "Añade pistas desde el menú de cada canción en Biblioteca.",
                    )
                }
            } else {
                itemsIndexed(tracks, key = { _, track -> track.id }) { index, track ->
                    TrackRow(
                        track = track,
                        current = player.trackId == track.id,
                        canDelegate = pairing != null,
                        onPlay = { repository.playTracks(tracks.map(Track::id), index) },
                        onRemoveFromPlaylist = {
                            scope.launch {
                                repository.removeFromPlaylist(playlist, track.path)
                                    .onFailure {
                                        repository.notify(it.message ?: "No se pudo quitar la pista")
                                    }
                            }
                        },
                    )
                }
                if (missing > 0) {
                    item {
                        Text(
                            text = "$missing pistas de esta lista ya no están indexadas. Ciacco no modificará tus archivos.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(20.dp),
                        )
                    }
                }
            }
        }
    }

    if (renameOpen) {
        AlertDialog(
            onDismissRequest = { renameOpen = false },
            title = { Text(stringResource(R.string.action_rename)) },
            text = {
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    singleLine = true,
                    shape = RoundedCornerShape(6.dp),
                )
            },
            confirmButton = {
                TextButton(
                    enabled = newName.isNotBlank(),
                    onClick = {
                        renameOpen = false
                        scope.launch {
                            repository.renamePlaylist(playlist.id, newName.trim())
                                .onFailure {
                                    repository.notify(it.message ?: "No se pudo renombrar")
                                }
                        }
                    },
                ) { Text(stringResource(R.string.action_save)) }
            },
            dismissButton = {
                TextButton(onClick = { renameOpen = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
    if (deleteOpen) {
        AlertDialog(
            onDismissRequest = { deleteOpen = false },
            title = { Text(stringResource(R.string.action_delete)) },
            text = {
                Text("¿Borrar la playlist «${playlist.name}»? Los archivos de audio no se tocan.")
            },
            confirmButton = {
                TextButton(onClick = {
                    deleteOpen = false
                    scope.launch {
                        repository.deletePlaylist(playlist.id)
                            .onSuccess { onBack() }
                            .onFailure { repository.notify(it.message ?: "No se pudo borrar") }
                    }
                }) {
                    Text(stringResource(R.string.action_delete), color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { deleteOpen = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
}

@Composable
fun M3uPlaylistScreen(path: String, onBack: () -> Unit) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val playlist = library.playlists.firstOrNull { it.path == path }
    var entries by remember(path) { mutableStateOf<List<String>?>(null) }
    LaunchedEffect(path) {
        repository.playlistEntries(path)
            .onSuccess { entries = it }
            .onFailure {
                entries = emptyList()
                repository.notify(it.message ?: "No se pudo leer la lista")
            }
    }
    val byPath = remember(library.tracks) { library.tracks.associateBy { it.path } }
    val tracks = remember(entries, byPath) {
        entries.orEmpty().mapNotNull(byPath::get)
    }
    if (playlist == null && entries == null) {
        MissingCollection(onBack = onBack, title = "Lista no encontrada")
        return
    }
    val title = playlist?.name ?: path.substringAfterLast('/').substringBeforeLast('.')
    val trackCountLabel = pluralStringResource(R.plurals.track_count_plural, tracks.size, tracks.size)
    val missing = (entries?.size ?: 0) - tracks.size
    CollectionDetailScreen(
        title = title,
        subtitle = buildString {
            append(trackCountLabel)
            if (missing > 0) append(" · $missing sin indexar")
        },
        artworkId = tracks.firstOrNull()?.artworkId,
        tracks = tracks,
        onBack = onBack,
        onPlay = { list, index -> repository.playTracks(list.map(Track::id), index) },
        onShuffle = {
            if (tracks.isNotEmpty()) {
                repository.playTracks(tracks.map(Track::id).shuffled())
                repository.setShuffle(true)
            }
        },
        topActions = {
            IconButton(onClick = {
                repository.playPlaylist(path)
            }) {
                Icon(Icons.Rounded.PlayArrow, contentDescription = stringResource(R.string.action_play_all))
            }
        },
    )
}

@Composable
fun MissingCollection(onBack: () -> Unit, title: String) {
    Column(Modifier.fillMaxSize()) {
        CiaccoTopBar(title = "", onBack = onBack)
        EmptyPane(
            icon = Icons.Rounded.Album,
            title = title,
            body = "Puede que la biblioteca se haya movido o que falte sincronizar.",
            actionLabel = stringResource(R.string.action_back),
            onAction = onBack,
        )
    }
}
