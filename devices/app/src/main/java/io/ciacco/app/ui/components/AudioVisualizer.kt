package io.ciacco.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.ciacco.app.core.AudioMeters
import io.ciacco.app.ui.theme.BloomPalette
import io.ciacco.app.ui.theme.CiaccoTheme
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive

/**
 * Selectable atmospheric audio visualizer modes for Ciacco v6.
 * All active modes render as fluid organic light behind the hero artwork and controls
 * (zero vertical bar blocks stealing layout height).
 */
@Immutable
enum class VisualizerMode(val label: String) {
    /** Full-bleed translucent silk waves flowing organically across the screen behind controls. */
    AURORA("Aurora"),
    /** Soft concentric aura rings & delicate halo radiating gently behind the album cover. */
    PULSE("Pulse"),
    /** Mirrored liquid-light sound horizon ribbon (kept under SPECTRUM key for compatibility). */
    SPECTRUM("Fluido"),
    /** Visual silence (0% CPU/GPU). */
    OFF("Off");

    fun next(): VisualizerMode {
        val list = entries
        return list[(ordinal + 1) % list.size]
    }

    companion object {
        fun fromKey(key: String?): VisualizerMode =
            entries.firstOrNull { it.name.equals(key, ignoreCase = true) } ?: AURORA
    }
}

private const val TWO_PI = (2.0 * PI).toFloat()
private const val WAVE_SAMPLES = 40
private const val SETTLE_EPSILON = 0.0018f
private const val FRAME_PACING_MS = 16L // ~60 fps silky waves without saturating 120 Hz HWUI bus

/**
 * Pre-allocated DSP smoothing engine driving atmospheric visualizer modes
 * with zero per-frame allocations and zero Compose recompositions.
 */
