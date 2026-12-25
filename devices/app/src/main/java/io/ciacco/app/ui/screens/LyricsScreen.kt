package io.ciacco.app.ui.screens

import android.os.Build
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Contrast
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Lyrics
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.LyricsLine
import io.ciacco.app.core.LyricsResult
import io.ciacco.app.core.LyricWord
import io.ciacco.app.core.formatDuration
import io.ciacco.app.core.progressMatchesPlayer
import io.ciacco.app.core.PlaybackRecording
import io.ciacco.app.sync.SyncForegroundService
import io.ciacco.app.ui.components.CiaccoEmptyState
import io.ciacco.app.ui.components.CiaccoLoadingState
import io.ciacco.app.ui.components.CoverBloomBackdrop
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import io.ciacco.app.ui.theme.pressScale
import kotlin.math.abs
import kotlinx.coroutines.isActive

private const val MIN_LYRICS_FONT_SP = 18
private const val MAX_LYRICS_FONT_SP = 40
private const val MAX_BLUR_DISTANCE = 6
private const val SWEEP_FEATHER_FRACTION = 0.28f

private data class DisplayWordSpan(
    val text: String,
    val startMs: Long,
    val endMs: Long,
    val trailingSpace: Boolean,
)

/**
 * Apple Music / SyncedLyrics-inspired full-bleed lyrics stage:
 * - Zero solid top bar or horizontal cut: controls float freely over CoverBloomBackdrop
 *   while an offscreen DstIn feather dissolves lyrics seamlessly at top and bottom.
 * - True vsync-driven (`withFrameNanos`, zero delay) continuous letter-by-letter horizontal
 *   luminance sweep for both word-timed and line-synced lyrics.
 * - Real optical depth blur (`Modifier.blur`, API 31+) capped to visible nearby verses.
 */
