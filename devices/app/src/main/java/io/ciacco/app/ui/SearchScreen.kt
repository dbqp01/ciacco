package io.ciacco.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.AutoAwesome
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
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.PluginInfoUi
import io.ciacco.app.core.PluginSearchItemUi
import io.ciacco.app.core.Track
import io.ciacco.app.sync.SyncForegroundService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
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
    var trackResults by remember { mutableStateOf(emptyList<Track>()) }
    var total by remember { mutableStateOf(0) }
    var loading by remember { mutableStateOf(false) }
    var queueOpen by remember { mutableStateOf(false) }
    var eqOpen by remember { mutableStateOf(false) }

    LaunchedEffect(query) {
        if (query.isBlank()) {
            trackResults = emptyList()
            total = 0
            loading = false
            return@LaunchedEffect
        }
        loading = true
        delay(160)
        repository.searchTracks(query, 80)
            .onSuccess {
                trackResults = it.tracks
                total = it.total
                loading = false
            }
            .onFailure {
                trackResults = emptyList()
                total = 0
                loading = false
            }
    }

    val albums = remember(library.albums, query) {
        if (query.isBlank()) emptyList() else library.albums.filter {
            normalizeQuery(it.title).contains(normalizeQuery(query)) ||
                normalizeQuery(it.artistLine).contains(normalizeQuery(query))
        }.take(6)
    }
    val artists = remember(library.artists, query) {
        if (query.isBlank()) emptyList() else library.artists.filter {
            normalizeQuery(it.name).contains(normalizeQuery(query))
        }.take(6)
    }
    val genres = remember(library.genres, query) {
        if (query.isBlank()) emptyList() else library.genres.filter {
            normalizeQuery(it.name).contains(normalizeQuery(query))
        }.take(4)
    }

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
            normalizeQuery(it.label).contains(normalizeQuery(query)) ||
                normalizeQuery(it.detail).contains(normalizeQuery(query))
        }
    }

    Column(Modifier.fillMaxSize()) {
        CiaccoTopBar(title = stringResource(R.string.nav_search))
        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 6.dp),
            placeholder = { Text(stringResource(R.string.search_hint)) },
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
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = 24.dp),
        ) {
            if (sources.isNotEmpty()) {
                item {
                    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp)) {
                        sources.forEach { plugin ->
                            TextButton(onClick = { sourceId = if (sourceId == plugin.id) null else plugin.id }) {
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
            if (filteredCommands.isNotEmpty()) {
                item {
                    SectionHeader(
                        modifier = Modifier.padding(horizontal = 20.dp),
                        title = stringResource(R.string.search_commands),
                    )
                }
                items(filteredCommands, key = { it.label }) { command ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { command.run() }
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

            if (source != null && trackResults.isEmpty() && !loading) return@LazyColumn
            item {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 20.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.tab_songs),
                        style = MaterialTheme.typography.headlineSmall,
                    )
                    Spacer(Modifier.width(8.dp))
                    if (total > 0) {
                        Text(
                            text = total.toString(),
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Spacer(Modifier.weight(1f))
                    if (loading) {
                        CircularProgressIndicator(
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(18.dp),
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            }
            if (trackResults.isEmpty() && !loading) {
                item {
                    EmptyPane(
                        icon = Icons.Rounded.SearchOff,
                        title = stringResource(R.string.empty_search),
                        body = "Prueba con otro título, artista o álbum.",
                    )
                }
            } else {
                items(trackResults, key = { "track-${it.id}" }) { track ->
                    TrackRow(
                        track = track,
                        current = player.trackId == track.id,
                        canDelegate = pairing != null,
                        onPlay = {
                            val ids = trackResults.map(Track::id)
                            val index = ids.indexOf(track.id).coerceAtLeast(0)
                            repository.playTracks(ids, index)
                        },
                    )
                }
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
