package io.ciacco.app.ui

import androidx.activity.compose.BackHandler
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Contrast
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Lyrics
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.LyricWord
import io.ciacco.app.core.LyricsLine
import io.ciacco.app.core.LyricsResult
import io.ciacco.app.core.formatDuration
import io.ciacco.app.sync.SyncForegroundService
import io.ciacco.app.ui.theme.LocalReducedMotion
import java.util.Locale
import kotlinx.coroutines.launch

private const val MIN_FONT_SP = 16
private const val MAX_FONT_SP = 40

@Composable
fun LyricsScreen(
    onBack: () -> Unit,
    startInStudio: Boolean = false,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val settings by repository.settings.collectAsStateWithLifecycle()
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val progress = repository.progress.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val prefs = repository.prefs
    val scope = rememberCoroutineScope()

    // Pin edits to the song that opened Studio. Playback can advance while the keyboard is open.
    var editorTrackId by rememberSaveable { mutableStateOf(if (startInStudio) player.trackId else null) }
    val editing = editorTrackId != null
    val displayedId = editorTrackId ?: player.trackId
    val track = remember(library.tracks, displayedId) {
        library.tracks.firstOrNull { it.id == displayedId }
    }
    var lyrics by remember(track?.id) { mutableStateOf(LyricsResult.EMPTY) }
    var loading by remember(track?.id) { mutableStateOf(track != null) }
    var error by remember(track?.id) { mutableStateOf<String?>(null) }
    var draft by rememberSaveable(displayedId) { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }
    var discardOpen by remember { mutableStateOf(false) }
    val initialText = remember(lyrics) { reconstructLrc(lyrics) }
    fun exitStudio() {
        if (saving) return
        if (draft != null && draft != initialText) {
            discardOpen = true
        } else {
            draft = null
            editorTrackId = null
        }
    }
    var menuOpen by remember { mutableStateOf(false) }
    var following by rememberSaveable(displayedId) { mutableStateOf(true) }
    var fontSp by remember { mutableStateOf(prefs.lyricsFontSp) }
    var highContrast by remember { mutableStateOf(prefs.lyricsHighContrast) }
    var reloadToken by remember { mutableStateOf(0) }
    var forceNext by remember { mutableStateOf(false) }
    val reducedMotion = LocalReducedMotion.current || settings.reducedMotion
    val veiled = following && !editing && !highContrast && !reducedMotion && !settings.liteMode &&
        settings.bloomIntensity != "off"
    val colors = MaterialTheme.colorScheme
    val wash = remember(colors.background, colors.primary, colors.surface, veiled) {
        Brush.verticalGradient(
            if (veiled) listOf(
                androidx.compose.ui.graphics.lerp(colors.background, colors.primary, 0.13f),
                colors.background,
                androidx.compose.ui.graphics.lerp(colors.background, colors.surface, 0.65f),
            ) else listOf(colors.background, colors.background),
        )
    }
    val listState = key(displayedId) { rememberLazyListState() }
    val dragged by listState.interactionSource.collectIsDraggedAsState()
    LaunchedEffect(dragged) { if (dragged) following = false }

    LaunchedEffect(track?.id, reloadToken) {
        val current = track
        if (current == null) {
            loading = false
            return@LaunchedEffect
        }
        loading = true
        error = null
        val force = forceNext
        forceNext = false
        repository.lyrics(current.id, force)
            .onSuccess { lyrics = it }
            .onFailure {
                lyrics = LyricsResult.EMPTY
                error = it.message ?: "No se pudieron cargar las letras"
            }
        loading = false
    }

    val position by remember(progress, displayedId, player.positionMs) {
        derivedStateOf {
            val live = progress.value
            if (live.trackId != null && live.trackId == displayedId) live.positionMs else player.positionMs
        }
    }
    val timeline = remember(lyrics) { LyricTimeline(lyrics.lines) }
    val activeIndex by remember(timeline, editing, lyrics.isSynced, displayedId, player.positionMs) {
        derivedStateOf { if (editing || !lyrics.isSynced) -1 else timeline.activeAt(position) }
    }
    LaunchedEffect(activeIndex, following, editing, reducedMotion) {
        if (!editing && following && activeIndex >= 0) {
            val offset = -listState.layoutInfo.viewportSize.height / 5
            if (reducedMotion) listState.scrollToItem(activeIndex, offset)
            else listState.animateScrollToItem(activeIndex, offset)
        }
    }

    BackHandler(enabled = editing) { exitStudio() }
    if (discardOpen) {
        AlertDialog(
            onDismissRequest = { discardOpen = false },
            title = { Text("¿Descartar los cambios?") },
            text = { Text("La letra que editaste aún no se ha guardado.") },
            confirmButton = {
                TextButton(onClick = {
                    discardOpen = false
                    draft = null
                    editorTrackId = null
                }) { Text("Descartar") }
            },
            dismissButton = {
                TextButton(onClick = { discardOpen = false }) { Text("Seguir editando") }
            },
        )
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(wash)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        CiaccoTopBar(
            title = stringResource(if (editing) R.string.action_lyrics_studio else R.string.action_lyrics),
            onBack = { if (editing) exitStudio() else onBack() },
            actions = {
                if (!editing) {
                    IconButton(
                        enabled = fontSp > MIN_FONT_SP,
                        onClick = {
                            fontSp = (fontSp - 2).coerceAtLeast(MIN_FONT_SP)
                            prefs.lyricsFontSp = fontSp
                        },
                    ) {
                        Icon(
                            Icons.Rounded.Remove,
                            contentDescription = stringResource(R.string.lyrics_size_decrease),
                        )
                    }
                    IconButton(
                        enabled = fontSp < MAX_FONT_SP,
                        onClick = {
                            fontSp = (fontSp + 2).coerceAtMost(MAX_FONT_SP)
                            prefs.lyricsFontSp = fontSp
                        },
                    ) {
                        Icon(
                            Icons.Rounded.Add,
                            contentDescription = stringResource(R.string.lyrics_size_increase),
                        )
                    }
                    IconButton(onClick = {
                        highContrast = !highContrast
                        prefs.lyricsHighContrast = highContrast
                    }) {
                        Icon(
                            Icons.Rounded.Contrast,
                            contentDescription = "Contraste",
                            tint = if (highContrast) MaterialTheme.colorScheme.primary
                            else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                if (!editing) Box {
                    IconButton(onClick = { menuOpen = true }) {
                        Icon(Icons.Rounded.MoreVert, contentDescription = stringResource(R.string.action_more))
                    }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        if (!editing) {
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        if (following) "Dejar de seguir la pista"
                                        else stringResource(R.string.lyrics_follow),
                                    )
                                },
                                onClick = {
                                    menuOpen = false
                                    following = !following
                                },
                            )
                            DropdownMenuItem(
                                text = { Text(stringResource(R.string.action_lyrics_studio)) },
                                leadingIcon = { Icon(Icons.Rounded.Edit, contentDescription = null) },
                                onClick = {
                                    menuOpen = false
                                    draft = null
                                    editorTrackId = track?.id
                                },
                                enabled = track != null,
                            )
                            DropdownMenuItem(
                                text = { Text(stringResource(R.string.action_search_lyrics_online)) },
                                leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                                onClick = {
                                    menuOpen = false
                                    forceNext = true
                                    reloadToken++
                                },
                                enabled = track != null,
                            )
                            if (pairing != null && track != null) {
                                DropdownMenuItem(
                                    text = { Text(stringResource(R.string.action_align_on_pc)) },
                                    leadingIcon = { Icon(Icons.Rounded.Sync, contentDescription = null) },
                                    onClick = {
                                        menuOpen = false
                                        SyncForegroundService.delegate(
                                            context,
                                            "align",
                                            track.id,
                                            track.title,
                                        )
                                    },
                                )
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        }
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_reload)) },
                            onClick = {
                                menuOpen = false
                                reloadToken++
                            },
                        )
                    }
                }
            },
        )

        if (!editing) track?.let {
            Text(
                text = listOf(it.title, it.artistLine).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 20.dp),
            )
            val sourceLabel = when {
                lyrics.hasWordTiming -> "Alineación por palabra"
                lyrics.isSynced -> "Sincronizada por línea"
                lyrics.text.isNotBlank() -> "Letra sin tiempos"
                else -> ""
            }
            if (sourceLabel.isNotBlank()) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp),
                ) {
                    Text(
                        text = sourceLabel,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary,
                    )
                    lyrics.alignmentQuality?.let { quality ->
                        Text(
                            text = " · ${(quality * 100).toInt()}%",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        when {
            track == null -> EmptyPane(
                icon = Icons.Rounded.Lyrics,
                title = stringResource(R.string.no_track),
                body = "Reproduce una pista para ver su letra.",
                actionLabel = stringResource(R.string.action_back),
                onAction = onBack,
            )
            loading -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(26.dp),
                    color = MaterialTheme.colorScheme.primary,
                )
            }
            error != null -> EmptyPane(
                icon = Icons.Rounded.Lyrics,
                title = "No se pudieron cargar las letras",
                body = error.orEmpty(),
                actionLabel = stringResource(R.string.action_retry),
                onAction = { reloadToken++ },
            )
            editing -> StudioEditor(
                draft = draft ?: initialText,
                saving = saving,
                changed = draft != null && draft != initialText,
                onDraftChange = { draft = it },
                title = track.title,
                hasWordTiming = lyrics.hasWordTiming,
                onCancel = { exitStudio() },
                onSave = { text ->
                    if (!saving) scope.launch {
                        saving = true
                        repository.saveLyrics(track.id, text)
                            .onSuccess {
                                repository.notify("Letra guardada")
                                draft = null
                                editorTrackId = null
                                forceNext = false
                                reloadToken++
                            }
                            .onFailure {
                                repository.notify(it.message ?: "No se pudo guardar la letra")
                            }
                        saving = false
                    }
                },
            )
            lyrics.lines.isEmpty() && lyrics.text.isBlank() -> EmptyPane(
                icon = Icons.Rounded.Lyrics,
                title = stringResource(R.string.empty_lyrics),
                body = if (pairing != null) {
                    "Puedes escribirlas aquí o delegar el alineado al PC si el archivo ya tiene letra."
                } else {
                    "Escribe una letra LRC o activa la búsqueda online en Ajustes."
                },
                actionLabel = stringResource(R.string.action_write_lyrics),
                onAction = {
                    draft = null
                    editorTrackId = track.id
                },
            )
            lyrics.isSynced && lyrics.lines.isNotEmpty() -> Column(Modifier.fillMaxSize()) {
                LazyColumn(
                    state = listState,
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    contentPadding = PaddingValues(horizontal = 24.dp, vertical = 26.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    itemsIndexed(lyrics.lines, key = { index, line -> "$index-${line.timeMs}" }) { index, line ->
                        val active = index == activeIndex
                        val blur = lyricVeilRadius(index, activeIndex, veiled && Build.VERSION.SDK_INT >= 31)
                        val shape = RoundedCornerShape(20.dp)
                        val base = if (highContrast) {
                            if (active) MaterialTheme.colorScheme.onSurface
                            else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.72f)
                        } else {
                            if (active) MaterialTheme.colorScheme.onSurface
                            else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.82f)
                        }
                        Text(
                            text = if (line.words.isNotEmpty()) {
                                wordAnnotated(
                                    words = line.words,
                                    positionMs = if (active) position else -1L,
                                    base = base,
                                    lineActive = active,
                                    highContrast = highContrast,
                                    activeColor = MaterialTheme.colorScheme.primary,
                                )
                            } else {
                                AnnotatedString(line.text)
                            },
                            style = MaterialTheme.typography.bodyLarge.copy(
                                fontSize = fontSp.sp,
                                lineHeight = (fontSp * 1.42f).sp,
                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                            ),
                            color = if (line.words.isNotEmpty()) Color.Unspecified else base,
                            textAlign = TextAlign.Start,
                            modifier = Modifier
                                .fillMaxWidth()
                                .then(
                                    if (active && veiled) Modifier
                                        .background(colors.surfaceVariant.copy(alpha = 0.46f), shape)
                                        .border(1.dp, colors.outlineVariant.copy(alpha = 0.56f), shape)
                                    else Modifier,
                                )
                                .semantics { selected = active }
                                .clickable(
                                    role = Role.Button,
                                    onClickLabel = "Ir a ${formatDuration(line.timeMs)}",
                                    onClick = { repository.seek(line.timeMs.coerceAtLeast(0L)) },
                                )
                                .heightIn(min = 48.dp)
                                .padding(horizontal = 12.dp, vertical = 8.dp)
                                .then(if (blur > 0f) Modifier.blur(blur.dp) else Modifier),
                        )
                    }
                    item {
                        Spacer(Modifier.height(80.dp))
                    }
                }
                if (!following && activeIndex >= 0) {
                    FilledTonalButton(
                        onClick = { following = true },
                        modifier = Modifier.align(Alignment.CenterHorizontally)
                            .padding(12.dp).heightIn(min = 48.dp),
                    ) { Text(stringResource(R.string.action_follow)) }
                }
            }
            else -> LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 26.dp),
            ) {
                item {
                    Text(
                        text = lyrics.text,
                        style = MaterialTheme.typography.bodyLarge.copy(
                            fontSize = fontSp.sp,
                            lineHeight = (fontSp * 1.5f).sp,
                        ),
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    Spacer(Modifier.height(80.dp))
                }
            }
        }
    }
}