private class AmbientVisualizerEngine(
    val petalCount: Int,
) {
    // Smoothed core meter envelopes
    var low = 0f
    var mid = 0f
    var high = 0f
    var rms = 0f
    var kick = 0f
    var transient = 0f
    var centroid = 0.45f
    var midMs = 0f
    var sideMs = 0f
    var pan = 0f
    var phase = 0f
    var ringPhase = 0f

    // Normalized silk wave sample buffers (3 layers)
    val waveLow = FloatArray(WAVE_SAMPLES)
    val waveMid = FloatArray(WAVE_SAMPLES)
    val waveHigh = FloatArray(WAVE_SAMPLES)
    val edgeEnv = FloatArray(WAVE_SAMPLES)

    // Mirrored liquid horizon upper/lower offsets
    val ribbonUpper = FloatArray(WAVE_SAMPLES)
    val ribbonLower = FloatArray(WAVE_SAMPLES)

    // Radial halo petals (for CoverPulseVisualizer)
    val petals = FloatArray(petalCount)
    val petalPeaks = FloatArray(petalCount)
    val petalLowW = FloatArray(petalCount)
    val petalMidW = FloatArray(petalCount)
    val petalHighW = FloatArray(petalCount)

    // Reusable paths (never reallocated during draw)
    val pathLow = Path()
    val pathMid = Path()
    val pathHigh = Path()
    val ridgeLow = Path()
    val ridgeMid = Path()
    val ridgeHigh = Path()

    init {
        for (i in 0 until petalCount) {
            val theta = (i.toFloat() / petalCount) * TWO_PI
            val sym = abs(sin(theta))
            petalLowW[i] = exp(-(sym * sym) / 0.24f)
            petalMidW[i] = exp(-((sym - 0.48f) * (sym - 0.48f)) / 0.16f)
            petalHighW[i] = exp(-((sym - 0.90f) * (sym - 0.90f)) / 0.18f)
        }

        // Gentle raised-cosine window for the mirrored horizon ribbon so edges taper smoothly.
        for (i in 0 until WAVE_SAMPLES) {
            val t = i.toFloat() / (WAVE_SAMPLES - 1)
            val hann = 0.5f * (1f - cos(t * TWO_PI))
            edgeEnv[i] = hann.pow(0.55f)
        }
    }

    /**
     * Advances envelopes and atmospheric wave buffers.
     * Returns true while residual energy remains so pause transitions settle serenely to rest
     * before exiting the coroutine loop (**0% CPU/GPU at rest**).
     */
    fun step(
        meters: AudioMeters,
        playing: Boolean,
        mode: VisualizerMode,
        dt: Float,
    ): Boolean {
        val tLow = if (playing) perceptualCurve(meters.levelLow, 2.35f) else 0f
        val tMid = if (playing) perceptualCurve(meters.levelMid, 3.20f) else 0f
        val tHigh = if (playing) perceptualCurve(meters.levelHigh, 5.20f) else 0f
        val tRms = if (playing) perceptualCurve(meters.level, 2.55f) else 0f
        val tKick = if (playing) meters.kickImpulse.coerceIn(0f, 1f) else 0f
        val tTrans = if (playing) meters.transientStrength.coerceIn(0f, 1f) else 0f
        val tCentroid = if (playing) meters.spectralCentroid.coerceIn(0f, 1f) else centroid
        val tMidMs = if (playing) perceptualCurve(meters.midLevel, 2.60f) else 0f
        val tSideMs = if (playing) perceptualCurve(meters.sideLevel, 4.40f) else 0f
        val tPan = if (playing) meters.stereoPan.coerceIn(-1f, 1f) else 0f

        low = smoothEnv(low, tLow, attackRate = 18f, releaseRate = 6.2f, dt = dt)
        mid = smoothEnv(mid, tMid, attackRate = 14f, releaseRate = 5.6f, dt = dt)
        high = smoothEnv(high, tHigh, attackRate = 22f, releaseRate = 7.8f, dt = dt)
        rms = smoothEnv(rms, tRms, attackRate = 9f, releaseRate = 3.8f, dt = dt)
        kick = smoothEnv(kick, tKick, attackRate = 30f, releaseRate = 6.8f, dt = dt)
        transient = smoothEnv(transient, tTrans, attackRate = 26f, releaseRate = 8.4f, dt = dt)
        centroid = smoothEnv(centroid, tCentroid, attackRate = 5f, releaseRate = 5f, dt = dt)
        midMs = smoothEnv(midMs, tMidMs, attackRate = 13f, releaseRate = 5.5f, dt = dt)
        sideMs = smoothEnv(sideMs, tSideMs, attackRate = 16f, releaseRate = 6.6f, dt = dt)
        pan = smoothEnv(pan, tPan, attackRate = 7f, releaseRate = 4.2f, dt = dt)

        val overall = max(max(low, max(mid, high)), rms)
        if (playing && overall > 0.004f) {
            val speed = 0.85f + rms * 1.45f + transient * 0.45f
            phase = (phase + dt * speed) % (TWO_PI * 16f)
            ringPhase = (ringPhase + dt * (0.28f + rms * 0.42f + kick * 0.35f)) % 1f
        }

        var maxResidual = max(overall, max(kick, transient))

        when (mode) {
            VisualizerMode.AURORA -> {
                val p = phase
                val ampLow = (low * 0.86f + kick * 0.36f).coerceIn(0f, 1.05f)
                val ampMid = (mid * 0.82f + midMs * 0.24f + transient * 0.14f).coerceIn(0f, 1.0f)
                val ampHigh = (high * 0.78f + sideMs * 0.30f + transient * 0.24f).coerceIn(0f, 1.0f)

                for (i in 0 until WAVE_SAMPLES) {
                    val t = i.toFloat() / (WAVE_SAMPLES - 1)
                    // Open edge-to-edge cinema curtain feel (softly tapers without pinching to 0).
                    val curtainEnv = 0.42f + 0.58f * edgeEnv[i]
                    val panLean = 1f + (t - 0.5f) * pan * 0.20f

                    val wLow = sin(t * TWO_PI * 1.15f - p * 0.78f) * 0.65f +
                        sin(t * TWO_PI * 1.85f + p * 0.42f) * 0.35f
                    val wMid = sin(t * TWO_PI * 1.75f + p * 1.08f + 1.3f) * 0.60f +
                        cos(t * TWO_PI * 2.65f - p * 0.66f) * 0.40f
                    val wHigh = sin(t * TWO_PI * 2.80f - p * 1.42f + 2.4f) * 0.55f +
                        sin(t * TWO_PI * 4.10f + p * 0.96f + 0.7f) * 0.45f

                    val targetLow = if (playing) (wLow * 0.45f + 0.55f) * ampLow * curtainEnv * panLean else 0f
                    val targetMid = if (playing) (wMid * 0.48f + 0.52f) * ampMid * curtainEnv * panLean else 0f
                    val targetHigh = if (playing) (wHigh * 0.50f + 0.50f) * ampHigh * curtainEnv * panLean else 0f

                    waveLow[i] = smoothEnv(waveLow[i], targetLow, 11f, 4.8f, dt)
                    waveMid[i] = smoothEnv(waveMid[i], targetMid, 13f, 5.2f, dt)
                    waveHigh[i] = smoothEnv(waveHigh[i], targetHigh, 16f, 6.4f, dt)

                    if (!playing) {
                        if (waveLow[i] < 0.001f) waveLow[i] = 0f
                        if (waveMid[i] < 0.001f) waveMid[i] = 0f
                        if (waveHigh[i] < 0.001f) waveHigh[i] = 0f
                    }
                    maxResidual = max(maxResidual, max(waveLow[i], max(waveMid[i], waveHigh[i])))
                }
            }

            VisualizerMode.SPECTRUM -> {
                val p = phase
                val amp = (low * 0.62f + mid * 0.48f + kick * 0.34f).coerceIn(0f, 1.0f)
                val shimmer = (high * 0.58f + sideMs * 0.36f + transient * 0.28f).coerceIn(0f, 1.0f)
                for (i in 0 until WAVE_SAMPLES) {
                    val t = i.toFloat() / (WAVE_SAMPLES - 1)
                    val env = edgeEnv[i]
                    val panLean = 1f + (t - 0.5f) * pan * 0.22f

                    val crest = (sin(t * TWO_PI * 1.9f - p * 1.25f) * 0.55f +
                        cos(t * TWO_PI * 3.1f + p * 0.72f) * 0.45f) * 0.40f + 0.60f
                    val detail = (sin(t * TWO_PI * 3.8f + p * 1.65f + 0.8f) * 0.5f + 0.5f)

                    val tUp = if (playing) (amp * crest + shimmer * detail * 0.38f) * env * panLean else 0f
                    val tLo = if (playing) (amp * (1.06f - crest * 0.32f) * 0.72f + low * 0.26f) * env * panLean else 0f

                    ribbonUpper[i] = smoothEnv(ribbonUpper[i], tUp.coerceIn(0f, 1f), 16f, 5.8f, dt)
                    ribbonLower[i] = smoothEnv(ribbonLower[i], tLo.coerceIn(0f, 1f), 14f, 5.4f, dt)

                    if (!playing) {
                        if (ribbonUpper[i] < 0.001f) ribbonUpper[i] = 0f
                        if (ribbonLower[i] < 0.001f) ribbonLower[i] = 0f
                    }
                    maxResidual = max(maxResidual, max(ribbonUpper[i], ribbonLower[i]))
                }
            }

            VisualizerMode.PULSE -> {
                for (i in 0 until petalCount) {
                    val theta = (i.toFloat() / petalCount) * TWO_PI
                    val wave1 = sin(theta * 4f + phase * 1.15f) * 0.5f + 0.5f
                    val wave2 = cos(theta * 6f - phase * 0.78f) * 0.5f + 0.5f
                    val ripple = 0.74f + 0.26f * (0.60f * wave1 + 0.40f * wave2)
                    val panShift = (1f + cos(theta) * pan * 0.14f).coerceIn(0.86f, 1.14f)

                    val raw = (low * petalLowW[i] * 0.92f +
                        mid * petalMidW[i] * 0.88f +
                        high * petalHighW[i] * 0.82f +
                        kick * 0.40f * (0.45f + 0.55f * petalLowW[i]) +
                        transient * 0.22f * petalHighW[i] +
                        sideMs * 0.16f * petalHighW[i]) * ripple * panShift

                    val target = if (playing && overall > 0.003f) raw.coerceIn(0f, 1f) else 0f
                    val next = smoothEnv(petals[i], target, attackRate = 22f, releaseRate = 6.8f, dt = dt)
                    petals[i] = if (next < 0.001f && target == 0f) 0f else next

                    if (petals[i] >= petalPeaks[i]) {
                        petalPeaks[i] = petals[i]
                    } else {
                        petalPeaks[i] = max(petals[i], petalPeaks[i] - dt * 0.78f)
                    }
                    if (!playing && petalPeaks[i] < 0.002f) petalPeaks[i] = 0f

                    if (petals[i] > maxResidual) maxResidual = petals[i]
                    if (petalPeaks[i] > maxResidual) maxResidual = petalPeaks[i]
                }
            }

            VisualizerMode.OFF -> {
                resetImmediate()
                return false
            }
        }

        return maxResidual > SETTLE_EPSILON
    }

    fun resetImmediate() {
        low = 0f; mid = 0f; high = 0f; rms = 0f
        kick = 0f; transient = 0f; midMs = 0f; sideMs = 0f; pan = 0f
        waveLow.fill(0f); waveMid.fill(0f); waveHigh.fill(0f)
        ribbonUpper.fill(0f); ribbonLower.fill(0f)
        petals.fill(0f); petalPeaks.fill(0f)
    }
}

