package io.ciacco.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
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
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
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
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.LyricWord
import io.ciacco.app.core.LyricsResult
import io.ciacco.app.core.Track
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
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val progress by repository.progress.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val prefs = repository.prefs
    val scope = rememberCoroutineScope()

    val track = remember(library.tracks, player.trackId) {
        library.tracks.firstOrNull { it.id == player.trackId }
    }
    var lyrics by remember(track?.id) { mutableStateOf(LyricsResult.EMPTY) }
    var loading by remember(track?.id) { mutableStateOf(track != null) }
    var error by remember(track?.id) { mutableStateOf<String?>(null) }
    var editing by rememberSaveable(startInStudio) { mutableStateOf(startInStudio) }
    var draft by remember { mutableStateOf("") }
    var menuOpen by remember { mutableStateOf(false) }
    var following by rememberSaveable { mutableStateOf(true) }
    var fontSp by remember { mutableStateOf(prefs.lyricsFontSp) }
    var highContrast by remember { mutableStateOf(prefs.lyricsHighContrast) }
    var reloadToken by remember { mutableStateOf(0) }
    var forceNext by remember { mutableStateOf(false) }
    val reducedMotion = LocalReducedMotion.current
    val listState = rememberLazyListState()

    DisposableEffect(Unit) {
        repository.setNowPlayingVisible(true)
        onDispose { repository.setNowPlayingVisible(false) }
    }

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

    LaunchedEffect(lyrics, editing) {
        if (!editing) draft = reconstructLrc(lyrics)
    }

    val position = if (progress.trackId != null && progress.trackId == track?.id) {
        progress.positionMs
    } else {
        player.positionMs
    }
    val activeIndex = remember(lyrics, position) {
        if (!lyrics.isSynced || lyrics.lines.isEmpty()) -1
        else lyrics.lines.indexOfLast { it.timeMs <= position }
    }
    LaunchedEffect(activeIndex, following, editing) {
        if (!editing && following && activeIndex >= 0) {
            if (reducedMotion) listState.scrollToItem(activeIndex) else listState.animateScrollToItem(activeIndex)
        }
    }

    BackHandler(enabled = editing) { editing = false }

    Column(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background),
    ) {
        CiaccoTopBar(
            title = stringResource(R.string.action_lyrics),
            onBack = {
                if (editing) editing = false else onBack()
            },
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
                Box {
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
                                    draft = reconstructLrc(lyrics)
                                    editing = true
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

        track?.let {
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
            editing -> StudioEditor(
                draft = draft,
                onDraftChange = { draft = it },
                title = track.title,
                hasWordTiming = lyrics.hasWordTiming,
                onCancel = { editing = false },
                onSave = { text ->
                    scope.launch {
                        repository.saveLyrics(track.id, text)
                            .onSuccess {
                                repository.notify("Letra guardada")
                                editing = false
                                forceNext = false
                                reloadToken++
                            }
                            .onFailure {
                                repository.notify(it.message ?: "No se pudo guardar la letra")
                            }
                    }
                },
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
                    draft = ""
                    editing = true
                },
            )
            lyrics.isSynced && lyrics.lines.isNotEmpty() -> LazyColumn(
                state = listState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 26.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                itemsIndexed(lyrics.lines, key = { index, line -> "$index-${line.timeMs}" }) { index, line ->
                    val active = index == activeIndex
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
                                positionMs = position,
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
                            .playbackScale(active)
                            .clickable { repository.seek(line.timeMs) }
                            .padding(vertical = 3.dp),
                    )
                }
                item {
                    Spacer(Modifier.height(80.dp))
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
            TextButton(onClick = onCancel) { Text(stringResource(R.string.action_cancel)) }
            TextButton(onClick = { onSave(draft) }) { Text(stringResource(R.string.action_save)) }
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

private fun reconstructLrc(lyrics: LyricsResult): String =
    if (lyrics.lines.isNotEmpty()) {
        lyrics.lines.joinToString("\n") { "${lrcTime(it.timeMs)}${it.text}" }
    } else {
        lyrics.text
    }

private fun lrcTime(ms: Long): String {
    val safe = ms.coerceAtLeast(0)
    val minutes = safe / 60_000
    val seconds = (safe % 60_000) / 1_000
    val centis = (safe % 1_000) / 10
    return String.format(Locale.ROOT, "[%02d:%02d.%02d]", minutes, seconds, centis)
}
