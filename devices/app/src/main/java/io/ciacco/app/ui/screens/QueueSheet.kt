package io.ciacco.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.AllInclusive
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Bedtime
import androidx.compose.material.icons.rounded.Block
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteSweep
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.SleepTimer
import io.ciacco.app.core.Track
import io.ciacco.app.core.audioFrequencies
import io.ciacco.app.core.clampBandGain
import io.ciacco.app.core.formatDuration
import io.ciacco.app.ui.components.CiaccoBadge
import io.ciacco.app.ui.components.CiaccoBottomSheet
import io.ciacco.app.ui.components.CiaccoDivider
import io.ciacco.app.ui.components.CiaccoEmptyState
import io.ciacco.app.ui.components.CiaccoFilterChip
import io.ciacco.app.ui.components.CiaccoGhostButton
import io.ciacco.app.ui.components.CiaccoGlassIconButton
import io.ciacco.app.ui.components.CiaccoPrimaryButton
import io.ciacco.app.ui.components.GlassCard
import io.ciacco.app.ui.components.LocalAddToPlaylist
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.components.TrackRow
import io.ciacco.app.core.matchingQueueIndex
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import kotlinx.coroutines.launch

@Composable
fun QueueSheet(onDismiss: () -> Unit) {
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()

    val queue by repository.queue.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val summary = remember(queue, settings.infiniteQueue) {
        summarizeQueueOrigin(queue, settings.infiniteQueue)
    }

    val selectedIndex = remember(player.queueEntryId, player.queueIndex, player.trackId, queue) {
        matchingQueueIndex(player, queue)
    }
    var saveDialogOpen by remember { mutableStateOf(false) }

    CiaccoBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.action_queue),
    ) {
        // Infinite Queue / Radio origin header strip (borderless tonal surface)
        GlassCard(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            cornerRadius = tokens.radii.md,
            containerColor = tokens.surface2,
            borderColor = Color.Transparent,
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    imageVector = Icons.Rounded.AllInclusive,
                    contentDescription = null,
                    tint = if (settings.infiniteQueue) bloom.accent else tokens.inkSecondary,
                    modifier = Modifier.size(20.dp),
                )
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        text = "Cola infinita",
                        style = MaterialTheme.typography.titleSmall,
                        color = tokens.ink,
                    )
                    Text(
                        text = summary.label ?: "Se detiene al terminar la lista",
                        style = CiaccoType.trackMeta,
                        color = tokens.inkSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Switch(
                    checked = settings.infiniteQueue,
                    onCheckedChange = { enabled ->
                        scope.launch {
                            repository.setInfiniteQueue(enabled)
                                .onFailure { repository.notify(it.message ?: "No se guardó la preferencia") }
                        }
                    },
                )
            }
        }

        if (queue.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = pluralTracks(queue.size),
                    style = CiaccoType.timecode,
                    color = tokens.inkSecondary,
                    modifier = Modifier.padding(start = 6.dp),
                )
                Spacer(Modifier.weight(1f))
                CiaccoGhostButton(
                    label = "Guardar",
                    icon = Icons.Rounded.Save,
                    onClick = { saveDialogOpen = true },
                    contentColor = bloom.accent,
                )
                CiaccoGhostButton(
                    label = "Vaciar",
                    icon = Icons.Rounded.DeleteSweep,
                    onClick = repository::clearQueueExceptCurrent,
                    contentColor = tokens.inkSecondary,
                )
            }
        }

        if (queue.isEmpty()) {
            CiaccoEmptyState(
                icon = Icons.Rounded.QueueMusic,
                title = stringResource(R.string.empty_queue),
                body = stringResource(R.string.queue_empty_hint),
            )
        } else {
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 460.dp),
                contentPadding = PaddingValues(start = 10.dp, end = 10.dp, top = 4.dp, bottom = 24.dp),
            ) {
                itemsIndexed(
                    items = queue,
                    key = { index, item -> item.entryId ?: "${item.trackId}:$index" },
                    contentType = { _, _ -> "queue_item" },
                ) { index, item ->
                    val isCurrent = index == selectedIndex
                    val previousEntryId = queue.getOrNull(index - 1)?.entryId
                    val nextEntryId = queue.getOrNull(index + 1)?.entryId
                    val badge = when {
                        item.autoAdded && item.isRemote -> "Radio · Net"
                        item.autoAdded -> "Auto"
                        item.isRemote -> "Stream"
                        else -> null
                    }
                    TrackRow(
                        title = item.title.ifBlank { "Pista" },
                        subtitle = item.artist.ifBlank { item.album },
                        artworkId = item.artworkId,
                        artworkUrl = item.artworkUrl,
                        durationMs = item.durationMs,
                        active = isCurrent,
                        playing = isCurrent && player.playing,
                        badge = badge,
                        onClick = { repository.playQueueIndex(index, item.entryId) },
                        trailing = {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                if (index > 0) {
                                    CiaccoGlassIconButton(
                                        icon = Icons.Rounded.ArrowUpward,
                                        contentDescription = stringResource(R.string.action_move_up),
                                        onClick = { repository.moveQueueEntry(index, index - 1, item.entryId, previousEntryId) },
                                        size = 38.dp,
                                        iconSize = 17.dp,
                                        showSurface = false,
                                        tint = tokens.inkSecondary,
                                    )
                                }
                                if (index < queue.lastIndex) {
                                    CiaccoGlassIconButton(
                                        icon = Icons.Rounded.ArrowDownward,
                                        contentDescription = stringResource(R.string.action_move_down),
                                        onClick = { repository.moveQueueEntry(index, index + 1, item.entryId, nextEntryId) },
                                        size = 38.dp,
                                        iconSize = 17.dp,
                                        showSurface = false,
                                        tint = tokens.inkSecondary,
                                    )
                                }
                                CiaccoGlassIconButton(
                                    icon = Icons.Rounded.Close,
                                    contentDescription = stringResource(R.string.action_remove),
                                    onClick = { repository.removeQueueEntry(index, item.entryId) },
                                    size = 38.dp,
                                    iconSize = 17.dp,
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

    if (saveDialogOpen) {
        var name by remember { mutableStateOf("Cola guardada") }
        AlertDialog(
            onDismissRequest = { saveDialogOpen = false },
            title = { Text("Guardar cola como lista") },
            text = {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(stringResource(R.string.playlist_name_hint)) },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    enabled = name.isNotBlank(),
                    onClick = {
                        val trimmed = name.trim()
                        saveDialogOpen = false
                        scope.launch {
                            repository.saveQueuePlaylist(trimmed)
                                .onSuccess { repository.notify("Lista «$trimmed» guardada") }
                                .onFailure { repository.notify(it.message ?: "No se pudo guardar la cola") }
                        }
                    },
                ) {
                    Text(stringResource(R.string.action_save))
                }
            },
            dismissButton = {
                TextButton(onClick = { saveDialogOpen = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
}

@Composable
fun EqualizerSheet(onDismiss: () -> Unit) {
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val eq = settings.eq
    val frequencies = remember { audioFrequencies() }

    val eqListState = rememberLazyListState()

    CiaccoBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.action_equalizer),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(
                        text = stringResource(R.string.eq_enable),
                        style = MaterialTheme.typography.titleSmall,
                        color = tokens.ink,
                    )
                    Text(
                        text = stringResource(R.string.eq_bands_hint),
                        style = CiaccoType.trackMeta,
                        color = tokens.inkSecondary,
                    )
                }
                Switch(
                    checked = eq.enabled,
                    onCheckedChange = { enabled ->
                        scope.launch { repository.setEqualizer(eq.copy(enabled = enabled)) }
                    },
                )
            }

            // Preset chips
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                EQ_PRESETS.forEach { preset ->
                    CiaccoFilterChip(
                        label = preset.label,
                        selected = eq.preset.equals(preset.id, ignoreCase = true),
                        onClick = {
                            scope.launch {
                                repository.setEqualizer(
                                    eq.copy(enabled = true, preset = preset.id, bands = preset.bands),
                                )
                            }
                        },
                    )
                }
            }

            // 10-band sliders with soft top/bottom edge fade so bands like 1k never clip harshly
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 312.dp),
            ) {
                LazyColumn(
                    state = eqListState,
                    modifier = Modifier.fillMaxWidth(),
                    contentPadding = PaddingValues(top = 4.dp, bottom = 28.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    itemsIndexed(
                        items = frequencies,
                        key = { _, freq -> "eq:$freq" },
                        contentType = { _, _ -> "eq_band" },
                    ) { index, freq ->
                        val gain = eq.bands.getOrElse(index) { 0f }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = freq,
                                style = CiaccoType.timecode,
                                color = if (eq.enabled) tokens.ink else tokens.inkSecondary,
                                modifier = Modifier.width(42.dp),
                            )
                            Slider(
                                value = gain,
                                onValueChange = { next ->
                                    val updated = eq.bands.toMutableList()
                                    while (updated.size < 10) updated.add(0f)
                                    updated[index] = clampBandGain(next)
                                    scope.launch {
                                        repository.setEqualizer(
                                            eq.copy(enabled = true, preset = "Custom", bands = updated),
                                        )
                                    }
                                },
                                valueRange = -12f..12f,
                                enabled = eq.enabled,
                                colors = SliderDefaults.colors(
                                    thumbColor = bloom.accent,
                                    activeTrackColor = bloom.accent,
                                    inactiveTrackColor = tokens.surfaceHighest,
                                ),
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = "${if (gain >= 0f) "+" else ""}${gain.toInt()} dB",
                                style = CiaccoType.timecode,
                                color = tokens.inkSecondary,
                                textAlign = TextAlign.End,
                                modifier = Modifier.width(50.dp),
                            )
                        }
                    }
                }
                if (eqListState.canScrollBackward) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopCenter)
                            .fillMaxWidth()
                            .height(20.dp)
                            .background(
                                Brush.verticalGradient(
                                    listOf(tokens.surface1, Color.Transparent),
                                ),
                            ),
                    )
                }
                if (eqListState.canScrollForward) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .height(28.dp)
                            .background(
                                Brush.verticalGradient(
                                    listOf(Color.Transparent, tokens.surface1),
                                ),
                            ),
                    )
                }
            }

            CiaccoDivider()

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Loudness adaptativo",
                    style = MaterialTheme.typography.bodyMedium,
                    color = tokens.ink,
                    modifier = Modifier.weight(1f),
                )
                Switch(
                    checked = eq.loudness,
                    onCheckedChange = { loudness ->
                        scope.launch { repository.setEqualizer(eq.copy(loudness = loudness)) }
                    },
                )
            }
        }
    }
}