/**
 * Calibrated soft-knee curve matched to `ciacco-core` raw RMS band meters
 * (typical mastered tracks hover ~0.08..0.40 RMS in lows and ~0.01..0.12 in highs).
 */
private fun perceptualCurve(raw: Float, gain: Float): Float {
    val x = raw.coerceAtLeast(0f) * gain
    if (x <= 0.0001f) return 0f
    val compressed = x / (1f + x * 0.42f)
    return compressed.coerceIn(0f, 1f).pow(0.76f)
}

private fun smoothEnv(
    current: Float,
    target: Float,
    attackRate: Float,
    releaseRate: Float,
    dt: Float,
): Float {
    val rate = if (target > current) attackRate else releaseRate
    val alpha = 1f - exp(-rate * dt)
    return current + (target - current) * alpha
}

/**
 * Full-bleed atmospheric audio visualizer designed to live **behind** the hero album artwork
 * and transport controls in `NowPlayingSheet` — occupies ZERO vertical layout height.
 *
 * Performance contract:
 * - Isolated into its own HWUI layer via `.graphicsLayer { }`.
 * - Frame pacing at ~60 fps (`delay(16L)`) + `withFrameNanos` read strictly in draw phase
 *   (**0 Compose recompositions per frame** and smooth headroom on 120 Hz OLED devices).
 * - Settles serenely to zero on pause and exits the coroutine completely (**0% CPU/GPU at rest**).
 * - Luminous colors derived from `BloomPalette` mixed toward pure white so light glows cleanly
 *   over vivid album blooms without ever turning muddy or gray.
 */
