package io.ciacco.app.ui.screens

import android.os.SystemClock
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.WifiOff
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.PluginHomeFeedUi
import io.ciacco.app.core.Track
import io.ciacco.app.ui.components.AlbumCard
import io.ciacco.app.ui.components.ArtistCard
import io.ciacco.app.ui.components.ArtworkImage
import io.ciacco.app.ui.components.CiaccoBadge
import io.ciacco.app.ui.components.CiaccoBrandMark
import io.ciacco.app.ui.components.CiaccoEmptyState
import io.ciacco.app.ui.components.CiaccoOfflineBanner
import io.ciacco.app.ui.components.CiaccoSectionHeader
import io.ciacco.app.ui.components.LocalLibraryAccess
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.components.PlaylistCard
import io.ciacco.app.ui.components.TrackRow
import io.ciacco.app.ui.components.rememberArtwork
import io.ciacco.app.ui.components.rememberRemoteArtwork
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import io.ciacco.app.ui.theme.pressScale
import kotlinx.coroutines.launch

private enum class MixTone { ACCENT, LOVE, PRIMARY }

@Immutable
private data class HomeMixPillData(
    val key: String,
    val title: String,
    val subtitle: String,
    val icon: ImageVector,
    val tone: MixTone,
    val trackIds: List<Long>,
)

