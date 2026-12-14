package io.ciacco.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Book
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Lyrics
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.VolumeDown
import androidx.compose.material.icons.rounded.VolumeUp
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.LoopMode
import io.ciacco.app.core.PlayerSnapshot
import io.ciacco.app.core.SleepTimer
import io.ciacco.app.core.Track
import io.ciacco.app.core.TrackAnalysis
import io.ciacco.app.core.formatDuration
import io.ciacco.app.ui.theme.LocalReducedMotion
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.isActive

private val nowControlOrder = listOf("shuffle", "previous", "play", "next", "repeat", "volume")

@Composable
fun NowPlayingScreen(
    onBack: () -> Unit,
    onOpenLyrics: () -> Unit,
    onOpenLyricsStudio: () -> Unit,
) {
    val repository = LocalRepository.current
    val player by repository.player.collectAsStateWithLifecycle()
    val library by repository.library.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val progress = repository.progress.collectAsStateWithLifecycle()
    val jobs by repository.jobs.collectAsStateWithLifecycle()
    val delegateState by repository.delegateState.collectAsStateWithLifecycle()
    val reducedBySystem = LocalReducedMotion.current
    var queueOpen by remember { mutableStateOf(false) }
    var eqOpen by remember { mutableStateOf(false) }
    var sleepOpen by remember { mutableStateOf(false) }
    var menuOpen by remember { mutableStateOf(false) }
    var playlistOpen by remember { mutableStateOf(false) }
    var volume by remember { mutableFloatStateOf(player.volume) }
    LaunchedEffect(player.volume) { volume = player.volume }

    val track = remember(library.tracks, player.trackId) {
        library.tracks.firstOrNull { it.id == player.trackId }
    }
    var analysis by remember(player.trackId) { mutableStateOf<TrackAnalysis?>(null) }
    // Job and delegation state are keys so the badge appears when analysis lands.
    LaunchedEffect(player.trackId, jobs, delegateState) {
        analysis = player.trackId?.let { repository.trackAnalysis(it) }
    }

    val activeControls = remember(settings.controlsLayout) {
        val chosen = settings.controlsLayout.ifEmpty {
            listOf("shuffle", "previous", "play", "next", "repeat", "volume")
        }
        nowControlOrder.filter { it == "play" || it in chosen }
    }
    val animate = !reducedBySystem && !settings.reducedMotion && !settings.liteMode &&
        settings.bloomIntensity != "off"

    Box(Modifier.fillMaxSize().arrive(Unit)) {
        EffectsBackground(
            style = settings.bloomStyle,
            intensity = settings.bloomIntensity,
            lite = settings.liteMode,
            playing = player.playing,
            level = { progress.value.level },
            reducedMotion = reducedBySystem,
            animate = animate && player.playing,
        )
        Box(
            Modifier
                .fillMaxSize()
                .background(MaterialTheme.colorScheme.background.copy(alpha = 0.38f)),
        )
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp, vertical = 6.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onBack) {
                    Icon(
                        Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = stringResource(R.string.action_back),
                    )
                }
                Spacer(Modifier.weight(1f))
                IconButton(onClick = { queueOpen = true }) {
                    Icon(
                        Icons.Rounded.QueueMusic,
                        contentDescription = stringResource(R.string.action_queue),
                    )
                }
                IconButton(onClick = onOpenLyrics) {
                    Icon(
                        Icons.Rounded.Lyrics,
                        contentDescription = stringResource(R.string.action_lyrics),
                    )
                }
                IconButton(onClick = { eqOpen = true }) {
                    Icon(
                        Icons.Rounded.GraphicEq,
                        contentDescription = stringResource(R.string.action_equalizer),
                    )
                }
                Box {
                    IconButton(onClick = { menuOpen = true }) {
                        Icon(
                            Icons.Rounded.MoreVert,
                            contentDescription = stringResource(R.string.action_more),
                        )
                    }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_sleep_timer)) },
                            leadingIcon = { Icon(Icons.Rounded.Timer, contentDescription = null) },
                            onClick = {
                                menuOpen = false
                                sleepOpen = true
                            },
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_add_to_playlist)) },
                            leadingIcon = { Icon(Icons.Rounded.PlaylistAdd, contentDescription = null) },
                            onClick = {
                                menuOpen = false
                                playlistOpen = true
                            },
                            enabled = track != null,
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_lyrics_studio)) },
                            leadingIcon = { Icon(Icons.Rounded.Book, contentDescription = null) },
                            onClick = {
                                menuOpen = false
                                onOpenLyricsStudio()
                            },
                            enabled = track != null,
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.action_play_all_random)) },
                            leadingIcon = { Icon(Icons.Rounded.Shuffle, contentDescription = null) },
                            onClick = {
                                menuOpen = false
                                if (library.tracks.isNotEmpty()) {
                                    repository.playTracks(library.tracks.shuffled().map(Track::id))
                                    repository.setShuffle(true)
                                }
                            },
                        )
                    }
                }
            }

            PlayerBody(
                modifier = Modifier.fillMaxWidth().weight(1f),
                artwork = { size ->
                    Artwork(
                        modifier = Modifier.playbackScale(player.playing).graphicsLayer {
                            val pulse = if (animate && player.playing) {
                                progress.value.levelLow.coerceIn(0f, 1f)
                            } else 0f
                            scaleX = 1f + pulse * 0.018f
                            scaleY = scaleX
                        },
                        artworkId = player.artworkId,
                        contentDescription = null,
                        size = size,
                        corner = 16.dp,
                    )
                },
            ) {
                Spacer(Modifier.height(8.dp))

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f).arrive(player.trackId)) {
                        Text(
                            text = player.title.ifBlank { stringResource(R.string.no_track) },
                            modifier = Modifier.semantics { heading() },
                            style = MaterialTheme.typography.headlineMedium,
                            letterSpacing = (-0.4).sp,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = listOf(player.artist, player.album)
                                .filter { it.isNotBlank() }
                                .joinToString(" · "),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    if (track != null) {
                        IconButton(onClick = { repository.setLove(track) }) {
                            Icon(
                                imageVector = if (track.love > 0) Icons.Rounded.Favorite
                                else Icons.Rounded.FavoriteBorder,
                                contentDescription = stringResource(
                                    if (track.love > 0) R.string.action_unlove else R.string.action_love,
                                ),
                                tint = if (track.love > 0) MaterialTheme.colorScheme.tertiary
                                else MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }

                analysis?.let { a ->
                    val parts = buildList {
                        a.moodLabel.takeIf { it.isNotBlank() }?.let(::add)
                        a.bpm.takeIf { it > 0f }?.let { add("${it.roundToInt()} BPM") }
                        a.key.takeIf { it.isNotBlank() }?.let(::add)
                        addAll(a.tags.take(3))
                    }
                    if (parts.isNotEmpty()) {
                        Spacer(Modifier.height(8.dp))
                        Surface(
                            color = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.72f),
                            shape = RoundedCornerShape(4.dp),
                        ) {
                            Text(
                                text = parts.joinToString(" · "),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                            )
                        }
                    }
                }

                Spacer(Modifier.height(6.dp))
                SongScrubber(player)
                Spacer(Modifier.height(4.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    activeControls.forEach { id ->
                        when (id) {
                            "shuffle" -> IconButton(
                                onClick = { repository.setShuffle(!player.shuffle) },
                                modifier = Modifier.modeIndicator(
                                    active = player.shuffle,
                                    description = if (player.shuffle) "Activado" else "Desactivado",
                                ),
                            ) {
                                Icon(
                                    Icons.Rounded.Shuffle,
                                    contentDescription = stringResource(R.string.action_shuffle),
                                    tint = if (player.shuffle) MaterialTheme.colorScheme.primary
                                    else MaterialTheme.colorScheme.onSurface,
                                )
                            }
                            "previous" -> IconButton(onClick = repository::previous) {
                                Icon(
                                    Icons.Rounded.SkipPrevious,
                                    contentDescription = stringResource(R.string.action_previous),
                                    modifier = Modifier.size(30.dp),
                                )
                            }
                            "play" -> Box(
                                modifier = Modifier
                                    .size(62.dp)
                                    .playbackScale(player.playing)
                                    .clip(CircleShape)
                                    .background(MaterialTheme.colorScheme.primary)
                                    .clickable(role = Role.Button) { repository.toggle() },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = if (player.playing) Icons.Rounded.Pause
                                    else Icons.Rounded.PlayArrow,
                                    contentDescription = stringResource(
                                        if (player.playing) R.string.action_pause else R.string.action_play,
                                    ),
                                    tint = MaterialTheme.colorScheme.onPrimary,
                                    modifier = Modifier.size(32.dp),
                                )
                            }
                            "next" -> IconButton(onClick = repository::next) {
                                Icon(
                                    Icons.Rounded.SkipNext,
                                    contentDescription = stringResource(R.string.action_next),
                                    modifier = Modifier.size(30.dp),
                                )
                            }
                            "repeat" -> IconButton(
                                onClick = {
                                    repository.setLoop(
                                        when (player.loopMode) {
                                            LoopMode.OFF -> LoopMode.ALL
                                            LoopMode.ALL -> LoopMode.ONE
                                            LoopMode.ONE -> LoopMode.OFF
                                        },
                                    )
                                },
                                modifier = Modifier.modeIndicator(
                                    active = player.loopMode != LoopMode.OFF,
                                    description = when (player.loopMode) {
                                        LoopMode.OFF -> "Desactivado"
                                        LoopMode.ALL -> "Toda la cola"
                                        LoopMode.ONE -> "Esta pista"
                                    },
                                ),
                            ) {
                                Icon(
                                    imageVector = if (player.loopMode == LoopMode.ONE) Icons.Rounded.RepeatOne
                                    else Icons.Rounded.Repeat,
                                    contentDescription = stringResource(R.string.action_repeat),
                                    tint = if (player.loopMode == LoopMode.OFF) {
                                        MaterialTheme.colorScheme.onSurface
                                    } else {
                                        MaterialTheme.colorScheme.primary
                                    },
                                )
                            }
                        }
                    }
                }
                if ("volume" in activeControls) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            Icons.Rounded.VolumeDown,
                            contentDescription = null,
                            tint = if (settings.ambientMode) MaterialTheme.colorScheme.primary
                            else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                        Slider(
                            value = volume,
                            onValueChange = { volume = it },
                            onValueChangeFinished = { repository.setVolume(volume) },
                            valueRange = 0f..1f,
                            modifier = Modifier.weight(1f).semantics { contentDescription = "Volumen" },
                        )
                        Icon(
                            Icons.Rounded.VolumeUp,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                        if (settings.ambientMode) {
                            Text(
                                text = "AMBIENTE",
                                style = MaterialTheme.typography.labelSmall,
                                letterSpacing = 1.sp,
                                color = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.padding(start = 6.dp),
                            )
                        }
                    }
                }
                SleepBadge(player.sleepTimer, player.sleepTimerRemainingSec)
                Spacer(Modifier.height(6.dp))
            }
        }
    }

    if (queueOpen) QueueSheet(onDismiss = { queueOpen = false })
    if (eqOpen) EqSheet(onDismiss = { eqOpen = false })
    if (sleepOpen) SleepTimerSheet(onDismiss = { sleepOpen = false })
    if (playlistOpen) {
        val selected = track
        if (selected != null) {
            AddToPlaylistSheet(tracks = listOf(selected), onDismiss = { playlistOpen = false })
        }
    }
}

