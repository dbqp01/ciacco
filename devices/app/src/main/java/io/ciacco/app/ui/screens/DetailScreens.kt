package io.ciacco.app.ui.screens

import android.graphics.BitmapFactory
import android.os.SystemClock
import android.util.LruCache
import androidx.activity.compose.BackHandler
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.snap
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.HybridArtistSnapshotUi
import io.ciacco.app.core.HybridRemoteAlbumUi
import io.ciacco.app.core.LocalAlbumPresentationUi
import io.ciacco.app.ffi.HybridArtistHandle
import io.ciacco.app.ffi.HybridAlbumHandle
import io.ciacco.app.core.Track
import io.ciacco.app.ui.components.AlbumCard
import io.ciacco.app.ui.components.ArtistCard
import io.ciacco.app.ui.components.ArtworkImage
import io.ciacco.app.ui.components.CiaccoBadge
import io.ciacco.app.ui.components.CiaccoEmptyState
import io.ciacco.app.ui.components.CiaccoGhostButton
import io.ciacco.app.ui.components.CiaccoGlassIconButton
import io.ciacco.app.ui.components.CiaccoHeader
import io.ciacco.app.ui.components.CiaccoOfflineBanner
import io.ciacco.app.ui.components.CiaccoSectionHeader
import io.ciacco.app.ui.components.CiaccoSegmentedTabs
import io.ciacco.app.ui.components.CiaccoTonalButton
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.components.TrackRow
import io.ciacco.app.ui.components.rememberArtwork
import io.ciacco.app.ui.components.rememberRemoteArtwork
import io.ciacco.app.ui.theme.BloomPalette
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import io.ciacco.app.ui.theme.LocalBloomPalette
import io.ciacco.app.ui.theme.deriveBloomPalette
import io.ciacco.app.ui.theme.pressScale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private object AlbumPaletteCache {
    private val cache = LruCache<String, BloomPalette>(64)

    fun get(key: String): BloomPalette? = cache.get(key)

    fun put(key: String, palette: BloomPalette) {
        cache.put(key, palette)
    }
}

/**
 * Extracts a dedicated OKLCH [BloomPalette] directly from the visited album's artwork
 * instead of inheriting the currently playing track's bloom. Falls back cleanly to neutral
 * while decoding or when the album has no chromatic artwork.
 */
@Composable
private fun rememberAlbumBloomPalette(artworkId: String?, dark: Boolean): BloomPalette {
    val repository = LocalRepository.current
    val reduced = CiaccoTheme.reducedMotion
    val neutral = remember(dark) { BloomPalette.neutral(dark) }
    val id = artworkId?.takeIf { it.isNotBlank() }

    val extracted by produceState(initialValue = neutral, key1 = id, key2 = dark) {
        if (id == null) {
            value = neutral
            return@produceState
        }
        val cacheKey = "$id|$dark"
        AlbumPaletteCache.get(cacheKey)?.let {
            value = it
            return@produceState
        }
        value = neutral
        val derived = withContext(Dispatchers.IO) {
            val path = repository.artworkFile(id) ?: return@withContext neutral
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@withContext neutral
            var sample = 1
            while (bounds.outWidth / (sample * 2) >= 48 && bounds.outHeight / (sample * 2) >= 48) {
                sample *= 2
            }
            val opts = BitmapFactory.Options().apply { inSampleSize = sample }
            val bmp = BitmapFactory.decodeFile(path, opts) ?: return@withContext neutral
            try {
                val w = bmp.width
                val h = bmp.height
                val pixels = IntArray(w * h)
                bmp.getPixels(pixels, 0, w, 0, 0, w, h)
                val trio = extractDominantHexPalette(pixels) ?: return@withContext neutral
                deriveBloomPalette(
                    accentHex = trio.first,
                    secondaryHex = trio.second,
                    tertiaryHex = trio.third,
                    dark = dark,
                )
            } finally {
                bmp.recycle()
            }
        }
        AlbumPaletteCache.put(cacheKey, derived)
        value = derived
    }

    val spec = if (reduced) snap<Color>() else CiaccoMotion.BloomColorSpec
    val animPrimary by animateColorAsState(extracted.primary, spec, label = "albumBloomPrimary")
    val animSecondary by animateColorAsState(extracted.secondary, spec, label = "albumBloomSecondary")
    val animTertiary by animateColorAsState(extracted.tertiary, spec, label = "albumBloomTertiary")
    val animAccent by animateColorAsState(extracted.accent, spec, label = "albumBloomAccent")
    val animTint by animateColorAsState(extracted.surfaceTint, spec, label = "albumBloomTint")

    return BloomPalette(
        primary = animPrimary,
        secondary = animSecondary,
        tertiary = animTertiary,
        accent = animAccent,
        surfaceTint = animTint,
        isNeutral = extracted.isNeutral,
    )
}

