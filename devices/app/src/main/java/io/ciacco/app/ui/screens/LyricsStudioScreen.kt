package io.ciacco.app.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Lyrics
import androidx.compose.material.icons.rounded.Schedule
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material3.AlertDialog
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.LyricsResult
import io.ciacco.app.sync.SyncForegroundService
import io.ciacco.app.ui.components.CiaccoEmptyState
import io.ciacco.app.ui.components.CiaccoHeader
import io.ciacco.app.ui.components.CiaccoLoadingState
import io.ciacco.app.ui.components.CiaccoPrimaryButton
import io.ciacco.app.ui.components.CiaccoTonalButton
import io.ciacco.app.ui.components.GlassCard
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.theme.CiaccoTheme
import kotlinx.coroutines.launch

@Composable
fun LyricsStudioScreen(onBack: () -> Unit) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()

    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val progress by repository.progress.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()

    // Pin the editor to the song that opened Studio even if playback advances.
    val rawPinnedId = rememberSaveable { player.trackId ?: -1L }
    val pinnedId = rawPinnedId.takeIf { it > 0L }
    val track = remember(library.tracks, pinnedId) {
        library.tracks.firstOrNull { it.id == pinnedId }
    }

    var lyrics by remember(pinnedId) { mutableStateOf(LyricsResult.EMPTY) }
    var loading by remember(pinnedId) { mutableStateOf(track != null) }
    var draft by rememberSaveable(pinnedId) { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }
    var discardOpen by remember { mutableStateOf(false) }

    val initialText = remember(lyrics) { reconstructLrc(lyrics) }
    val currentText = draft ?: initialText
    val changed = draft != null && draft != initialText

    LaunchedEffect(track?.id) {
        val t = track ?: run {
            loading = false
            return@LaunchedEffect
        }
        loading = true
        repository.lyrics(t.id, force = false).onSuccess { lyrics = it }
        loading = false
    }

    fun requestExit() {
        if (saving) return
        if (changed) discardOpen = true else onBack()
    }

    BackHandler(enabled = changed && !saving) { requestExit() }

    if (discardOpen) {
        AlertDialog(
            onDismissRequest = { discardOpen = false },
            title = { Text("¿Descartar los cambios?") },
            text = { Text("La letra que editaste aún no se ha guardado.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        discardOpen = false
                        onBack()
                    },
                ) { Text("Descartar", color = tokens.error) }
            },
            dismissButton = {
                TextButton(onClick = { discardOpen = false }) { Text("Seguir editando") }
            },
        )
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .imePadding()
            .navigationBarsPadding(),
    ) {
        CiaccoHeader(
            title = stringResource(R.string.action_lyrics_studio),
            subtitle = track?.let { "${it.title} · ${it.artistLine}" },
            onBack = ::requestExit,
        )

        when {
            track == null -> CiaccoEmptyState(
                icon = Icons.Rounded.Lyrics,
                title = stringResource(R.string.no_track),
                body = "Reproduce una pista antes de abrir Lyrics Studio.",
                actionLabel = stringResource(R.string.action_back),
                onAction = onBack,
            )

            loading -> CiaccoLoadingState(label = "Preparando editor…")

            else -> Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (lyrics.hasWordTiming) {
                    GlassCard(
                        modifier = Modifier.fillMaxWidth(),
                        cornerRadius = tokens.radii.md,
                        containerColor = tokens.warning.copy(alpha = 0.12f),
                        borderColor = tokens.warning.copy(alpha = 0.3f),
                    ) {
                        Text(
                            text = "Esta letra tenía tiempos por palabra. Guardar desde el móvil conserva los tiempos de línea; puedes realinear en el PC por LAN.",
                            style = MaterialTheme.typography.bodySmall,
                            color = tokens.inkSecondary,
                            modifier = Modifier.padding(12.dp),
                        )
                    }
                }

                // Toolbar: Insert live timestamp + Delegate to Desktop PC
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val livePos = if (progress.trackId == track.id) progress.positionMs else player.positionMs
                    CiaccoTonalButton(
                        label = "+ ${formatLrcTimestamp(livePos)}",
                        icon = Icons.Rounded.Schedule,
                        onClick = { draft = insertLrcTimestampLine(currentText, livePos) },
                    )
                    if (pairing != null) {
                        CiaccoTonalButton(
                            label = "Alinear en PC",
                            icon = Icons.Rounded.Sync,
                            contentColor = bloom.accent,
                            onClick = {
                                SyncForegroundService.delegate(
                                    context,
                                    "align",
                                    track.id,
                                    track.title,
                                )
                                repository.notify("Alineado delegado al PC")
                            },
                        )
                    }
                }

                OutlinedTextField(
                    value = currentText,
                    onValueChange = { draft = it },
                    readOnly = saving,
                    placeholder = {
                        Text("[00:12.00]Primera línea\n[00:16.50]Segunda línea")
                    },
                    textStyle = MaterialTheme.typography.bodyMedium.copy(
                        fontFamily = FontFamily.Monospace,
                        fontSize = 13.5.sp,
                        lineHeight = 20.sp,
                        color = tokens.ink,
                    ),
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                )

                Text(
                    text = "Se guarda en formato LRC en la base local del teléfono; no altera el archivo de audio.",
                    style = MaterialTheme.typography.bodySmall,
                    color = tokens.inkSecondary,
                )

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    CiaccoTonalButton(
                        label = stringResource(R.string.action_cancel),
                        enabled = !saving,
                        onClick = ::requestExit,
                        modifier = Modifier.weight(1f),
                    )
                    CiaccoPrimaryButton(
                        label = if (saving) "Guardando…" else stringResource(R.string.action_save),
                        enabled = changed && !saving && currentText.isNotBlank(),
                        loading = saving,
                        onClick = {
                            if (!saving) {
                                saving = true
                                scope.launch {
                                    repository.saveLyrics(track.id, currentText)
                                        .onSuccess {
                                            repository.notify("Letra guardada")
                                            onBack()
                                        }
                                        .onFailure {
                                            repository.notify(it.message ?: "No se pudo guardar")
                                        }
                                    saving = false
                                }
                            }
                        },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }
}