@Composable
private fun StudioEditor(
    draft: String,
    saving: Boolean,
    changed: Boolean,
    onDraftChange: (String) -> Unit,
    title: String,
    hasWordTiming: Boolean,
    onCancel: () -> Unit,
    onSave: (String) -> Unit,
) {
    Column(
        Modifier
            .fillMaxSize()
            .imePadding()
            .navigationBarsPadding()
            .padding(horizontal = 20.dp, vertical = 10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = "Editor LRC · tiempos [mm:ss.cc]",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            TextButton(onClick = onCancel, enabled = !saving) { Text(stringResource(R.string.action_cancel)) }
            TextButton(
                onClick = { onSave(draft) },
                enabled = changed && !saving && draft.isNotBlank(),
            ) { Text(if (saving) "Guardando…" else stringResource(R.string.action_save)) }
        }
        if (hasWordTiming) {
            Text(
                text = "Esta letra tenía tiempos por palabra. Al guardar desde el móvil se conservan " +
                    "los tiempos de línea; la granularidad por palabra se rehace en el PC.",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(vertical = 8.dp),
            )
        }
        OutlinedTextField(
            value = draft,
            readOnly = saving,
            onValueChange = onDraftChange,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .padding(top = 4.dp),
            textStyle = MaterialTheme.typography.bodyMedium.copy(
                fontFamily = FontFamily.Monospace,
                fontSize = 13.sp,
                lineHeight = 19.sp,
            ),
            placeholder = {
                Text("[00:12.00]Primera línea\n[00:16.50]Segunda línea")
            },
            shape = RoundedCornerShape(6.dp),
        )
        Text(
            text = "Se guarda en la base local del teléfono; no se toca el archivo de audio.",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 8.dp),
        )
    }
}

