@file:OptIn(ExperimentalMaterial3Api::class)

package io.ciacco.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Equalizer
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.ui.theme.LocalReducedMotion
import io.ciacco.app.core.AppUiSettings
import io.ciacco.app.core.CustomPlaylist
import io.ciacco.app.core.EqState
import io.ciacco.app.core.Playlist
import io.ciacco.app.core.SleepTimer
import io.ciacco.app.core.Track
import io.ciacco.app.core.audioFrequencies
import io.ciacco.app.core.clampBandGain
import io.ciacco.app.core.formatDuration
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.roundToInt

@Composable
fun CreatePlaylistDialog(
    onDismiss: () -> Unit,
    onCreate: (String) -> Unit,
) {
    var name by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.action_create_playlist)) },
        text = {
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                placeholder = { Text(stringResource(R.string.playlist_name_hint)) },
                singleLine = true,
                shape = RoundedCornerShape(6.dp),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = {
                    if (name.isNotBlank()) onCreate(name.trim())
                }),
            )
        },
        confirmButton = {
            TextButton(
                enabled = name.isNotBlank(),
                onClick = { onCreate(name.trim()) },
            ) {
                Text(stringResource(R.string.action_create))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}

@Composable
fun AddToPlaylistSheet(tracks: List<Track>, onDismiss: () -> Unit) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    var createForTracks by remember { mutableStateOf(false) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
    ) {
        Column(Modifier.navigationBarsPadding()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(
                        text = stringResource(R.string.action_add_to_playlist),
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Text(
                        text = pluralStringResource(
                            R.plurals.selection_count_plural,
                            tracks.size,
                            tracks.size,
                        ),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                IconButton(onClick = { createForTracks = true }) {
                    Icon(
                        imageVector = Icons.Rounded.Add,
                        contentDescription = stringResource(R.string.action_create_playlist),
                    )
                }
            }
            if (library.customPlaylists.isEmpty()) {
                Text(
                    text = stringResource(R.string.playlist_empty_hint),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(20.dp),
                )
            } else {
                LazyColumn(Modifier.heightIn(max = 440.dp)) {
                    items(library.customPlaylists, key = { it.id }) { playlist ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    scope.launch {
                                        var added = 0
                                        for (track in tracks) {
                                            val result = repository.addToPlaylist(playlist, track.path)
                                            if (result.isSuccess) added++
                                        }
                                        repository.notify(
                                            if (added > 0) "Añadidas $added pistas a ${playlist.name}"
                                            else "Las pistas ya estaban en ${playlist.name}",
                                        )
                                        onDismiss()
                                    }
                                }
                                .padding(horizontal = 20.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.QueueMusic,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Spacer(Modifier.width(14.dp))
                            Text(
                                text = playlist.name,
                                style = MaterialTheme.typography.bodyLarge,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = playlist.trackPaths.size.toString(),
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }

    if (createForTracks) {
        CreatePlaylistDialog(
            onDismiss = { createForTracks = false },
            onCreate = { name ->
                createForTracks = false
                scope.launch {
                    repository.createPlaylist(name, tracks.map(Track::path))
                        .onFailure { repository.notify(it.message ?: "No se pudo crear la playlist") }
                        .onSuccess {
                            repository.notify("Playlist ${it.name} creada")
                            onDismiss()
                        }
                }
            },
        )
    }
}

@Composable
fun PlaylistsSheet(
    onDismiss: () -> Unit,
    onOpenCustom: (CustomPlaylist) -> Unit,
    onOpenM3u: (Playlist) -> Unit,
) {
    val repository = LocalRepository.current
    val library by repository.library.collectAsStateWithLifecycle()
    var create by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
    ) {
        Column(Modifier.navigationBarsPadding()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = stringResource(R.string.playlists),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = { create = true }) {
                    Icon(
                        imageVector = Icons.Rounded.Add,
                        contentDescription = stringResource(R.string.action_create_playlist),
                    )
                }
            }
            LazyColumn(Modifier.heightIn(max = 480.dp)) {
                items(library.customPlaylists, key = { "custom-${it.id}" }) { playlist ->
                    SheetListRow(
                        title = playlist.name,
                        detail = pluralStringResource(
                            R.plurals.track_count_plural,
                            playlist.trackPaths.size,
                            playlist.trackPaths.size,
                        ),
                        onClick = { onOpenCustom(playlist) },
                    )
                }
                items(library.playlists, key = { "m3u-${it.path}" }) { playlist ->
                    SheetListRow(
                        title = playlist.name,
                        detail = listOf(playlist.folderName, "${
                            playlist.trackCount
                        } pistas").filter { it.isNotBlank() }.joinToString(" · "),
                        onClick = { onOpenM3u(playlist) },
                    )
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }
    if (create) {
        CreatePlaylistDialog(
            onDismiss = { create = false },
            onCreate = { name ->
                create = false
                scope.launch {
                    repository.createPlaylist(name, emptyList())
                        .onFailure { repository.notify(it.message ?: "No se pudo crear la playlist") }
                }
            },
        )
    }
}

@Composable
private fun SheetListRow(title: String, detail: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClickLabel = stringResource(R.string.action_open), onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Rounded.QueueMusic,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                detail,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
fun QueueSheet(onDismiss: () -> Unit) {
    val repository = LocalRepository.current
    val queue by repository.queue.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val currentIndex = player.queueIndex.takeIf { index ->
        player.hasTrack && queue.getOrNull(index)?.trackId == player.trackId
    }
    val reduced = LocalReducedMotion.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = (currentIndex ?: 0).coerceAtLeast(0))
    var confirmClear by remember { mutableStateOf(false) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
    ) {
        Column(Modifier.navigationBarsPadding()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(
                        text = stringResource(R.string.action_queue),
                        style = MaterialTheme.typography.titleLarge,
                        modifier = Modifier.semantics { heading() },
                    )
                    val count = pluralStringResource(R.plurals.track_count_plural, queue.size, queue.size)
                    Text(
                        text = if (currentIndex == null) count else "$count · actual: ${currentIndex + 1}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                if (currentIndex != null) {
                    IconButton(onClick = {
                        scope.launch {
                            if (reduced) listState.scrollToItem(currentIndex)
                            else listState.animateScrollToItem(currentIndex)
                        }
                    }) {
                        Icon(Icons.Rounded.Equalizer, contentDescription = "Ir a la pista actual")
                    }
                }
                if (queue.isNotEmpty()) {
                    TextButton(onClick = { confirmClear = true }) {
                        Text("Vaciar")
                    }
                }
            }
            if (queue.isEmpty()) {
                Text(
                    text = stringResource(R.string.empty_queue),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(20.dp),
                )
            } else {
                LazyColumn(modifier = Modifier.heightIn(max = 500.dp), state = listState) {
                    itemsIndexed(queue, key = { index, item -> item.entryId ?: "$index-${item.trackId}" }) { index, item ->
                        val current = index == currentIndex
                        var menuOpen by remember(queue, index) { mutableStateOf(false) }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .semantics(mergeDescendants = true) {
                                    if (current) stateDescription = "Pista actual"
                                }
                                .background(
                                    if (current) MaterialTheme.colorScheme.primary.copy(alpha = 0.10f)
                                    else MaterialTheme.colorScheme.surface.copy(alpha = 0f),
                                )
                                .clickable(onClickLabel = "Reproducir pista ${index + 1}") {
                                    repository.playQueueIndex(index, item.entryId)
                                    onDismiss()
                                }
                                .padding(start = 12.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (current) {
                                Icon(
                                    imageVector = Icons.Rounded.Equalizer,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.width(32.dp).padding(end = 8.dp),
                                )
                            } else {
                                Text(
                                    text = "${index + 1}",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.width(32.dp),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Artwork(
                                artworkId = item.artworkId,
                                contentDescription = null,
                                size = 42.dp,
                                corner = 5.dp,
                            )
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.weight(1f).padding(end = 8.dp)) {
                                Text(
                                    text = item.title,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = if (current) MaterialTheme.colorScheme.primary
                                    else MaterialTheme.colorScheme.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = item.artist,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Text(
                                text = formatDuration(item.durationMs),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Box {
                                IconButton(onClick = { menuOpen = true }) {
                                    Icon(Icons.Rounded.MoreVert, contentDescription = "Opciones de ${item.title}")
                                }
                                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                                    DropdownMenuItem(
                                        text = { Text(stringResource(R.string.action_move_up)) },
                                        leadingIcon = { Icon(Icons.Rounded.ArrowUpward, contentDescription = null) },
                                        enabled = index > 0,
                                        onClick = {
                                            menuOpen = false
                                            repository.moveInQueue(index, index - 1)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text(stringResource(R.string.action_move_down)) },
                                        leadingIcon = { Icon(Icons.Rounded.ArrowDownward, contentDescription = null) },
                                        enabled = index < queue.lastIndex,
                                        onClick = {
                                            menuOpen = false
                                            repository.moveInQueue(index, index + 1)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text(stringResource(R.string.action_remove)) },
                                        leadingIcon = { Icon(Icons.Rounded.Close, contentDescription = null) },
                                        onClick = {
                                            menuOpen = false
                                            repository.removeFromQueue(index)
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }

    if (confirmClear && queue.isNotEmpty()) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            title = { Text("¿Vaciar la cola?") },
            text = { Text("Se quitarán las pistas de la cola. Tu biblioteca no se modificará.") },
            confirmButton = {
                TextButton(onClick = {
                    confirmClear = false
                    repository.clearQueue()
                }) { Text(stringResource(R.string.action_clear_queue)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmClear = false }) { Text(stringResource(R.string.action_cancel)) }
            },
        )
    }
}

@Composable
fun SleepTimerSheet(onDismiss: () -> Unit) {
    val repository = LocalRepository.current
    val player by repository.player.collectAsStateWithLifecycle()
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val options = listOf<Pair<String, SleepTimer>>(
        stringResource(R.string.sleep_off) to SleepTimer.Off,
        stringResource(R.string.sleep_end_of_track) to SleepTimer.EndOfTrack,
        stringResource(R.string.sleep_15) to SleepTimer.Minutes(15),
        stringResource(R.string.sleep_30) to SleepTimer.Minutes(30),
        stringResource(R.string.sleep_45) to SleepTimer.Minutes(45),
        stringResource(R.string.sleep_60) to SleepTimer.Minutes(60),
    )
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
    ) {
        Column(Modifier.navigationBarsPadding()) {
            Text(
                text = stringResource(R.string.action_sleep_timer),
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
            )
            player.sleepTimerRemainingSec?.let { remaining ->
                Text(
                    text = "Quedan ${formatDuration(remaining * 1000)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(horizontal = 20.dp),
                )
            }
            options.forEach { (label, timer) ->
                val active = player.sleepTimer == timer
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable {
                            repository.setSleepTimer(timer)
                            onDismiss()
                        }
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label, modifier = Modifier.weight(1f))
                    if (active) {
                        Icon(
                            imageVector = Icons.Rounded.Check,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }
}

private val presetGains = mapOf(
    "Flat" to List(10) { 0f },
    "Rock" to listOf(5f, 4f, 2f, -1f, -2f, 1f, 2f, 3f, 4f, 3f),
    "Pop" to listOf(-1f, 2f, 4f, 3f, 0f, -1f, 1f, 2f, 3f, 2f),
    "Jazz" to listOf(3f, 2f, 1f, 2f, -1f, -1f, 0f, 1f, 2f, 2f),
    "Vocal" to listOf(-3f, -2f, 0f, 2f, 4f, 4f, 2f, 0f, -1f, -2f),
    "Bass" to listOf(7f, 6f, 4f, 2f, 0f, 0f, 0f, 0f, 0f, 0f),
    "Treble" to listOf(0f, 0f, 0f, 0f, 0f, 1f, 2f, 4f, 6f, 7f),
)

@Composable
fun EqSheet(onDismiss: () -> Unit) {
    val repository = LocalRepository.current
    val settings by repository.settings.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val eq = settings.eq
    var enabled by remember(eq.enabled) { mutableStateOf(eq.enabled) }
    var preset by remember(eq.preset) { mutableStateOf(eq.preset) }
    var bands by remember(eq.bands) { mutableStateOf(eq.bands) }
    val frequencies = remember { audioFrequencies() }
    val compactIndices = remember { listOf(1, 2, 3, 4, 5, 6, 7, 8) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    fun save(nextBands: List<Float>, nextPreset: String = preset, nextEnabled: Boolean = enabled) {
        scope.launch {
            repository.setEqualizer(
                EqState(
                    enabled = nextEnabled,
                    preset = nextPreset,
                    bands = nextBands,
                    bassGainDb = eq.bassGainDb,
                    bassFrequencyHz = eq.bassFrequencyHz,
                    balance = eq.balance,
                    loudness = eq.loudness,
                ),
            ).onFailure { repository.notify(it.message ?: "No se guardó el EQ") }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
    ) {
        Column(Modifier.navigationBarsPadding().padding(horizontal = 20.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(stringResource(R.string.action_equalizer), style = MaterialTheme.typography.titleMedium)
                    Text(
                        text = stringResource(R.string.eq_bands_hint),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Switch(
                    checked = enabled,
                    onCheckedChange = {
                        enabled = it
                        save(bands, nextEnabled = it)
                    },
                )
            }
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                presetGains.keys.take(4).forEach { name ->
                    PresetChip(
                        label = presetLabel(name),
                        active = preset == name,
                        enabled = enabled,
                        onClick = {
                            preset = name
                            bands = presetGains.getValue(name)
                            save(bands, name)
                        },
                    )
                }
            }
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                presetGains.keys.drop(4).forEach { name ->
                    PresetChip(
                        label = presetLabel(name),
                        active = preset == name,
                        enabled = enabled,
                        onClick = {
                            preset = name
                            bands = presetGains.getValue(name)
                            save(bands, name)
                        },
                    )
                }
            }
            Spacer(Modifier.height(14.dp))
            EqCurve(bands = compactIndices.map { bands[it] })
            Spacer(Modifier.height(12.dp))
            Row(
                modifier = Modifier.fillMaxWidth().height(190.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                compactIndices.forEach { index ->
                    VerticalFader(
                        value = bands[index],
                        label = frequencies[index],
                        enabled = enabled,
                        onValueChange = { gain ->
                            bands = bands.toMutableList().also { it[index] = gain }
                            preset = "Custom"
                        },
                        onValueChangeFinished = { save(bands, "Custom") },
                    )
                }
            }
            Text(
                text = "8 bandas visibles de las 10 del motor · ±12 dB",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(top = 6.dp, bottom = 18.dp),
            )
        }
    }
}

private fun presetLabel(name: String): String = when (name) {
    "Rock" -> "Rock"
    "Pop" -> "Pop"
    "Jazz" -> "Jazz"
    "Vocal" -> "Voz"
    "Bass" -> "Graves"
    "Treble" -> "Agudos"
    else -> "Plano"
}

@Composable
private fun PresetChip(
    label: String,
    active: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .playbackScale(active)
            .clip(RoundedCornerShape(5.dp))
            .background(
                if (active) MaterialTheme.colorScheme.primary
                else MaterialTheme.colorScheme.surfaceContainerHigh,
            )
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 7.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = when {
                !enabled -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f)
                active -> MaterialTheme.colorScheme.onPrimary
                else -> MaterialTheme.colorScheme.onSurface
            },
        )
    }
}

@Composable
private fun EqCurve(bands: List<Float>) {
    val accent = MaterialTheme.colorScheme.primary
    val grid = MaterialTheme.colorScheme.outlineVariant
    Canvas(
        modifier = Modifier
            .fillMaxWidth()
            .height(86.dp)
            .clip(RoundedCornerShape(6.dp))
            .background(MaterialTheme.colorScheme.surfaceContainerHigh),
    ) {
        val pad = 10.dp.toPx()
        val usableW = size.width - pad * 2
        val usableH = size.height - pad * 2
        drawLine(grid, Offset(0f, size.height / 2), Offset(size.width, size.height / 2), 1.dp.toPx())
        if (bands.isEmpty()) return@Canvas
        val points = bands.mapIndexed { index, gain ->
            val x = pad + usableW * index / (bands.size - 1).coerceAtLeast(1)
            val y = pad + usableH * (0.5f - gain / 24f)
            Offset(x, y)
        }
        for (i in 0 until points.lastIndex) {
            drawLine(accent, points[i], points[i + 1], 2.dp.toPx(), StrokeCap.Round)
        }
        points.forEach { drawCircle(accent, 3.dp.toPx(), it) }
    }
}

@Composable
private fun VerticalFader(
    value: Float,
    label: String,
    enabled: Boolean,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit,
) {
    val accent = MaterialTheme.colorScheme.primary
    val muted = MaterialTheme.colorScheme.outlineVariant
    val trackColor = MaterialTheme.colorScheme.surfaceContainerHighest
    var heightPx by remember { mutableFloatStateOf(1f) }
    val clamped = clampBandGain(value)

    fun gainFor(y: Float): Float {
        val fraction = 1f - (y / heightPx).coerceIn(0f, 1f)
        return clampBandGain(-12f + fraction * 24f)
    }

    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .width(34.dp)
            .semantics {
                contentDescription = "$label hercios"
                stateDescription = "${clamped.roundToInt()} dB"
                progressBarRangeInfo = ProgressBarRangeInfo(clamped, -12f..12f)
                setProgress { target ->
                    if (!enabled) false else {
                        onValueChange(clampBandGain(target))
                        onValueChangeFinished()
                        true
                    }
                }
            },
    ) {
        Text(
            text = if (abs(clamped) < 0.5f) "0" else "${clamped.roundToInt()}",
            style = MaterialTheme.typography.labelSmall,
            color = if (enabled) MaterialTheme.colorScheme.onSurfaceVariant
            else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.4f),
            modifier = Modifier.height(18.dp),
        )
        Canvas(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .onSizeChanged { heightPx = it.height.toFloat().coerceAtLeast(1f) }
                .pointerInput(enabled) {
                    if (!enabled) return@pointerInput
                    detectDragGestures(
                        onDragStart = { onValueChange(gainFor(it.y)) },
                        onDragEnd = onValueChangeFinished,
                        onDragCancel = onValueChangeFinished,
                    ) { change, _ ->
                        onValueChange(gainFor(change.position.y))
                    }
                }
                .pointerInput(enabled) {
                    if (!enabled) return@pointerInput
                    detectTapGestures(
                        onTap = {
                            onValueChange(gainFor(it.y))
                            onValueChangeFinished()
                        },
                    )
                },
        ) {
            val centerX = size.width / 2
            val centerY = size.height / 2
            drawLine(trackColor, Offset(centerX, 0f), Offset(centerX, size.height), 6.dp.toPx(), StrokeCap.Round)
            drawLine(muted, Offset(0f, centerY), Offset(size.width, centerY), 1.dp.toPx())
            val fraction = (clamped + 12f) / 24f
            val thumbY = size.height * (1f - fraction)
            drawLine(
                color = if (enabled) accent else muted,
                start = Offset(centerX, centerY),
                end = Offset(centerX, thumbY),
                strokeWidth = 4.dp.toPx(),
                cap = StrokeCap.Round,
            )
            drawLine(
                color = if (enabled) accent else muted,
                start = Offset(centerX - 9.dp.toPx(), thumbY),
                end = Offset(centerX + 9.dp.toPx(), thumbY),
                strokeWidth = 3.dp.toPx(),
                cap = StrokeCap.Round,
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            fontSize = 9.sp,
            modifier = Modifier.padding(top = 4.dp),
        )
    }
}