@Composable
fun AmbientAudioBackdrop(
    meters: AudioMeters,
    playing: Boolean,
    mode: VisualizerMode,
    modifier: Modifier = Modifier,
    palette: BloomPalette = CiaccoTheme.bloom,
    darkTheme: Boolean = CiaccoTheme.tokens.dark,
    reducedMotion: Boolean = CiaccoTheme.reducedMotion,
    heroCenterYFraction: Float = 0.36f,
) {
    if (mode == VisualizerMode.OFF) return

    val engine = remember { AmbientVisualizerEngine(petalCount = 56) }
    val latestMeters by rememberUpdatedState(meters)
    val frameTick = remember { mutableIntStateOf(0) }
    val masterAlpha = remember { mutableFloatStateOf(0f) }

    LaunchedEffect(playing, mode, reducedMotion, engine) {
        if (reducedMotion) {
            engine.resetImmediate()
            masterAlpha.floatValue = 0f
            frameTick.intValue++
            return@LaunchedEffect
        }
        var lastNanos = withFrameNanos { it }
        while (isActive) {
            delay(FRAME_PACING_MS)
            val now = withFrameNanos { it }
            val dt = ((now - lastNanos) / 1_000_000_000f).coerceIn(0.004f, 0.06f)
            lastNanos = now
            val hasEnergy = engine.step(latestMeters, playing, mode, dt)
            val targetAlpha = if (playing) 1f else 0f
            masterAlpha.floatValue = smoothEnv(masterAlpha.floatValue, targetAlpha, 8f, 4.5f, dt)
            frameTick.intValue++
            if (!playing && !hasEnergy && masterAlpha.floatValue < 0.01f) {
                engine.resetImmediate()
                masterAlpha.floatValue = 0f
                frameTick.intValue++
                break
            }
        }
    }

    Canvas(
        modifier = modifier
            .fillMaxSize()
            .graphicsLayer { }
            .clearAndSetSemantics {},
    ) {
        @Suppress("UNUSED_EXPRESSION")
        frameTick.intValue
        val alpha = masterAlpha.floatValue
        if (alpha <= 0.005f) return@Canvas

        when (mode) {
            VisualizerMode.AURORA -> drawAmbientSilkAurora(
                engine = engine,
                palette = palette,
                darkTheme = darkTheme,
                masterAlpha = alpha,
                anchorY = size.height * 0.72f,
                amplitude = size.height * 0.24f,
                showHorizon = false,
            )
            VisualizerMode.PULSE -> drawAmbientPulseRings(
                engine = engine,
                palette = palette,
                darkTheme = darkTheme,
                masterAlpha = alpha,
                centerY = size.height * heroCenterYFraction,
            )
            VisualizerMode.SPECTRUM -> drawMirroredFluidHorizon(
                engine = engine,
                palette = palette,
                darkTheme = darkTheme,
                masterAlpha = alpha,
                horizonY = size.height * 0.61f,
                maxSpread = size.height * 0.14f,
            )
            VisualizerMode.OFF -> Unit
        }
    }
}

/**
 * Compact standalone atmospheric visualizer (replaces vertical bar blocks cleanly everywhere).
 * Renders fluid silk waves, concentric pulse, or mirrored liquid-light horizon with zero
 * background boxes and zero Compose recompositions per frame.
 */
@Composable
fun AudioVisualizer(
    meters: AudioMeters,
    playing: Boolean,
    mode: VisualizerMode,
    modifier: Modifier = Modifier,
    palette: BloomPalette = CiaccoTheme.bloom,
    @Suppress("UNUSED_PARAMETER") barCount: Int = 32,
    darkTheme: Boolean = CiaccoTheme.tokens.dark,
    reducedMotion: Boolean = CiaccoTheme.reducedMotion,
) {
    if (mode == VisualizerMode.OFF) return

    val engine = remember { AmbientVisualizerEngine(petalCount = 48) }
    val latestMeters by rememberUpdatedState(meters)
    val frameTick = remember { mutableIntStateOf(0) }

    LaunchedEffect(playing, mode, reducedMotion, engine) {
        if (reducedMotion) {
            engine.resetImmediate()
            frameTick.intValue++
            return@LaunchedEffect
        }
        var lastNanos = withFrameNanos { it }
        while (isActive) {
            delay(FRAME_PACING_MS)
            val now = withFrameNanos { it }
            val dt = ((now - lastNanos) / 1_000_000_000f).coerceIn(0.004f, 0.06f)
            lastNanos = now
            val hasEnergy = engine.step(latestMeters, playing, mode, dt)
            frameTick.intValue++
            if (!playing && !hasEnergy) {
                engine.resetImmediate()
                frameTick.intValue++
                break
            }
        }
    }

    Canvas(
        modifier = modifier
            .fillMaxWidth()
            .height(64.dp)
            .graphicsLayer { }
            .clearAndSetSemantics {},
    ) {
        @Suppress("UNUSED_EXPRESSION")
        frameTick.intValue

        when (mode) {
            VisualizerMode.AURORA -> drawAmbientSilkAurora(
                engine = engine,
                palette = palette,
                darkTheme = darkTheme,
                masterAlpha = 1f,
                anchorY = size.height * 0.90f,
                amplitude = size.height * 0.78f,
                showHorizon = true,
            )
            VisualizerMode.PULSE -> drawAmbientPulseRings(
                engine = engine,
                palette = palette,
                darkTheme = darkTheme,
                masterAlpha = 1f,
                centerY = size.height * 0.5f,
            )
            VisualizerMode.SPECTRUM -> drawMirroredFluidHorizon(
                engine = engine,
                palette = palette,
                darkTheme = darkTheme,
                masterAlpha = 1f,
                horizonY = size.height * 0.5f,
                maxSpread = size.height * 0.44f,
            )
            VisualizerMode.OFF -> Unit
        }
    }
}

