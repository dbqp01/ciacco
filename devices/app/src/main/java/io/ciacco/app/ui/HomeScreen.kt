package io.ciacco.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.PlayerSnapshot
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
        library.tracks.homeHighlights(limit = 12) { it.dateLastPlayed }
            .ifEmpty { library.tracks.homeHighlights(limit = 12, includeZero = true) { it.dateAdded } }
    }
    val top = remember(library.tracks) {
        library.tracks.homeHighlights(limit = 6) { it.playCount.toLong() }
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
                    ListeningFeature(
                        player = player,
                        latest = recent.firstOrNull(),
                        onToggle = {
                            if (player.hasTrack) repository.toggle()
                            else repository.playTracks(recent.map(Track::id))
                        },
                        onOpen = onOpenNowPlaying,
                        onLibrary = onNavigateLibrary,
                    )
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
                            title = if (recent.firstOrNull()?.dateLastPlayed == 0L) "Recién añadidas"
                                else stringResource(R.string.recently_played),
                            actionLabel = stringResource(R.string.action_play_all),
                            actionIcon = Icons.Rounded.PlayArrow,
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

/** A quiet record sleeve. A single static drawing avoids animating every pixel behind the cover. */
@Composable
private fun ListeningFeature(
    player: PlayerSnapshot,
    latest: Track?,
    onToggle: () -> Unit,
    onOpen: () -> Unit,
    onLibrary: () -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    val playing = player.hasTrack && player.playing
    val title = if (player.hasTrack) player.title else latest?.title.orEmpty()
    val artist = if (player.hasTrack) player.artist else latest?.artistLine.orEmpty()
    val label = when {
        playing -> stringResource(R.string.now_playing)
        player.hasTrack -> "Continuar escuchando"
        (latest?.dateLastPlayed ?: 0L) > 0L -> "Volver a escuchar"
        else -> "Recién añadido"
    }
    val background = remember(colors.surfaceContainer, colors.primaryContainer) {
        Brush.horizontalGradient(listOf(colors.surfaceContainer, colors.primaryContainer))
    }
    BoxWithConstraints(
        Modifier.padding(horizontal = 20.dp)
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.extraLarge)
            .background(background)
            .clickable(
                role = Role.Button,
                onClickLabel = stringResource(if (player.hasTrack) R.string.now_playing else R.string.action_play),
                onClick = if (player.hasTrack) onOpen else onToggle,
            )
            .padding(16.dp),
    ) {
        val cover = (maxWidth * 0.37f).coerceIn(76.dp, 148.dp)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).arrive(player.trackId ?: latest?.id)) {
                Text(
                    text = label,
                    color = colors.onSurfaceVariant,
                    style = MaterialTheme.typography.labelMedium,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = title,
                    style = MaterialTheme.typography.headlineSmall,
                    letterSpacing = (-0.5).sp,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = artist,
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    color = colors.onSurfaceVariant,
                )
                Spacer(Modifier.height(12.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = onToggle, modifier = Modifier.playbackScale(playing)) {
                        Icon(
                            imageVector = if (playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = stringResource(if (playing) R.string.action_pause else R.string.action_play),
                            modifier = Modifier.size(44.dp).background(colors.primary, CircleShape).padding(9.dp),
                            tint = colors.onPrimary,
                        )
                    }
                    IconButton(onClick = onLibrary) {
                        Icon(Icons.Rounded.QueueMusic, contentDescription = stringResource(R.string.nav_library))
                    }
                }
            }
            Spacer(Modifier.width(16.dp))
            Box(contentAlignment = Alignment.Center) {
                Canvas(Modifier.size(cover)) {
                    val stroke = Stroke(width = 1.dp.toPx())
                    repeat(5) { index ->
                        drawCircle(
                            color = colors.primary.copy(alpha = 0.12f),
                            center = center.copy(x = size.width * 0.68f),
                            radius = size.width * (0.5f - index * 0.036f),
                            style = stroke,
                        )
                    }
                }
                Artwork(
                    artworkId = if (player.hasTrack) player.artworkId else latest?.artworkId,
                    contentDescription = null,
                    modifier = Modifier.playbackScale(playing),
                    size = cover,
                    corner = 12.dp,
                )
            }
        }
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