private fun wordAnnotated(
    words: List<LyricWord>,
    positionMs: Long,
    base: Color,
    lineActive: Boolean,
    highContrast: Boolean,
    activeColor: Color,
): AnnotatedString = buildAnnotatedString {
    words.forEachIndexed { index, word ->
        val end = word.endMs ?: words.getOrNull(index + 1)?.timeMs ?: Long.MAX_VALUE
        val active = lineActive && positionMs >= word.timeMs && positionMs < end
        val style = SpanStyle(
            color = when {
                active -> activeColor
                highContrast -> base
                lineActive -> base.copy(alpha = 0.86f)
                else -> base
            },
            fontWeight = if (active) FontWeight.Bold else FontWeight.Normal,
        )
        withStyle(style) { append(word.text) }
        val next = words.getOrNull(index + 1)?.text
        if (next != null && needsSpace(word.text, next)) append(' ')
    }
}

private fun needsSpace(current: String, next: String): Boolean {
    if (current.isEmpty() || next.isEmpty()) return false
    val last = current.last()
    val first = next.first()
    if (last.isWhitespace() || first.isWhitespace()) return false
    if (first in ",.;:!?)]}") return false
    if (last in "([{") return false
    val cjk = { ch: Char ->
        ch.code in 0x3040..0x30FF || ch.code in 0x3400..0x4DBF ||
            ch.code in 0x4E00..0x9FFF || ch.code in 0xF900..0xFAFF
    }
    return !(cjk(last) || cjk(first))
}

