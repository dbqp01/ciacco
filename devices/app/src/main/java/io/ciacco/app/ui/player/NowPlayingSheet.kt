package io.ciacco.app.ui.player

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Bedtime
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Equalizer
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.MoreHoriz
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.VolumeDown
import androidx.compose.material.icons.rounded.VolumeUp
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.border
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.core.LoopMode
import io.ciacco.app.core.PlayerSnapshot
import io.ciacco.app.core.VoteHintPayload
import io.ciacco.app.core.progressMatchesPlayer
import io.ciacco.app.core.SleepTimer
import io.ciacco.app.core.Track
import io.ciacco.app.core.TrackAnalysis
import io.ciacco.app.ui.components.ArtworkImage
import io.ciacco.app.ui.components.CiaccoGlassIconButton
import io.ciacco.app.ui.components.CoverBloomBackdrop
import io.ciacco.app.ui.components.CoverBloomGlow
import io.ciacco.app.ui.components.LocalAddToPlaylist
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.components.PlayPauseMorphButton
import io.ciacco.app.ui.components.ReactionPairButtons
import io.ciacco.app.ui.components.WavyProgressBar
import io.ciacco.app.ui.theme.BloomPalette
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import io.ciacco.app.ui.theme.pressScale
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

private val DEFAULT_CONTROLS = listOf("shuffle", "previous", "play", "next", "repeat")

private val BACKDROP_OPTIONS = listOf(
    "bokeh" to "Sinestesia",
    "lava" to "Lava",
    "rorschach" to "Rorschach",
    "off" to "Desactivado",
)

/**
 * Calm, atmospheric full-bleed Now Playing sheet for Ciacco v6.
 *
 * Visual & interaction guarantees:
 * - Always 100% opaque (`alpha = 1f` at all times; vertical dismiss uses strictly `translationY`).
 * - Balanced portrait proportions: dominant hero artwork, breathable control deck, zero empty
 *   top cavity or cramped bottom stack.
 * - Backed exclusively by the real GPU AGSL atmospheric modes (**Sinestesia**, **Lava**,
 *   **Rorschach**) smoothly interpolating palette colors across track switches with zero black flash.
 * - YT Music-style liftable bottom handle (`A CONTINUACIÓN` · `LETRAS`): swipe up or tap to raise
 *   Queue / open Lyrics smoothly; secondary tools live cleanly inside `⋯`.
 */
