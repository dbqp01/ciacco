package io.ciacco.app.ui.screens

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

    var pluginResults by remember { mutableStateOf<List<PluginSearchItemUi>>(emptyList()) }
    var pluginLoading by remember { mutableStateOf(false) }
    var pluginError by remember { mutableStateOf<String?>(null) }
    var contextTrack by remember { mutableStateOf<Track?>(null) }

    // Instant local matching
    val allTrackIds = remember(library.tracks) {
        library.tracks.map(Track::id)
    }
    val localTracks = remember(library.tracks, query) {
        if (query.isBlank()) emptyList()
        else filterAndSortTracks(library.tracks, query, favoritesOnly = false, sortMode = LibrarySortMode.PLAYS).take(40)
    }
    val localTrackIds = remember(localTracks) {
        localTracks.map(Track::id)
    }
    val localAlbums = remember(library.albums, query) {
        if (query.isBlank()) emptyList()
        else filterAlbums(library.albums, query, LibrarySortMode.TITLE).take(16)
    }
    val localArtists = remember(library.artists, query) {
        if (query.isBlank()) emptyList()
        else filterArtists(library.artists, query).take(16)
    }
    val localGenres = remember(library.genres, query) {
        if (query.isBlank()) emptyList()
        else filterGenres(library.genres, query).take(12)
    }

    // Debounced plugin search (strictly suppressed when offline)
    LaunchedEffect(query, activeChip.pluginId, online) {
        val pluginId = activeChip.pluginId
        if (!online || pluginId == null || query.trim().length < 2) {
            pluginResults = emptyList()
            pluginLoading = false
            pluginError = null
            return@LaunchedEffect
        }
        delay(280)
        pluginLoading = true
        pluginError = null
        repository.searchPlugin(pluginId, query.trim(), kind = "track", page = 0)
            .onSuccess { pluginResults = it }
            .onFailure {
                pluginResults = emptyList()
                pluginError = it.message ?: "El plugin no respondió"
            }
        pluginLoading = false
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
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = 196.dp),
            ) {
                if (pluginLoading) {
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
                            body = pluginError.orEmpty(),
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
                    itemsIndexed(
                        items = pluginResults,
                        key = { i, item -> "${item.remoteId}:$i" },
                        contentType = { _, _ -> "remote_track_row" },
                    ) { index, item ->
                        val pluginId = activeChip.pluginId!!
                        TrackRow(
                            title = item.title,
                            subtitle = listOf(item.artistLine, item.album)
                                .filter { it.isNotBlank() }
                                .joinToString(" · "),
                            artworkUrl = item.artworkUrl,
                            durationMs = item.durationMs,
                            badge = activeChip.label.take(6),
                            onClick = {
                                scope.launch {
                                    repository.playPluginQueue(pluginId, pluginResults, index)
                                        .onFailure { repository.notify(it.message ?: "Error al reproducir") }
                                }
                            },
                            trailing = {
                                CiaccoGlassIconButton(
                                    icon = Icons.Rounded.Download,
                                    contentDescription = stringResource(R.string.action_download),
                                    onClick = {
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
                                    },
                                    size = 38.dp,
                                    iconSize = 18.dp,
                                    showSurface = false,
                                    tint = tokens.inkSecondary,
                                )
                            },
                            modifier = Modifier.padding(horizontal = 10.dp),
                        )
                    }
                }
            }
        } else {
            val showAll = activeFilterId == SearchFilterKind.ALL.id
            val showTracks = showAll || activeFilterId == SearchFilterKind.SONGS.id
            val showAlbums = showAll || activeFilterId == SearchFilterKind.ALBUMS.id
            val showArtists = showAll || activeFilterId == SearchFilterKind.ARTISTS.id
            val showGenres = showAll || activeFilterId == SearchFilterKind.GENRES.id

            val nothingFound =
                (!showTracks || localTracks.isEmpty()) &&
                    (!showAlbums || localAlbums.isEmpty()) &&
                    (!showArtists || localArtists.isEmpty()) &&
                    (!showGenres || localGenres.isEmpty())

            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = 196.dp),
            ) {
                if (nothingFound) {
                    item(key = "search:local_empty", contentType = "empty") {
                        CiaccoEmptyState(
                            icon = Icons.Rounded.Search,
                            title = stringResource(R.string.empty_search),
                            body = "No encontramos coincidencias locales para «$query».",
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