@Composable
private fun Modifier.modeIndicator(active: Boolean, description: String): Modifier =
    background(if (active) MaterialTheme.colorScheme.primaryContainer else Color.Transparent, CircleShape)
        .semantics { stateDescription = description }

/** Keep transport controls reachable, even on a short split screen or at 200% font size. */
@Composable
private fun PlayerBody(
    modifier: Modifier,
    artwork: @Composable (Dp) -> Unit,
    controls: @Composable () -> Unit,
) {
    BoxWithConstraints(modifier) {
        val compact = maxHeight < 510.dp || LocalDensity.current.fontScale > 1.25f
        when {
            maxWidth >= 530.dp && maxWidth > maxHeight -> {
                val side = minOf(maxWidth * 0.38f, maxHeight - 12.dp, 410.dp).coerceAtLeast(1.dp)
                Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                    artwork(side)
                    Spacer(Modifier.width(24.dp))
                    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) { controls() }
                }
            }
            compact -> {
                val side = minOf(maxWidth - 8.dp, maxHeight * 0.40f, 280.dp).coerceAtLeast(1.dp)
                Column(
                    modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Spacer(Modifier.height(6.dp))
                    artwork(side)
                    controls()
                }
            }
            else -> Column(Modifier.fillMaxSize()) {
                BoxWithConstraints(
                    modifier = Modifier.fillMaxWidth().weight(1f),
                    contentAlignment = Alignment.Center,
                ) {
                    artwork(minOf(maxWidth - 8.dp, maxHeight - 24.dp, 410.dp).coerceAtLeast(1.dp))
                }
                controls()
            }
        }
    }
}