@Composable
private fun AtmosphericDetailHero(
    title: String,
    subtitle: String,
    artworkId: String?,
    artworkUrl: String? = null,
    round: Boolean = false,
    badge: String? = null,
    onSubtitleClick: (() -> Unit)? = null,
    onPlayAll: () -> Unit,
    onShuffleAll: (() -> Unit)?,
    playEnabled: Boolean = true,
    extraAction: (@Composable () -> Unit)? = null,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val artSize = if (round) 168.dp else 224.dp
    val corner = if (round) artSize / 2 else 20.dp
    val localBg = rememberArtwork(artworkId, 128.dp)
    val remoteBg = if (localBg == null) rememberRemoteArtwork(artworkUrl, 128.dp) else null
    val bgBitmap = localBg ?: remoteBg
    val playInteraction = remember { MutableInteractionSource() }
    val shuffleInteraction = remember { MutableInteractionSource() }
    val playContainer = if (tokens.dark) Color.White else tokens.ink
    val playInk = if (tokens.dark) Color(0xFF050506) else Color.White

    Box(Modifier.fillMaxWidth().clipToBounds()) {
        // Full-bleed atmospheric artwork backdrop melting smoothly into pure OLED black.
        if (bgBitmap != null) {
            Image(
                bitmap = bgBitmap,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .matchParentSize()
                    .blur(36.dp),
            )
        }
        Box(
            modifier = Modifier
                .matchParentSize()
                .background(
                    Brush.verticalGradient(
                        colorStops = arrayOf(
                            0f to bloom.primary.copy(alpha = if (bgBitmap != null) 0.24f else 0.44f),
                            0.38f to tokens.bg.copy(alpha = if (bgBitmap != null) 0.56f else 0.34f),
                            0.78f to tokens.bg.copy(alpha = 0.88f),
                            1f to tokens.bg,
                        ),
                    ),
                ),
        )
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp, vertical = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier
                    .size(artSize)
                    .shadow(
                        elevation = 28.dp,
                        shape = RoundedCornerShape(corner),
                        ambientColor = bloom.primary.copy(alpha = 0.45f),
                        spotColor = Color.Black.copy(alpha = 0.65f),
                    ),
                contentAlignment = Alignment.Center,
            ) {
                ArtworkImage(
                    artworkId = artworkId,
                    artworkUrl = artworkUrl,
                    contentDescription = title,
                    size = artSize,
                    corner = corner,
                    showBorder = false,
                    placeholderIcon = if (round) Icons.Rounded.Person else Icons.Rounded.Album,
                )
            }
            Spacer(Modifier.height(22.dp))
            if (badge != null) {
                Text(
                    text = badge.uppercase(),
                    style = CiaccoType.eyebrow.copy(letterSpacing = 1.4.sp),
                    color = bloom.accent,
                    maxLines = 1,
                )
                Spacer(Modifier.height(6.dp))
            }
            Text(
                text = title,
                style = CiaccoType.displayHero.copy(
                    fontSize = 30.sp,
                    lineHeight = 34.sp,
                    letterSpacing = (-0.9).sp,
                ),
                color = tokens.ink,
                textAlign = TextAlign.Center,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle.isNotBlank()) {
                Spacer(Modifier.height(6.dp))
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    fontWeight = if (onSubtitleClick != null) FontWeight.Medium else FontWeight.Normal,
                    color = if (onSubtitleClick != null) bloom.accent else tokens.inkSecondary,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = if (onSubtitleClick != null) {
                        Modifier.clickable(onClick = onSubtitleClick)
                    } else {
                        Modifier
                    },
                )
            }
            Spacer(Modifier.height(22.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // Solid luminous white primary Play pill
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .height(50.dp)
                        .pressScale(playInteraction, pressedScale = 0.96f)
                        .clip(RoundedCornerShape(999.dp))
                        .background(playContainer)
                        .clickable(
                            interactionSource = playInteraction,
                            indication = null,
                            role = Role.Button,
                            enabled = playEnabled,
                            onClick = onPlayAll,
                        )
                        .padding(horizontal = 24.dp),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.PlayArrow,
                        contentDescription = null,
                        tint = playInk,
                        modifier = Modifier.size(22.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = stringResource(R.string.action_play_all),
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.Bold,
                        color = playInk,
                        maxLines = 1,
                    )
                }
                // Floating glyph shuffle button (no grey circle box)
                if (onShuffleAll != null) Box(
                    modifier = Modifier
                        .size(48.dp)
                        .pressScale(shuffleInteraction, pressedScale = 0.9f)
                        .clickable(
                            interactionSource = shuffleInteraction,
                            indication = null,
                            role = Role.Button,
                            onClickLabel = stringResource(R.string.action_shuffle_play),
                            onClick = onShuffleAll,
                        )
                        .semantics { contentDescription = "Aleatorio" },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Shuffle,
                        contentDescription = null,
                        tint = tokens.ink,
                        modifier = Modifier.size(23.dp),
                    )
                }
                extraAction?.invoke()
            }
            Spacer(Modifier.height(10.dp))
        }
    }
}

@Composable
fun AlbumDetailScreen(
    albumKey: String,
    onBack: () -> Unit,
    onOpenArtist: (String) -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    var local by remember(albumKey) { mutableStateOf<LocalAlbumPresentationUi?>(null) }
    var loaded by remember(albumKey) { mutableStateOf(false) }
    LaunchedEffect(albumKey, library.tracks, library.albums) {
        repository.localAlbumPresentation(albumKey).onSuccess { local = it }
        loaded = true
    }
    val album = local?.album
    val tracks = local?.tracks.orEmpty()
    val trackIds = remember(tracks) { tracks.map(Track::id) }
    var contextTrack by remember { mutableStateOf<Track?>(null) }
    var selected by remember(albumKey) { mutableStateOf(emptySet<Long>()) }
    var addBatch by remember { mutableStateOf<List<Track>?>(null) }
    BackHandler(enabled = selected.isNotEmpty()) { selected = emptySet() }

    if (!loaded) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator()
        }
        return
    }
    if (album == null) {
        MissingCollectionPane(title = "Álbum no encontrado", onBack = onBack)
        return
    }

    val albumBloom = rememberAlbumBloomPalette(album.artworkId, dark = tokens.dark)
    val subtitle = remember(album.artistLine, album.year, tracks.size) {
        buildList {
            if (album.artistLine.isNotBlank()) add(album.artistLine)
            if (album.year > 0) add(album.year.toString())
            add(pluralTracks(tracks.size))
        }.joinToString(" · ")
    }

    CompositionLocalProvider(LocalBloomPalette provides albumBloom) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(tokens.bg),
        ) {
            if (selected.isNotEmpty()) {
                val chosen = remember(tracks, selected) { tracks.filter { it.id in selected } }
                TrackSelectionBar(
                    count = selected.size,
                    onPlay = {
                        repository.playLocalContext(chosen.map(Track::id), 0)
                        selected = emptySet()
                    },
                    onQueue = {
                        repository.enqueue(chosen.map(Track::id))
                        selected = emptySet()
                    },
                    onPlaylist = { addBatch = chosen },
                    onDone = { selected = emptySet() },
                )
            } else {
                CiaccoHeader(
                    title = "",
                    onBack = onBack,
                    actions = {
                        if (trackIds.isNotEmpty()) {
                            CiaccoGlassIconButton(
                                icon = Icons.Rounded.QueueMusic,
                                contentDescription = stringResource(R.string.action_add_to_queue),
                                onClick = {
                                    repository.enqueue(trackIds)
                                    repository.notify("Álbum añadido a la cola")
                                },
                                size = 40.dp,
                                iconSize = 19.dp,
                            )
                        }
                    },
                )
            }

            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = 196.dp),
            ) {
                item(key = "album:hero", contentType = "detail_hero") {
                    AtmosphericDetailHero(
                        title = album.title,
                        subtitle = subtitle,
                        artworkId = album.artworkId,
                        badge = album.genres.firstOrNull(),
                        onSubtitleClick = album.artistLine.takeIf { it.isNotBlank() }?.let { artist ->
                            { onOpenArtist(artist.split(",").first().trim()) }
                        },
                        onPlayAll = {
                            if (trackIds.isNotEmpty()) repository.playLocalContext(trackIds, 0)
                        },
                        onShuffleAll = {
                            if (trackIds.isNotEmpty()) {
                                repository.setShuffle(false)
                                repository.playLocalContext(trackIds.shuffled(), 0)
                            }
                        },
                    )
                }
                itemsIndexed(
                    items = tracks,
                    key = { _, t -> "album_track:${t.id}" },
                    contentType = { _, _ -> "track_row" },
                ) { index, track ->
                    TrackRow(
                        track = track,
                        trackNumber = track.trackNumber.takeIf { it > 0 } ?: (index + 1),
                        active = player.trackId == track.id,
                        playing = player.trackId == track.id && player.playing,
                        selected = if (selected.isNotEmpty()) track.id in selected else null,
                        badge = trackQualityBadge(track),
                        onClick = {
                            if (selected.isNotEmpty()) {
                                selected = if (track.id in selected) selected - track.id else selected + track.id
                            } else {
                                repository.playLocalContext(trackIds, index)
                            }
                        },
                        onLongClick = {
                            selected = if (track.id in selected) selected - track.id else selected + track.id
                        },
                        onMoreClick = { contextTrack = track },
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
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
        )
    }
    addBatch?.let { list ->
        AddToPlaylistSheet(
            tracks = list,
            onDismiss = {
                addBatch = null
                selected = emptySet()
            },
        )
    }
}