@Composable
fun SleepTimerSheet(onDismiss: () -> Unit) {
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val player by repository.player.collectAsStateWithLifecycle()

    val options = listOf(
        SleepTimer.Off to stringResource(R.string.sleep_off),
        SleepTimer.EndOfTrack to stringResource(R.string.sleep_end_of_track),
        SleepTimer.Minutes(15) to stringResource(R.string.sleep_15),
        SleepTimer.Minutes(30) to stringResource(R.string.sleep_30),
        SleepTimer.Minutes(45) to stringResource(R.string.sleep_45),
        SleepTimer.Minutes(60) to stringResource(R.string.sleep_60),
        SleepTimer.Minutes(90) to "90 minutos",
    )

    CiaccoBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.action_sleep_timer),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            player.sleepTimerRemainingSec?.takeIf { it > 0 }?.let { sec ->
                GlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    cornerRadius = tokens.radii.md,
                    containerColor = bloom.primary.copy(alpha = 0.14f),
                    borderColor = bloom.accent.copy(alpha = 0.3f),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            Icons.Rounded.Bedtime,
                            contentDescription = null,
                            tint = bloom.accent,
                            modifier = Modifier.size(20.dp),
                        )
                        Spacer(Modifier.width(10.dp))
                        Text(
                            text = "Se detendrá en ${formatDuration(sec * 1000L)}",
                            style = CiaccoType.statNumber,
                            color = tokens.ink,
                        )
                    }
                }
            }

            options.forEach { (timer, label) ->
                val selected = player.sleepTimer == timer
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(tokens.radii.md))
                        .background(if (selected) bloom.accent.copy(alpha = 0.16f) else tokens.surface2)
                        .clickable {
                            repository.setSleepTimer(timer)
                            onDismiss()
                        }
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.bodyLarge,
                        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                        color = if (selected) bloom.accent else tokens.ink,
                        modifier = Modifier.weight(1f),
                    )
                    if (selected) {
                        Icon(
                            Icons.Rounded.Check,
                            contentDescription = null,
                            tint = bloom.accent,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun AddToPlaylistSheet(
    tracks: List<Track>,
    onDismiss: () -> Unit,
) {
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()
    val library by repository.library.collectAsStateWithLifecycle()
    var newName by remember { mutableStateOf("") }

    CiaccoBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.action_add_to_playlist),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    label = { Text("Nueva playlist") },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.weight(1f),
                )
                CiaccoPrimaryButton(
                    label = "Crear",
                    enabled = newName.isNotBlank(),
                    onClick = {
                        val trimmed = newName.trim()
                        scope.launch {
                            repository.createPlaylist(trimmed, tracks.map(Track::path))
                                .onSuccess {
                                    repository.notify("Añadida a «$trimmed»")
                                    onDismiss()
                                }
                                .onFailure { repository.notify(it.message ?: "No se pudo crear") }
                        }
                    },
                )
            }

            if (library.customPlaylists.isEmpty()) {
                Text(
                    text = stringResource(R.string.playlist_empty_hint),
                    style = MaterialTheme.typography.bodySmall,
                    color = tokens.inkSecondary,
                    modifier = Modifier.padding(vertical = 12.dp),
                )
            } else {
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 320.dp),
                    contentPadding = PaddingValues(bottom = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    itemsIndexed(
                        items = library.customPlaylists,
                        key = { _, p -> p.id },
                        contentType = { _, _ -> "playlist_pick" },
                    ) { _, playlist ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(tokens.radii.md))
                                .background(tokens.surface2)
                                .clickable {
                                    scope.launch {
                                        val nextPaths = (playlist.trackPaths + tracks.map(Track::path)).distinct()
                                        repository.setPlaylistTracks(playlist, nextPaths)
                                            .onSuccess {
                                                repository.notify("Añadida a «${playlist.name}»")
                                                onDismiss()
                                            }
                                            .onFailure { repository.notify(it.message ?: "Error al añadir") }
                                    }
                                }
                                .padding(horizontal = 14.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                Icons.Rounded.PlaylistAdd,
                                contentDescription = null,
                                tint = bloom.accent,
                                modifier = Modifier.size(20.dp),
                            )
                            Spacer(Modifier.width(12.dp))
                            Column(Modifier.weight(1f)) {
                                Text(
                                    text = playlist.name,
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = tokens.ink,
                                )
                                Text(
                                    text = pluralTracks(playlist.trackPaths.size),
                                    style = CiaccoType.trackMeta,
                                    color = tokens.inkSecondary,
                                )
                            }
                            CiaccoBadge(label = "+${tracks.size}")
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun TrackContextSheet(
    track: Track,
    onDismiss: () -> Unit,
    onOpenArtist: (() -> Unit)? = null,
    onOpenAlbum: (() -> Unit)? = null,
    onRemoveFromPlaylist: (() -> Unit)? = null,
) {
    val repository = LocalRepository.current
    val addToPlaylist = LocalAddToPlaylist.current
    val tokens = CiaccoTheme.tokens
    val scope = rememberCoroutineScope()

    CiaccoBottomSheet(
        onDismiss = onDismiss,
        title = track.title,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = formatTrackMeta(track),
                style = CiaccoType.trackMeta,
                color = tokens.inkSecondary,
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
            )
            CiaccoDivider(Modifier.padding(vertical = 6.dp))

            SheetActionRow(
                icon = Icons.Rounded.PlayArrow,
                label = "Reproducir (radio infinita)",
                onClick = {
                    repository.playLocalStation(track.id)
                    onDismiss()
                },
            )
            SheetActionRow(
                icon = Icons.Rounded.QueueMusic,
                label = stringResource(R.string.action_add_to_queue),
                onClick = {
                    repository.enqueue(listOf(track.id))
                    repository.notify("Añadida a la cola")
                    onDismiss()
                },
            )
            SheetActionRow(
                icon = Icons.Rounded.PlaylistAdd,
                label = stringResource(R.string.action_add_to_playlist),
                onClick = {
                    onDismiss()
                    addToPlaylist(track)
                },
            )
            SheetActionRow(
                icon = if (track.love > 0) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                label = if (track.love > 0) stringResource(R.string.action_unlove) else stringResource(R.string.action_love),
                tint = if (track.love > 0) tokens.love else tokens.ink,
                onClick = {
                    repository.setLove(track)
                    onDismiss()
                },
            )
            SheetActionRow(
                icon = Icons.Rounded.Block,
                label = "No me gusta (ocultar en radio)",
                tint = tokens.dislike,
                onClick = {
                    scope.launch {
                        repository.dislikeLocalTrack(track)
                            .onSuccess { repository.notify("Omitida en recomendaciones") }
                            .onFailure { repository.notify(it.message ?: "Error al marcar") }
                    }
                    onDismiss()
                },
            )
            if (onOpenArtist != null) {
                SheetActionRow(
                    icon = Icons.Rounded.Person,
                    label = stringResource(R.string.action_artist),
                    onClick = onOpenArtist,
                )
            }
            if (onOpenAlbum != null) {
                SheetActionRow(
                    icon = Icons.Rounded.Album,
                    label = "Abrir álbum",
                    onClick = onOpenAlbum,
                )
            }
            if (onRemoveFromPlaylist != null) {
                SheetActionRow(
                    icon = Icons.Rounded.Close,
                    label = stringResource(R.string.action_remove_from_playlist),
                    tint = tokens.error,
                    onClick = {
                        onRemoveFromPlaylist()
                        onDismiss()
                    },
                )
            }
        }
    }
}

@Composable
private fun SheetActionRow(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    tint: androidx.compose.ui.graphics.Color = CiaccoTheme.tokens.ink,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(CiaccoTheme.tokens.radii.md))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
        Spacer(Modifier.width(14.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge,
            color = tint,
        )
    }
}