/** Progress updates recompose this small subtree, not the toolbar, artwork or transport controls. */
@Composable
private fun SongScrubber(player: PlayerSnapshot) {
    val repository = LocalRepository.current
    val progress by repository.progress.collectAsStateWithLifecycle()
    val live = progress.takeIf { it.trackId != null && it.trackId == player.trackId }
    val duration = (live?.durationMs?.takeIf { it > 0L } ?: player.durationMs).coerceAtLeast(0L)
    var preview by remember(player.trackId) { mutableStateOf<Long?>(null) }
    val position = (preview ?: live?.positionMs ?: player.positionMs).coerceIn(0L, duration)
    val elapsed = formatDuration(position)
    val end = formatDuration(duration)
    Slider(
        value = position.toFloat(),
        onValueChange = { preview = it.toLong() },
        valueRange = 0f..duration.coerceAtLeast(1L).toFloat(),
        onValueChangeFinished = {
            preview?.let { repository.seek(it.coerceIn(0L, duration)) }
            preview = null
        },
        enabled = duration > 0 && player.hasTrack,
        modifier = Modifier.fillMaxWidth().semantics {
            contentDescription = "Posición de reproducción"
            stateDescription = "$elapsed de $end"
        },
    )
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(elapsed, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(end, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun SleepBadge(timer: SleepTimer, remainingSec: Long?) {
    if (timer == SleepTimer.Off) return
    val label = when (timer) {
        SleepTimer.EndOfTrack -> stringResource(R.string.sleep_end_of_track)
        is SleepTimer.Minutes -> stringResource(R.string.sleep_minutes_label, timer.minutes)
        SleepTimer.Off -> ""
    }
    Text(
        text = buildString {
            append(stringResource(R.string.action_sleep_timer))
            append(" · ")
            append(label)
            if (remainingSec != null && remainingSec > 0) {
                append(" · ")
                append(formatDuration(remainingSec * 1000))
            }
        },
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.fillMaxWidth(),
        textAlign = TextAlign.Center,
    )
}

/**
 * Canvas-only ambience driven by real core meters. Lite and reduced motion
 * render one static composition; nothing here allocates bitmaps or uses SVG
 * filters (the desktop freeze came from those).
 */
@Composable
private fun EffectsBackground(
    style: String,
    intensity: String,
    lite: Boolean,
    playing: Boolean,
    level: () -> Float,
    reducedMotion: Boolean,
    animate: Boolean,
) {
    if (intensity == "off") return
    val accent = MaterialTheme.colorScheme.primary
    val background = MaterialTheme.colorScheme.background
    var phase by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(animate) {
        if (!animate) {
            phase = 0f
            return@LaunchedEffect
        }
        val start = withFrameNanos { it }
        var lastDraw = start
        while (isActive) {
            val now = withFrameNanos { it }
            // Ambient drift does not need to redraw at 90/120 Hz on high-refresh phones.
            if (now - lastDraw < 32_000_000L) continue
            lastDraw = now
            phase = (now - start) / 1_000_000_000f
        }
    }
    val strength = when (intensity) {
        "off" -> 0f
        "subtle" -> 1f
        else -> 2f
    }
    Canvas(Modifier.fillMaxSize()) {
        drawRect(
            Brush.radialGradient(
                colors = listOf(accent.copy(alpha = 0.16f * strength), Color.Transparent),
                center = Offset(size.width * 0.7f, size.height * 0.22f),
                radius = size.maxDimension * 0.8f,
            ),
        )
        if (strength <= 0f) return@Canvas
        val motion = if (reducedMotion || lite) 0f else phase
        val energy = if (animate && playing && !reducedMotion && !lite) max(level(), 0.12f) else 0.10f
        when (style) {
            "lava" -> drawLava(accent, motion, energy, strength)
            "rorschach" -> drawRorschach(accent, motion, energy, strength)
            else -> drawBokeh(accent, motion, energy, strength)
        }
        drawRect(
            Brush.verticalGradient(
                listOf(Color.Transparent, background.copy(alpha = 0.35f)),
                startY = size.height * 0.3f,
                endY = size.height,
            ),
        )
    }
}

private val bokehSeeds = listOf(
    Triple(0.18f, 0.26f, 0.30f),
    Triple(0.72f, 0.16f, 0.23f),
    Triple(0.55f, 0.48f, 0.36f),
    Triple(0.24f, 0.68f, 0.20f),
    Triple(0.83f, 0.62f, 0.28f),
    Triple(0.42f, 0.86f, 0.18f),
    Triple(0.08f, 0.52f, 0.14f),
)

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawBokeh(
    accent: Color,
    phase: Float,
    energy: Float,
    strength: Float,
) {
    bokehSeeds.forEachIndexed { index, seed ->
        val wobbleX = sin(phase * (0.10f + index * 0.017f) + index) * size.width * 0.03f
        val wobbleY = cos(phase * (0.08f + index * 0.013f) + index) * size.height * 0.02f
        val radius = size.minDimension * seed.third *
            (1f + 0.08f * sin(phase * 0.5f + index))
        val center = Offset(
            size.width * seed.first + wobbleX,
            size.height * seed.second + wobbleY,
        )
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(
                    accent.copy(alpha = 0.10f * strength * (0.45f + energy)),
                    accent.copy(alpha = 0.035f * strength),
                    Color.Transparent,
                ),
                center = center,
                radius = radius,
            ),
            radius = radius,
            center = center,
        )
    }
}

private val lavaSeeds = listOf(
    Triple(0.30f, 0.80f, 0.42f),
    Triple(0.66f, 0.74f, 0.34f),
    Triple(0.50f, 0.94f, 0.52f),
    Triple(0.82f, 0.90f, 0.24f),
)

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawLava(
    accent: Color,
    phase: Float,
    energy: Float,
    strength: Float,
) {
    lavaSeeds.forEachIndexed { index, blob ->
        val x = size.width * (blob.first + 0.035f * sin(phase * 0.22f + index * 1.4f))
        val y = size.height * (blob.second + 0.02f * cos(phase * 0.18f + index))
        val rx = size.width * blob.third * (1f + 0.05f * sin(phase * 0.3f + index))
        val ry = rx * 0.42f
        drawOval(
            brush = Brush.radialGradient(
                colors = listOf(
                    accent.copy(alpha = 0.12f * strength * (0.5f + energy)),
                    accent.copy(alpha = 0.04f * strength),
                    Color.Transparent,
                ),
                center = Offset(x, y),
                radius = rx,
            ),
            topLeft = Offset(x - rx, y - ry),
            size = Size(rx * 2f, ry * 2f),
        )
    }
    drawCircle(
        brush = Brush.radialGradient(
            colors = listOf(accent.copy(alpha = 0.08f * strength), Color.Transparent),
            center = Offset(size.width * 0.5f, size.height * 0.95f),
            radius = size.width * 0.7f,
        ),
        radius = size.width * 0.7f,
        center = Offset(size.width * 0.5f, size.height * 0.95f),
    )
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawRorschach(
    accent: Color,
    phase: Float,
    energy: Float,
    strength: Float,
) {
    val center = Offset(size.width / 2f, size.height * 0.38f)
    val maxRadius = size.minDimension * 0.44f
    val points = 34
    for (blob in 0 until 3) {
        val seed = blob * 2.1f
        val base = maxRadius * (0.45f + blob * 0.24f)
        val path = Path()
        for (i in 0..points) {
            val theta = (i.toFloat() / points) * 2f * PI.toFloat()
            val radius = base * (
                0.68f +
                   0.20f * sin(theta * 3f + phase * 0.18f + seed) +
                   0.12f * cos(theta * 5f - phase * 0.13f + seed * 1.7f) +
                   0.08f * sin(theta * 9f + phase * 0.09f + seed)
               ) * (0.9f + 0.1f * energy)
            val x = center.x + cos(theta) * radius
            val y = center.y + sin(theta) * radius * 0.82f
            if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        path.close()
        drawPath(path, accent.copy(alpha = 0.055f * strength * (0.7f + energy)))
        val mirror = Path()
        for (i in 0..points) {
            val theta = (i.toFloat() / points) * 2f * PI.toFloat()
            val radius = base * (
                0.68f +
                   0.20f * sin(theta * 3f + phase * 0.18f + seed + 0.4f) +
                   0.12f * cos(theta * 5f - phase * 0.13f + seed * 1.3f) +
                   0.08f * sin(theta * 9f + phase * 0.09f + seed + 0.8f)
               ) * (0.9f + 0.1f * energy)
            val x = center.x - cos(theta) * radius
            val y = center.y + sin(theta) * radius * 0.82f
            if (i == 0) mirror.moveTo(x, y) else mirror.lineTo(x, y)
        }
        mirror.close()
        drawPath(mirror, accent.copy(alpha = 0.048f * strength * (0.7f + energy)))
    }
    drawLine(
        color = accent.copy(alpha = 0.10f * strength),
        start = Offset(center.x, center.y - maxRadius * 1.1f),
        end = Offset(center.x, center.y + maxRadius * 1.1f),
        strokeWidth = 1.dp.toPx(),
        cap = StrokeCap.Round,
    )
}