@Composable
fun LyricsScreen(
    onBack: () -> Unit,
    onOpenStudio: () -> Unit,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val reducedMotion = CiaccoTheme.reducedMotion
    val prefs = repository.prefs
    val density = LocalDensity.current

    val settings by repository.settings.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val progressState = repository.progress.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()

    val target = player.activePlayback?.lyricsTarget
    val displayedKey = target?.key ?: if (player.hasTrack) "unresolved:${player.queueEntryId ?: player.queueIndex}" else "idle"
    val localTarget = target?.recording as? PlaybackRecording.Local
    val remoteTarget = target?.recording as? PlaybackRecording.Remote
    val remoteOnline = isEffectiveOnline(settings) && settings.downloadLyricsOnline
    val remotePolicy = if (remoteTarget != null) remoteOnline else null

    var lyrics by remember(displayedKey) { mutableStateOf(LyricsResult.EMPTY) }
    var footer by remember(displayedKey) { mutableStateOf("") }
    var loading by remember(displayedKey) { mutableStateOf(target != null) }
    var unresolved by remember(displayedKey) { mutableStateOf(false) }
    var error by remember(displayedKey) { mutableStateOf<String?>(null) }
    var reloadToken by remember(displayedKey) { mutableIntStateOf(0) }
    var forceNext by remember(displayedKey) { mutableStateOf(false) }
    var following by rememberSaveable(displayedKey) { mutableStateOf(true) }
    var fontSp by remember { mutableIntStateOf(prefs.lyricsFontSp.coerceIn(MIN_LYRICS_FONT_SP, MAX_LYRICS_FONT_SP)) }
    var highContrast by remember { mutableStateOf(prefs.lyricsHighContrast) }
    var menuOpen by remember { mutableStateOf(false) }

    val listState = key(displayedKey) { rememberLazyListState() }
    val dragged by listState.interactionSource.collectIsDraggedAsState()
    LaunchedEffect(dragged) { if (dragged) following = false }

    LaunchedEffect(target, displayedKey, reloadToken, remotePolicy) {
        val current = target
        if (current == null) {
            loading = false
            // Authoritative projection and transport arrive in the same snapshot.
            // No independently loaded queue can repair a missing target.
            unresolved = player.hasTrack
            return@LaunchedEffect
        }
        loading = true
        error = null
        footer = ""
        val force = forceNext
        forceNext = false
        // Composition may lag the StateFlow update. Never publish lyrics from
        // an obsolete occurrence, even if the coroutine has not yet cancelled.
        fun isCurrent() = repository.player.value.activePlayback?.lyricsTarget == current
        when (val recording = current.recording) {
            is PlaybackRecording.Local -> repository.lyrics(recording.trackId, force)
                .onSuccess { if (isCurrent()) lyrics = it }
                .onFailure {
                    if (isCurrent()) {
                        lyrics = LyricsResult.EMPTY
                        error = it.message ?: "No se pudieron cargar las letras"
                    }
                }
            is PlaybackRecording.Remote -> {
                if (!remoteOnline) {
                    lyrics = LyricsResult.EMPTY
                } else {
                    repository.pluginLyrics(recording.providerId, recording.remoteId)
                        .onSuccess {
                            if (isCurrent()) {
                                lyrics = it.asLyricsResult()
                                footer = it.footer
                            }
                        }
                        .onFailure {
                            if (isCurrent()) {
                                lyrics = LyricsResult.EMPTY
                                error = "La fuente no pudo proporcionar la letra de esta pista."
                            }
                        }
                }
            }
        }
        if (isCurrent()) loading = false
    }

    val rawLivePos by remember(progressState, displayedKey, player.positionMs, player.trackId, player.queueEntryId) {
        derivedStateOf {
            val live = progressState.value
            if (progressMatchesPlayer(live, player)) live.positionMs else player.positionMs
        }
    }

    // Continuous vsync-locked clock (no delay()!) with soft error correction modeled on SyncedLyrics.qml.
    val smoothClockMs = remember(displayedKey) { mutableLongStateOf(rawLivePos) }
    var anchorPosMs by remember(displayedKey) { mutableLongStateOf(rawLivePos) }
    var anchorFrameNs by remember(displayedKey) { mutableLongStateOf(0L) }
    var ceilingPosMs by remember(displayedKey) { mutableLongStateOf(rawLivePos + 320L) }

    LaunchedEffect(rawLivePos, player.playing, displayedKey) {
        val nowNs = withFrameNanos { it }
        val elapsedMs = if (anchorFrameNs > 0L) ((nowNs - anchorFrameNs) / 1_000_000L).coerceAtLeast(0L) else 0L
        val predicted = (anchorPosMs + elapsedMs).coerceAtMost(ceilingPosMs)
        val errorMs = rawLivePos - predicted
        val shouldSnap = !player.playing || anchorFrameNs == 0L || abs(errorMs) > 380L
        if (shouldSnap) {
            anchorPosMs = rawLivePos
            smoothClockMs.longValue = rawLivePos
        } else {
            // Softly blend toward the player sample so sweep speed never stutters or rewinds.
            val blended = predicted + (errorMs * 0.18f).toLong()
            anchorPosMs = blended
            smoothClockMs.longValue = maxOf(smoothClockMs.longValue, blended)
        }
        ceilingPosMs = rawLivePos + 350L
        anchorFrameNs = nowNs
    }

    val animateSweep = player.playing && lyrics.isSynced && !reducedMotion
    LaunchedEffect(animateSweep, displayedKey) {
        if (!animateSweep) {
            smoothClockMs.longValue = rawLivePos
            return@LaunchedEffect
        }
        while (isActive) {
            val nowNs = withFrameNanos { it }
            if (anchorFrameNs > 0L) {
                val elapsedMs = ((nowNs - anchorFrameNs) / 1_000_000L).coerceAtLeast(0L)
                val next = (anchorPosMs + elapsedMs).coerceAtMost(ceilingPosMs)
                if (next >= smoothClockMs.longValue) {
                    smoothClockMs.longValue = next
                }
            }
        }
    }

    val timeline = remember(lyrics) { LyricTimeline(lyrics.lines) }
    val activeIndex by remember(timeline, lyrics.isSynced, displayedKey) {
        derivedStateOf {
            if (!lyrics.isSynced) -1 else timeline.activeAt(smoothClockMs.longValue)
        }
    }

    // Precompute display word spans once per loaded track (synthetic fallback for line-synced LRC).
    val wordSpansByLine = remember(lyrics.lines) {
        lyrics.lines.mapIndexed { index, line ->
            buildDisplayWordSpans(line, lyrics.lines.getOrNull(index + 1))
        }
    }

    LaunchedEffect(activeIndex, following, reducedMotion) {
        if (following && activeIndex >= 0) {
            val viewportH = listState.layoutInfo.viewportSize.height
            val targetOffset = -(viewportH * 0.28f).toInt()
            if (reducedMotion) listState.scrollToItem(activeIndex, targetOffset)
            else listState.animateScrollToItem(activeIndex, targetOffset)
        }
    }

    val sourceInfo = remember(lyrics) {
        when {
            lyrics.hasWordTiming -> {
                val q = lyrics.alignmentQuality?.let { " · ${(it * 100).toInt()}%" }.orEmpty()
                "Alineación por palabra$q"
            }
            lyrics.isSynced -> "Sincronizada por línea"
            lyrics.text.isNotBlank() -> "Sin sincronización"
            else -> null
        }
    }

    val lyricInk = if (tokens.dark) Color.White else tokens.ink
    val scrimColor = if (tokens.dark) Color(0xFF050506) else tokens.bg
    val scrimAlpha = if (highContrast) 0.84f else 0.30f
    val durationMs = player.durationMs.coerceAtLeast(1L)
    val playProgress = (rawLivePos.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    val blurSupported = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val enableDepthBlur = blurSupported && !highContrast && !reducedMotion && !dragged

    val statusBarTopDp = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val headerClearanceDp = statusBarTopDp + 64.dp
    val topFeatherEndDp = statusBarTopDp + 128.dp
    val bottomControlsClearanceDp = 152.dp
    val bottomFeatherStartDp = 248.dp

    Box(Modifier.fillMaxSize()) {
        // Full-bleed live album bloom — uninterrupted edge to edge.
        CoverBloomBackdrop(
            palette = bloom,
            playing = player.playing,
            intensity = if (highContrast) "subtle" else "intense",
            style = settings.bloomStyle,
            energy = progressState.value.meters.level,
            kick = progressState.value.meters.kickImpulse,
            modifier = Modifier.fillMaxSize(),
        )
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        colorStops = arrayOf(
                            0f to scrimColor.copy(alpha = (scrimAlpha + 0.08f).coerceAtMost(0.90f)),
                            0.28f to scrimColor.copy(alpha = scrimAlpha),
                            0.68f to scrimColor.copy(alpha = scrimAlpha),
                            1f to scrimColor.copy(alpha = (scrimAlpha + 0.38f).coerceAtMost(0.94f)),
                        ),
                    ),
                ),
        )

        // Full-bleed lyrics viewport with offscreen DstIn alpha feathering at BOTH edges.
        // Lyrics literally dissolve to 0% alpha behind the floating top header and well above
        // the bottom playback controls — zero HTML-style hard cut anywhere.
        Box(
            modifier = Modifier
                .fillMaxSize()
                .then(
                    if (lyrics.lines.isNotEmpty() || lyrics.text.isNotBlank()) {
                        Modifier
                            .graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)
                            .drawWithContent {
                                drawContent()
                                val h = size.height.coerceAtLeast(1f)
                                val topStart = (with(density) { (statusBarTopDp + 10.dp).toPx() } / h).coerceIn(0f, 0.35f)
                                val topEnd = (with(density) { topFeatherEndDp.toPx() } / h).coerceIn(topStart + 0.04f, 0.45f)
                                val bottomEnd = (1f - with(density) { (bottomControlsClearanceDp - 14.dp).toPx() } / h)
                                    .coerceIn(0.55f, 0.96f)
                                val bottomStart = (1f - with(density) { bottomFeatherStartDp.toPx() } / h)
                                    .coerceIn(0.45f, bottomEnd - 0.04f)
                                drawRect(
                                    brush = Brush.verticalGradient(
                                        colorStops = arrayOf(
                                            0f to Color.Transparent,
                                            topStart to Color.Transparent,
                                            topEnd to Color.White,
                                            bottomStart to Color.White,
                                            bottomEnd to Color.Transparent,
                                            1f to Color.Transparent,
                                        ),
                                    ),
                                    blendMode = BlendMode.DstIn,
                                )
                            }
                    } else {
                        Modifier
                    },
                ),
        ) {
            when {
                !player.hasTrack -> Box(
                    modifier = Modifier.fillMaxSize().padding(top = headerClearanceDp, bottom = bottomControlsClearanceDp),
                    contentAlignment = Alignment.Center,
                ) {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.Lyrics,
                        title = stringResource(R.string.no_track),
                        body = "Reproduce una pista para ver su letra.",
                        actionLabel = stringResource(R.string.action_back),
                        onAction = onBack,
                    )
                }

                target == null -> Box(
                    modifier = Modifier.fillMaxSize().padding(top = headerClearanceDp, bottom = bottomControlsClearanceDp),
                    contentAlignment = Alignment.Center,
                ) {
                    if (unresolved) {
                        CiaccoEmptyState(
                            icon = Icons.Rounded.Lyrics,
                            title = "La pista aún no está identificada",
                            body = "No se ha podido confirmar la canción activa.",
                            actionLabel = stringResource(R.string.action_retry),
                            onAction = { reloadToken++ },
                        )
                    } else {
                        CiaccoLoadingState(label = "Identificando la pista actual.")
                    }
                }

                loading -> Box(
                    modifier = Modifier.fillMaxSize().padding(top = headerClearanceDp, bottom = bottomControlsClearanceDp),
                    contentAlignment = Alignment.Center,
                ) {
                    CiaccoLoadingState(label = "Cargando letra…")
                }

                error != null -> Box(
                    modifier = Modifier.fillMaxSize().padding(top = headerClearanceDp, bottom = bottomControlsClearanceDp),
                    contentAlignment = Alignment.Center,
                ) {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.Lyrics,
                        title = "No se pudieron cargar las letras",
                        body = error.orEmpty(),
                        actionLabel = stringResource(R.string.action_retry),
                        onAction = { reloadToken++ },
                    )
                }

                lyrics.lines.isEmpty() && lyrics.text.isBlank() -> Box(
                    modifier = Modifier.fillMaxSize().padding(top = headerClearanceDp, bottom = bottomControlsClearanceDp),
                    contentAlignment = Alignment.Center,
                ) {
                    CiaccoEmptyState(
                        icon = Icons.Rounded.Lyrics,
                        title = stringResource(R.string.empty_lyrics),
                        body = when {
                            remoteTarget != null && !remoteOnline -> "Activa internet y la búsqueda de letras en Ajustes."
                            remoteTarget != null -> "La fuente no ofrece letra para esta pista."
                            pairing != null -> "Puedes escribirla en Studio o delegar el alineado al PC."
                            else -> "Abre Lyrics Studio para pegar o escribir la letra LRC."
                        },
                        actionLabel = if (remoteTarget != null) stringResource(R.string.action_retry)
                        else stringResource(R.string.action_lyrics_studio),
                        onAction = if (remoteTarget != null) ({ reloadToken++; Unit }) else onOpenStudio,
                    )
                }

                lyrics.isSynced && lyrics.lines.isNotEmpty() -> {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(
                            start = 26.dp,
                            end = 26.dp,
                            top = headerClearanceDp + 72.dp,
                            bottom = bottomControlsClearanceDp + 180.dp,
                        ),
                        verticalArrangement = Arrangement.spacedBy(24.dp),
                    ) {
                        itemsIndexed(
                            items = lyrics.lines,
                            key = { index, line -> "$index-${line.timeMs}" },
                            contentType = { _, _ -> "lyric_line" },
                        ) { index, line ->
                            val active = index == activeIndex
                            val distance = if (activeIndex < 0) 1 else abs(index - activeIndex)
                            val blurDpTarget = when {
                                !enableDepthBlur || active || distance > MAX_BLUR_DISTANCE -> 0.dp
                                distance == 1 -> 1.5.dp
                                else -> 3.dp
                            }
                            AppleMusicLyricLine(
                                line = line,
                                displayWords = wordSpansByLine.getOrElse(index) { emptyList() },
                                active = active,
                                distance = distance,
                                targetBlurDp = blurDpTarget,
                                positionProvider = { smoothClockMs.longValue },
                                fontSp = fontSp,
                                highContrast = highContrast,
                                reducedMotion = reducedMotion,
                                dragged = dragged,
                                animateSweep = animateSweep || !player.playing,
                                lyricInk = lyricInk,
                                onClick = {
                                    following = true
                                    repository.seek(line.timeMs.coerceAtLeast(0L))
                                },
                            )
                        }
                    }
                }

                else -> LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(
                        start = 26.dp,
                        end = 26.dp,
                        top = headerClearanceDp + 44.dp,
                        bottom = bottomControlsClearanceDp + 80.dp,
                    ),
                ) {
                    item(key = "lyrics:plain", contentType = "plain_lyrics") {
                        Text(
                            text = lyrics.text,
                            style = CiaccoType.lyricsLine.copy(
                                fontSize = fontSp.sp,
                                lineHeight = (fontSp * 1.44f).sp,
                                fontWeight = FontWeight.SemiBold,
                            ),
                            color = lyricInk.copy(alpha = 0.92f),
                        )
                    }
                }
            }
        }

        // Borderless floating top controls — zero container fill, zero bottom edge, pure glass glyphs.
        Row(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .statusBarsPadding()
                .padding(horizontal = 10.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FloatingGlyphButton(
                icon = Icons.AutoMirrored.Rounded.ArrowBack,
                contentDescription = "Atrás",
                tint = lyricInk.copy(alpha = 0.94f),
                onClick = onBack,
            )
            Spacer(Modifier.width(6.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = player.title.takeIf { player.hasTrack && it.isNotBlank() } ?: stringResource(R.string.action_lyrics),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = lyricInk.copy(alpha = 0.92f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                player.artist.takeIf { player.hasTrack && it.isNotBlank() }?.let { artist ->
                    Text(
                        text = artist,
                        style = CiaccoType.trackMeta,
                        color = lyricInk.copy(alpha = 0.66f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            FloatingGlyphButton(
                icon = Icons.Rounded.Contrast,
                contentDescription = "Alto contraste",
                tint = if (highContrast) lyricInk else lyricInk.copy(alpha = 0.62f),
                onClick = {
                    highContrast = !highContrast
                    prefs.lyricsHighContrast = highContrast
                },
            )
            Box {
                FloatingGlyphButton(
                    icon = Icons.Rounded.MoreVert,
                    contentDescription = stringResource(R.string.action_more),
                    tint = lyricInk.copy(alpha = 0.90f),
                    onClick = { menuOpen = true },
                )
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    if (sourceInfo != null) {
                        DropdownMenuItem(
                            text = {
                                Text(
                                    text = sourceInfo,
                                    style = MaterialTheme.typography.labelMedium,
                                    color = tokens.inkSecondary,
                                )
                            },
                            enabled = false,
                            onClick = {},
                        )
                        HorizontalDivider(color = tokens.hairline)
                    }
                    if (footer.isNotBlank()) {
                        DropdownMenuItem(
                            text = { Text(footer, color = tokens.inkSecondary) },
                            enabled = false,
                            onClick = {},
                        )
                        HorizontalDivider(color = tokens.hairline)
                    }
                    DropdownMenuItem(
                        text = { Text("${stringResource(R.string.lyrics_size_increase)} (${fontSp} sp)") },
                        leadingIcon = { Icon(Icons.Rounded.Add, contentDescription = null) },
                        enabled = fontSp < MAX_LYRICS_FONT_SP,
                        onClick = {
                            fontSp = (fontSp + 2).coerceAtMost(MAX_LYRICS_FONT_SP)
                            prefs.lyricsFontSp = fontSp
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("${stringResource(R.string.lyrics_size_decrease)} (${fontSp} sp)") },
                        leadingIcon = { Icon(Icons.Rounded.Remove, contentDescription = null) },
                        enabled = fontSp > MIN_LYRICS_FONT_SP,
                        onClick = {
                            fontSp = (fontSp - 2).coerceAtLeast(MIN_LYRICS_FONT_SP)
                            prefs.lyricsFontSp = fontSp
                        },
                    )
                    HorizontalDivider(color = tokens.hairline)
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.action_lyrics_studio)) },
                        leadingIcon = { Icon(Icons.Rounded.Edit, contentDescription = null) },
                        enabled = localTarget != null,
                        onClick = {
                            menuOpen = false
                            onOpenStudio()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.action_search_lyrics_online)) },
                        leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                        enabled = localTarget != null || (remoteTarget != null && remoteOnline),
                        onClick = {
                            menuOpen = false
                            forceNext = true
                            reloadToken++
                        },
                    )
                    if (pairing != null && localTarget != null) {
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_align_on_pc)) },
                            leadingIcon = { Icon(Icons.Rounded.Sync, contentDescription = null) },
                            onClick = {
                                menuOpen = false
                                SyncForegroundService.delegate(
                                    context,
                                    "align",
                                    localTarget.trackId,
                                    player.title,
                                )
                            },
                        )
                    }
                    HorizontalDivider(color = tokens.hairline)
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.action_reload)) },
                        onClick = {
                            menuOpen = false
                            reloadToken++
                        },
                    )
                }
            }
        }

        // Bottom floating controls over a soft feathered scrim (lyrics are already alpha-masked above).
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .background(
                    Brush.verticalGradient(
                        colorStops = arrayOf(
                            0f to Color.Transparent,
                            0.38f to scrimColor.copy(alpha = 0.56f),
                            0.74f to scrimColor.copy(alpha = 0.86f),
                            1f to scrimColor.copy(alpha = 0.94f),
                        ),
                    ),
                )
                .navigationBarsPadding()
                .padding(top = 36.dp, start = 24.dp, end = 24.dp, bottom = 14.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            AnimatedVisibility(
                visible = !following && activeIndex >= 0 && lyrics.isSynced,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(lyricInk.copy(alpha = if (tokens.dark) 0.16f else 0.10f))
                        .clickable(
                            role = Role.Button,
                            onClick = { following = true },
                        )
                        .padding(horizontal = 16.dp, vertical = 8.dp),
                ) {
                    Text(
                        text = stringResource(R.string.lyrics_follow),
                        style = MaterialTheme.typography.labelLarge,
                        color = lyricInk,
                    )
                }
            }

            if (player.hasTrack) {
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(22.dp)
                            .pointerInput(durationMs) {
                                detectTapGestures { offset ->
                                    val fraction = (offset.x / size.width.toFloat()).coerceIn(0f, 1f)
                                    repository.seek((fraction * durationMs).toLong())
                                }
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(3.dp)
                                .clip(RoundedCornerShape(999.dp))
                                .background(lyricInk.copy(alpha = 0.22f)),
                        ) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth(playProgress)
                                    .height(3.dp)
                                    .clip(RoundedCornerShape(999.dp))
                                    .background(lyricInk.copy(alpha = 0.94f)),
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = formatDuration(rawLivePos),
                            style = CiaccoType.timecode,
                            color = lyricInk.copy(alpha = 0.65f),
                            modifier = Modifier.width(46.dp),
                        )
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(22.dp),
                        ) {
                            FloatingGlyphButton(
                                icon = Icons.Rounded.SkipPrevious,
                                contentDescription = "Anterior",
                                tint = lyricInk,
                                iconSize = 30.dp,
                                onClick = repository::previous,
                            )
                            val playInteraction = remember { MutableInteractionSource() }
                            Box(
                                modifier = Modifier
                                    .size(56.dp)
                                    .pressScale(playInteraction, pressedScale = 0.92f)
                                    .clip(CircleShape)
                                    .background(if (tokens.dark) Color.White else tokens.ink)
                                    .clickable(
                                        interactionSource = playInteraction,
                                        indication = null,
                                        role = Role.Button,
                                        onClick = repository::toggle,
                                    )
                                    .semantics {
                                        contentDescription = if (player.playing) "Pausar" else "Reproducir"
                                    },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = if (player.playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                    contentDescription = null,
                                    tint = if (tokens.dark) Color(0xFF050506) else Color.White,
                                    modifier = Modifier.size(30.dp),
                                )
                            }
                            FloatingGlyphButton(
                                icon = Icons.Rounded.SkipNext,
                                contentDescription = "Siguiente",
                                tint = lyricInk,
                                iconSize = 30.dp,
                                onClick = repository::next,
                            )
                        }
                        Text(
                            text = formatDuration(player.durationMs),
                            style = CiaccoType.timecode,
                            color = lyricInk.copy(alpha = 0.65f),
                            textAlign = TextAlign.End,
                            modifier = Modifier.width(46.dp),
                        )
                    }
                }
            }
        }
    }
}

