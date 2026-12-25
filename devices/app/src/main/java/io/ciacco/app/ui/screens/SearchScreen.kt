package io.ciacco.app.ui.screens

import android.os.SystemClock
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material.icons.rounded.Tag
import androidx.compose.material.icons.rounded.WifiOff
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.FederatedSearchUi
import io.ciacco.app.core.LibrarySnapshot
import io.ciacco.app.core.PluginInfoUi
import io.ciacco.app.core.PluginSearchItemUi
import io.ciacco.app.core.Track
import io.ciacco.app.core.YtmSidecarStatus
import io.ciacco.app.sync.SyncForegroundService
import io.ciacco.app.ui.ROUTE_LIBRARY
import io.ciacco.app.ui.components.AlbumCard
import io.ciacco.app.ui.components.ArtistCard
import io.ciacco.app.ui.components.CiaccoBadge
import io.ciacco.app.ui.components.CiaccoEmptyState
import io.ciacco.app.ui.components.CiaccoFilterChip
import io.ciacco.app.ui.components.CiaccoGlassIconButton
import io.ciacco.app.ui.components.CiaccoHeader
import io.ciacco.app.ui.components.CiaccoOfflineBanner
import io.ciacco.app.ui.components.CiaccoSearchBar
import io.ciacco.app.ui.components.CiaccoSectionHeader
import io.ciacco.app.ui.components.GlassCard
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.components.TrackRow
import io.ciacco.app.ui.theme.CiaccoTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

internal fun searchablePluginsWithBundledYtm(
    plugins: List<PluginInfoUi>,
    bundledAvailable: Boolean,
    bundledEnabled: Boolean,
    bundledStatus: YtmSidecarStatus,
): List<PluginInfoUi> = if (!bundledAvailable ||
    (bundledEnabled && bundledStatus == YtmSidecarStatus.Ready)
) plugins else plugins.filterNot { isBundledYtm(it.id, bundledAvailable) }

