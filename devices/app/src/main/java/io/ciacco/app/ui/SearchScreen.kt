package io.ciacco.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.SearchOff
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.PluginInfoUi
import io.ciacco.app.core.PluginSearchItemUi
import io.ciacco.app.core.Track
import io.ciacco.app.sync.SyncForegroundService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.coroutines.launch

private data class SearchCommand(
    val label: String,
    val detail: String,
    val icon: ImageVector,
    val run: () -> Unit,
)

@Composable
fun SearchScreen(
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenGenre: (String) -> Unit,
    onNavigateRoot: (String) -> Unit,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    var query by rememberSaveable { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    val plugins by repository.plugins.collectAsStateWithLifecycle()
    val sources = remember(plugins) { plugins.filter { it.enabled && "search" in it.capabilities } }
    // Editing the local query deselects external sources before any network request.
    var sourceId by remember(query) { mutableStateOf<String?>(null) }
    val source = sources.firstOrNull { it.id == sourceId }
    var hits by remember(query, sourceId) { mutableStateOf(emptyList<PluginSearchItemUi>()) }
    var sourceError by remember(query, sourceId) { mutableStateOf<String?>(null) }
    var searching by remember(query, sourceId) { mutableStateOf(source != null) }
    LaunchedEffect(source?.id, query) {
        if (source == null) return@LaunchedEffect
        repository.searchPlugin(source.id, query.trim())
            .onSuccess { hits = it }
            .onFailure { sourceError = it.message ?: "No se pudo consultar la fuente." }
        searching = false
    }
    val focus = LocalFocusManager.current
    val term = query.trim()
    val needle = remember(term) { normalizeQuery(term) }
    val resultsPosition = key(term, sourceId) { rememberLazyListState() }
    var queueOpen by remember { mutableStateOf(false) }
    var eqOpen by remember { mutableStateOf(false) }

    // Keep results tied to the term. A slow previous request must never leave the wrong song tappable.
    var results by remember(term, library) { mutableStateOf(TrackResults()) }
    var pageRequest by remember(term, library) { mutableStateOf(0) }
    var loading by remember(term, library) { mutableStateOf(term.isNotEmpty()) }
    var failed by remember(term, library) { mutableStateOf(false) }
    var expanded by remember(term) { mutableStateOf(false) }
    var groups by remember(term, library) { mutableStateOf(LibraryRows()) }
    LaunchedEffect(term, library, pageRequest) {
        if (term.isEmpty()) return@LaunchedEffect
        if (pageRequest == 0) {
            delay(160)
            groups = withContext(Dispatchers.Default) {
                LibraryRows(albums = library.albums, artists = library.artists, genres = library.genres)
                    .matching(term, groupLimit = 6)
            }
        }
        repository.searchTracks(term, limit = 80, offset = results.offset)
            .onSuccess { results = results.append(it) }
            .onFailure { failed = true }
        loading = false
    }
    fun requestPage() {
        if (loading) return
        failed = false
        loading = true
        pageRequest++
    }
    val albums = groups.albums
    val artists = groups.artists
    val genres = groups.genres
    val trackResults = results.tracks

    val commands = listOf(
        SearchCommand(
            label = stringResource(R.string.search_command_shuffle_all),
            detail = "Reproduce toda la biblioteca en orden aleatorio",
            icon = Icons.Rounded.Shuffle,
            run = {
                if (library.tracks.isNotEmpty()) {
                    repository.playTracks(library.tracks.shuffled().map(Track::id))
                    repository.setShuffle(true)
                } else {
                    repository.notify("La biblioteca está vacía")
                }
            },
        ),
        SearchCommand(
            label = stringResource(R.string.search_command_queue),
            detail = stringResource(R.string.action_queue),
            icon = Icons.Rounded.QueueMusic,
            run = { queueOpen = true },
        ),
        SearchCommand(
            label = stringResource(R.string.search_command_eq),
            detail = stringResource(R.string.action_equalizer),
            icon = Icons.Rounded.GraphicEq,
            run = { eqOpen = true },
        ),
        SearchCommand(
            label = stringResource(R.string.search_command_sync),
            detail = if (pairing != null) pairing!!.url else stringResource(R.string.sync_not_paired),
            icon = Icons.Rounded.Sync,
            run = {
                if (pairing == null) {
                    repository.notify("Empareja primero con un PC")
                } else {
                    SyncForegroundService.startSync(context)
                    repository.notify("Sincronización iniciada")
                }
            },
        ),
        SearchCommand(
            label = stringResource(R.string.search_command_library),
            detail = stringResource(R.string.nav_library),
            icon = Icons.Rounded.LibraryMusic,
            run = { onNavigateRoot(ROUTE_LIBRARY) },
        ),
        SearchCommand(
            label = stringResource(R.string.nav_settings),
            detail = stringResource(R.string.settings_sync),
            icon = Icons.Rounded.Settings,
            run = { onNavigateRoot(ROUTE_SETTINGS) },
        ),
    )
    val filteredCommands = remember(query, commands) {
        if (query.isBlank()) commands
        else commands.filter {
            normalizeQuery(it.label).contains(needle) ||
                normalizeQuery(it.detail).contains(needle)
        }
    }

    Column(Modifier.fillMaxSize()) {
        CiaccoTopBar(title = stringResource(R.string.nav_search))
        CiaccoSearchField(query, stringResource(R.string.search_hint)) { query = it }

        LazyColumn(
            state = resultsPosition,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 24.dp),
        ) {
            if (sources.isNotEmpty()) {
                item {
                    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp)) {
                        sources.forEach { plugin ->
                            TextButton(onClick = {
                                focus.clearFocus()
                                sourceId = if (sourceId == plugin.id) null else plugin.id
                            }) {
                                Text(when {
                                    sourceId == plugin.id -> "Cerrar ${plugin.name}"
                                    query.isBlank() -> "Explorar ${plugin.name}"
                                    else -> "Buscar en ${plugin.name}"
                                })
                            }
                        }
                    }
                }
            }
            if (source != null) {
                if (hits.isEmpty()) {
                    item {
                        Text(sourceError ?: if (searching) "Consultando ${source.name}…" else "Sin resultados en ${source.name}.",
                            modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                            color = if (sourceError != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                items(hits) { SourceResult(source, it, scope) }
                if (query.isBlank()) return@LazyColumn
            }
            if (term.isNotEmpty() && (trackResults.isNotEmpty() || loading || failed)) {
                item(key = "track-header") {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 12.dp, top = 14.dp, bottom = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = stringResource(R.string.tab_songs),
                            style = MaterialTheme.typography.titleLarge,
                            modifier = Modifier.weight(1f, fill = false),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.width(8.dp))
                        if (results.total > 0) {
                            Text(
                                text = results.total.toString(),
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Spacer(Modifier.width(10.dp))
                        if (loading && trackResults.isEmpty()) {
                            CircularProgressIndicator(strokeWidth = 2.dp, modifier = Modifier.size(18.dp))
                        }
                    }
                }
                // A short preview leaves space for matching artists and albums on phones.
                val shown = if (expanded) trackResults else trackResults.take(5)
                itemsIndexed(shown, key = { _, track -> "track-${track.id}" }) { index, track ->
                    Box(Modifier.padding(horizontal = 12.dp)) {
                        TrackRow(
                            track = track,
                            current = player.trackId == track.id,
                            canDelegate = pairing != null,
                            onPlay = {
                                focus.clearFocus()
                                repository.playTracks(trackResults.map(Track::id), index)
                            },
                        )
                    }
                }
                if (failed) {
                    item(key = "track-failure") {
                        Row(
                            Modifier.fillMaxWidth().padding(horizontal = 20.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "No se pudieron cargar las pistas.",
                                color = MaterialTheme.colorScheme.error,
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.weight(1f),
                            )
                            TextButton(onClick = { requestPage() }) { Text(stringResource(R.string.action_retry)) }
                        }
                    }
                } else if (shown.size < trackResults.size || results.hasMore) {
                    item(key = "more-tracks") {
                        TextButton(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp),
                            enabled = !loading,
                            onClick = {
                                if (shown.size < trackResults.size) expanded = true else requestPage()
                            },
                        ) {
                            Text(
                                when {
                                    loading -> "Cargando pistas…"
                                    shown.size < trackResults.size -> "Ver más pistas"
                                    else -> "Cargar más · ${trackResults.size} de ${results.total}"
                                },
                            )
                        }
                    }
                }
            }
            if (term.isNotEmpty() && source == null && !loading && !failed &&
                trackResults.isEmpty() && albums.isEmpty() && artists.isEmpty() &&
                genres.isEmpty() && filteredCommands.isEmpty()
            ) {
                item {
                    EmptyPane(
                        icon = Icons.Rounded.SearchOff,
                        title = stringResource(R.string.empty_search),
                        body = "Prueba con otro título, artista o álbum.",
                        actionLabel = stringResource(R.string.action_clear),
                        onAction = { query = "" },
                    )
                }
            }

            if (albums.isNotEmpty()) {
                item { SectionHeader(modifier = Modifier.padding(horizontal = 20.dp), title = stringResource(R.string.tab_albums)) }
                items(albums, key = { "album-${it.albumKey}" }) { album ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onOpenAlbum(album.albumKey) }
                            .padding(horizontal = 20.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Artwork(
                            artworkId = album.artworkId,
                            contentDescription = null,
                            size = 44.dp,
                            corner = 5.dp,
                        )
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            Text(
                                album.title,
                                style = MaterialTheme.typography.titleSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                album.artistLine,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                            )
                        }
                        Icon(
                            Icons.Rounded.Album,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }

            if (artists.isNotEmpty()) {
                item { SectionHeader(modifier = Modifier.padding(horizontal = 20.dp), title = stringResource(R.string.tab_artists)) }
                items(artists, key = { "artist-${it.name}" }) { artist ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onOpenArtist(artist.name) }
                            .padding(horizontal = 20.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Artwork(
                            artworkId = artist.artworkId,
                            contentDescription = null,
                            size = 44.dp,
                            corner = 22.dp,
                        )
                        Spacer(Modifier.width(12.dp))
                        Text(
                            artist.name,
                            style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.weight(1f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Icon(
                            Icons.Rounded.Person,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }

            if (genres.isNotEmpty()) {
                item { SectionHeader(modifier = Modifier.padding(horizontal = 20.dp), title = stringResource(R.string.tab_genres)) }
                items(genres, key = { "genre-${it.name}" }) { genre ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onOpenGenre(genre.name) }
                            .padding(horizontal = 20.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            genre.name,
                            style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            "${genre.trackCount}",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }

            if (filteredCommands.isNotEmpty()) {
                item {
                    SectionHeader(
                        modifier = Modifier.padding(horizontal = 20.dp),
                        title = stringResource(R.string.search_commands),
                    )
                }
                items(filteredCommands, key = { "command-${it.label}" }) { command ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { focus.clearFocus(); command.run() }
                            .padding(horizontal = 20.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            Modifier
                                .size(38.dp)
                                .background(
                                    MaterialTheme.colorScheme.surfaceContainerHigh,
                                    RoundedCornerShape(6.dp),
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = command.icon,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(19.dp),
                            )
                        }
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            Text(command.label, style = MaterialTheme.typography.titleSmall)
                            Text(
                                command.detail,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }

            if (query.isBlank()) {
                item {
                    Column(Modifier.padding(horizontal = 20.dp, vertical = 10.dp)) {
                        Text(
                            text = "Escribe para buscar en pistas, álbumes, artistas, géneros o comandos.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                return@LazyColumn
            }
        }
    }

    if (queueOpen) QueueSheet(onDismiss = { queueOpen = false })
    if (eqOpen) EqSheet(onDismiss = { eqOpen = false })
}

@Composable
private fun SourceResult(source: PluginInfoUi, hit: PluginSearchItemUi, scope: CoroutineScope) {
    val repository = LocalRepository.current
    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(hit.title, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val detail = listOf(hit.artistLine, hit.album).filter { it.isNotBlank() }.joinToString(" · ")
            if (detail.isNotEmpty()) Text(detail, style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (hit.kind == "track" && "stream" in source.capabilities) {
            IconButton(onClick = { scope.launch {
                repository.playPluginTrack(source.id, hit).onFailure { repository.notify(it.message ?: "No se pudo reproducir") }
            } }) { Icon(Icons.Rounded.PlayArrow, contentDescription = "Reproducir ${hit.title}") }
        }
        if (hit.kind == "track" && "download" in source.capabilities) {
            IconButton(onClick = { scope.launch {
                repository.downloadPluginTrack(source.id, hit)
                    .onSuccess { repository.notify(if (it) "Ya estaba descargado" else "Pista descargada") }
                    .onFailure { repository.notify(it.message ?: "Error al descargar") }
            } }) { Icon(Icons.Rounded.Download, contentDescription = "Descargar ${hit.title}") }
        }
        if (hit.kind == "playlist" && "import_playlists" in source.capabilities) {
            TextButton(onClick = { scope.launch {
                repository.importPluginPlaylist(source.id, hit.remoteId)
                    .onSuccess { repository.notify("Playlist importada: $it") }
                    .onFailure { repository.notify(it.message ?: "Error al importar") }
            } }) { Text("Importar") }
        }
    }
}