@Composable
fun HomeScreen(
    onOpenSettings: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenCustomPlaylist: (String) -> Unit,
    onOpenM3uPlaylist: (String) -> Unit,
    onNavigateLibrary: () -> Unit,
    onOpenNowPlaying: () -> Unit,
    allowBrandMotion: Boolean = true,
) {
    val repository = LocalRepository.current
    val access = LocalLibraryAccess.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    var resumed by remember { mutableStateOf(true) }
    LifecycleResumeEffect(Unit) {
        resumed = true
        onPauseOrDispose { resumed = false }
    }

    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val plugins by repository.plugins.collectAsStateWithLifecycle()
    val artistPhotos by repository.artistPhotos.collectAsStateWithLifecycle()
    val online = isEffectiveOnline(settings)

    var contextTrack by remember { mutableStateOf<Track?>(null) }
    var remoteShelves by remember { mutableStateOf<List<Pair<String, PluginHomeFeedUi>>>(emptyList()) }

    val homePlugins = remember(plugins, online) {
        if (!online) emptyList() else plugins.filter { it.enabled && "home" in it.capabilities }
    }

    LaunchedEffect(homePlugins) {
        if (homePlugins.isEmpty()) {
            remoteShelves = emptyList()
            return@LaunchedEffect
        }
        val loaded = mutableListOf<Pair<String, PluginHomeFeedUi>>()
        for (plugin in homePlugins.take(2)) {
            repository.pluginHome(plugin.id).onSuccess { feed ->
                if (feed.shelves.isNotEmpty()) loaded += plugin.name to feed
            }
        }
        remoteShelves = loaded
    }

    val allTrackIds = remember(library.tracks) {
        library.tracks.map(Track::id)
    }
    val recentTracks = remember(library.tracks) {
        library.tracks
            .filter { it.dateLastPlayed > 0L }
            .sortedByDescending { it.dateLastPlayed }
            .take(12)
    }
    val recentVisible = remember(recentTracks) { recentTracks.take(5) }
    val recentTrackIds = remember(recentTracks) { recentTracks.map(Track::id) }
    val mostPlayed = remember(library.tracks) {
        library.tracks
            .filter { it.playCount > 0 }
            .sortedByDescending { it.playCount }
            .take(8)
    }
    val showMostPlayed = remember(mostPlayed, recentTracks) {
        mostPlayed.isNotEmpty() && mostPlayed.map(Track::id) != recentTracks.take(8).map(Track::id)
    }
    val mostPlayedVisible = remember(mostPlayed) { mostPlayed.take(5) }
    val mostPlayedIds = remember(mostPlayed) { mostPlayed.map(Track::id) }
    val recentAlbums = remember(library.albums) {
        library.albums
            .sortedByDescending { it.dateAdded }
            .take(12)
    }
    val featuredArtists = remember(library.artists) {
        library.artists
            .sortedByDescending { it.trackCount }
            .take(12)
    }
    val resumeTrack = remember(player.hasTrack, recentTracks, library.tracks) {
        if (player.hasTrack) null
        else recentTracks.firstOrNull() ?: library.tracks.firstOrNull()
    }
    val resumeTrackIndex = remember(resumeTrack, library.tracks) {
        if (resumeTrack == null) 0 else library.tracks.indexOf(resumeTrack).coerceAtLeast(0)
    }
    val mixPills = remember(library.tracks, library.genres) {
        if (library.tracks.isEmpty()) emptyList()
        else buildList {
            add(
                HomeMixPillData(
                    key = "mix:shuffle",
                    title = "Radio aleatoria",
                    subtitle = pluralLocalTracks(library.tracks.size),
                    icon = Icons.Rounded.Shuffle,
                    tone = MixTone.ACCENT,
                    trackIds = library.tracks.map(Track::id),
                ),
            )
            val lovedIds = library.tracks.filter { it.love > 0 }.map(Track::id)
            if (lovedIds.isNotEmpty()) {
                add(
                    HomeMixPillData(
                        key = "mix:loved",
                        title = "Favoritas",
                        subtitle = pluralTracks(lovedIds.size),
                        icon = Icons.Rounded.Favorite,
                        tone = MixTone.LOVE,
                        trackIds = lovedIds,
                    ),
                )
            }
            library.genres
                .sortedByDescending { it.trackCount }
                .take(4)
                .forEach { genre ->
                    val ids = library.tracks.filter { genre.name in it.genres }.map(Track::id)
                    if (ids.isNotEmpty()) {
                        add(
                            HomeMixPillData(
                                key = "mix:genre:${genre.name}",
                                title = genre.name,
                                subtitle = pluralTracks(genre.trackCount),
                                icon = Icons.Rounded.AutoAwesome,
                                tone = MixTone.PRIMARY,
                                trackIds = ids,
                            ),
                        )
                    }
                }
        }
    }

    val subtitle = remember(library.tracks.size, library.albums.size) {
        if (library.tracks.isEmpty()) "Tu biblioteca en alta fidelidad"
        else "${pluralTracks(library.tracks.size)} · ${pluralAlbums(library.albums.size)}"
    }

    val hasAnyPlaylist = library.customPlaylists.isNotEmpty() || library.playlists.isNotEmpty()
    val hasPluginShelves = remoteShelves.isNotEmpty()
    val overlayWash = if (tokens.dark) Color.White.copy(alpha = 0.08f) else Color.Black.copy(alpha = 0.06f)

    // Scroll-only status-bar veil: 0% invisible at top so the cover bloom breathes edge-to-edge.
    val isScrolled by remember {
        derivedStateOf {
            listState.firstVisibleItemIndex > 0 || listState.firstVisibleItemScrollOffset > 72
        }
    }
    val statusVeilAlpha by animateFloatAsState(
        targetValue = if (isScrolled) 0.88f else 0f,
        animationSpec = tween(durationMillis = 220),
        label = "homeStatusVeil",
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        // Edge-to-edge atmospheric wash from y = 0 behind the status bar, melting softly into OLED black.
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(420.dp)
                .background(
                    Brush.verticalGradient(
                        colorStops = arrayOf(
                            0f to bloom.primary.copy(alpha = if (bloom.isNeutral) 0.14f else 0.36f),
                            0.36f to bloom.secondary.copy(alpha = if (bloom.isNeutral) 0.06f else 0.18f),
                            0.72f to bloom.tertiary.copy(alpha = if (bloom.isNeutral) 0.02f else 0.06f),
                            1f to Color.Transparent,
                        ),
                    ),
                ),
        )

        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 164.dp),
        ) {
            item(key = "home:header", contentType = "header") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .statusBarsPadding()
                        .padding(start = 20.dp, end = 10.dp, top = 16.dp, bottom = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        CiaccoBrandMark(
                            markSize = 30.dp,
                            live = player.playing && allowBrandMotion && resumed,
                            wordmarkColor = tokens.ink,
                            onClick = {
                                if (player.hasTrack) onOpenNowPlaying()
                            },
                        )
                        Text(
                            text = subtitle,
                            style = CiaccoType.trackMeta,
                            color = tokens.inkSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.padding(start = 2.dp),
                        )
                    }

                    if (!online) {
                        CiaccoBadge(
                            label = "Offline",
                            tint = tokens.warning,
                            containerColor = tokens.warning.copy(alpha = 0.18f),
                            modifier = Modifier.padding(end = 4.dp),
                        )
                    }

                    val settingsInteraction = remember { MutableInteractionSource() }
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .pressScale(settingsInteraction, pressedScale = 0.9f)
                            .clickable(
                                interactionSource = settingsInteraction,
                                indication = null,
                                role = Role.Button,
                                onClickLabel = stringResource(R.string.nav_settings),
                                onClick = onOpenSettings,
                            )
                            .semantics { contentDescription = "Ajustes" },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Settings,
                            contentDescription = null,
                            tint = tokens.ink,
                            modifier = Modifier.size(23.dp),
                        )
                    }
                }
            }

            if (!online) {
                item(key = "home:offline", contentType = "banner") {
                    CiaccoOfflineBanner(
                        message = "Modo sin conexión activo. Tu biblioteca local sigue disponible.",
                        icon = Icons.Rounded.WifiOff,
                        actionLabel = "Ajustes",
                        onAction = onOpenSettings,
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                    )
                }
            }

            if (library.tracks.isEmpty() && !hasPluginShelves) {
                item(key = "home:empty", contentType = "empty") {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.LibraryMusic,
                        title = stringResource(R.string.empty_library),
                        body = stringResource(R.string.empty_home),
                        actionLabel = stringResource(R.string.action_add_music_folder),
                        onAction = access.requestAndScan,
                        secondaryLabel = "Configurar Sync LAN o plugins",
                        onSecondary = onOpenSettings,
                        modifier = Modifier.padding(top = 28.dp),
                    )
                }
                return@LazyColumn
            }

            // Immersive full-bleed cover resume card (NO grey AI box!)
            if (player.hasTrack || resumeTrack != null) {
                item(key = "home:hero", contentType = "hero") {
                    Spacer(Modifier.height(10.dp))
                    Box(Modifier.padding(horizontal = 20.dp)) {
                        if (player.hasTrack) {
                            ImmersiveResumeHero(
                                eyebrow = if (player.playing) "Sonando ahora" else "En pausa",
                                title = player.title.ifBlank { "Pista actual" },
                                subtitle = listOf(player.artist, player.album)
                                    .filter { it.isNotBlank() }
                                    .joinToString(" · "),
                                playing = player.playing,
                                artworkId = player.artworkId,
                                artworkUrl = player.artworkUrl,
                                progress = player.progress,
                                onClick = onOpenNowPlaying,
                                onToggle = repository::toggle,
                            )
                        } else if (resumeTrack != null) {
                            ImmersiveResumeHero(
                                eyebrow = if (recentTracks.isNotEmpty()) "Seguir escuchando" else "Empezar a escuchar",
                                title = resumeTrack.title,
                                subtitle = formatTrackMeta(resumeTrack),
                                playing = false,
                                artworkId = resumeTrack.artworkId,
                                artworkUrl = resumeTrack.artworkUrl,
                                onClick = {
                                    if (settings.infiniteQueue) {
                                        repository.playLocalStation(resumeTrack.id)
                                    } else {
                                        repository.playTracks(allTrackIds, resumeTrackIndex)
                                    }
                                },
                                onToggle = {
                                    if (settings.infiniteQueue) {
                                        repository.playLocalStation(resumeTrack.id)
                                    } else {
                                        repository.playTracks(allTrackIds, resumeTrackIndex)
                                    }
                                },
                            )
                        }
                    }
                }
            }

            // Shelf 1: Large borderless album covers (164.dp)
            if (recentAlbums.isNotEmpty()) {
                item(key = "home:albums_shelf", contentType = "album_shelf") {
                    Spacer(Modifier.height(30.dp))
                    CiaccoSectionHeader(
                        title = "Álbumes recientes",
                        count = library.albums.size,
                        actionLabel = "Ver todo",
                        onAction = onNavigateLibrary,
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    Spacer(Modifier.height(4.dp))
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        items(
                            items = recentAlbums,
                            key = { "album:${it.albumKey}" },
                            contentType = { "album_card" },
                        ) { album ->
                            AlbumCard(
                                title = album.title,
                                subtitle = album.artistLine.ifBlank {
                                    pluralStringResource(R.plurals.track_count_plural, album.trackCount, album.trackCount)
                                },
                                artworkId = album.artworkId,
                                width = 164.dp,
                                onClick = { onOpenAlbum(album.albumKey) },
                            )
                        }
                    }
                }
            }

            // Shelf 2: Clean circular artists
            if (featuredArtists.isNotEmpty()) {
                item(key = "home:artists_shelf", contentType = "artist_shelf") {
                    Spacer(Modifier.height(30.dp))
                    CiaccoSectionHeader(
                        title = stringResource(R.string.tab_artists),
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    Spacer(Modifier.height(4.dp))
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        items(
                            items = featuredArtists,
                            key = { "artist:${it.name}" },
                            contentType = { "artist_card" },
                        ) { artist ->
                            val (artId, photoUrl) = resolveArtistAvatar(artist.name, artist.artworkId, artistPhotos)
                            ArtistCard(
                                name = artist.name,
                                subtitle = pluralTracks(artist.trackCount),
                                artworkId = artId,
                                artworkUrl = photoUrl,
                                size = 100.dp,
                                onClick = { onOpenArtist(artist.name) },
                            )
                        }
                    }
                }
            }

            // Shelf 3: Translucent borderless quick-mix pills
            if (mixPills.isNotEmpty()) {
                item(key = "home:mixes_shelf", contentType = "mix_shelf") {
                    Spacer(Modifier.height(30.dp))
                    CiaccoSectionHeader(
                        title = "Mixes rápidos",
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    Spacer(Modifier.height(4.dp))
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(
                            items = mixPills,
                            key = { it.key },
                            contentType = { "mix_pill" },
                        ) { mix ->
                            val tint = when (mix.tone) {
                                MixTone.ACCENT -> bloom.accent
                                MixTone.LOVE -> tokens.love
                                MixTone.PRIMARY -> bloom.primary
                            }
                            QuickMixPill(
                                title = mix.title,
                                subtitle = mix.subtitle,
                                icon = mix.icon,
                                tint = tint,
                                containerColor = overlayWash,
                                onClick = {
                                    val shuffled = mix.trackIds.shuffled()
                                    if (shuffled.isNotEmpty()) {
                                        repository.setShuffle(false)
                                        repository.playLocalContext(shuffled, 0)
                                    }
                                },
                            )
                        }
                    }
                }
            }

            // List: Recientes
            if (recentVisible.isNotEmpty()) {
                item(key = "home:recent_header", contentType = "section_header") {
                    Spacer(Modifier.height(30.dp))
                    CiaccoSectionHeader(
                        title = stringResource(R.string.recently_played),
                        count = recentTracks.size,
                        actionLabel = "Biblioteca",
                        onAction = onNavigateLibrary,
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                }
                itemsIndexed(
                    items = recentVisible,
                    key = { _, track -> "recent:${track.id}" },
                    contentType = { _, _ -> "track_row" },
                ) { index, track ->
                    TrackRow(
                        track = track,
                        active = player.trackId == track.id,
                        playing = player.trackId == track.id && player.playing,
                        showAlbum = true,
                        badge = null,
                        onClick = {
                            if (settings.infiniteQueue) {
                                repository.playLocalStation(track.id)
                            } else {
                                repository.playTracks(recentTrackIds, index)
                            }
                        },
                        onMoreClick = { contextTrack = track },
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
                }
            }

            // List: Más escuchadas
            if (showMostPlayed) {
                item(key = "home:top_header", contentType = "section_header") {
                    Spacer(Modifier.height(30.dp))
                    CiaccoSectionHeader(
                        title = stringResource(R.string.most_played),
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                }
                itemsIndexed(
                    items = mostPlayedVisible,
                    key = { _, track -> "top:${track.id}" },
                    contentType = { _, _ -> "track_row" },
                ) { index, track ->
                    TrackRow(
                        track = track,
                        active = player.trackId == track.id,
                        playing = player.trackId == track.id && player.playing,
                        showAlbum = false,
                        badge = "${track.playCount}×",
                        onClick = {
                            if (settings.infiniteQueue) {
                                repository.playLocalStation(track.id)
                            } else {
                                repository.playTracks(mostPlayedIds, index)
                            }
                        },
                        onMoreClick = { contextTrack = track },
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
                }
            }

            // Shelf: Listas
            if (hasAnyPlaylist) {
                item(key = "home:playlists_shelf", contentType = "playlist_shelf") {
                    Spacer(Modifier.height(30.dp))
                    CiaccoSectionHeader(
                        title = stringResource(R.string.playlists),
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    Spacer(Modifier.height(4.dp))
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        items(
                            items = library.customPlaylists,
                            key = { "custom:${it.id}" },
                            contentType = { "playlist_card" },
                        ) { playlist ->
                            PlaylistCard(
                                title = playlist.name,
                                subtitle = pluralStringResource(
                                    R.plurals.track_count_plural,
                                    playlist.trackPaths.size,
                                    playlist.trackPaths.size,
                                ),
                                width = 160.dp,
                                icon = Icons.Rounded.QueueMusic,
                                onClick = { onOpenCustomPlaylist(playlist.id) },
                            )
                        }
                        items(
                            items = library.playlists,
                            key = { "m3u:${it.path}" },
                            contentType = { "playlist_card" },
                        ) { playlist ->
                            PlaylistCard(
                                title = playlist.name,
                                subtitle = pluralStringResource(
                                    R.plurals.track_count_plural,
                                    playlist.trackCount,
                                    playlist.trackCount,
                                ),
                                width = 160.dp,
                                icon = Icons.Rounded.LibraryMusic,
                                onClick = { onOpenM3uPlaylist(playlist.path) },
                            )
                        }
                    }
                }
            }

            // Plugin home shelves when online
            remoteShelves.forEach { (pluginName, feed) ->
                val plugin = homePlugins.firstOrNull { it.name == pluginName } ?: return@forEach
                feed.shelves.forEachIndexed { shelfIdx, shelf ->
                    if (shelf.items.isNotEmpty()) {
                        item(
                            key = "plugin:${plugin.id}:${shelf.title}:$shelfIdx",
                            contentType = "plugin_shelf",
                        ) {
                            Spacer(Modifier.height(30.dp))
                            CiaccoSectionHeader(
                                title = shelf.title.ifBlank { plugin.name },
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            Spacer(Modifier.height(4.dp))
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(16.dp),
                            ) {
                                items(
                                    items = shelf.items,
                                    key = { "${plugin.id}:${it.remoteId}" },
                                    contentType = { "plugin_album_card" },
                                ) { item ->
                                    AlbumCard(
                                        title = item.title,
                                        subtitle = item.artistLine.ifBlank { plugin.name },
                                        artworkUrl = item.artworkUrl,
                                        width = 160.dp,
                                        badge = plugin.name.take(8).uppercase(),
                                        onClick = {
                                            val tapStartedAtMs = SystemClock.elapsedRealtime()
                                            scope.launch {
                                                repository.playPluginTrack(plugin.id, item, tapStartedAtMs = tapStartedAtMs)
                                                    .onFailure { repository.notify(it.message ?: "Error al reproducir") }
                                            }
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        // Scroll-only status-bar veil: invisible at rest so the cover bloom breathes edge-to-edge;
        // fades softly over 12.dp only after scrolling past the header.
        if (statusVeilAlpha > 0.01f) {
            Column(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .fillMaxWidth()
                    .graphicsLayer { alpha = statusVeilAlpha },
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(tokens.bg)
                        .statusBarsPadding(),
                )
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(12.dp)
                        .background(
                            Brush.verticalGradient(
                                listOf(tokens.bg, Color.Transparent),
                            ),
                        ),
                )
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
}

/**
 * Full-bleed atmospheric continuation hero powered by the track's blurred artwork
 * and a pure white Play/Pause circle. Zero flat grey card aesthetics.
 */
@Composable
private fun ImmersiveResumeHero(
    eyebrow: String,
    title: String,
    subtitle: String,
    playing: Boolean,
    artworkId: String?,
    artworkUrl: String?,
    progress: Float = 0f,
    onClick: () -> Unit,
    onToggle: () -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val localBg = rememberArtwork(artworkId, 128.dp)
    val remoteBg = if (localBg == null) rememberRemoteArtwork(artworkUrl, 128.dp) else null
    val bgBitmap = localBg ?: remoteBg
    val shape = RoundedCornerShape(24.dp)
    val cardInteraction = remember { MutableInteractionSource() }
    val playInteraction = remember { MutableInteractionSource() }
    val heroBase = if (tokens.dark) Color(0xFF0A0A0C) else Color(0xFF141417)

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(148.dp)
            .pressScale(cardInteraction, pressedScale = 0.985f)
            .clip(shape)
            .background(
                Brush.linearGradient(
                    listOf(
                        bloom.primary.copy(alpha = 0.52f),
                        bloom.secondary.copy(alpha = 0.34f),
                        heroBase,
                    ),
                ),
            )
            .clickable(
                interactionSource = cardInteraction,
                indication = null,
                role = Role.Button,
                onClick = onClick,
            ),
    ) {
        if (bgBitmap != null) {
            Image(
                bitmap = bgBitmap,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxSize()
                    .blur(26.dp),
            )
        }
        // Rich editorial scrim so crisp white typography pops effortlessly over any cover art.
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.horizontalGradient(
                        colorStops = arrayOf(
                            0f to Color.Black.copy(alpha = 0.62f),
                            0.55f to Color.Black.copy(alpha = 0.42f),
                            1f to Color.Black.copy(alpha = 0.58f),
                        ),
                    ),
                ),
        )
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        listOf(
                            Color.Black.copy(alpha = 0.14f),
                            Color.Black.copy(alpha = 0.68f),
                        ),
                    ),
                ),
        )

        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ArtworkImage(
                artworkId = artworkId,
                artworkUrl = artworkUrl,
                contentDescription = title,
                size = 96.dp,
                corner = 16.dp,
                showBorder = false,
            )
            Spacer(Modifier.width(16.dp))
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = eyebrow.uppercase(),
                    style = CiaccoType.eyebrow.copy(letterSpacing = 1.4.sp),
                    color = Color.White.copy(alpha = 0.78f),
                    maxLines = 1,
                )
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleLarge.copy(
                        fontSize = 20.sp,
                        lineHeight = 24.sp,
                        letterSpacing = (-0.4).sp,
                    ),
                    fontWeight = FontWeight.Bold,
                    color = Color.White,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (subtitle.isNotBlank()) {
                    Text(
                        text = subtitle,
                        style = CiaccoType.trackMeta,
                        color = Color.White.copy(alpha = 0.74f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Spacer(Modifier.width(12.dp))
            Box(
                modifier = Modifier
                    .size(50.dp)
                    .pressScale(playInteraction, pressedScale = 0.9f)
                    .clip(CircleShape)
                    .background(Color.White)
                    .clickable(
                        interactionSource = playInteraction,
                        indication = null,
                        role = Role.Button,
                        onClick = onToggle,
                    )
                    .semantics {
                        contentDescription = if (playing) "Pausar" else "Reproducir"
                    },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = null,
                    tint = Color(0xFF050506),
                    modifier = Modifier.size(28.dp),
                )
            }
        }

        if (progress > 0.005f) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .height(3.dp)
                    .background(Color.White.copy(alpha = 0.18f)),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(progress.coerceIn(0f, 1f))
                        .height(3.dp)
                        .background(Color.White),
                )
            }
        }
    }
}

/**
 * Clean translucent pill for quick mixes on HomeScreen.
 * Pure white-alpha wash over OLED canvas — zero slate-grey box clutter.
 */
@Composable
private fun QuickMixPill(
    title: String,
    subtitle: String,
    icon: ImageVector,
    tint: Color,
    containerColor: Color,
    onClick: () -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    val interaction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(999.dp)

    Row(
        modifier = Modifier
            .height(54.dp)
            .pressScale(interaction, pressedScale = 0.96f)
            .clip(shape)
            .background(containerColor)
            .clickable(
                interactionSource = interaction,
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(start = 8.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(CircleShape)
                .background(tint.copy(alpha = if (tokens.dark) 0.24f else 0.18f)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = tint,
                modifier = Modifier.size(18.dp),
            )
        }
        Column(
            verticalArrangement = Arrangement.spacedBy(1.dp),
            modifier = Modifier.padding(end = 2.dp),
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
                color = tokens.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = subtitle,
                style = CiaccoType.trackMeta,
                color = tokens.inkSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Icon(
            imageVector = Icons.Rounded.PlayArrow,
            contentDescription = null,
            tint = tokens.inkSecondary,
            modifier = Modifier.size(17.dp),
        )
    }
}
