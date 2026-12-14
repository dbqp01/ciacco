package io.ciacco.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.CustomPlaylist
import io.ciacco.app.core.Playlist
import io.ciacco.app.core.Track
import kotlinx.coroutines.launch

@Composable
fun HomeScreen(
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenCustomPlaylist: (String) -> Unit,
    onOpenM3uPlaylist: (String) -> Unit,
    onNavigateLibrary: () -> Unit,
    onOpenNowPlaying: () -> Unit,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val access = LocalLibraryAccess.current
    val scope = rememberCoroutineScope()
    var createPlaylist by remember { mutableStateOf(false) }
    val canDelegate = pairing != null

    val recent = remember(library.tracks) {
        library.tracks
            .filter { it.dateLastPlayed > 0 }
            .sortedByDescending { it.dateLastPlayed }
            .ifEmpty { library.tracks.sortedByDescending { it.dateAdded } }
            .take(12)
    }
    val top = remember(library.tracks) {
        library.tracks
            .filter { it.playCount > 0 }
            .sortedByDescending { it.playCount }
            .take(6)
    }

    val now = remember { java.time.LocalDateTime.now() }
    val greeting = when (now.hour) {
        in 6..11 -> "Buenos días"
        in 12..19 -> "Buenas tardes"
        else -> "Buenas noches"
    }
    Column(Modifier.fillMaxWidth()) {
        CiaccoTopBar(
            title = greeting,
            actions = {
                if (library.tracks.isNotEmpty()) {
                    IconButton(
                        onClick = {
                            val shuffled = library.tracks.shuffled()
                            repository.playTracks(shuffled.map(Track::id))
                            repository.setShuffle(true)
                        },
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Shuffle,
                            contentDescription = stringResource(R.string.action_shuffle_play),
                        )
                    }
                }
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxWidth(),
            contentPadding = PaddingValues(bottom = 28.dp),
        ) {
            item {
                Text(
                    now.format(java.time.format.DateTimeFormatter.ofPattern("EEEE, d 'de' MMMM", java.util.Locale.forLanguageTag("es")))
                        .replaceFirstChar { it.titlecase() },
                    modifier = Modifier.padding(start = 20.dp, bottom = 18.dp),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (player.hasTrack || recent.isNotEmpty()) {
                item {
                    val latest = recent.firstOrNull()
                    val playing = player.hasTrack && player.playing
                    val play: () -> Unit = {
                        if (player.hasTrack) repository.toggle()
                        else repository.playTracks(recent.map(Track::id))
                    }
                    Row(
                        modifier = Modifier.padding(horizontal = 20.dp).fillMaxWidth()
                            .clip(MaterialTheme.shapes.extraLarge)
                            .background(MaterialTheme.colorScheme.surfaceContainer)
                            .clickable { if (player.hasTrack) onOpenNowPlaying() else play() }
                            .padding(18.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f).arrive(player.trackId)) {
                            Text(if (player.hasTrack) player.title else latest?.title.orEmpty(),
                                style = MaterialTheme.typography.headlineSmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
                            Text(if (player.hasTrack) player.artist else latest?.artistLine.orEmpty(),
                                style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis,
                                color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Spacer(Modifier.height(12.dp))
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                IconButton(onClick = play, modifier = Modifier.playbackScale(playing)) {
                                    Icon(if (playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                        stringResource(if (playing) R.string.action_pause else R.string.action_play),
                                        Modifier.size(44.dp).background(MaterialTheme.colorScheme.primary, CircleShape).padding(10.dp),
                                        tint = MaterialTheme.colorScheme.onPrimary)
                                }
                                IconButton(onClick = onNavigateLibrary) {
                                    Icon(Icons.Rounded.QueueMusic, stringResource(R.string.nav_library))
                                }
                            }
                        }
                        Spacer(Modifier.width(10.dp))
                        Box(contentAlignment = Alignment.Center) {
                            Box(Modifier.size(110.dp).offset(5.dp, 5.dp).background(MaterialTheme.colorScheme.outline, RoundedCornerShape(10.dp)))
                            Artwork(if (player.hasTrack) player.artworkId else latest?.artworkId, null,
                                modifier = Modifier.playbackScale(playing), size = 110.dp)
                        }
                    }
                }
            }

            if (library.tracks.isEmpty()) {
                item {
                    EmptyPane(
                        icon = Icons.Rounded.FolderOpen,
                        title = stringResource(R.string.empty_library),
                        body = if (access.granted) {
                            "Busca canciones en la carpeta Música de este dispositivo. Tus archivos se quedan aquí."
                        } else {
                            "Permite el acceso al audio para encontrar las canciones de este dispositivo."
                        },
                        actionLabel = if (access.granted) stringResource(R.string.action_scan_library)
                        else stringResource(R.string.permission_grant),
                        onAction = access.requestAndScan,
                    )
                }
            } else {
                item {
                    Column(Modifier.padding(horizontal = 20.dp)) {
                        SectionHeader(
                            title = if (recent.firstOrNull()?.dateLastPlayed == 0L) "Añadido recientemente"
                                else stringResource(R.string.recently_played),
                            actionLabel = stringResource(R.string.action_play_all),
                            onAction = { repository.playTracks(recent.map(Track::id)) },
                        )
                    }
                }
                item {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        items(recent, key = { "recent-${it.id}" }) { track ->
                            TrackTile(
                                track = track,
                                onClick = {
                                    val ids = recent.map(Track::id)
                                    repository.playTracks(ids, ids.indexOf(track.id))
                                },
                            )
                        }
                    }
                }

                if (top.isNotEmpty()) {
                    item {
                        Column(Modifier.padding(horizontal = 20.dp)) {
                            SectionHeader(title = stringResource(R.string.most_played))
                        }
                    }
                    items(top, key = { "top-${it.id}" }) { track ->
                        Column(Modifier.padding(horizontal = 12.dp)) {
                            TrackRow(
                                track = track,
                                current = player.trackId == track.id,
                                canDelegate = canDelegate,
                                onPlay = {
                                    val ids = top.map(Track::id)
                                    repository.playTracks(ids, ids.indexOf(track.id))
                                },
                            )
                        }
                    }
                }

                item {
                    Column(Modifier.padding(horizontal = 20.dp)) {
                        SectionHeader(
                            title = stringResource(R.string.playlists),
                            actionLabel = stringResource(R.string.action_create_playlist),
                            onAction = { createPlaylist = true },
                        )
                    }
                }
                if (library.customPlaylists.isEmpty() && library.playlists.isEmpty()) {
                    item {
                        Column(
                            Modifier
                                .padding(horizontal = 20.dp)
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(8.dp))
                                .background(MaterialTheme.colorScheme.surfaceContainerLow)
                                .padding(16.dp),
                        ) {
                            Text(
                                text = "Guarda tus canciones favoritas en una lista desde Biblioteca.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
                items(library.customPlaylists, key = { "custom-${it.id}" }) { playlist ->
                    PlaylistRow(
                        name = playlist.name,
                        detail = context.resources.getQuantityString(
                            R.plurals.track_count_plural,
                            playlist.trackPaths.size,
                            playlist.trackPaths.size,
                        ),
                        onClick = { onOpenCustomPlaylist(playlist.id) },
                    )
                }
                items(library.playlists, key = { "m3u-${it.path}" }) { playlist ->
                    PlaylistRow(
                        name = playlist.name,
                        detail = context.resources.getQuantityString(
                            R.plurals.track_count_plural,
                            playlist.trackCount,
                            playlist.trackCount,
                        ),
                        onClick = { onOpenM3uPlaylist(playlist.path) },
                    )
                }
            }
        }
    }

    if (createPlaylist) {
        CreatePlaylistDialog(
            onDismiss = { createPlaylist = false },
            onCreate = { name ->
                createPlaylist = false
                scope.launch {
                    repository.createPlaylist(name, emptyList())
                        .onFailure {
                            repository.notify(it.message ?: "No se pudo crear la playlist")
                        }
                }
            },
        )
    }
}

@Composable
fun PlaylistRow(name: String, detail: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClickLabel = stringResource(R.string.action_open), onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(52.dp)
                .clip(RoundedCornerShape(6.dp))
                .background(MaterialTheme.colorScheme.surfaceContainerHigh),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Rounded.QueueMusic,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = name,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = detail,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
            )
        }
        Icon(
            imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