/**
 * Subtle radial petal & breathing corona halo designed to sit directly behind the hero album artwork.
 * Always ensure the outer container has room on all 4 sides (`edge + coverInset * 2 <= availableWidth`).
 */
@Composable
fun CoverPulseVisualizer(
    meters: AudioMeters,
    playing: Boolean,
    modifier: Modifier = Modifier,
    palette: BloomPalette = CiaccoTheme.bloom,
    enabled: Boolean = true,
    petalCount: Int = 56,
    coverInset: Dp = 24.dp,
    cornerRadius: Dp = 20.dp,
    darkTheme: Boolean = CiaccoTheme.tokens.dark,
    reducedMotion: Boolean = CiaccoTheme.reducedMotion,
) {
    if (!enabled) return

    val clampedPetals = petalCount.coerceIn(36, 72)
    val engine = remember(clampedPetals) { AmbientVisualizerEngine(petalCount = clampedPetals) }
    val latestMeters by rememberUpdatedState(meters)
    val frameTick = remember { mutableIntStateOf(0) }
    val activeAlpha = remember { mutableFloatStateOf(0f) }

    LaunchedEffect(playing, reducedMotion, engine) {
        if (reducedMotion) {
            engine.resetImmediate()
            activeAlpha.floatValue = 0f
            frameTick.intValue++
            return@LaunchedEffect
        }
        var lastNanos = withFrameNanos { it }
        while (isActive) {
            delay(FRAME_PACING_MS)
            val now = withFrameNanos { it }
            val dt = ((now - lastNanos) / 1_000_000_000f).coerceIn(0.004f, 0.06f)
            lastNanos = now
            val hasEnergy = engine.step(latestMeters, playing, VisualizerMode.PULSE, dt)
            val targetAlpha = if (playing) 1f else 0f
            activeAlpha.floatValue = smoothEnv(activeAlpha.floatValue, targetAlpha, 10f, 5.0f, dt)
            frameTick.intValue++
            if (!playing && !hasEnergy && activeAlpha.floatValue < 0.01f) {
                engine.resetImmediate()
                activeAlpha.floatValue = 0f
                frameTick.intValue++
                break
            }
        }
    }

    Canvas(
        modifier = modifier
            .graphicsLayer { }
            .clearAndSetSemantics {},
    ) {
        @Suppress("UNUSED_EXPRESSION")
        frameTick.intValue
        val alpha = activeAlpha.floatValue
        if (alpha <= 0.005f) return@Canvas

        val insetPx = coverInset.toPx()
        val halfMin = min(size.width, size.height) * 0.5f
        val innerRadius = (halfMin - insetPx).coerceAtLeast(halfMin * 0.50f)
        val maxPetalLen = (halfMin - innerRadius - 3.dp.toPx()).coerceAtLeast(8.dp.toPx())

        drawRadialCoverHalo(
            engine = engine,
            palette = palette,
            darkTheme = darkTheme,
            innerRadius = innerRadius,
            maxPetalLength = maxPetalLen,
            roundedCornerRadius = cornerRadius.toPx(),
            strokeWidthPx = 2.0.dp.toPx(),
            masterAlpha = alpha,
        )
    }
}

