package io.ciacco.app.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

private val SettleEasing = CubicBezierEasing(0.33f, 1f, 0.68f, 1f)
private const val SPIN_DEG_PER_MS = 0.12f

/**
 * Official Ciacco brand lockup ported faithfully from desktop (`BrandMark.qml` + `Sidebar.qml`).
 *
 * The animated concentric vinyl "C" mark acts as the initial "C", tightly kerned to "iacco"
 * with matching weight (800), proportional scale (`0.70 * markSize`), and `-0.03em` tracking.
 */
@Composable
fun CiaccoBrandMark(
    modifier: Modifier = Modifier,
    markSize: Dp = 30.dp,
    live: Boolean = false,
    level: Float = 0f,
    wordmarkColor: Color = CiaccoTheme.tokens.ink,
    isHeading: Boolean = true,
    onClick: (() -> Unit)? = null,
) {
    val scope = rememberCoroutineScope()
    val reduced = CiaccoTheme.reducedMotion
    val clickPulse = remember { Animatable(0f) }
    val scaleFactor = markSize.value / 30f
    val fontSize = (markSize.value * 0.72f).sp
    val letterSpacing = (-0.03f * fontSize.value).sp

    val triggerPulse: () -> Unit = {
        if (!reduced) {
            scope.launch {
                clickPulse.snapTo(0f)
                clickPulse.animateTo(1f, tween(durationMillis = 95, easing = FastOutSlowInEasing))
                clickPulse.animateTo(
                    0f,
                    spring(dampingRatio = 0.45f, stiffness = Spring.StiffnessMediumLow),
                )
            }
        }
    }

    val clickModifier = if (onClick != null) {
        Modifier.clickable(
            interactionSource = remember { MutableInteractionSource() },
            indication = null,
            onClick = {
                triggerPulse()
                onClick()
            },
        )
    } else {
        Modifier
    }

    Row(
        modifier = modifier
            .then(clickModifier)
            .clearAndSetSemantics {
                contentDescription = "Ciacco"
                if (isHeading) heading()
            },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy((-2.4f * scaleFactor).dp),
    ) {
        CiaccoVinylMark(
            size = markSize,
            live = live,
            level = level,
            pulseValue = { clickPulse.value },
        )

        Text(
            text = "iacco",
            color = wordmarkColor,
            maxLines = 1,
            modifier = Modifier.offset(y = (-0.6f * scaleFactor).dp),
            style = TextStyle(
                fontFamily = FontFamily.SansSerif,
                fontSize = fontSize,
                lineHeight = fontSize,
                fontWeight = FontWeight.ExtraBold,
                letterSpacing = letterSpacing,
                platformStyle = PlatformTextStyle(includeFontPadding = false),
            ),
        )
    }
}

/**
 * Animated Ciacco vinyl "C" mark (`BrandMark.qml`):
 * Two concentric open C-arcs (gap -45°..+45° on the right) + rim gloss while spinning
 * + center dot pulsing smoothly with level, tinted by the active cover palette.
 *
 * Spins softly at 30 Hz (0.12 deg/ms) while playing and brakes upright to 0° when paused.
 */