@Composable
fun NowPlayingSheet(
    onDismiss: () -> Unit,
    onOpenLyrics: () -> Unit,
    onOpenLyricsStudio: () -> Unit,
    onOpenQueue: () -> Unit,
    onOpenEqualizer: () -> Unit,
    onOpenSleepTimer: () -> Unit,
    onOpenArtist: ((String) -> Unit)? = null,
    onOpenAlbum: ((String) -> Unit)? = null,
    onDislike: ((Track) -> Unit)? = null,
    isDisliked: Boolean? = null,
    modifier: Modifier = Modifier,
) {
    val repository = LocalRepository.current
    val addToPlaylist = LocalAddToPlaylist.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val reduced = CiaccoTheme.reducedMotion
    val scope = rememberCoroutineScope()

    val player by repository.player.collectAsStateWithLifecycle()
    val library by repository.library.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val exclusions by repository.exclusions.collectAsStateWithLifecycle()

    val localTrackId = (player.activePlayback?.lyricsTarget?.recording as? io.ciacco.app.core.PlaybackRecording.Local)?.trackId
    val currentTrack = remember(localTrackId, library.tracks) {
        localTrackId?.let { id -> library.tracks.firstOrNull { it.id == id } }
    }
    val trackDisliked = isDisliked ?: (currentTrack != null && currentTrack.path in exclusions.tracks)
    val remote = player.activePlayback?.remoteSource
    val remoteReactionState = remember(remote, player.queueEntryId) { mutableStateOf<String?>(null) }
    val remoteReactionBusy = remember(remote, player.queueEntryId) { mutableStateOf(false) }
    LaunchedEffect(remote, player.queueEntryId) {
        if (remote != null) {
            repository.pluginTrackReaction(remote.first, remote.second)
                .onSuccess { remoteReactionState.value = it }
        }
    }
    fun reactToRemote(reaction: String) {
        val identity = remote ?: return
        val previous = remoteReactionState.value ?: return
        if (remoteReactionBusy.value) return
        // Ignore an input from an obsolete composition after transport changed.
        val latest = repository.player.value
        if (latest.activePlayback?.entryId != player.activePlayback?.entryId ||
            latest.activePlayback?.remoteSource != identity
        ) return
        val next = if (previous == reaction) "none" else reaction
        remoteReactionBusy.value = true
        scope.launch {
            try {
                repository.setPluginTrackReaction(
                    identity.first, identity.second, next,
                    VoteHintPayload(player.title, player.artist.split(", ").filter(String::isNotBlank), player.album, player.durationMs),
                ).onSuccess { remoteReactionState.value = next }
                    .onFailure { repository.notify(it.message ?: "No se pudo actualizar la preferencia") }
            } finally {
                remoteReactionBusy.value = false
            }
        }
    }

    var analysis by remember(localTrackId) { mutableStateOf<TrackAnalysis?>(null) }
    LaunchedEffect(localTrackId) {
        val id = localTrackId ?: return@LaunchedEffect
        analysis = repository.trackAnalysis(id)
    }

    var menuOpen by remember { mutableStateOf(false) }
    var volumeExpanded by remember { mutableStateOf(false) }
    var volumeDraft by remember { mutableFloatStateOf(player.volume) }
    LaunchedEffect(player.volume) { volumeDraft = player.volume }

    val latestOnDismiss by rememberUpdatedState(onDismiss)
    val latestOnOpenQueue by rememberUpdatedState(onOpenQueue)

    // Synchronous float drag state + separate spring jobs eliminate per-event coroutine races
    // that could leave the sheet stuck mid-screen during fast swipes.
    val dismissOffsetY = remember { Animatable(0f) }
    val artSwipeX = remember { Animatable(0f) }
    val drawerLiftY = remember { Animatable(0f) }
    val dismissDragY = remember { mutableFloatStateOf(0f) }
    val artDragX = remember { mutableFloatStateOf(0f) }
    val drawerDragY = remember { mutableFloatStateOf(0f) }
    var isDraggingDismiss by remember { mutableStateOf(false) }
    var isDraggingArt by remember { mutableStateOf(false) }
    var isDraggingDrawer by remember { mutableStateOf(false) }
    var dismissAnimJob by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    var artAnimJob by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    var drawerAnimJob by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    var swipeDirection by remember { mutableStateOf(1) }

    // Untranslated hit zones captured in outer (fixed) Box coords so translationY NEVER feeds back
    // into pointer deltas during fast vertical dismiss or drawer lift gestures.
    val outerCoordsRef = remember { arrayOfNulls<LayoutCoordinates>(1) }
    val headerBoundsRef = remember { arrayOf(Rect.Zero) }
    val artBoundsRef = remember { arrayOf(Rect.Zero) }
    val drawerBoundsRef = remember { arrayOf(Rect.Zero) }

    val recordZone: (Int, LayoutCoordinates) -> Unit = { zoneIdx, childCoords ->
        val outer = outerCoordsRef[0]
        if (outer != null && outer.isAttached && childCoords.isAttached &&
            !isDraggingDismiss && !isDraggingDrawer &&
            dismissOffsetY.value < 1f && drawerLiftY.value > -1f
        ) {
            val rect = outer.localBoundingBoxOf(childCoords, clipBounds = false)
            when (zoneIdx) {
                0 -> headerBoundsRef[0] = rect
                1 -> artBoundsRef[0] = rect
                2 -> drawerBoundsRef[0] = rect
            }
        }
    }

    // Guarantee a clean, fully anchored state every time the sheet opens.
    LaunchedEffect(Unit) {
        dismissAnimJob?.cancel()
        artAnimJob?.cancel()
        drawerAnimJob?.cancel()
        isDraggingDismiss = false
        isDraggingArt = false
        isDraggingDrawer = false
        dismissDragY.floatValue = 0f
        artDragX.floatValue = 0f
        drawerDragY.floatValue = 0f
        dismissOffsetY.snapTo(0f)
        artSwipeX.snapTo(0f)
        drawerLiftY.snapTo(0f)
    }

    val settleDismiss: (Float, Float, Boolean) -> Unit = { releasedY, vy, allowClose ->
        dismissAnimJob?.cancel()
        val startY = releasedY.coerceAtLeast(0f)
        if (allowClose && (startY > 180f || vy > 900f)) {
            dismissDragY.floatValue = startY
            isDraggingDismiss = true
            latestOnDismiss()
        } else {
            dismissDragY.floatValue = startY
            isDraggingDismiss = true
            dismissAnimJob = scope.launch {
                dismissOffsetY.snapTo(startY)
                isDraggingDismiss = false
                dismissDragY.floatValue = 0f
                dismissOffsetY.animateTo(0f, CiaccoMotion.SheetSpring)
            }
        }
    }

    val settleArt: (Float, Float, Boolean) -> Unit = { releasedX, vx, allowSkip ->
        artAnimJob?.cancel()
        if (allowSkip) {
            when {
                releasedX < -130f || vx < -700f -> {
                    swipeDirection = 1
                    repository.next()
                }
                releasedX > 130f || vx > 700f -> {
                    swipeDirection = -1
                    repository.previous()
                }
            }
        }
        val startX = releasedX.coerceIn(-340f, 340f)
        artDragX.floatValue = startX
        isDraggingArt = true
        artAnimJob = scope.launch {
            artSwipeX.snapTo(startX)
            isDraggingArt = false
            artDragX.floatValue = 0f
            artSwipeX.animateTo(0f, CiaccoMotion.SheetSpring)
        }
    }

    val settleDrawer: (Float, Float, Boolean) -> Unit = { releasedY, vy, allowTrigger ->
        drawerAnimJob?.cancel()
        val startY = releasedY.coerceIn(-88f, 0f)
        val triggerQueue = allowTrigger && (releasedY < -52f || vy < -600f)
        drawerDragY.floatValue = startY
        isDraggingDrawer = true
        drawerAnimJob = scope.launch {
            drawerLiftY.snapTo(startY)
            isDraggingDrawer = false
            drawerDragY.floatValue = 0f
            drawerLiftY.animateTo(0f, CiaccoMotion.SheetSpring)
        }
        if (triggerQueue) latestOnOpenQueue()
    }

    val activeControls = remember(settings.controlsLayout) {
        val allowed = setOf("shuffle", "previous", "play", "next", "repeat")
        val filtered = settings.controlsLayout.filter { it in allowed }
        if (filtered.isEmpty()) DEFAULT_CONTROLS else filtered
    }

    val activeBackdropKey = if (settings.bloomIntensity == "off") {
        "off"
    } else {
        when (settings.bloomStyle.lowercase()) {
            "lava" -> "lava"
            "rorschach" -> "rorschach"
            else -> "bokeh"
        }
    }

    val selectBackdrop: (String) -> Unit = { key ->
        scope.launch {
            repository.updateSettings { json ->
                if (key == "off") {
                    json.put("bloomIntensity", "off")
                } else {
                    json.put("bloomStyle", key)
                    if (json.optString("bloomIntensity", "intense") == "off") {
                        json.put("bloomIntensity", "intense")
                    }
                }
            }.onFailure {
                repository.notify(it.message ?: "No se pudo cambiar el estilo de fondo")
            }
        }
    }

    // Fixed outer Box owns gesture tracking in untranslated screen coordinates so vertical drag
    // translationY NEVER feeds back into pointer deltas. Inner Box is 100% opaque (alpha = 1f).
    Box(
        modifier = modifier
            .fillMaxSize()
            .onGloballyPositioned { outerCoordsRef[0] = it }
            .pointerInput(Unit) {
                val touchSlop = viewConfiguration.touchSlop
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                    val startPos = down.position
                    val inHeader = headerBoundsRef[0].contains(startPos)
                    val inArt = artBoundsRef[0].contains(startPos)
                    val inDrawer = drawerBoundsRef[0].contains(startPos)
                    if (!inHeader && !inArt && !inDrawer) return@awaitEachGesture

                    val tracker = VelocityTracker()
                    tracker.addPosition(down.uptimeMillis, startPos)
                    var lockedAxis = 0 // 0=undecided, 1=art horizontal, 2=sheet dismiss down, 3=drawer lift up
                    var lastDx = 0f
                    var lastDy = 0f
                    var endedCleanly = false

                    try {
                        while (true) {
                            val event = awaitPointerEvent(pass = PointerEventPass.Initial)
                            val change = event.changes.firstOrNull { it.id == down.id } ?: break
                            tracker.addPosition(change.uptimeMillis, change.position)
                            val dx = change.position.x - startPos.x
                            val dy = change.position.y - startPos.y
                            lastDx = dx
                            lastDy = dy

                            if (!change.pressed) {
                                if (lockedAxis != 0) change.consume()
                                endedCleanly = true
                                break
                            }

                            if (lockedAxis == 0) {
                                lockedAxis = when {
                                    inHeader && dy > touchSlop -> {
                                        dismissAnimJob?.cancel()
                                        isDraggingDismiss = true
                                        2
                                    }
                                    inDrawer && -dy > touchSlop -> {
                                        drawerAnimJob?.cancel()
                                        isDraggingDrawer = true
                                        3
                                    }
                                    inArt && (abs(dx) > touchSlop || dy > touchSlop) -> {
                                        if (abs(dx) >= abs(dy)) {
                                            artAnimJob?.cancel()
                                            isDraggingArt = true
                                            1
                                        } else if (dy > 0f) {
                                            dismissAnimJob?.cancel()
                                            isDraggingDismiss = true
                                            2
                                        } else 0
                                    }
                                    else -> 0
                                }
                            }

                            if (lockedAxis != 0) {
                                change.consume()
                                when (lockedAxis) {
                                    1 -> artDragX.floatValue = dx.coerceIn(-340f, 340f)
                                    2 -> dismissDragY.floatValue = dy.coerceAtLeast(0f)
                                    3 -> drawerDragY.floatValue = dy.coerceIn(-88f, 0f)
                                }
                            }
                        }
                    } finally {
                        val vel = tracker.calculateVelocity()
                        when (lockedAxis) {
                            1 -> settleArt(lastDx, vel.x, endedCleanly)
                            2 -> settleDismiss(lastDy, vel.y, endedCleanly)
                            3 -> settleDrawer(lastDy, vel.y, endedCleanly)
                        }
                    }
                }
            },
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    val y = if (isDraggingDismiss) dismissDragY.floatValue else dismissOffsetY.value
                    translationY = y.coerceAtLeast(0f)
                    alpha = 1f
                }
                .background(tokens.bg),
        ) {
        // Isolated leaf layer: progress/meter ticks ONLY drive the live AGSL atmospheric shader.
        AmbientBackdropSlot(
            repository = repository,
            bloom = bloom,
            playing = player.playing,
            intensity = settings.bloomIntensity,
            style = settings.bloomStyle,
        )

        // Touch shield + velvety depth scrim that preserves rich blurred color across the full height.
        Box(
            modifier = Modifier
                .fillMaxSize()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                )
                .background(
                    Brush.verticalGradient(
                        colorStops = if (tokens.dark) {
                            arrayOf(
                                0f to tokens.bg.copy(alpha = 0.14f),
                                0.44f to tokens.bg.copy(alpha = 0.08f),
                                0.76f to tokens.bg.copy(alpha = 0.36f),
                                1f to tokens.bg.copy(alpha = 0.56f),
                            )
                        } else {
                            arrayOf(
                                0f to tokens.bg.copy(alpha = 0.16f),
                                0.46f to tokens.bg.copy(alpha = 0.14f),
                                0.78f to tokens.bg.copy(alpha = 0.50f),
                                1f to tokens.bg.copy(alpha = 0.72f),
                            )
                        },
                    ),
                ),
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding(),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // --- Main padded playback surface (balanced vertical rhythm) ---
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(horizontal = tokens.spacing.screenHorizontal),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                // --- Minimalist floating header (`⌄ · album · ⋯`) -------------
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .onGloballyPositioned { recordZone(0, it) },
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Box(
                        modifier = Modifier
                            .padding(top = 8.dp, bottom = 4.dp)
                            .size(width = 36.dp, height = 4.dp)
                            .clip(CircleShape)
                            .background(tokens.ink.copy(alpha = 0.24f)),
                    )

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(44.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CiaccoGlassIconButton(
                            icon = Icons.Rounded.KeyboardArrowDown,
                            contentDescription = "Cerrar reproductor",
                            onClick = onDismiss,
                            size = 44.dp,
                            iconSize = 28.dp,
                            showSurface = false,
                            tint = tokens.ink,
                        )

                        Text(
                            text = player.album.ifBlank { "Reproduciendo" },
                            style = MaterialTheme.typography.labelLarge,
                            color = tokens.ink.copy(alpha = 0.88f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier
                                .weight(1f)
                                .padding(horizontal = 10.dp)
                                .let { mod ->
                                    val albumKey = currentTrack?.albumKey?.takeIf { it.isNotBlank() }
                                    if (onOpenAlbum != null && albumKey != null) {
                                        mod.clickable {
                                            onDismiss()
                                            onOpenAlbum(albumKey)
                                        }
                                    } else mod
                                },
                            textAlign = TextAlign.Center,
                        )

                    Box {
                        CiaccoGlassIconButton(
                            icon = Icons.Rounded.MoreHoriz,
                            contentDescription = "Más opciones",
                            onClick = { menuOpen = true },
                            size = 44.dp,
                            iconSize = 24.dp,
                            showSurface = false,
                            tint = tokens.ink,
                        )
                        DropdownMenu(
                            expanded = menuOpen,
                            onDismissRequest = { menuOpen = false },
                            containerColor = tokens.surface2,
                        ) {
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        if (settings.eq.enabled) "Ecualizador · Activo" else "Ecualizador",
                                        color = tokens.ink,
                                    )
                                },
                                leadingIcon = {
                                    Icon(
                                        Icons.Rounded.Equalizer,
                                        null,
                                        tint = if (settings.eq.enabled) tokens.ink else tokens.inkSecondary,
                                    )
                                },
                                onClick = {
                                    menuOpen = false
                                    onOpenEqualizer()
                                },
                            )
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        if (player.sleepTimer !is SleepTimer.Off) "Temporizador · Activo" else "Temporizador",
                                        color = tokens.ink,
                                    )
                                },
                                leadingIcon = {
                                    Icon(
                                        Icons.Rounded.Bedtime,
                                        null,
                                        tint = if (player.sleepTimer !is SleepTimer.Off) tokens.ink else tokens.inkSecondary,
                                    )
                                },
                                onClick = {
                                    menuOpen = false
                                    onOpenSleepTimer()
                                },
                            )
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        if (volumeExpanded) "Ocultar volumen" else "Volumen",
                                        color = tokens.ink,
                                    )
                                },
                                leadingIcon = {
                                    Icon(Icons.Rounded.VolumeUp, null, tint = tokens.inkSecondary)
                                },
                                onClick = {
                                    menuOpen = false
                                    volumeExpanded = !volumeExpanded
                                },
                            )
                            if (currentTrack != null) {
                                DropdownMenuItem(
                                    text = { Text("Añadir a playlist", color = tokens.ink) },
                                    leadingIcon = {
                                        Icon(Icons.Rounded.PlaylistAdd, null, tint = tokens.inkSecondary)
                                    },
                                    onClick = {
                                        menuOpen = false
                                        addToPlaylist(currentTrack)
                                    },
                                )
                            }
                            if (onOpenArtist != null && player.artist.isNotBlank()) {
                                DropdownMenuItem(
                                    text = { Text("Ir al artista", color = tokens.ink) },
                                    leadingIcon = {
                                        Icon(Icons.Rounded.Person, null, tint = tokens.inkSecondary)
                                    },
                                    onClick = {
                                        menuOpen = false
                                        onDismiss()
                                        onOpenArtist(player.artist)
                                    },
                                )
                            }
                            val albumKey = currentTrack?.albumKey?.takeIf { it.isNotBlank() }
                            if (onOpenAlbum != null && albumKey != null) {
                                DropdownMenuItem(
                                    text = { Text("Ir al álbum", color = tokens.ink) },
                                    leadingIcon = {
                                        Icon(Icons.Rounded.Album, null, tint = tokens.inkSecondary)
                                    },
                                    onClick = {
                                        menuOpen = false
                                        onDismiss()
                                        onOpenAlbum(albumKey)
                                    },
                                )
                            }
                            // Studio edits a local file; remote playback uses the read-only Lyrics view.
                            if (player.trackId != 0L) {
                                DropdownMenuItem(
                                    text = { Text("Estudio de letras", color = tokens.ink) },
                                    leadingIcon = {
                                        Icon(Icons.Rounded.Tune, null, tint = tokens.inkSecondary)
                                    },
                                    onClick = {
                                        menuOpen = false
                                        onOpenLyricsStudio()
                                    },
                                )
                            }

                            HorizontalDivider(
                                color = tokens.ink.copy(alpha = 0.08f),
                                modifier = Modifier.padding(vertical = 4.dp),
                            )
                            Text(
                                text = "ESTILO DE FONDO",
                                style = CiaccoType.eyebrow.copy(fontSize = 10.sp),
                                color = tokens.inkSecondary,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                            )
                            BACKDROP_OPTIONS.forEach { (key, label) ->
                                val selected = activeBackdropKey == key
                                DropdownMenuItem(
                                    text = {
                                        Text(
                                            text = label,
                                            color = if (selected) tokens.ink else tokens.inkSecondary,
                                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                        )
                                    },
                                    trailingIcon = if (selected) {
                                        {
                                            Icon(
                                                imageVector = Icons.Rounded.Check,
                                                contentDescription = null,
                                                tint = tokens.ink,
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                    } else null,
                                    onClick = {
                                        menuOpen = false
                                        selectBackdrop(key)
                                    },
                                )
                            }
                        }
                    }
                }
            }

            // --- Dominant Hero Artwork with unified horizontal (skip) & vertical (dismiss) swipe ---
            Spacer(Modifier.height(10.dp))
            BoxWithConstraints(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(vertical = 8.dp)
                    .onGloballyPositioned { recordZone(1, it) },
                contentAlignment = Alignment.Center,
            ) {
                val edge = minOf(maxWidth - 8.dp, maxHeight - 8.dp, 376.dp).coerceAtLeast(180.dp)
                val coverShape = RoundedCornerShape(tokens.radii.heroCover)

                Box(
                    modifier = Modifier
                        .size(edge)
                        .graphicsLayer {
                            val drag = if (isDraggingArt) artDragX.floatValue else artSwipeX.value
                            translationX = drag * 0.42f
                            rotationZ = (drag / 48f).coerceIn(-5f, 5f)
                            val playingScale = if (player.playing || reduced) 1f else 0.94f
                            scaleX = playingScale
                            scaleY = playingScale
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    if (activeBackdropKey != "off") {
                        CoverBloomGlow(
                            palette = bloom,
                            playing = player.playing,
                            cornerRadius = tokens.radii.heroCover,
                            spread = 42.dp,
                            intensity = if (player.playing) 0.62f else 0.34f,
                            modifier = Modifier.size(edge),
                        )
                    }
                    AnimatedContent(
                        targetState = player.artworkId to player.artworkUrl,
                        transitionSpec = {
                            if (reduced) {
                                fadeIn(CiaccoMotion.FadeSpec) togetherWith fadeOut(CiaccoMotion.FadeSpec)
                            } else {
                                (fadeIn(CiaccoMotion.FadeSpec) + slideInHorizontally { it / 5 * swipeDirection }) togetherWith
                                    (fadeOut(CiaccoMotion.FadeSpec) + slideOutHorizontally { -it / 5 * swipeDirection })
                            }
                        },
                        label = "heroArt",
                    ) { (artId, artUrl) ->
                        ArtworkImage(
                            artworkId = artId,
                            artworkUrl = artUrl,
                            contentDescription = player.title,
                            size = edge,
                            corner = tokens.radii.heroCover,
                            showBorder = false,
                            modifier = Modifier
                                .aspectRatio(1f)
                                .shadow(
                                    elevation = if (tokens.dark) 36.dp else 24.dp,
                                    shape = coverShape,
                                    ambientColor = Color.Black.copy(alpha = if (tokens.dark) 0.72f else 0.24f),
                                    spotColor = Color.Black.copy(alpha = if (tokens.dark) 0.84f else 0.30f),
                                ),
                        )
                    }
                }
            }

            Spacer(Modifier.height(22.dp))

            // --- Title + Artist (tappable to open Artist detail) + Block / Favorite ---
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(3.dp),
                ) {
                    Text(
                        text = player.title.ifBlank { "Nada en reproducción" },
                        style = CiaccoType.playerTitle,
                        color = tokens.ink,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = player.artist.ifBlank { "Artista desconocido" },
                        style = CiaccoType.playerArtist,
                        color = tokens.inkSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = if (onOpenArtist != null && player.artist.isNotBlank()) {
                            Modifier
                                .clip(RoundedCornerShape(6.dp))
                                .clickable {
                                    onDismiss()
                                    onOpenArtist(player.artist)
                                }
                                .padding(vertical = 2.dp)
                        } else Modifier,
                    )
                }

                if (currentTrack != null) {
                    ReactionPairButtons(
                        loved = currentTrack.love > 0,
                        disliked = trackDisliked,
                        onLove = { repository.setLove(currentTrack) },
                        onDislike = {
                            if (onDislike != null) {
                                onDislike(currentTrack)
                            } else {
                                scope.launch {
                                    val result = if (trackDisliked) {
                                        repository.undoDislikeLocalTrack(currentTrack)
                                    } else {
                                        repository.dislikeLocalTrack(currentTrack)
                                    }
                                    result.onFailure {
                                        repository.notify(it.message ?: "No se pudo actualizar la preferencia")
                                    }
                                }
                            }
                        },
                        buttonSize = 44.dp,
                    )
                } else if (remote != null && remoteReactionState.value != null) {
                    ReactionPairButtons(
                        loved = remoteReactionState.value == "like",
                        disliked = remoteReactionState.value == "dislike",
                        onLove = { reactToRemote("like") },
                        onDislike = { reactToRemote("dislike") },
                        buttonSize = 44.dp,
                    )
                }
            }

            // Quiet audio metadata line (belongs strictly to Now Playing, never list rows).
            val metaParts = buildList {
                if (player.lossless) add("Lossless")
                player.streamBitrate?.takeIf { it > 0 }?.let { add("$it kbps") }
                player.streamSource?.takeIf { it.isNotBlank() }?.let(::add)
                analysis?.let { a ->
                    a.moodLabel.takeIf { it.isNotBlank() }?.let(::add)
                    a.bpm.takeIf { it > 0f }?.let { add("${it.roundToInt()} BPM") }
                    a.key.takeIf { it.isNotBlank() }?.let(::add)
                }
            }
            Spacer(Modifier.height(6.dp))
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(18.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                if (metaParts.isNotEmpty()) {
                    Text(
                        text = metaParts.joinToString(" · "),
                        style = CiaccoType.timecode.copy(fontSize = 11.5.sp),
                        color = tokens.inkSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            Spacer(Modifier.height(22.dp))

            // --- Isolated Wavy Progress Slot (0 parent recompositions) -----
            PlayerProgressSlot(
                repository = repository,
                player = player,
                activeColor = tokens.ink,
            )

            Spacer(Modifier.height(24.dp))

            // --- Spacious Floating Transport (only Play/Pause has white fill) ---
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .widthIn(max = 380.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                activeControls.forEach { id ->
                    when (id) {
                        "shuffle" -> CiaccoGlassIconButton(
                            icon = Icons.Rounded.Shuffle,
                            contentDescription = "Aleatorio",
                            onClick = { repository.setShuffle(!player.shuffle) },
                            size = 46.dp,
                            iconSize = 22.dp,
                            active = player.shuffle,
                            showActiveDot = true,
                            showSurface = false,
                            tint = if (player.shuffle) tokens.ink else tokens.inkMuted,
                        )

                        "previous" -> CiaccoGlassIconButton(
                            icon = Icons.Rounded.SkipPrevious,
                            contentDescription = "Anterior",
                            onClick = {
                                swipeDirection = -1
                                repository.previous()
                            },
                            size = 56.dp,
                            iconSize = 36.dp,
                            showSurface = false,
                            tint = tokens.ink,
                        )

                        "play" -> PlayPauseMorphButton(
                            playing = player.playing,
                            onClick = repository::toggle,
                            size = 76.dp,
                            containerColor = tokens.ink,
                            bloomGlow = true,
                        )

                        "next" -> CiaccoGlassIconButton(
                            icon = Icons.Rounded.SkipNext,
                            contentDescription = "Siguiente",
                            onClick = {
                                swipeDirection = 1
                                repository.next()
                            },
                            size = 56.dp,
                            iconSize = 36.dp,
                            showSurface = false,
                            tint = tokens.ink,
                        )

                        "repeat" -> {
                            val loopActive = player.loopMode != LoopMode.OFF
                            CiaccoGlassIconButton(
                                icon = if (player.loopMode == LoopMode.ONE) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                                contentDescription = "Repetir",
                                onClick = { repository.setLoop(player.loopMode.next()) },
                                size = 46.dp,
                                iconSize = 22.dp,
                                active = loopActive,
                                showActiveDot = true,
                                showSurface = false,
                                tint = if (loopActive) tokens.ink else tokens.inkMuted,
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(26.dp))

            // Expandable Volume slider toggled from `⋯` menu.
            AnimatedVisibility(
                visible = volumeExpanded,
                enter = expandVertically() + fadeIn(CiaccoMotion.FadeSpec),
                exit = shrinkVertically() + fadeOut(CiaccoMotion.FadeSpec),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 12.dp)
                        .clip(RoundedCornerShape(tokens.radii.pill))
                        .background(tokens.glassStrong)
                        .padding(horizontal = 14.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.VolumeDown,
                        contentDescription = null,
                        tint = tokens.inkSecondary,
                        modifier = Modifier.size(18.dp),
                    )
                    Slider(
                        value = volumeDraft,
                        onValueChange = {
                            volumeDraft = it
                            repository.setVolume(it)
                        },
                        colors = SliderDefaults.colors(
                            thumbColor = tokens.ink,
                            activeTrackColor = tokens.ink,
                            inactiveTrackColor = tokens.glassStrong,
                        ),
                        modifier = Modifier
                            .weight(1f)
                            .padding(horizontal = 6.dp),
                    )
                    Icon(
                        imageVector = Icons.Rounded.VolumeUp,
                        contentDescription = null,
                        tint = tokens.inkSecondary,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
            } // end main padded Column

            // --- YT Music-style liftable bottom handle (`A CONTINUACIÓN` · `LETRAS`) ---
            val drawerShape = RoundedCornerShape(topStart = 22.dp, topEnd = 22.dp)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .onGloballyPositioned { recordZone(2, it) }
                    .graphicsLayer {
                        val lift = if (isDraggingDrawer) drawerDragY.floatValue else drawerLiftY.value
                        translationY = lift.coerceIn(-88f, 0f)
                    }
                    .clip(drawerShape)
                    .background(tokens.ink.copy(alpha = if (tokens.dark) 0.065f else 0.055f))
                    .border(
                        width = 0.5.dp,
                        color = tokens.ink.copy(alpha = if (tokens.dark) 0.11f else 0.09f),
                        shape = drawerShape,
                    )
                    .navigationBarsPadding(),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box(
                    modifier = Modifier
                        .padding(top = 9.dp, bottom = 2.dp)
                        .size(width = 34.dp, height = 3.5.dp)
                        .clip(CircleShape)
                        .background(tokens.ink.copy(alpha = 0.28f)),
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp)
                        .padding(horizontal = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    DrawerTabLabel(
                        label = "A CONTINUACIÓN",
                        onClick = onOpenQueue,
                        modifier = Modifier.weight(1f),
                    )
                    DrawerTabLabel(
                        label = "LETRAS",
                        onClick = onOpenLyrics,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
        }
    }
}

/**
 * Isolated leaf composable feeding live audio meters solely into the GPU AGSL [CoverBloomBackdrop].
 * Collecting `progress` here prevents recomposing the hero cover, typography, or controls on ticks.
 */
@Composable
private fun AmbientBackdropSlot(
    repository: CoreRepository,
    bloom: BloomPalette,
    playing: Boolean,
    intensity: String,
    style: String,
) {
    val progress by repository.progress.collectAsStateWithLifecycle()
    val meters = progress.meters

    CoverBloomBackdrop(
        palette = bloom,
        playing = playing,
        intensity = intensity,
        style = style,
        energy = if (playing) meters.levelLow else 0f,
        mid = if (playing) meters.levelMid else 0f,
        high = if (playing) meters.levelHigh else 0f,
        kick = if (playing) meters.kickImpulse else 0f,
        modifier = Modifier.fillMaxSize(),
    )
}

/** Isolated leaf composable for the fine progress scrubber so ticks never recompose the sheet. */
@Composable
private fun PlayerProgressSlot(
    repository: CoreRepository,
    player: PlayerSnapshot,
    activeColor: Color,
) {
    val progress by repository.progress.collectAsStateWithLifecycle()
    val matching = progressMatchesPlayer(progress, player) && progress.durationMs > 0L
    WavyProgressBar(
        positionMs = if (matching) progress.positionMs else player.positionMs,
        durationMs = if (matching) progress.durationMs else player.durationMs,
        playing = player.playing,
        onSeek = repository::seek,
        activeColor = activeColor,
    )
}

@Composable
private fun DrawerTabLabel(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val tokens = CiaccoTheme.tokens
    val interaction = remember { MutableInteractionSource() }

    Box(
        modifier = modifier
            .height(44.dp)
            .pressScale(interaction, pressedScale = 0.94f)
            .clip(RoundedCornerShape(10.dp))
            .clickable(
                interactionSource = interaction,
                indication = null,
                role = Role.Tab,
                onClickLabel = label,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 0.9.sp,
            ),
            color = tokens.ink.copy(alpha = 0.80f),
            maxLines = 1,
        )
    }
}