private fun DrawScope.drawAmbientSilkAurora(
    engine: AmbientVisualizerEngine,
    palette: BloomPalette,
    darkTheme: Boolean,
    masterAlpha: Float,
    anchorY: Float,
    amplitude: Float,
    showHorizon: Boolean,
) {
    val w = size.width

    if (showHorizon) {
        val horizonColor = if (darkTheme) Color.White.copy(alpha = 0.14f) else Color.Black.copy(alpha = 0.12f)
        drawLine(
            color = horizonColor,
            start = Offset(0f, anchorY),
            end = Offset(w, anchorY),
            strokeWidth = 1.dp.toPx(),
            cap = StrokeCap.Round,
        )
    }

    // Soft atmospheric bottom wash synced strictly to live kick & low RMS
    val washEnergy = (engine.low * 0.55f + engine.kick * 0.55f).coerceIn(0f, 1f) * masterAlpha
    if (!showHorizon && washEnergy > 0.02f) {
        val washColor = if (darkTheme) lerp(palette.primary, Color.White, 0.25f) else palette.primary
        val washR = w * (0.72f + engine.kick * 0.18f)
        val washCenter = Offset(w * (0.5f + engine.pan * 0.14f), anchorY - amplitude * 0.18f)
        drawCircle(
            brush = Brush.radialGradient(
                colorStops = arrayOf(
                    0f to washColor.copy(alpha = (0.18f * washEnergy)),
                    0.55f to washColor.copy(alpha = (0.06f * washEnergy)),
                    1f to Color.Transparent,
                ),
                center = washCenter,
                radius = washR,
            ),
            radius = washR,
            center = washCenter,
        )
    }

    val cLowFill = if (darkTheme) lerp(palette.secondary, Color.White, 0.35f) else lerp(palette.secondary, Color.Black, 0.10f)
    val cMidFill = if (darkTheme) lerp(palette.primary, Color.White, 0.38f) else lerp(palette.primary, Color.Black, 0.14f)
    val cHighFill = if (darkTheme) lerp(palette.tertiary, Color.White, 0.42f) else lerp(palette.tertiary, Color.Black, 0.12f)

    val cLowRidge = if (darkTheme) lerp(palette.secondary, Color.White, 0.56f) else lerp(palette.secondary, Color.Black, 0.25f)
    val cMidRidge = if (darkTheme) lerp(palette.accent, Color.White, 0.52f) else lerp(palette.accent, Color.Black, 0.22f)
    val cHighRidge = if (darkTheme) lerp(palette.accent, Color.White, 0.80f) else lerp(palette.primary, Color.Black, 0.30f)

    val depthMul = if (showHorizon) 1.0f else 0.72f
    val fillMul = (if (darkTheme) 1.0f else 0.72f) * masterAlpha * depthMul

    // 1. Sub / Bass silk curtain (deepest, slowest)
    drawSmoothWaveLayer(
        samples = engine.waveLow,
        fillPath = engine.pathLow,
        ridgePath = engine.ridgeLow,
        width = w,
        baseY = anchorY,
        maxAmp = amplitude * 1.05f,
        fillTop = cLowFill.copy(alpha = 0.34f * fillMul),
        fillBottom = Color.Transparent,
        ridgeColor = cLowRidge.copy(alpha = 0.42f * masterAlpha),
        ridgeStrokePx = 1.4.dp.toPx(),
    )

    // 2. Mid / Vocal silk ribbon
    drawSmoothWaveLayer(
        samples = engine.waveMid,
        fillPath = engine.pathMid,
        ridgePath = engine.ridgeMid,
        width = w,
        baseY = anchorY + (if (showHorizon) 0f else 18.dp.toPx()),
        maxAmp = amplitude * 0.92f,
        fillTop = cMidFill.copy(alpha = 0.32f * fillMul),
        fillBottom = Color.Transparent,
        ridgeColor = cMidRidge.copy(alpha = 0.56f * masterAlpha),
        ridgeStrokePx = 1.5.dp.toPx(),
    )

    // 3. Air / Treble gossamer highlight crest
    drawSmoothWaveLayer(
        samples = engine.waveHigh,
        fillPath = engine.pathHigh,
        ridgePath = engine.ridgeHigh,
        width = w,
        baseY = anchorY + (if (showHorizon) 0f else 8.dp.toPx()),
        maxAmp = amplitude * 0.76f,
        fillTop = cHighFill.copy(alpha = 0.24f * fillMul),
        fillBottom = Color.Transparent,
        ridgeColor = cHighRidge.copy(alpha = 0.64f * masterAlpha),
        ridgeStrokePx = 1.15.dp.toPx(),
    )
}

/**
 * Mirrored liquid-light horizon ribbon (zero vertical bars).
 */
private fun DrawScope.drawMirroredFluidHorizon(
    engine: AmbientVisualizerEngine,
    palette: BloomPalette,
    darkTheme: Boolean,
    masterAlpha: Float,
    horizonY: Float,
    maxSpread: Float,
) {
    val w = size.width
    val count = WAVE_SAMPLES
    val dx = w / (count - 1)

    var peak = 0f
    for (i in 0 until count) {
        if (engine.ribbonUpper[i] > peak) peak = engine.ribbonUpper[i]
        if (engine.ribbonLower[i] > peak) peak = engine.ribbonLower[i]
    }
    if (peak < 0.004f) {
        drawLine(
            color = (if (darkTheme) Color.White else Color.Black).copy(alpha = 0.14f * masterAlpha),
            start = Offset(w * 0.08f, horizonY),
            end = Offset(w * 0.92f, horizonY),
            strokeWidth = 1.dp.toPx(),
            cap = StrokeCap.Round,
        )
        return
    }

    val upper = engine.ridgeMid
    val fill = engine.pathMid
    upper.reset()
    val startUpY = horizonY - engine.ribbonUpper[0] * maxSpread
    upper.moveTo(0f, startUpY)
    var prevX = 0f
    var prevY = startUpY
    for (i in 1 until count - 1) {
        val x = i * dx
        val y = horizonY - engine.ribbonUpper[i] * maxSpread
        upper.quadraticTo(prevX, prevY, (prevX + x) * 0.5f, (prevY + y) * 0.5f)
        prevX = x
        prevY = y
    }
    upper.quadraticTo(prevX, prevY, w, horizonY - engine.ribbonUpper[count - 1] * maxSpread)

    val lower = engine.ridgeLow
    lower.reset()
    val endLoY = horizonY + engine.ribbonLower[count - 1] * maxSpread
    lower.moveTo(w, endLoY)
    prevX = w
    prevY = endLoY
    for (i in count - 2 downTo 1) {
        val x = i * dx
        val y = horizonY + engine.ribbonLower[i] * maxSpread
        lower.quadraticTo(prevX, prevY, (prevX + x) * 0.5f, (prevY + y) * 0.5f)
        prevX = x
        prevY = y
    }
    lower.quadraticTo(prevX, prevY, 0f, horizonY + engine.ribbonLower[0] * maxSpread)

    fill.reset()
    fill.addPath(upper)
    fill.lineTo(w, endLoY)
    // Walk lower edge back smoothly to form a single closed liquid ribbon
    prevX = w
    prevY = endLoY
    for (i in count - 2 downTo 1) {
        val x = i * dx
        val y = horizonY + engine.ribbonLower[i] * maxSpread
        fill.quadraticTo(prevX, prevY, (prevX + x) * 0.5f, (prevY + y) * 0.5f)
        prevX = x
        prevY = y
    }
    fill.quadraticTo(prevX, prevY, 0f, horizonY + engine.ribbonLower[0] * maxSpread)
    fill.close()

    val glowColor = if (darkTheme) lerp(palette.primary, Color.White, 0.36f) else palette.primary
    val rimColor = if (darkTheme) lerp(palette.accent, Color.White, 0.64f) else lerp(palette.accent, Color.Black, 0.16f)

    drawPath(
        path = fill,
        brush = Brush.verticalGradient(
            colorStops = arrayOf(
                0f to glowColor.copy(alpha = 0.28f * masterAlpha),
                0.5f to rimColor.copy(alpha = 0.16f * masterAlpha),
                1f to glowColor.copy(alpha = 0.04f * masterAlpha),
            ),
            startY = horizonY - peak * maxSpread,
            endY = horizonY + peak * maxSpread,
        ),
    )
    drawPath(
        path = upper,
        color = rimColor.copy(alpha = 0.66f * masterAlpha),
        style = Stroke(width = 1.4.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round),
    )
    drawPath(
        path = lower,
        color = glowColor.copy(alpha = 0.42f * masterAlpha),
        style = Stroke(width = 1.1.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round),
    )
}