@Composable
fun CiaccoVinylMark(
    modifier: Modifier = Modifier,
    size: Dp = 30.dp,
    live: Boolean = false,
    level: Float = 0f,
    pulseValue: () -> Float = { 0f },
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val reduced = CiaccoTheme.reducedMotion
    val canAnimate = !reduced

    // Exact hue derivation from desktop/qml/components/BrandMark.qml.
    val baseHueDeg = remember(bloom.primary, bloom.isNeutral) {
        if (bloom.isNeutral) {
            -1f
        } else {
            val hsv = FloatArray(3)
            android.graphics.Color.colorToHSV(bloom.primary.toArgb(), hsv)
            hsv[0]
        }
    }

    val targetOuter = remember(baseHueDeg, tokens.dark, tokens.ink) {
        if (baseHueDeg < 0f) {
            tokens.ink
        } else {
            Color.hsl(
                hue = (baseHueDeg + 57.6f) % 360f,
                saturation = 0.42f,
                lightness = if (tokens.dark) 0.72f else 0.42f,
            )
        }
    }
    val targetInner = remember(baseHueDeg, tokens.dark, tokens.inkSecondary) {
        if (baseHueDeg < 0f) {
            tokens.inkSecondary
        } else {
            Color.hsl(
                hue = (baseHueDeg + 345.6f) % 360f,
                saturation = 0.72f,
                lightness = if (tokens.dark) 0.72f else 0.48f,
            )
        }
    }
    val targetDot = if (bloom.isNeutral) tokens.ink else bloom.accent

    val colorSpec = if (reduced) tween(0) else CiaccoMotion.BloomColorSpec
    val outerColor by animateColorAsState(targetOuter, colorSpec, label = "brandOuter")
    val innerColor by animateColorAsState(targetInner, colorSpec, label = "brandInner")
    val dotColor by animateColorAsState(targetDot, colorSpec, label = "brandDot")

    val rotorAngle = remember { Animatable(0f) }
    var settling by remember { mutableStateOf(false) }

    // 30 Hz record rotation while playing; smooth OutCubic brake back to 0° when paused.
    LaunchedEffect(live, canAnimate) {
        if (!canAnimate) {
            settling = false
            rotorAngle.snapTo(0f)
            return@LaunchedEffect
        }
        if (live) {
            settling = false
            var lastNs = System.nanoTime()
            while (isActive) {
                delay(33L)
                val nowNs = System.nanoTime()
                val elapsedMs = ((nowNs - lastNs) / 1_000_000f).coerceIn(0f, 100f)
                lastNs = nowNs
                rotorAngle.snapTo((rotorAngle.value + elapsedMs * SPIN_DEG_PER_MS) % 360f)
            }
        } else {
            val current = ((rotorAngle.value % 360f) + 360f) % 360f
            if (current > 1f && current < 359f) {
                settling = true
                val remaining = 360f - current
                val duration = (remaining / SPIN_DEG_PER_MS).toInt().coerceIn(320, 1400)
                rotorAngle.snapTo(current)
                rotorAngle.animateTo(
                    targetValue = 360f,
                    animationSpec = tween(durationMillis = duration, easing = SettleEasing),
                )
                rotorAngle.snapTo(0f)
                settling = false
            } else {
                settling = false
                rotorAngle.snapTo(0f)
            }
        }
    }

    val energy = if (canAnimate && live && level.isFinite()) {
        (level * 2.4f).coerceIn(0f, 1f)
    } else {
        0f
    }
    val showGloss = canAnimate && (live || settling)
    val dotSize = (size * 0.20f).coerceAtLeast(4.dp)

    Box(
        modifier = modifier.size(size),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(
            modifier = Modifier
                .matchParentSize()
                .graphicsLayer {
                    rotationZ = rotorAngle.value
                    val pulse = 1f + pulseValue() * 0.16f
                    scaleX = pulse
                    scaleY = pulse
                },
        ) {
            val side = this.size.minDimension
            if (side <= 0f) return@Canvas
            val scale = side / 24f
            val cx = this.size.width * 0.5f
            val cy = this.size.height * 0.5f

            val outerRadius = 8.2f * scale
            val outerTopLeft = Offset(cx - outerRadius, cy - outerRadius)
            val outerArcSize = Size(outerRadius * 2f, outerRadius * 2f)

            // Rim gloss while spinning or winding down (PI*1.11 .. PI*1.39 → 199.8° sweep 50.4°).
            if (showGloss) {
                drawArc(
                    color = Color.White.copy(alpha = 0.42f),
                    startAngle = 199.8f,
                    sweepAngle = 50.4f,
                    useCenter = false,
                    topLeft = outerTopLeft,
                    size = outerArcSize,
                    style = Stroke(width = 1.1f * scale, cap = StrokeCap.Round),
                )
            }

            // Outer C arc (open on the right: -45° to +45° gap).
            drawArc(
                color = outerColor,
                startAngle = 45f,
                sweepAngle = 270f,
                useCenter = false,
                topLeft = outerTopLeft,
                size = outerArcSize,
                style = Stroke(width = 2.6f * scale, cap = StrokeCap.Round),
            )

            // Inner c arc.
            val innerRadius = 4.6f * scale
            drawArc(
                color = innerColor,
                startAngle = 45f,
                sweepAngle = 270f,
                useCenter = false,
                topLeft = Offset(cx - innerRadius, cy - innerRadius),
                size = Size(innerRadius * 2f, innerRadius * 2f),
                style = Stroke(width = 2.2f * scale, cap = StrokeCap.Round),
            )
        }

        // Center dot: GPU-composited scale pulse (never repaints the canvas).
        Box(
            modifier = Modifier
                .size(dotSize)
                .graphicsLayer {
                    val s = 1f + energy * 0.38f + pulseValue() * 0.24f
                    scaleX = s
                    scaleY = s
                }
                .clip(CircleShape)
                .background(dotColor),
        )
    }
}