@Composable
fun SearchScreen(
    onOpenSettings: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenGenre: (String) -> Unit,
    onNavigateRoot: (String) -> Unit,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()

    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val plugins by repository.plugins.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val artistPhotos by repository.artistPhotos.collectAsStateWithLifecycle()

    val online = isEffectiveOnline(settings)
    val bundledYtmAvailable = repository.bundledYtmAvailable
    val bundledYtmEnabled by repository.bundledYtmEnabled.collectAsStateWithLifecycle()
    val ytmSidecarStatus by repository.ytmSidecarStatus.collectAsStateWithLifecycle()
    val filterChips = remember(online, plugins, bundledYtmAvailable, bundledYtmEnabled, ytmSidecarStatus) {
        availableSearchFilters(
            online,
            searchablePluginsWithBundledYtm(plugins, bundledYtmAvailable, bundledYtmEnabled, ytmSidecarStatus),
        )
    }

    var query by rememberSaveable { mutableStateOf("") }
    var requestedFilterId by rememberSaveable { mutableStateOf(SearchFilterKind.ALL.id) }
    val activeFilterId = remember(requestedFilterId, filterChips) {
        resolveActiveSearchFilter(requestedFilterId, filterChips)
    }
    val activeChip = remember(activeFilterId, filterChips) {
        filterChips.firstOrNull { it.id == activeFilterId } ?: filterChips.first()
    }

    // Presentation readiness is an additional restriction, never provider authorization.
    val visibleProviders = remember(filterChips) { filterChips.mapNotNull { it.pluginId } }
    var federated by remember(query, activeFilterId, visibleProviders, online) {
        mutableStateOf(FederatedSearchUi.EMPTY)
    }
    var remoteLoading by remember(query, activeFilterId, visibleProviders, online) {
        mutableStateOf(false)
    }
    var remoteFailure by remember(query, activeFilterId, visibleProviders, online) {
        mutableStateOf<String?>(null)
    }
    val remoteTargets = federated.providers.map { provider ->
        SearchFilterChip(
            id = "plugin:${provider.providerId}",
            label = provider.providerName,
            pluginId = provider.providerId,
        )
    }
    val remoteResults = federated.providers.associate { it.providerId to it.items }
    val remoteErrors = federated.providers.mapNotNull {
        it.error?.let { error -> it.providerId to error }
    }.toMap()
    var pendingRemoteKey by remember { mutableStateOf<String?>(null) }
    var contextTrack by remember { mutableStateOf<Track?>(null) }

    val onPlayRemote: (String, List<PluginSearchItemUi>, Int, String) -> Unit = { pluginId, items, index, rowKey ->
        if (pendingRemoteKey != rowKey) {
            pendingRemoteKey = rowKey
            val tapStartedAtMs = SystemClock.elapsedRealtime()
            scope.launch {
                repository.playPluginQueue(pluginId, items, index, tapStartedAtMs = tapStartedAtMs)
                    .onFailure { repository.notify(it.message ?: "Error al reproducir") }
                if (pendingRemoteKey == rowKey) pendingRemoteKey = null
            }
        }
    }
    val onDownloadRemote: (String, PluginSearchItemUi) -> Unit = { pluginId, item ->
        scope.launch {
            repository.downloadPluginTrack(pluginId, item)
                .onSuccess { reused ->
                    repository.notify(
                        if (reused) "Ya estaba en tu biblioteca"
                        else "Descarga iniciada",
                    )
                }
                .onFailure {
                    repository.notify(it.message ?: "Error al descargar")
                }
        }
    }

    val allTrackIds = remember(library.tracks) { library.tracks.map(Track::id) }
    var localSearch by remember(query, library) { mutableStateOf(LibrarySnapshot.EMPTY) }
    var localLoading by remember(query, library) { mutableStateOf(query.isNotBlank()) }
    val localTracks = localSearch.tracks
    val localTrackIds = remember(localTracks) { localTracks.map(Track::id) }
    val localAlbums = localSearch.albums
    val localArtists = localSearch.artists
    val localGenres = localSearch.genres

    // Local results are independent of the remote budget, and never wait for it.
    LaunchedEffect(query, library) {
        localLoading = query.isNotBlank()
        try {
            if (query.isNotBlank()) {
                repository.federatedLocalSearch(query).onSuccess { localSearch = it }
            }
        } finally {
            localLoading = false
        }
    }

    // Debounce only the remote transport. The core selects active providers.
    LaunchedEffect(query, activeFilterId, visibleProviders, online) {
        val trimmed = query.trim()
        if (!online || visibleProviders.isEmpty() || trimmed.length < 2) return@LaunchedEffect
        remoteLoading = activeFilterId == SearchFilterKind.ALL.id || activeChip.isRemote
        try {
            delay(280)
            repository.observeFederatedSearch(trimmed, activeFilterId, visibleProviders) {
                federated = it
                remoteLoading = !it.done
            }.onFailure {
                remoteFailure = "No se pudo completar la búsqueda remota."
            }
        } finally {
            remoteLoading = false
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        CiaccoHeader(
            title = stringResource(R.string.nav_search),
            actions = {
                if (!online) {
                    CiaccoBadge(
                        label = "Offline",
                        tint = tokens.warning,
                        containerColor = tokens.warning.copy(alpha = 0.16f),
                    )
                }
                CiaccoGlassIconButton(
                    icon = Icons.Rounded.Settings,
                    contentDescription = stringResource(R.string.nav_settings),
                    onClick = onOpenSettings,
                    size = 40.dp,
                    iconSize = 19.dp,
                )
            },
        )

        CiaccoSearchBar(
            query = query,
            onQueryChange = { query = it },
            placeholder = if (activeChip.isRemote) {
                "Buscar en ${activeChip.label}…"
            } else {
                stringResource(R.string.search_hint)
            },
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
        )

        if (!online) {
            CiaccoOfflineBanner(
                message = "Sin conexión: filtros remotos ocultos; buscando en tu biblioteca local.",
                icon = Icons.Rounded.WifiOff,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 6.dp),
            )
        }

        // Filter chips (never shows ghost plugin filters while offline)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            filterChips.forEach { chip ->
                CiaccoFilterChip(
                    label = chip.label,
                    selected = chip.id == activeFilterId,
                    onClick = { requestedFilterId = chip.id },
                )
            }
        }

        if (query.isBlank()) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 196.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                item(key = "search:commands_header", contentType = "section_header") {
                    CiaccoSectionHeader(title = stringResource(R.string.search_commands))
                }
                item(key = "search:cmd_shuffle", contentType = "command_card") {
                    QuickCommandCard(
                        icon = Icons.Rounded.Shuffle,
                        title = stringResource(R.string.search_command_shuffle_all),
                        subtitle = "${pluralTracks(library.tracks.size)} locales",
                        onClick = {
                            if (allTrackIds.isNotEmpty()) {
                                repository.setShuffle(false)
                                repository.playLocalContext(allTrackIds.shuffled(), 0)
                            }
                        },
                    )
                }
                item(key = "search:cmd_library", contentType = "command_card") {
                    QuickCommandCard(
                        icon = Icons.Rounded.LibraryMusic,
                        title = stringResource(R.string.search_command_library),
                        subtitle = "${pluralAlbums(library.albums.size)} · ${pluralArtists(library.artists.size)}",
                        onClick = { onNavigateRoot(ROUTE_LIBRARY) },
                    )
                }
                if (pairing != null) {
                    item(key = "search:cmd_sync", contentType = "command_card") {
                        QuickCommandCard(
                            icon = Icons.Rounded.Sync,
                            title = stringResource(R.string.search_command_sync),
                            subtitle = pairing!!.remoteUrl ?: pairing!!.url,
                            onClick = { SyncForegroundService.startSync(context) },
                        )
                    }
                }
            }
        } else if (activeChip.isRemote) {
            val pluginId = activeChip.pluginId!!
            val pluginResults = remoteResults[pluginId].orEmpty()
            val pluginError = remoteErrors[pluginId] ?: remoteFailure
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = 196.dp),
            ) {
                if (remoteLoading) {
                    item(key = "search:plugin_loading", contentType = "loading") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 48.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            CircularProgressIndicator(color = bloom.accent, strokeWidth = 2.dp)
                        }
                    }
                } else if (pluginError != null) {
                    item(key = "search:plugin_error", contentType = "empty") {
                        CiaccoEmptyState(
                            icon = Icons.Rounded.WifiOff,
                            title = "Error en ${activeChip.label}",
                            body = pluginError,
                        )
                    }
                } else if (pluginResults.isEmpty()) {
                    item(key = "search:plugin_empty", contentType = "empty") {
                        CiaccoEmptyState(
                            icon = Icons.Rounded.Search,
                            title = stringResource(R.string.empty_search),
                            body = "Prueba con otro título o artista en ${activeChip.label}.",
                        )
                    }
                } else {
                    remoteTrackRows(
                        pluginId = pluginId,
                        label = activeChip.label,
                        items = pluginResults,
                        pendingRemoteKey = pendingRemoteKey,
                        accent = bloom.accent,
                        secondaryTint = tokens.inkSecondary,
                        downloadLabel = context.getString(R.string.action_download),
                        onPlay = onPlayRemote,
                        onDownload = onDownloadRemote,
                    )
                }
            }
        } else {
            val showAll = activeFilterId == SearchFilterKind.ALL.id
            val showTracks = showAll || activeFilterId == SearchFilterKind.SONGS.id
            val showAlbums = showAll || activeFilterId == SearchFilterKind.ALBUMS.id
            val showArtists = showAll || activeFilterId == SearchFilterKind.ARTISTS.id
            val showGenres = showAll || activeFilterId == SearchFilterKind.GENRES.id

            val localNothingFound =
                (!showTracks || localTracks.isEmpty()) &&
                    (!showAlbums || localAlbums.isEmpty()) &&
                    (!showArtists || localArtists.isEmpty()) &&
                    (!showGenres || localGenres.isEmpty())
            val hasRemoteResults = showAll && remoteTargets.any { !remoteResults[it.pluginId].isNullOrEmpty() }
            val hasRemoteLoading = showAll && remoteLoading
            val hasRemoteErrors = showAll && (remoteFailure != null || remoteTargets.any { remoteErrors[it.pluginId] != null })
            val nothingFound = localNothingFound && !localLoading && !hasRemoteResults && !hasRemoteLoading && !hasRemoteErrors

            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = 196.dp),
            ) {
                if (localLoading && localNothingFound) {
                    item(key = "search:local_loading", contentType = "loading") {
                        Box(Modifier.fillMaxWidth().padding(vertical = 24.dp), contentAlignment = Alignment.Center) {
                            CircularProgressIndicator(color = bloom.accent, strokeWidth = 2.dp)
                        }
                    }
                } else if (nothingFound) {
                    item(key = "search:local_empty", contentType = "empty") {
                        CiaccoEmptyState(
                            icon = Icons.Rounded.Search,
                            title = stringResource(R.string.empty_search),
                            body = if (online && remoteTargets.isNotEmpty() && query.trim().length >= 2) {
                                "No encontramos coincidencias locales ni en streaming para «$query»."
                            } else {
                                "No encontramos coincidencias locales para «$query»."
                            },
                        )
                    }
                } else {
                    if (showArtists && localArtists.isNotEmpty()) {
                        item(key = "search:artists_shelf", contentType = "artist_shelf") {
                            CiaccoSectionHeader(
                                title = "Artistas",
                                count = localArtists.size,
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                items(
                                    items = localArtists,
                                    key = { "artist:${it.name}" },
                                    contentType = { "artist_card" },
                                ) { artist ->
                                    val (artId, photoUrl) = resolveArtistAvatar(artist.name, artist.artworkId, artistPhotos)
                                    ArtistCard(
                                        name = artist.name,
                                        artworkId = artId,
                                        artworkUrl = photoUrl,
                                        size = 90.dp,
                                        onClick = { onOpenArtist(artist.name) },
                                    )
                                }
                            }
                            Spacer(Modifier.height(14.dp))
                        }
                    }

                    if (showAlbums && localAlbums.isNotEmpty()) {
                        item(key = "search:albums_shelf", contentType = "album_shelf") {
                            CiaccoSectionHeader(
                                title = "Álbumes",
                                count = localAlbums.size,
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                items(
                                    items = localAlbums,
                                    key = { "album:${it.albumKey}" },
                                    contentType = { "album_card" },
                                ) { album ->
                                    AlbumCard(
                                        title = album.title,
                                        subtitle = album.artistLine,
                                        artworkId = album.artworkId,
                                        width = 142.dp,
                                        onClick = { onOpenAlbum(album.albumKey) },
                                    )
                                }
                            }
                            Spacer(Modifier.height(14.dp))
                        }
                    }

                    if (showTracks && localTracks.isNotEmpty()) {
                        item(key = "search:tracks_header", contentType = "section_header") {
                            CiaccoSectionHeader(
                                title = "Canciones",
                                count = localTracks.size,
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                        }
                        itemsIndexed(
                            items = localTracks,
                            key = { _, t -> "track:${t.id}" },
                            contentType = { _, _ -> "track_row" },
                        ) { index, track ->
                            TrackRow(
                                track = track,
                                active = player.trackId == track.id,
                                playing = player.trackId == track.id && player.playing,
                                showAlbum = true,
                                onClick = {
                                    if (settings.infiniteQueue) {
                                        repository.playLocalStation(track.id)
                                    } else {
                                        repository.playLocalContext(localTrackIds, index)
                                    }
                                },
                                onMoreClick = { contextTrack = track },
                                modifier = Modifier.padding(horizontal = 10.dp),
                            )
                        }
                    }

                    if (showGenres && localGenres.isNotEmpty()) {
                        item(key = "search:genres_shelf", contentType = "genre_shelf") {
                            Spacer(Modifier.height(14.dp))
                            CiaccoSectionHeader(
                                title = "Géneros",
                                count = localGenres.size,
                                modifier = Modifier.padding(horizontal = 20.dp),
                            )
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                localGenres.forEach { genre ->
                                    CiaccoFilterChip(
                                        label = genre.name,
                                        count = genre.trackCount,
                                        leadingIcon = Icons.Rounded.Tag,
                                        selected = false,
                                        onClick = { onOpenGenre(genre.name) },
                                    )
                                }
                            }
                        }
                    }

                    if (showAll && remoteFailure != null && localNothingFound && !hasRemoteResults) {
                        item(key = "search:remote_failure", contentType = "empty") {
                            CiaccoEmptyState(
                                icon = Icons.Rounded.WifiOff,
                                title = "Error de búsqueda",
                                body = remoteFailure.orEmpty(),
                            )
                        }
                    }
                    if (showAll && (remoteTargets.isNotEmpty() || hasRemoteLoading)) {
                        remoteTargets.forEach { chip ->
                            val pid = chip.pluginId!!
                            val items = remoteResults[pid].orEmpty()
                            val err = remoteErrors[pid]
                            if (items.isNotEmpty()) {
                                item(key = "search:remote_header:$pid", contentType = "section_header") {
                                    if (!localNothingFound) Spacer(Modifier.height(14.dp))
                                    CiaccoSectionHeader(
                                        title = "En ${chip.label}",
                                        count = items.size,
                                        modifier = Modifier.padding(horizontal = 20.dp),
                                    )
                                }
                                remoteTrackRows(
                                    pluginId = pid,
                                    label = chip.label,
                                    items = items,
                                    pendingRemoteKey = pendingRemoteKey,
                                    accent = bloom.accent,
                                    secondaryTint = tokens.inkSecondary,
                                    downloadLabel = context.getString(R.string.action_download),
                                    onPlay = onPlayRemote,
                                    onDownload = onDownloadRemote,
                                )
                            } else if (err != null && localNothingFound && !hasRemoteResults && !hasRemoteLoading) {
                                item(key = "search:remote_error:$pid", contentType = "empty") {
                                    CiaccoEmptyState(
                                        icon = Icons.Rounded.WifiOff,
                                        title = "Error en ${chip.label}",
                                        body = err,
                                    )
                                }
                            }
                        }
                        if (hasRemoteLoading) {
                            item(key = "search:remote_loading", contentType = "loading") {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 20.dp, vertical = 24.dp),
                                    horizontalArrangement = Arrangement.Center,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    CircularProgressIndicator(
                                        color = bloom.accent,
                                        strokeWidth = 2.dp,
                                        modifier = Modifier.size(18.dp),
                                    )
                                    Spacer(Modifier.width(10.dp))
                                    Text(
                                        text = if (remoteTargets.isEmpty()) "Buscando…" else "Buscando en ${remoteTargets.joinToString(", ") { it.label }}…",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = tokens.inkSecondary,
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
}

private fun LazyListScope.remoteTrackRows(
    pluginId: String,
    label: String,
    items: List<PluginSearchItemUi>,
    pendingRemoteKey: String?,
    accent: Color,
    secondaryTint: Color,
    downloadLabel: String,
    onPlay: (String, List<PluginSearchItemUi>, Int, String) -> Unit,
    onDownload: (String, PluginSearchItemUi) -> Unit,
) {
    itemsIndexed(
        items = items,
        key = { i, item -> "remote:$pluginId:${item.remoteId}:$i" },
        contentType = { _, _ -> "remote_track_row" },
    ) { index, item ->
        val rowKey = "$pluginId:${item.remoteId}:$index"
        val isPending = pendingRemoteKey == rowKey
        TrackRow(
            title = item.title,
            subtitle = listOf(item.artistLine, item.album)
                .filter { it.isNotBlank() }
                .joinToString(" · "),
            artworkUrl = item.artworkUrl,
            durationMs = item.durationMs,
            active = isPending,
            badge = label.take(8),
            onClick = { onPlay(pluginId, items, index, rowKey) },
            trailing = {
                if (isPending) {
                    Box(
                        modifier = Modifier.size(38.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(
                            color = accent,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                } else {
                    CiaccoGlassIconButton(
                        icon = Icons.Rounded.Download,
                        contentDescription = downloadLabel,
                        onClick = { onDownload(pluginId, item) },
                        size = 38.dp,
                        iconSize = 18.dp,
                        showSurface = false,
                        tint = secondaryTint,
                    )
                }
            },
            modifier = Modifier.padding(horizontal = 10.dp),
        )
    }
}

@Composable
private fun QuickCommandCard(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    title: String,
    subtitle: String,
    onClick: () -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val rowWash = if (tokens.dark) Color.White.copy(alpha = 0.055f) else Color.Black.copy(alpha = 0.04f)
    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        cornerRadius = tokens.radii.md,
        containerColor = rowWash,
        borderColor = Color.Transparent,
        onClick = onClick,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = bloom.accent,
                modifier = Modifier.size(22.dp),
            )
            Spacer(Modifier.width(14.dp))
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    color = tokens.ink,
                )
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = tokens.inkSecondary,
                )
            }
        }
    }
}