/**
 * Builds continuous sweep spans for a line.
 * Real word timestamps always win; line-synced LRC lines receive character-weighted
 * visual spans so the horizontal letter-by-letter sweep still glides seamlessly.
 */
private fun buildDisplayWordSpans(
    line: LyricsLine,
    nextLine: LyricsLine?,
): List<DisplayWordSpan> {
    if (line.words.isNotEmpty()) {
        return line.words.mapIndexed { idx, word: LyricWord ->
            val nextWord = line.words.getOrNull(idx + 1)
            val fallbackEnd = nextWord?.timeMs ?: nextLine?.timeMs ?: (word.timeMs + 650L)
            val boundedEnd = (word.endMs ?: fallbackEnd)
                .let { e -> if (nextWord != null) minOf(e, nextWord.timeMs) else e }
                .let { e -> if (nextLine != null) minOf(e, nextLine.timeMs) else e }
                .coerceAtLeast(word.timeMs + 80L)
            DisplayWordSpan(
                text = word.text,
                startMs = word.timeMs,
                endMs = boundedEnd,
                trailingSpace = nextWord != null && needsSpaceBetweenWords(word.text, nextWord.text),
            )
        }
    }

    val rawTokens = tokenizeLineForSweep(line.text)
    if (rawTokens.isEmpty()) return emptyList()
    val startMs = line.timeMs
    val maxLineSpan = 6_800L
    val nextStart = nextLine?.timeMs ?: (startMs + 4_000L)
    val span = (nextStart - startMs).coerceIn(600L, maxLineSpan)
    val weights = rawTokens.map { it.length.coerceAtLeast(1) }
    val totalWeight = weights.sum().coerceAtLeast(1)
    var passed = 0
    return rawTokens.mapIndexed { idx, token ->
        val wStart = startMs + (span * passed / totalWeight)
        passed += weights[idx]
        val wEnd = (startMs + (span * passed / totalWeight)).coerceAtLeast(wStart + 80L)
        val nextTok = rawTokens.getOrNull(idx + 1)
        DisplayWordSpan(
            text = token,
            startMs = wStart,
            endMs = wEnd,
            trailingSpace = nextTok != null && needsSpaceBetweenWords(token, nextTok),
        )
    }
}

