package io.ciacco.app.ui.theme

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.Dp

/**
 * 120 Hz-tuned physics and motion specs for Ciacco v6.
 * Motion is purposeful only: tactile press springs, control morphs, sheet expansion,
 * and tab crossfades — never per-row scroll entrance animations.
 */
object CiaccoMotion {
    val EaseOutQuint = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)
    val EaseInOutSine = CubicBezierEasing(0.37f, 0f, 0.63f, 1f)

    /** Snappy tactile press response for buttons and cards. */
    val PressSpring: SpringSpec<Float> = spring(
        dampingRatio = 0.72f,
        stiffness = 680f,
    )

    /** Expressive morph for Play/Pause, Love pop, and tab indicators. */
    val MorphSpring: SpringSpec<Float> = spring(
        dampingRatio = 0.66f,
        stiffness = 440f,
    )

    /** Typed Dp morph spring for corner/size transitions. */
    val MorphDpSpring: SpringSpec<Dp> = spring(
        dampingRatio = 0.66f,
        stiffness = 440f,
    )

    /** Silky expansion/dismissal curve for MiniPlayerBar ↔ NowPlayingSheet. */
    val SheetSpring: SpringSpec<Float> = spring(
        dampingRatio = 0.88f,
        stiffness = 320f,
    )

    /** Cover-to-cover chromatic palette crossfade. */
    val BloomColorSpec: TweenSpec<Color> = tween(
        durationMillis = 820,
        easing = FastOutSlowInEasing,
    )

    val FadeSpec: TweenSpec<Float> = tween(
        durationMillis = 190,
        easing = EaseOutQuint,
    )

    /** Typed Color fade for interactive controls, chips, and tabs. */
    val FadeColorSpec: TweenSpec<Color> = tween(
        durationMillis = 180,
        easing = EaseOutQuint,
    )

    val SubtleSlideSpec: TweenSpec<Float> = tween(
        durationMillis = 280,
        easing = EaseOutQuint,
    )

    val WaveAmplitudeSpring: SpringSpec<Float> = spring(
        dampingRatio = Spring.DampingRatioNoBouncy,
        stiffness = 280f,
    )
}

/** GPU-only tactile press scale modifier; zero layout passes. */
fun Modifier.pressScale(
    interactionSource: InteractionSource,
    pressedScale: Float = 0.94f,
): Modifier = composed {
    val reduced = LocalReducedMotion.current
    val pressed by interactionSource.collectIsPressedAsState()
    val target = if (pressed && !reduced) pressedScale else 1f
    val scale by animateFloatAsState(
        targetValue = target,
        animationSpec = CiaccoMotion.PressSpring,
        label = "pressScale",
    )
    graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

/**
 * Intentionally a zero-cost no-op: per-row entrance animations cause jank and visual dizziness
 * during 120 Hz scrolling. Kept for source compatibility while call sites are cleaned up.
 */
@Suppress("UNUSED_PARAMETER")
fun Modifier.ciaccoEnter(
    key: Any?,
    offsetYPx: Float = 0f,
    durationMs: Int = 0,
): Modifier = this

/** Crisp arrival crossfade for artwork/title swaps. */
@Composable
fun rememberCrossfadeAlpha(key: Any?, durationMs: Int = 220): Float {
    val reduced = LocalReducedMotion.current
    if (reduced) return 1f
    val progress = remember(key) { Animatable(0f) }
    LaunchedEffect(key) {
        progress.animateTo(1f, tween(durationMillis = durationMs, easing = CiaccoMotion.EaseOutQuint))
    }
    return progress.value
}