/** At most four small render layers, with no effect on the current verse or manual reading. */
internal fun lyricVeilRadius(index: Int, active: Int, enabled: Boolean): Float =
    if (!enabled || active < 0) 0f else when (index - active) {
        -1, 1 -> 1f
        -2, 2 -> 1.6f
        else -> 0f
    }

/** Inclusive upper bound so a duplicate timestamp activates the last matching line. */
internal class LyricTimeline(private val lines: List<LyricsLine>) {
    private val sorted = (1 until lines.size).all { lines[it - 1].timeMs <= lines[it].timeMs }

    fun activeAt(positionMs: Long): Int {
        if (!sorted) return lines.indexOfLast { it.timeMs <= positionMs }
        var low = 0
        var high = lines.size
        while (low < high) {
            val middle = low + (high - low) / 2
            if (lines[middle].timeMs <= positionMs) low = middle + 1 else high = middle
        }
        return low - 1
    }
}

internal fun reconstructLrc(lyrics: LyricsResult): String =
    if (lyrics.isSynced && lyrics.lines.isNotEmpty()) {
        lyrics.lines.joinToString("\n") { "${lrcTime(it.timeMs)}${it.text}" }
    } else {
        lyrics.text.ifBlank { lyrics.lines.joinToString("\n") { it.text } }
    }

private fun lrcTime(ms: Long): String {
    val safe = ms.coerceAtLeast(0)
    val minutes = safe / 60_000
    val seconds = (safe % 60_000) / 1_000
    val centis = (safe % 1_000) / 10
    return String.format(Locale.ROOT, "[%02d:%02d.%02d]", minutes, seconds, centis)
}