private fun tokenizeLineForSweep(text: String): List<String> {
    if (text.isBlank()) return emptyList()
    val tokens = mutableListOf<String>()
    val current = StringBuilder()
    for (ch in text) {
        val isCjk = ch.code in 0x3040..0x30FF ||
            ch.code in 0x3400..0x4DBF ||
            ch.code in 0x4E00..0x9FFF ||
            ch.code in 0xF900..0xFAFF
        when {
            ch.isWhitespace() -> {
                if (current.isNotEmpty()) {
                    tokens.add(current.toString())
                    current.setLength(0)
                }
            }
            isCjk -> {
                if (current.isNotEmpty()) {
                    tokens.add(current.toString())
                    current.setLength(0)
                }
                tokens.add(ch.toString())
            }
            else -> current.append(ch)
        }
    }
    if (current.isNotEmpty()) tokens.add(current.toString())
    return tokens
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AppleMusicLyricLine(
    line: LyricsLine,
    displayWords: List<DisplayWordSpan>,
    active: Boolean,
    distance: Int,
    targetBlurDp: androidx.compose.ui.unit.Dp,
    positionProvider: () -> Long,
    fontSp: Int,
    highContrast: Boolean,
    reducedMotion: Boolean,
    dragged: Boolean,
    animateSweep: Boolean,
    lyricInk: Color,
    onClick: () -> Unit,
) {
    val lineScale by animateFloatAsState(
        targetValue = when {
            active -> 1f
            dragged -> 0.98f
            distance == 1 -> 0.955f
            else -> 0.93f
        },
        animationSpec = if (reducedMotion) snap() else spring(dampingRatio = 0.80f, stiffness = 260f),
        label = "lyricLineScale",
    )
    val lineAlpha by animateFloatAsState(
        targetValue = when {
            active -> 1f
            highContrast -> 0.68f
            dragged -> 0.78f
            distance == 1 -> 0.56f
            distance == 2 -> 0.34f
            else -> 0.22f
        },
        animationSpec = if (reducedMotion) snap() else tween(260, easing = FastOutSlowInEasing),
        label = "lyricLineAlpha",
    )
    val blurDp by animateDpAsState(
        targetValue = targetBlurDp,
        animationSpec = if (reducedMotion) snap() else tween(260, easing = FastOutSlowInEasing),
        label = "lyricLineBlur",
    )

    val activeFontSp = (fontSp + 3).coerceAtMost(MAX_LYRICS_FONT_SP + 2)
    val lineStyle = CiaccoType.lyricsLine.copy(
        fontSize = (if (active) activeFontSp else fontSp).sp,
        lineHeight = ((if (active) activeFontSp else fontSp) * 1.24f).sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = (-0.5).sp,
    )
    val dimActiveColor = lyricInk.copy(alpha = if (highContrast) 0.58f else 0.32f)
    val spaceDp = with(LocalDensity.current) { (activeFontSp * 0.27f).sp.toDp() }
    val liftPx = with(LocalDensity.current) { 2.5.dp.toPx() }
    val activeGlow = if (highContrast) null else Shadow(
        color = lyricInk.copy(alpha = 0.44f),
        offset = Offset.Zero,
        blurRadius = 18f,
    )

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .then(
                if (blurDp > 0.2.dp && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                    Modifier.blur(blurDp, BlurredEdgeTreatment.Unbounded)
                } else {
                    Modifier
                },
            )
            .graphicsLayer {
                scaleX = lineScale
                scaleY = lineScale
                alpha = lineAlpha
                transformOrigin = TransformOrigin(0f, 0.5f)
            }
            .semantics { selected = active }
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClickLabel = "Ir a ${formatDuration(line.timeMs)}",
                onClick = onClick,
            )
            .heightIn(min = 42.dp),
    ) {
        if (active && animateSweep && displayWords.isNotEmpty()) {
            // Smooth draw-phase horizontal luminance sweep letter-by-letter across each word.
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(0.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                displayWords.forEach { word ->
                    val spanMs = (word.endMs - word.startMs).coerceAtLeast(1L).toFloat()
                    val wordModifier = if (word.trailingSpace) Modifier.padding(end = spaceDp) else Modifier
                    Box(modifier = wordModifier) {
                        // Base unsung dim glyph layer (White @ 32%)
                        Text(
                            text = word.text,
                            style = lineStyle,
                            color = dimActiveColor,
                        )
                        // Luminous #FFFFFF swept layer — reads smooth clock in draw phase ONLY (zero recomposition!)
                        Text(
                            text = word.text,
                            style = lineStyle.copy(shadow = activeGlow),
                            color = lyricInk,
                            modifier = Modifier
                                .graphicsLayer {
                                    compositingStrategy = CompositingStrategy.Offscreen
                                    val p = ((positionProvider() - word.startMs).toFloat() / spanMs).coerceIn(0f, 1f)
                                    translationY = if (reducedMotion) 0f else {
                                        when {
                                            p <= 0f -> 0f
                                            p >= 1f -> -liftPx * 0.22f
                                            else -> -liftPx * p
                                        }
                                    }
                                }
                                .drawWithContent {
                                    val p = ((positionProvider() - word.startMs).toFloat() / spanMs).coerceIn(0f, 1f)
                                    if (p <= 0f) return@drawWithContent
                                    drawContent()
                                    if (p < 1f) {
                                        val feather = SWEEP_FEATHER_FRACTION
                                        val edgeStart = (p * (1f + feather) - feather).coerceIn(0f, 1f)
                                        val edgeEnd = (p * (1f + feather)).coerceIn(0f, 1f)
                                        drawRect(
                                            brush = Brush.horizontalGradient(
                                                colorStops = arrayOf(
                                                    0f to Color.White,
                                                    edgeStart to Color.White,
                                                    edgeEnd to Color.Transparent,
                                                    1f to Color.Transparent,
                                                ),
                                            ),
                                            blendMode = BlendMode.DstIn,
                                        )
                                    }
                                },
                        )
                    }
                }
            }
        } else {
            Text(
                text = line.text,
                style = if (active) lineStyle.copy(shadow = activeGlow) else lineStyle,
                color = lyricInk,
                textAlign = TextAlign.Start,
            )
        }
    }
}

@Composable
private fun FloatingGlyphButton(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    contentDescription: String,
    tint: Color,
    onClick: () -> Unit,
    iconSize: androidx.compose.ui.unit.Dp = 24.dp,
) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = Modifier
            .size(48.dp)
            .pressScale(interaction, pressedScale = 0.90f)
            .clickable(
                interactionSource = interaction,
                indication = null,
                role = Role.Button,
                onClickLabel = contentDescription,
                onClick = onClick,
            )
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(iconSize),
        )
    }
}