/**
 * Remote album view is a renderer over the exact core catalogue. Opening the
 * screen warms the first track; transport commands refer to the album and index,
 * never round-trip the catalogue JSON back into Rust.
 */
@Composable
fun RemoteAlbumDetailScreen(
    pluginId: String,
    remoteId: String,
    onBack: () -> Unit,
) {
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val plugins by repository.plugins.collectAsStateWithLifecycle()
    val activeRemote = player.activePlayback?.remoteRecording
    val online = isEffectiveOnline(settings)
    var albumProjection by remember(pluginId, remoteId, online, plugins) { mutableStateOf<HybridRemoteAlbumUi?>(null) }
    // Only local library values from native certificates survive a network
    // transition. The provider catalogue/portrait is scoped to its live
    // generation and never shown after the source changes.
    var certifiedIds by remember(pluginId, remoteId) { mutableStateOf<List<String>>(emptyList()) }
    var localCopies by remember(pluginId, remoteId, online) { mutableStateOf<List<Track>>(emptyList()) }
    val library by repository.library.collectAsStateWithLifecycle()
    val detail = albumProjection?.detail
    var loading by remember(pluginId, remoteId) { mutableStateOf(true) }
    var failed by remember(pluginId, remoteId) { mutableStateOf(false) }
    var revision by remember(pluginId, remoteId) { mutableIntStateOf(0) }
    var playGeneration by remember(pluginId, remoteId) { mutableIntStateOf(0) }
    var playJob by remember(pluginId, remoteId) { mutableStateOf<Job?>(null) }
    var pendingIndex by remember(pluginId, remoteId) { mutableStateOf<Int?>(null) }

    LaunchedEffect(pluginId, remoteId, online, plugins, revision) {
        loading = online
        failed = false
        if (!online) return@LaunchedEffect
        var browse: HybridAlbumHandle? = null
        try {
            withContext(NonCancellable + Dispatchers.IO) {
                browse = repository.beginHybridRemoteAlbum(pluginId, remoteId).getOrThrow()
            }
            val handle = browse ?: return@LaunchedEffect
            while (isActive) {
                val result = repository.hybridRemoteAlbumSnapshot(handle).getOrThrow()
                if (result != null) {
                    albumProjection = result
                    certifiedIds = result.detail.tracks.indices.mapNotNull { i ->
                        result.detail.tracks[i].remoteId.takeIf { result.localTracks[i] != null }
                    }
                    break
                }
                delay(100)
            }
        } catch (c: kotlinx.coroutines.CancellationException) {
            throw c
        } catch (_: Exception) {
            failed = true
        } finally {
            withContext(NonCancellable + Dispatchers.IO) {
                browse?.let { runCatching { it.cancel() }; it.destroy() }
            }
            loading = false
        }
    }
    LaunchedEffect(pluginId, remoteId, online, plugins, certifiedIds, library.tracks) {
        if (!online) {
            repository.certifiedAlbumCopies(pluginId, certifiedIds)
                .onSuccess { localCopies = it }
                .onFailure { localCopies = emptyList() }
        }
    }

    // Start as soon as the user opens this exact album, in parallel with
    // the hybrid presentation query. Native album_detail single-flights the
    // catalogue; waiting for the complete projection would lose the lead
    // time before a quick Play tap. Card shelves never prewarm all albums.
    // A matching first-row Play takes ownership of an in-flight native token
    // so disposal does not abort the provider's shared resolve/prefix work.
    LaunchedEffect(pluginId, remoteId, online, plugins, revision) {
        if (online) repository.warmupPluginAlbum(pluginId, remoteId)
    }
    DisposableEffect(pluginId, remoteId) {
        onDispose {
            playGeneration += 1
            playJob?.cancel()
        }
    }

    fun play(index: Int, expectedTrackId: String? = null) {
        if (!online || pendingIndex == index) return
        val tap = SystemClock.elapsedRealtime()
        val intent = repository.reserveAlbumPlayIntent()
        val generation = ++playGeneration
        pendingIndex = index
        playJob?.cancel()
        playJob = scope.launch {
            try {
                repository.playPluginAlbum(pluginId, remoteId, index, tap, expectedTrackId, intent)
                    .onFailure {
                        if (generation == playGeneration) repository.notify(it.message ?: "No se pudo reproducir")
                    }
            } finally {
                if (generation == playGeneration) pendingIndex = null
            }
        }
    }

    Column(Modifier.fillMaxSize().background(tokens.bg)) {
        CiaccoHeader(
            title = "",
            onBack = onBack,
            actions = {
                if (online) CiaccoGlassIconButton(
                    icon = Icons.Rounded.Refresh,
                    contentDescription = stringResource(R.string.action_refresh),
                    onClick = { revision += 1 },
                )
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 196.dp),
        ) {
            val albumDetail = detail
            if (!online && localCopies.isNotEmpty()) {
                item(key = "remote_album:offline_copies") {
                    AtmosphericDetailHero(
                        title = "Copias locales",
                        subtitle = pluralLocalTracks(localCopies.size),
                        artworkId = localCopies.firstOrNull()?.artworkId,
                        badge = "SIN CONEXIÓN · PARCIAL",
                        onPlayAll = { repository.playLocalContext(localCopies.map(Track::id), 0) },
                        onShuffleAll = null,
                    )
                }
                itemsIndexed(localCopies, key = { i, track -> "remote_album:local:${track.id}:$i" }) { index, track ->
                    TrackRow(
                        track = track,
                        trackNumber = index + 1,
                        active = player.trackId == track.id,
                        playing = player.trackId == track.id && player.playing,
                        badge = "Local",
                        onClick = { repository.playLocalContext(localCopies.map(Track::id), index) },
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
                }
            } else if (albumDetail == null) {
                item(key = "remote_album:state") {
                    Box(
                        Modifier.fillMaxWidth().padding(vertical = 48.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (loading) {
                            CircularProgressIndicator(color = bloom.accent, strokeWidth = 2.dp)
                        } else {
                            Text(
                                if (!online) "Sin conexión" else if (failed) "No se pudo abrir el álbum" else "Álbum no disponible",
                                style = CiaccoType.trackMeta,
                                color = tokens.inkSecondary,
                            )
                        }
                    }
                }
            } else {
                val album = albumDetail.album
                item(key = "remote_album:hero") {
                    AtmosphericDetailHero(
                        title = album.title,
                        subtitle = listOfNotNull(
                            album.artistLine.takeIf { it.isNotBlank() },
                            album.year?.toString(),
                            pluralTracks(albumDetail.tracks.size),
                        ).joinToString(" · "),
                        artworkId = null,
                        artworkUrl = album.artworkUrl,
                        badge = if (albumDetail.incomplete || albumDetail.nextPage != null) "CATÁLOGO PARCIAL" else "PLUGIN",
                        onPlayAll = { if (albumDetail.tracks.isNotEmpty()) play(0) },
                        onShuffleAll = null,
                        playEnabled = online && albumDetail.tracks.isNotEmpty() && pendingIndex != 0,
                    )
                }
                if (pendingIndex != null) {
                    item(key = "remote_album:pending") {
                        Row(
                            Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            CircularProgressIndicator(color = bloom.accent, strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                            Text("Preparando reproducción.", style = CiaccoType.trackMeta, color = tokens.inkSecondary)
                        }
                    }
                }
                itemsIndexed(albumDetail.tracks, key = { i, item -> "remote_album:${item.remoteId}:$i" }) { index, item ->
                    val local = albumProjection?.localTracks?.getOrNull(index)
                    val active = activeRemote == (pluginId to item.remoteId) ||
                        (local != null && player.trackId == local.id)
                    TrackRow(
                        title = item.title,
                        subtitle = item.artistLine.ifBlank { album.artistLine },
                        artworkId = local?.artworkId,
                        artworkUrl = item.artworkUrl ?: album.artworkUrl,
                        durationMs = item.durationMs,
                        trackNumber = index + 1,
                        active = active || pendingIndex == index,
                        playing = active && player.playing,
                        badge = if (local != null) "Local" else "Net",
                        onClick = {
                            if (!online && local != null) repository.playLocalContext(listOf(local.id), 0)
                            else play(index, item.remoteId)
                        },
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
                }
            }
        }
    }
}

@Composable
fun ArtistDetailScreen(
    name: String,
    onBack: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenRemoteAlbum: (String, String) -> Unit,
    onOpenRemoteArtist: (String, String, String) -> Unit,
    providerId: String? = null,
    remoteId: String? = null,
) {
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()

    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val plugins by repository.plugins.collectAsStateWithLifecycle()
    val activeRemote = player.activePlayback?.remoteRecording
    val online = isEffectiveOnline(settings)
    var projection by remember(name, providerId, remoteId, online, plugins) { mutableStateOf<HybridArtistSnapshotUi?>(null) }
    var activeBrowse by remember(name, providerId, remoteId, online, plugins) { mutableStateOf<HybridArtistHandle?>(null) }
    val wake = remember(name, providerId, remoteId, online, plugins) { Channel<Unit>(Channel.CONFLATED) }
    val localTracks = projection?.local?.tracks.orEmpty()
    val localAlbums = projection?.local?.albums.orEmpty()
    val sources = projection?.sources.orEmpty()
    val featured = sources.firstOrNull { it.detail != null }
    val catalog = featured?.detail
    val artistInfo = projection?.info
    var browseFailed by remember(name, providerId, remoteId, online, plugins) { mutableStateOf(false) }
    val catalogLoading = (projection == null && !browseFailed) || sources.any { it.status == "loading" }
    val infoLoading = projection?.infoLoading == true
    val isSaved = projection?.saved == true
    val localArtId = projection?.local?.artist?.artworkId
    val heroPhotoUrl = catalog?.artist?.artworkUrl?.takeIf { it.isNotBlank() }
        ?: artistInfo?.imageUrl?.takeIf { it.isNotBlank() }
    val localGenres = projection?.local?.genres.orEmpty()
    val hasRemoteData = sources.any { it.detail != null }
    val bioText = catalog?.description?.takeIf { it.isNotBlank() } ?: artistInfo?.biography.orEmpty()
    var catalogRevision by remember(name, providerId, remoteId) { mutableIntStateOf(0) }
    var consumedRefresh by remember(name, providerId, remoteId) { mutableIntStateOf(0) }
    var albumGeneration by remember(name, providerId, remoteId) { mutableIntStateOf(0) }
    var albumJob by remember(name, providerId, remoteId) { mutableStateOf<Job?>(null) }
    var loadingAlbumId by remember(name, providerId, remoteId) { mutableStateOf<String?>(null) }
    var bioExpanded by remember(name, providerId, remoteId) { mutableStateOf(false) }
    var tabIndex by rememberSaveable(name, providerId, remoteId) { mutableIntStateOf(0) }
    var contextTrack by remember { mutableStateOf<Track?>(null) }

    DisposableEffect(name, providerId, remoteId, online, plugins) {
        onDispose {
            albumGeneration += 1
            albumJob?.cancel()
            wake.close()
        }
    }
    // The native surface publishes its local projection before dispatching
    // remote work. The shell polls only while work is pending; page cursors,
    // source selection, identity checks and merging remain in Rust.
    LaunchedEffect(name, providerId, remoteId, online, plugins, catalogRevision, library.tracks, library.albums) {
        // A refresh click grants exactly one bounded native corroboration.
        // Library/plugin snapshots and reconnects must not repeat that grant.
        val forceRefresh = catalogRevision != consumedRefresh
        consumedRefresh = catalogRevision
        var browse: HybridArtistHandle? = null
        browseFailed = false
        try {
            withContext(NonCancellable + Dispatchers.IO) {
                browse = repository.beginHybridArtist(name, providerId, remoteId, forceRefresh).getOrThrow()
            }
            val handle = browse ?: return@LaunchedEffect
            activeBrowse = handle
            var revision = 0UL
            var finished = false
            while (isActive) {
                repository.hybridArtistSnapshot(handle, revision).getOrThrow()?.let { snapshot ->
                    projection = snapshot
                    revision = snapshot.revision
                    finished = snapshot.finished
                }
                if (finished) wake.receive() else delay(100)
            }
        } catch (c: kotlinx.coroutines.CancellationException) {
            throw c
        } catch (_: Exception) {
            browseFailed = true
            projection = projection?.copy(sources = emptyList(), info = null, infoLoading = false, finished = true)
        } finally {
            val handle = browse
            if (activeBrowse === handle) activeBrowse = null
            withContext(NonCancellable + Dispatchers.IO) {
                handle?.let { runCatching { it.cancel() }; it.destroy() }
            }
        }
    }

    val tabs = remember(hasRemoteData, bioText, online, catalogLoading) {
        buildList {
            add("Música")
            if (online && (hasRemoteData || catalogLoading)) add("Discografía")
            if (bioText.isNotBlank()) add("Biografía")
        }
    }
    val safeTab = tabIndex.coerceIn(0, tabs.lastIndex)

    val localTrackIds = remember(localTracks) { localTracks.map(Track::id) }

    fun LazyListScope.remoteTrackSection() {
        if (!online) return
        if (catalogLoading && sources.none { it.detail != null }) {
            item(key = "artist:remote_loading", contentType = "loading") {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    CircularProgressIndicator(color = bloom.accent, strokeWidth = 1.8.dp, modifier = Modifier.size(16.dp))
                    Text("Cargando catálogo remoto.", style = CiaccoType.trackMeta, color = tokens.inkSecondary)
                }
            }
        }
        for (source in sources) {
            val pid = source.providerId
            val tracks = source.detail?.tracks.orEmpty()
            if (source.status == "timedOut" || source.status == "unavailable" || source.status == "deferred") {
                item(key = "artist:remote_status:$pid", contentType = "status") {
                    Text(
                        if (source.status == "deferred") "${source.providerName}: comprobación aplazada. Actualiza para verificar el catálogo."
                        else "${source.providerName}: catálogo no disponible. Puedes reintentar.",
                        style = CiaccoType.trackMeta,
                        color = tokens.inkSecondary,
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                    )
                }
            }
            if (tracks.isNotEmpty()) {
                item(key = "artist:remote_tracks_header:$pid", contentType = "section_header") {
                    CiaccoSectionHeader(
                        title = if (source.tracksIncomplete) "Pistas · ${source.providerName} (parcial)" else "Pistas · ${source.providerName}",
                        count = tracks.size,
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                }
                itemsIndexed(
                    items = tracks,
                    key = { i, t -> "remote:$pid:${t.remoteId}:$i" },
                    contentType = { _, _ -> "remote_track_row" },
                ) { index, item ->
                    val localId = source.localTrackIds[item.remoteId]
                    val active = activeRemote == (pid to item.remoteId) ||
                        (localId != null && player.trackId == localId)
                    TrackRow(
                        title = item.title,
                        subtitle = item.artistLine.ifBlank { name },
                        artworkUrl = item.artworkUrl,
                        durationMs = item.durationMs,
                        badge = if (localId != null) "Local" else "Net",
                        active = active,
                        playing = player.playing && active,
                        onClick = {
                            val tapStartedAtMs = SystemClock.elapsedRealtime()
                            albumGeneration += 1
                            albumJob?.cancel()
                            loadingAlbumId = null
                            scope.launch {
                                repository.playPluginQueue(pid, tracks, index, tapStartedAtMs = tapStartedAtMs)
                                    .onFailure { repository.notify(it.message ?: "Error al reproducir") }
                            }
                        },
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
                }
            }
            if (source.tracksNextPage != null) {
                item(key = "artist:load_more:$pid", contentType = "action") {
                    Box(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 14.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        CiaccoTonalButton(
                            label = if (source.loadingPage) "Cargando." else "Cargar más canciones · ${source.providerName}",
                            enabled = !source.loadingPage && activeBrowse != null,
                            onClick = {
                                val handle = activeBrowse
                                if (handle != null) scope.launch {
                                    val result = repository.loadMoreHybridArtist(handle, pid)
                                    if (activeBrowse === handle) {
                                        result.onFailure { repository.notify(it.message ?: "No hay más canciones") }
                                        wake.trySend(Unit)
                                    }
                                }
                            },
                        )
                    }
                }
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        CiaccoHeader(
            title = "",
            onBack = onBack,
            actions = {
                if (online) {
                    CiaccoGlassIconButton(
                        icon = Icons.Rounded.Refresh,
                        contentDescription = stringResource(R.string.action_refresh),
                        onClick = { catalogRevision += 1 },
                        size = 40.dp,
                        iconSize = 19.dp,
                    )
                }
            },
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 196.dp),
        ) {
            item(key = "artist:hero", contentType = "detail_hero") {
                val stats = buildList {
                    if (localTracks.isNotEmpty()) add(pluralLocalTracks(localTracks.size))
                    if (localAlbums.isNotEmpty()) add(pluralAlbums(localAlbums.size))
                    formatSubscriberCount(catalog?.artist?.subscriberCount)?.let { add("$it suscriptores") }
                }.joinToString(" · ")

                AtmosphericDetailHero(
                    title = name,
                    subtitle = stats,
                    artworkId = localArtId,
                    artworkUrl = heroPhotoUrl,
                    round = true,
                    badge = if (catalog != null && localTracks.isNotEmpty()) "Híbrido · Local + Plugin" else null,
                    onPlayAll = {
                        if (localTrackIds.isNotEmpty()) {
                            repository.playLocalContext(localTrackIds, 0)
                        } else if (online && featured != null && catalog?.tracks?.isNotEmpty() == true) {
                            val tapStartedAtMs = SystemClock.elapsedRealtime()
                            val pid = featured.providerId
                            val items = catalog.tracks
                            albumGeneration += 1
                            albumJob?.cancel()
                            loadingAlbumId = null
                            scope.launch {
                                repository.playPluginQueue(pid, items, 0, tapStartedAtMs = tapStartedAtMs)
                                    .onFailure { repository.notify(it.message ?: "Error al reproducir") }
                            }
                        }
                    },
                    onShuffleAll = {
                        if (localTrackIds.isNotEmpty()) {
                            repository.setShuffle(false)
                            repository.playLocalContext(localTrackIds.shuffled(), 0)
                        }
                    },
                    extraAction = {
                        CiaccoGlassIconButton(
                            icon = if (isSaved) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                            contentDescription = if (isSaved) {
                                stringResource(R.string.action_stop_following)
                            } else {
                                stringResource(R.string.action_follow)
                            },
                            active = isSaved,
                            tint = if (isSaved) tokens.love else tokens.ink,
                            onClick = {
                                scope.launch {
                                    repository.toggleSavedArtist(
                                        name = name,
                                        providerId = providerId.orEmpty(),
                                        remoteId = remoteId.orEmpty(),
                                    )
                                    wake.trySend(Unit)
                                }
                            },
                            size = 46.dp,
                            iconSize = 20.dp,
                        )
                    },
                )
            }

            if (!online) {
                item(key = "artist:offline", contentType = "banner") {
                    CiaccoOfflineBanner(
                        message = "Sin conexión: mostrando únicamente tu biblioteca local.",
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 6.dp),
                    )
                }
            }

            if (tabs.size > 1) {
                item(key = "artist:tabs", contentType = "tabs") {
                    CiaccoSegmentedTabs(
                        tabs = tabs,
                        selectedIndex = safeTab,
                        onSelect = { tabIndex = it },
                        modifier = Modifier.padding(vertical = 8.dp),
                    )
                }
            }

            when (tabs[safeTab]) {
                "Música" -> {
                    if (localGenres.isNotEmpty()) {
                        item(key = "artist:genres", contentType = "chips") {
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp, vertical = 6.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                items(localGenres, key = { "genre:$it" }) { genre ->
                                    CiaccoBadge(label = genre)
                                }
                            }
                        }
                    }

                    if (online && infoLoading && bioText.isBlank() && heroPhotoUrl.isNullOrBlank()) {
                        item(key = "artist:info_loading", contentType = "loading") {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                CircularProgressIndicator(
                                    color = bloom.accent,
                                    strokeWidth = 1.8.dp,
                                    modifier = Modifier.size(16.dp),
                                )
                                Text(
                                    text = "Buscando foto y biografía del artista…",
                                    style = CiaccoType.trackMeta,
                                    color = tokens.inkSecondary,
                                )
                            }
                        }
                    }

                    if (localAlbums.isNotEmpty()) {
                        item(key = "artist:local_albums", contentType = "album_shelf") {
                            CiaccoSectionHeader(
                                title = "Álbumes locales",
                                count = localAlbums.size,
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(16.dp),
                            ) {
                                items(
                                    items = localAlbums,
                                    key = { "local_album:${it.albumKey}" },
                                    contentType = { "album_card" },
                                ) { album ->
                                    AlbumCard(
                                        title = album.title,
                                        subtitle = album.year.takeIf { it > 0 }?.toString()
                                            ?: pluralTracks(album.trackCount),
                                        artworkId = album.artworkId,
                                        width = 148.dp,
                                        onClick = { onOpenAlbum(album.albumKey) },
                                    )
                                }
                            }
                            Spacer(Modifier.height(18.dp))
                        }
                    }

                    if (localTracks.isNotEmpty()) {
                        item(key = "artist:local_tracks_header", contentType = "section_header") {
                            CiaccoSectionHeader(
                                title = "Canciones locales",
                                count = localTracks.size,
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                        }
                        itemsIndexed(
                            items = localTracks,
                            key = { _, t -> "local:${t.id}" },
                            contentType = { _, _ -> "track_row" },
                        ) { index, track ->
                            TrackRow(
                                track = track,
                                active = player.trackId == track.id,
                                playing = player.trackId == track.id && player.playing,
                                showAlbum = true,
                                onClick = { repository.playLocalContext(localTrackIds, index) },
                                onMoreClick = { contextTrack = track },
                                modifier = Modifier.padding(horizontal = 10.dp),
                            )
                        }
                    } else if (!catalogLoading && (!online || sources.none { it.detail?.tracks?.isNotEmpty() == true })) {
                        item(key = "artist:empty", contentType = "empty") {
                            CiaccoEmptyState(
                                icon = Icons.Rounded.Person,
                                title = "Sin pistas locales",
                                body = "Añade música de este artista o activa un plugin online.",
                            )
                        }
                    }

                    remoteTrackSection()
                    val similarPlugin = if (online) catalog?.similarArtists.orEmpty() else emptyList()
                    val similarInfo = artistInfo?.similarArtists.orEmpty()
                    if (similarPlugin.isNotEmpty()) {
                        item(key = "artist:similar", contentType = "artist_shelf") {
                            Spacer(Modifier.height(24.dp))
                            CiaccoSectionHeader(
                                title = "Artistas similares",
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                items(
                                    items = similarPlugin,
                                    key = { "sim:${it.remoteId}" },
                                    contentType = { "artist_card" },
                                ) { sim ->
                                    ArtistCard(
                                        name = sim.name,
                                        artworkUrl = sim.artworkUrl,
                                        size = 92.dp,
                                        onClick = {
                                            featured?.let { onOpenRemoteArtist(it.providerId, sim.remoteId, sim.name) }
                                        },
                                    )
                                }
                            }
                        }
                    } else if (similarInfo.isNotEmpty()) {
                        item(key = "artist:similar_info", contentType = "artist_shelf") {
                            Spacer(Modifier.height(24.dp))
                            CiaccoSectionHeader(
                                title = "Artistas similares",
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                items(
                                    items = similarInfo,
                                    key = { "sim_info:${it.name}" },
                                    contentType = { "artist_card" },
                                ) { sim ->
                                    ArtistCard(
                                        name = sim.name,
                                        artworkUrl = sim.imageUrl.takeIf { it.isNotBlank() },
                                        size = 92.dp,
                                        onClick = { onOpenArtist(sim.name) },
                                    )
                                }
                            }
                        }
                    }

                    if (bioText.isNotBlank()) {
                        item(key = "artist:bio_preview", contentType = "bio_preview") {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp, vertical = 20.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                CiaccoSectionHeader(title = "Acerca de $name")
                                Text(
                                    text = bioText,
                                    style = MaterialTheme.typography.bodyMedium.copy(lineHeight = 22.sp),
                                    color = tokens.inkSecondary,
                                    maxLines = if (bioExpanded) Int.MAX_VALUE else 4,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (bioText.length > 200) {
                                    CiaccoGhostButton(
                                        label = if (bioExpanded) {
                                            stringResource(R.string.action_show_less)
                                        } else {
                                            stringResource(R.string.action_show_more)
                                        },
                                        onClick = { bioExpanded = !bioExpanded },
                                        contentColor = bloom.accent,
                                    )
                                }
                            }
                        }
                    }
                }

                "Discografía" -> {
                    if (catalogLoading && catalog == null) {
                        item(key = "artist:loading", contentType = "loading") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 48.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                CircularProgressIndicator(color = bloom.accent, strokeWidth = 2.dp)
                            }
                        }
                    }
                    for (source in sources) {
                    val pid = source.providerId
                    val remoteAlbums = source.detail?.albums.orEmpty()
                    if (source.status == "deferred") {
                        item(key = "artist:remote_albums_deferred:$pid", contentType = "status") {
                            Text(
                                "${source.providerName}: comprobación aplazada. Actualiza para verificar el catálogo.",
                                style = CiaccoType.trackMeta,
                                color = tokens.inkSecondary,
                                modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                            )
                        }
                    }
                    if (remoteAlbums.isNotEmpty()) {
                        item(key = "artist:remote_albums:$pid", contentType = "album_shelf") {
                            CiaccoSectionHeader(
                                title = if (source.albumsIncomplete) "Lanzamientos · ${source.providerName} (parcial)" else "Lanzamientos · ${source.providerName}",
                                count = remoteAlbums.size,
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(16.dp),
                            ) {
                                items(
                                    items = remoteAlbums,
                                    key = { "remote_album:$pid:${it.remoteId}" },
                                    contentType = { "album_card" },
                                ) { album ->
                                    AlbumCard(
                                        title = album.title,
                                        subtitle = listOfNotNull(
                                            album.year?.toString(),
                                            album.trackCount?.let { pluralTracks(it) },
                                        ).joinToString(" · "),
                                        artworkUrl = album.artworkUrl,
                                        width = 148.dp,
                                        badge = if (loadingAlbumId == "$pid:${album.remoteId}") "Cargando…" else "PLUGIN",
                                        onClick = {
                                            if (online) onOpenRemoteAlbum(pid, album.remoteId)
                                        },
                                        onPlay = {
                                            if (online && loadingAlbumId != "$pid:${album.remoteId}") {
                                                val tapStartedAtMs = SystemClock.elapsedRealtime()
                                                val intent = repository.reserveAlbumPlayIntent()
                                                val generation = ++albumGeneration
                                                albumJob?.cancel()
                                                loadingAlbumId = "$pid:${album.remoteId}"
                                                albumJob = scope.launch {
                                                    try {
                                                        repository.playPluginAlbum(
                                                            pid, album.remoteId,
                                                            tapStartedAtMs = tapStartedAtMs,
                                                            playbackIntent = intent,
                                                        )
                                                            .onFailure {
                                                                if (generation == albumGeneration) {
                                                                    repository.notify(it.message ?: "No se pudo reproducir")
                                                                }
                                                            }
                                                    } finally {
                                                        if (generation == albumGeneration) loadingAlbumId = null
                                                    }
                                                }
                                            }
                                        },
                                    )
                                }
                            }
                            Spacer(Modifier.height(18.dp))
                        }
                    }

                    }
                    remoteTrackSection()
                }

                "Biografía" -> {
                    item(key = "artist:bio", contentType = "bio") {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 22.dp, vertical = 14.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            HorizontalDivider(
                                thickness = 0.75.dp,
                                color = if (tokens.dark) Color.White.copy(alpha = 0.08f) else Color.Black.copy(alpha = 0.08f),
                            )
                            Text(
                                text = bioText,
                                style = MaterialTheme.typography.bodyLarge.copy(lineHeight = 25.sp),
                                color = tokens.inkSecondary,
                                maxLines = if (bioExpanded) Int.MAX_VALUE else 10,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (bioText.length > 420) {
                                CiaccoGhostButton(
                                    label = if (bioExpanded) {
                                        stringResource(R.string.action_show_less)
                                    } else {
                                        stringResource(R.string.action_show_more)
                                    },
                                    onClick = { bioExpanded = !bioExpanded },
                                    contentColor = bloom.accent,
                                )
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
            onOpenAlbum = {
                contextTrack = null
                if (track.albumKey.isNotBlank()) onOpenAlbum(track.albumKey)
            },
        )
    }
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
    val player by repository.player.collectAsStateWithLifecycle()

    val tokens = CiaccoTheme.tokens
    val tracks = remember(library.tracks, name) {
        library.tracks.filter { name in it.genres }.sortedBy { it.title }
    }
    val trackIds = remember(tracks) { tracks.map(Track::id) }
    val albums = remember(library.albums, name) {
        library.albums.filter { name in it.genres }
    }
    var contextTrack by remember { mutableStateOf<Track?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        CiaccoHeader(title = "", onBack = onBack)
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 196.dp),
        ) {
            item(key = "genre:hero", contentType = "detail_hero") {
                AtmosphericDetailHero(
                    title = name,
                    subtitle = "${pluralAlbums(albums.size)} · ${pluralTracks(tracks.size)}",
                    artworkId = albums.firstOrNull()?.artworkId ?: tracks.firstOrNull()?.artworkId,
                    badge = "Género",
                    onPlayAll = {
                        if (trackIds.isNotEmpty()) repository.playLocalContext(trackIds, 0)
                    },
                    onShuffleAll = {
                        if (trackIds.isNotEmpty()) {
                            repository.setShuffle(false)
                            repository.playLocalContext(trackIds.shuffled(), 0)
                        }
                    },
                )
            }
            if (albums.isNotEmpty()) {
                item(key = "genre:albums", contentType = "album_shelf") {
                    CiaccoSectionHeader(
                        title = "Álbumes",
                        count = albums.size,
                        modifier = Modifier.padding(horizontal = 20.dp),
                    )
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        items(
                            items = albums,
                            key = { "genre_album:${it.albumKey}" },
                            contentType = { "album_card" },
                        ) { album ->
                            AlbumCard(
                                title = album.title,
                                subtitle = album.artistLine,
                                artworkId = album.artworkId,
                                width = 148.dp,
                                onClick = { onOpenAlbum(album.albumKey) },
                            )
                        }
                    }
                    Spacer(Modifier.height(18.dp))
                }
            }
            itemsIndexed(
                items = tracks,
                key = { _, t -> "genre_track:${t.id}" },
                contentType = { _, _ -> "track_row" },
            ) { index, track ->
                TrackRow(
                    track = track,
                    active = player.trackId == track.id,
                    playing = player.trackId == track.id && player.playing,
                    showAlbum = true,
                    onClick = { repository.playLocalContext(trackIds, index) },
                    onMoreClick = { contextTrack = track },
                    modifier = Modifier.padding(horizontal = 10.dp),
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

@Composable
fun CustomPlaylistScreen(
    playlistId: String,
    onBack: () -> Unit,
) {
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val scope = rememberCoroutineScope()
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()

    val playlist = remember(library.customPlaylists, playlistId) {
        library.customPlaylists.firstOrNull { it.id == playlistId }
    }
    if (playlist == null) {
        MissingCollectionPane(title = "Lista no encontrada", onBack = onBack)
        return
    }

    val tracksByPath = remember(library.tracks) { library.tracks.associateBy { it.path } }
    val resolvedTracks = remember(playlist.trackPaths, tracksByPath) {
        playlist.trackPaths.mapNotNull { path -> tracksByPath[path] }
    }
    val resolvedIds = remember(resolvedTracks) { resolvedTracks.map(Track::id) }
    val resolvedPaths = remember(resolvedTracks) { resolvedTracks.map(Track::path) }

    var renameOpen by remember { mutableStateOf(false) }
    var deleteOpen by remember { mutableStateOf(false) }
    var contextTrack by remember { mutableStateOf<Track?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        CiaccoHeader(
            title = "",
            onBack = onBack,
            actions = {
                CiaccoGlassIconButton(
                    icon = Icons.Rounded.Edit,
                    contentDescription = stringResource(R.string.action_rename),
                    onClick = { renameOpen = true },
                    size = 40.dp,
                    iconSize = 18.dp,
                )
                CiaccoGlassIconButton(
                    icon = Icons.Rounded.Delete,
                    contentDescription = stringResource(R.string.action_delete),
                    tint = tokens.error,
                    onClick = { deleteOpen = true },
                    size = 40.dp,
                    iconSize = 18.dp,
                )
            },
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 196.dp),
        ) {
            item(key = "playlist:hero", contentType = "detail_hero") {
                AtmosphericDetailHero(
                    title = playlist.name,
                    subtitle = pluralStringResource(
                        R.plurals.track_count_plural,
                        resolvedTracks.size,
                        resolvedTracks.size,
                    ),
                    artworkId = resolvedTracks.firstOrNull()?.artworkId,
                    badge = "Playlist",
                    onPlayAll = {
                        if (resolvedIds.isNotEmpty()) {
                            repository.playLocalContext(resolvedIds, 0)
                        }
                    },
                    onShuffleAll = {
                        if (resolvedIds.isNotEmpty()) {
                            repository.setShuffle(false)
                            repository.playLocalContext(resolvedIds.shuffled(), 0)
                        }
                    },
                )
            }
            if (resolvedTracks.isEmpty()) {
                item(key = "playlist:empty", contentType = "empty") {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.QueueMusic,
                        title = "Playlist vacía",
                        body = "Añade canciones desde el menú de cualquier pista.",
                    )
                }
            } else {
                itemsIndexed(
                    items = resolvedTracks,
                    key = { i, t -> "${t.path}:$i" },
                    contentType = { _, _ -> "track_row" },
                ) { index, track ->
                    TrackRow(
                        track = track,
                        active = player.trackId == track.id,
                        playing = player.trackId == track.id && player.playing,
                        showAlbum = true,
                        onClick = { repository.playLocalContext(resolvedIds, index) },
                        trailing = {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                if (index > 0) {
                                    CiaccoGlassIconButton(
                                        icon = Icons.Rounded.ArrowUpward,
                                        contentDescription = stringResource(R.string.action_move_up),
                                        onClick = {
                                            val next = moveListItem(resolvedPaths, index, index - 1)
                                            scope.launch { repository.setPlaylistTracks(playlist, next) }
                                        },
                                        size = 34.dp,
                                        iconSize = 16.dp,
                                        showSurface = false,
                                        tint = tokens.inkSecondary,
                                    )
                                }
                                if (index < resolvedTracks.lastIndex) {
                                    CiaccoGlassIconButton(
                                        icon = Icons.Rounded.ArrowDownward,
                                        contentDescription = stringResource(R.string.action_move_down),
                                        onClick = {
                                            val next = moveListItem(resolvedPaths, index, index + 1)
                                            scope.launch { repository.setPlaylistTracks(playlist, next) }
                                        },
                                        size = 34.dp,
                                        iconSize = 16.dp,
                                        showSurface = false,
                                        tint = tokens.inkSecondary,
                                    )
                                }
                                CiaccoGlassIconButton(
                                    icon = Icons.Rounded.Close,
                                    contentDescription = stringResource(R.string.action_remove_from_playlist),
                                    onClick = {
                                        scope.launch { repository.removeFromPlaylist(playlist, track.path) }
                                    },
                                    size = 34.dp,
                                    iconSize = 16.dp,
                                    showSurface = false,
                                    tint = tokens.inkSecondary,
                                )
                            }
                        },
                    )
                }
            }
        }
    }

    if (renameOpen) {
        var newName by remember { mutableStateOf(playlist.name) }
        AlertDialog(
            onDismissRequest = { renameOpen = false },
            title = { Text(stringResource(R.string.action_rename)) },
            text = {
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    enabled = newName.isNotBlank(),
                    onClick = {
                        renameOpen = false
                        scope.launch {
                            repository.renamePlaylist(playlist.id, newName.trim())
                                .onFailure { repository.notify(it.message ?: "No se pudo renombrar") }
                        }
                    },
                ) { Text(stringResource(R.string.action_save)) }
            },
            dismissButton = {
                TextButton(onClick = { renameOpen = false }) { Text(stringResource(R.string.action_cancel)) }
            },
        )
    }

    if (deleteOpen) {
        AlertDialog(
            onDismissRequest = { deleteOpen = false },
            title = { Text("¿Borrar «${playlist.name}»?") },
            text = { Text("Las canciones no se borrarán de tu dispositivo.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        deleteOpen = false
                        scope.launch {
                            repository.deletePlaylist(playlist.id)
                                .onSuccess { onBack() }
                                .onFailure { repository.notify(it.message ?: "No se pudo borrar") }
                        }
                    },
                ) { Text(stringResource(R.string.action_delete), color = tokens.error) }
            },
            dismissButton = {
                TextButton(onClick = { deleteOpen = false }) { Text(stringResource(R.string.action_cancel)) }
            },
        )
    }

    contextTrack?.let { track ->
        TrackContextSheet(
            track = track,
            onDismiss = { contextTrack = null },
            onRemoveFromPlaylist = {
                scope.launch { repository.removeFromPlaylist(playlist, track.path) }
            },
        )
    }
}

@Composable
fun M3uPlaylistScreen(
    path: String,
    onBack: () -> Unit,
) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val playlist = remember(library.playlists, path) {
        library.playlists.firstOrNull { it.path == path }
    }
    var entryPaths by remember(path) { mutableStateOf<List<String>>(emptyList()) }
    LaunchedEffect(path) {
        repository.playlistEntries(path).onSuccess { entryPaths = it }
    }
    val tracksByPath = remember(library.tracks) { library.tracks.associateBy { it.path } }
    val tracks = remember(entryPaths, tracksByPath) {
        entryPaths.mapNotNull { tracksByPath[it] }
    }
    val trackIds = remember(tracks) { tracks.map(Track::id) }
    val tokens = CiaccoTheme.tokens

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        CiaccoHeader(title = "", onBack = onBack)
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 196.dp),
        ) {
            item(key = "m3u:hero", contentType = "detail_hero") {
                AtmosphericDetailHero(
                    title = playlist?.name ?: "Lista M3U",
                    subtitle = pluralTracks(tracks.size),
                    artworkId = tracks.firstOrNull()?.artworkId,
                    badge = "M3U",
                    onPlayAll = { repository.playPlaylist(path) },
                    onShuffleAll = {
                        if (trackIds.isNotEmpty()) {
                            repository.setShuffle(false)
                            repository.playLocalContext(trackIds.shuffled(), 0)
                        }
                    },
                )
            }
            if (tracks.isEmpty()) {
                item(key = "m3u:empty", contentType = "empty") {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.LibraryMusic,
                        title = "Sin pistas disponibles",
                        body = "Las rutas de esta lista M3U no coinciden con archivos escaneados.",
                    )
                }
            } else {
                itemsIndexed(
                    items = tracks,
                    key = { i, t -> "${t.id}:$i" },
                    contentType = { _, _ -> "track_row" },
                ) { index, track ->
                    TrackRow(
                        track = track,
                        active = player.trackId == track.id,
                        playing = player.trackId == track.id && player.playing,
                        showAlbum = true,
                        onClick = { repository.playLocalContext(trackIds, index) },
                        modifier = Modifier.padding(horizontal = 10.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun MissingCollectionPane(title: String, onBack: () -> Unit) {
    Column(Modifier.fillMaxSize()) {
        CiaccoHeader(title = "", onBack = onBack)
        CiaccoEmptyState(
            icon = Icons.Rounded.Album,
            title = title,
            body = "Esta colección ya no está en tu biblioteca.",
            actionLabel = stringResource(R.string.action_back),
            onAction = onBack,
        )
    }
}