/**
 * Full-bleed soft concentric breathing aura rings behind the hero artwork.
 */
private fun DrawScope.drawAmbientPulseRings(
    engine: AmbientVisualizerEngine,
    palette: BloomPalette,
    darkTheme: Boolean,
    masterAlpha: Float,
    centerY: Float,
) {
    val cx = size.width * 0.5f
    val maxR = min(size.width, size.height) * 0.64f
    val baseLight = if (darkTheme) lerp(palette.primary, Color.White, 0.35f) else palette.primary
    val accentLight = if (darkTheme) lerp(palette.accent, Color.White, 0.58f) else lerp(palette.accent, Color.Black, 0.18f)

    // Soft core breathing bloom synced strictly to kick & bass
    val coreStrength = (0.14f + engine.kick * 0.30f + engine.low * 0.20f).coerceIn(0f, 0.58f) * masterAlpha
    if (coreStrength > 0.01f) {
        val coreR = maxR * (0.68f + engine.kick * 0.22f)
        drawCircle(
            brush = Brush.radialGradient(
                colorStops = arrayOf(
                    0f to baseLight.copy(alpha = coreStrength),
                    0.52f to accentLight.copy(alpha = coreStrength * 0.36f),
                    1f to Color.Transparent,
                ),
                center = Offset(cx, centerY),
                radius = coreR,
            ),
            radius = coreR,
            center = Offset(cx, centerY),
        )
    }

    // 3 expanding translucent wave rings driven continuously by audio energy
    val energy = max(engine.rms, max(engine.low, engine.kick))
    if (energy > 0.01f) {
        for (i in 0 until 3) {
            val t = (engine.ringPhase + i / 3f) % 1f
            val radius = maxR * (0.28f + t * 0.78f)
            val fade = (1f - t).pow(1.4f) * (0.26f + energy * 0.42f) * masterAlpha
            val color = if (i == 0) accentLight else baseLight
            drawCircle(
                color = color.copy(alpha = fade.coerceIn(0f, 0.6f)),
                radius = radius,
                center = Offset(cx, centerY),
                style = Stroke(width = (1.6f + (1f - t) * 2.2f).dp.toPx()),
            )
        }
    }
}

private fun DrawScope.drawSmoothWaveLayer(
    samples: FloatArray,
    fillPath: Path,
    ridgePath: Path,
    width: Float,
    baseY: Float,
    maxAmp: Float,
    fillTop: Color,
    fillBottom: Color,
    ridgeColor: Color,
    ridgeStrokePx: Float,
) {
    val count = samples.size
    if (count < 3) return
    var peak = 0f
    for (i in 0 until count) {
        if (samples[i] > peak) peak = samples[i]
    }
    if (peak < 0.004f) return

    val dx = width / (count - 1)
    ridgePath.reset()
    val startY = baseY - samples[0] * maxAmp
    ridgePath.moveTo(0f, startY)

    var prevX = 0f
    var prevY = startY
    for (i in 1 until count - 1) {
        val x = i * dx
        val y = baseY - samples[i] * maxAmp
        val midX = (prevX + x) * 0.5f
        val midY = (prevY + y) * 0.5f
        ridgePath.quadraticTo(prevX, prevY, midX, midY)
        prevX = x
        prevY = y
    }
    val endY = baseY - samples[count - 1] * maxAmp
    ridgePath.quadraticTo(prevX, prevY, width, endY)

    fillPath.reset()
    fillPath.addPath(ridgePath)
    fillPath.lineTo(width, baseY + maxAmp * 0.16f)
    fillPath.lineTo(0f, baseY + maxAmp * 0.16f)
    fillPath.close()

    val topY = (baseY - peak * maxAmp).coerceAtLeast(0f)
    drawPath(
        path = fillPath,
        brush = Brush.verticalGradient(
            colorStops = arrayOf(
                0f to fillTop,
                0.70f to fillTop.copy(alpha = fillTop.alpha * 0.25f),
                1f to fillBottom,
            ),
            startY = topY,
            endY = baseY + maxAmp * 0.16f,
        ),
    )
    drawPath(
        path = ridgePath,
        color = ridgeColor,
        style = Stroke(width = ridgeStrokePx, cap = StrokeCap.Round, join = StrokeJoin.Round),
    )
}

