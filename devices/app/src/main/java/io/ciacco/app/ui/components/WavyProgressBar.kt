package io.ciacco.app.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.ciacco.app.core.formatDuration
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import kotlin.math.PI
import kotlin.math.sin
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive

/**
 * Refined flagship progress bar for Ciacco v6.
 *
 * - Crisp hairline elapsed track with a subtle, fluid sine wave ONLY while [playing] is true.
 * - Springs smoothly to a razor-sharp straight line when paused, scrubbing, or under reduced motion.
 * - Minimalist tactile bead thumb that expands gently with a soft halo while dragging.
 * - High-contrast tabular timecodes (>= 7:1 WCAG AAA against both dark OLED and light alabaster surfaces).
 * - Animation clock lives strictly inside the Canvas draw phase (**0 Compose recompositions per frame**).
 */
@Composable
fun WavyProgressBar(
    positionMs: Long,
    durationMs: Long,
    playing: Boolean,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
    showTimecodes: Boolean = true,
    activeColor: Color = CiaccoTheme.bloom.accent,
    trackColor: Color = if (CiaccoTheme.tokens.dark) {
        Color.White.copy(alpha = 0.24f)
    } else {
        Color.Black.copy(alpha = 0.16f)
    },
    waveHeight: Dp = 2.4.dp,
    strokeWidth: Dp = 2.5.dp,
    wavelength: Dp = 32.dp,
    accessibilityLabel: String = "Progreso de reproducción",
) {
    val tokens = CiaccoTheme.tokens
    val reduced = CiaccoTheme.reducedMotion

    var dragging by remember { mutableStateOf(false) }
    var dragFraction by remember { mutableFloatStateOf(0f) }

    val rawFraction = if (durationMs <= 0L) 0f else (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    val displayFraction = if (dragging) dragFraction else rawFraction
    val displayMs = if (dragging) (dragFraction * durationMs).toLong() else positionMs

    val waveActive = playing && !dragging && !reduced && durationMs > 0L
    val amplitudeScale by animateFloatAsState(
        targetValue = if (waveActive) 1f else 0f,
        animationSpec = CiaccoMotion.WaveAmplitudeSpring,
        label = "waveAmp",
    )
    val thumbScale by animateFloatAsState(
        targetValue = if (dragging) 1.42f else 1f,
        animationSpec = CiaccoMotion.PressSpring,
        label = "thumbScale",
    )

    val phaseState = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(waveActive) {
        if (!waveActive) return@LaunchedEffect
        var last = withFrameNanos { it }
        while (isActive) {
            // Pace wave phase smoothly at ~60 fps so HWUI never redraws the full 120 Hz screen needlessly.
            delay(16L)
            val now = withFrameNanos { it }
            val dt = ((now - last) / 1_000_000_000f).coerceIn(0.004f, 0.06f)
            last = now
            phaseState.floatValue = (phaseState.floatValue + dt * 3.1f) % (2f * PI.toFloat())
        }
    }

    val wavePath = remember { Path() }
    val thumbCore = remember(activeColor, tokens.dark) {
        if (tokens.dark) lerp(activeColor, Color.White, 0.68f)
        else lerp(activeColor, Color.Black, 0.12f)
    }
    val lineLeadColor = remember(activeColor, tokens.dark) {
        if (tokens.dark) lerp(activeColor, Color.White, 0.32f) else activeColor
    }

    // Pure neutral high-contrast tabular timecodes (zero blue-slate gray; >= 7:1 over OLED + bloom).
    val timecodeColor = when {
        dragging && tokens.dark -> Color.White
        dragging -> Color(0xFF0A0A0C)
        tokens.dark -> Color.White.copy(alpha = 0.90f)
        else -> Color(0xFF141416)
    }
    val totalTimecodeColor = if (tokens.dark) {
        Color.White.copy(alpha = 0.80f)
    } else {
        Color(0xFF141416).copy(alpha = 0.78f)
    }

    Column(modifier = modifier.fillMaxWidth()) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(42.dp)
                .graphicsLayer { }
                .semantics {
                    contentDescription = accessibilityLabel
                    progressBarRangeInfo = ProgressBarRangeInfo(displayFraction, 0f..1f)
                    setProgress { target ->
                        if (durationMs <= 0L) false
                        else {
                            onSeek((target.coerceIn(0f, 1f) * durationMs).toLong())
                            true
                        }
                    }
                }
                .pointerInput(durationMs) {
                    if (durationMs <= 0L) return@pointerInput
                    detectTapGestures { offset ->
                        val frac = (offset.x / size.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                        onSeek((frac * durationMs).toLong())
                    }
                }
                .pointerInput(durationMs) {
                    if (durationMs <= 0L) return@pointerInput
                    detectHorizontalDragGestures(
                        onDragStart = { offset ->
                            dragging = true
                            dragFraction = (offset.x / size.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                        },
                        onHorizontalDrag = { change, _ ->
                            change.consume()
                            dragFraction = (change.position.x / size.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                        },
                        onDragEnd = {
                            onSeek((dragFraction * durationMs).toLong())
                            dragging = false
                        },
                        onDragCancel = {
                            dragging = false
                        },
                    )
                },
        ) {
            val midY = size.height * 0.5f
            val strokePx = strokeWidth.toPx()
            val inset = 6.dp.toPx()
            val usableWidth = (size.width - inset * 2f).coerceAtLeast(1f)
            val thumbX = inset + usableWidth * displayFraction

            // Crisp remaining track
            if (thumbX < size.width - inset) {
                drawLine(
                    color = trackColor,
                    start = Offset(thumbX, midY),
                    end = Offset(size.width - inset, midY),
                    strokeWidth = (strokePx * 0.78f).coerceAtLeast(1.8.dp.toPx()),
                    cap = StrokeCap.Round,
                )
            }

            // Elapsed crisp track (with subtle harmonic wave while playing)
            if (thumbX > inset + 0.5f) {
                val ampPx = waveHeight.toPx() * amplitudeScale
                if (ampPx < 0.08f) {
                    drawLine(
                        brush = Brush.horizontalGradient(
                            colors = listOf(activeColor.copy(alpha = 0.86f), lineLeadColor),
                            startX = inset,
                            endX = thumbX,
                        ),
                        start = Offset(inset, midY),
                        end = Offset(thumbX, midY),
                        strokeWidth = strokePx,
                        cap = StrokeCap.Round,
                    )
                } else {
                    val wlPx = wavelength.toPx().coerceAtLeast(14f)
                    val phase = phaseState.floatValue
                    val step = 1.8.dp.toPx()
                    val fadeInPx = 14.dp.toPx()
                    val fadeOutPx = 16.dp.toPx()

                    wavePath.reset()
                    var prevX = inset
                    var prevY = midY
                    wavePath.moveTo(inset, midY)

                    var x = inset + step
                    while (x < thumbX) {
                        val edgeFade = ((x - inset) / fadeInPx).coerceIn(0f, 1f) *
                            ((thumbX - x) / fadeOutPx).coerceIn(0f, 1f)
                        val y = midY + sin(((x - inset) / wlPx) * 2f * PI.toFloat() - phase) * ampPx * edgeFade
                        val midX = (prevX + x) * 0.5f
                        val midSampleY = (prevY + y) * 0.5f
                        wavePath.quadraticTo(prevX, prevY, midX, midSampleY)
                        prevX = x
                        prevY = y
                        x += step
                    }
                    wavePath.quadraticTo(prevX, prevY, thumbX, midY)

                    // Whisper chromatic sheen under the wave while playing
                    drawPath(
                        path = wavePath,
                        color = activeColor.copy(alpha = 0.16f * amplitudeScale),
                        style = Stroke(
                            width = strokePx * 2.15f,
                            cap = StrokeCap.Round,
                            join = StrokeJoin.Round,
                        ),
                    )

                    drawPath(
                        path = wavePath,
                        brush = Brush.horizontalGradient(
                            colors = listOf(activeColor.copy(alpha = 0.84f), lineLeadColor),
                            startX = inset,
                            endX = thumbX,
                        ),
                        style = Stroke(
                            width = strokePx,
                            cap = StrokeCap.Round,
                            join = StrokeJoin.Round,
                        ),
                    )
                }
            }

            // Minimalist tactile bead thumb
            val thumbRadius = 4.4.dp.toPx() * thumbScale
            if (dragging) {
                drawCircle(
                    color = activeColor.copy(alpha = 0.24f),
                    radius = thumbRadius * 2.15f,
                    center = Offset(thumbX, midY),
                )
            }
            // Subtle dark/light rim separates the bead sharply over any album bloom
            drawCircle(
                color = if (tokens.dark) Color.Black.copy(alpha = 0.36f) else Color.White.copy(alpha = 0.72f),
                radius = thumbRadius + 1.dp.toPx(),
                center = Offset(thumbX, midY),
            )
            drawCircle(
                color = thumbCore,
                radius = thumbRadius,
                center = Offset(thumbX, midY),
            )
        }

        if (showTimecodes) {
            Spacer(Modifier.height(1.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = formatDuration(displayMs),
                    style = CiaccoType.timecode,
                    color = timecodeColor,
                )
                Text(
                    text = formatDuration(durationMs),
                    style = CiaccoType.timecode,
                    color = totalTimecodeColor,
                )
            }
        }
    }
}