/**
 * Draws delicate luminous radial light petals hugging the rounded-square album cover perimeter.
 */
private fun DrawScope.drawRadialCoverHalo(
    engine: AmbientVisualizerEngine,
    palette: BloomPalette,
    darkTheme: Boolean,
    innerRadius: Float,
    maxPetalLength: Float,
    roundedCornerRadius: Float,
    strokeWidthPx: Float,
    masterAlpha: Float = 1f,
) {
    val cx = size.width * 0.5f
    val cy = size.height * 0.5f
    val kickExpand = engine.kick * 3.5.dp.toPx() + engine.low * 2.0.dp.toPx()

    // Soft ambient breathing corona behind the cover
    val coronaAlpha = (0.14f + engine.kick * 0.28f + engine.low * 0.14f).coerceIn(0f, 0.52f) * masterAlpha
    if (coronaAlpha > 0.015f) {
        val coronaRadius = innerRadius + maxPetalLength * (0.95f + engine.kick * 0.24f)
        val coronaInner = if (darkTheme) lerp(palette.primary, Color.White, 0.30f) else palette.primary
        val coronaOuter = if (darkTheme) lerp(palette.secondary, Color.White, 0.24f) else palette.secondary
        drawCircle(
            brush = Brush.radialGradient(
                colorStops = arrayOf(
                    0f to coronaInner.copy(alpha = coronaAlpha),
                    0.58f to coronaOuter.copy(alpha = coronaAlpha * 0.42f),
                    1f to Color.Transparent,
                ),
                center = Offset(cx, cy),
                radius = coronaRadius,
            ),
            radius = coronaRadius,
            center = Offset(cx, cy),
        )
    }

    val primaryColor = if (darkTheme) lerp(palette.primary, Color.White, 0.38f) else lerp(palette.primary, Color.Black, 0.12f)
    val accentTip = if (darkTheme) lerp(palette.accent, Color.White, 0.65f) else lerp(palette.accent, Color.Black, 0.24f)
    val secondaryColor = if (darkTheme) lerp(palette.secondary, Color.White, 0.35f) else lerp(palette.secondary, Color.Black, 0.10f)

    val n = engine.petalCount
    val baseGap = 4.dp.toPx()
    val minPetalLen = 2.0.dp.toPx()

    for (i in 0 until n) {
        val angle = (i.toFloat() / n) * TWO_PI
        val cosA = cos(angle)
        val sinA = sin(angle)

        val edgeDist = roundedSquareRadiusAtAngle(
            halfSide = innerRadius,
            cornerR = roundedCornerRadius,
            cosA = cosA,
            sinA = sinA,
        )

        val level = engine.petals[i]
        val petalLen = max(minPetalLen, level * maxPetalLength)
        val r0 = edgeDist + baseGap + kickExpand * (0.40f + 0.60f * level)
        val r1 = r0 + petalLen

        val start = Offset(cx + cosA * r0, cy + sinA * r0)
        val end = Offset(cx + cosA * r1, cy + sinA * r1)

        val mix = (0.5f + 0.5f * sin(angle * 2f)).coerceIn(0f, 1f)
        val baseHue = lerp(secondaryColor, primaryColor, mix)
        val petalColor = lerp(baseHue, accentTip, (level * 0.85f).coerceIn(0f, 1f))
        val petalAlpha = (0.24f + level * 0.72f) * masterAlpha

        drawLine(
            color = petalColor.copy(alpha = petalAlpha),
            start = start,
            end = end,
            strokeWidth = strokeWidthPx,
            cap = StrokeCap.Round,
        )
    }
}

private fun roundedSquareRadiusAtAngle(
    halfSide: Float,
    cornerR: Float,
    cosA: Float,
    sinA: Float,
): Float {
    val ax = abs(cosA)
    val ay = abs(sinA)
    val inner = (halfSide - cornerR).coerceAtLeast(0f)

    val tx = if (ax > 1e-4f) halfSide / ax else Float.MAX_VALUE
    val ty = if (ay > 1e-4f) halfSide / ay else Float.MAX_VALUE
    val tBox = min(tx, ty)
    val px = tBox * ax
    val py = tBox * ay

    if (px <= inner || py <= inner) return tBox

    val b = inner * (ax + ay)
    val c = 2f * inner * inner - cornerR * cornerR
    val disc = (b * b - c).coerceAtLeast(0f)
    return b + sqrt(disc)
}
