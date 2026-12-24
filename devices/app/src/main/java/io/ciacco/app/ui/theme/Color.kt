package io.ciacco.app.ui.theme

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cbrt
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Pure OLED obsidian and luminous white palette for Ciacco v6.
 * Zero blue-slate grays: neutral warm carbon surfaces let cover blooms shine cleanly.
 */
object CiaccoPalette {
    // Dark (true OLED obsidian + pure white ink alphas)
    val DarkVoid = Color(0xFF050506)
    val DarkBg = Color(0xFF050506)
    val DarkSurface1 = Color(0xFF0C0C0E)
    val DarkSurface2 = Color(0xFF141417)
    val DarkSurface3 = Color(0xFF1C1C20)
    val DarkSurfaceHighest = Color(0xFF26262A)

    val DarkInk = Color(0xFFFFFFFF)
    val DarkInkSecondary = Color(0xB8FFFFFF) // ~72% pure white
    val DarkInkMuted = Color(0x78FFFFFF)     // ~47% pure white
    val DarkDefaultAccent = Color(0xFFFFFFFF)

    // Translucent white overlays (6% / 11% / 17%)
    val DarkGlass = Color(0x0FFFFFFF)
    val DarkGlassStrong = Color(0x1CFFFFFF)
    val DarkGlassStroke = Color(0x2BFFFFFF)
    val DarkGlassStrokeSoft = Color(0x0FFFFFFF)
    val DarkHairline = Color(0x12FFFFFF)     // ~7% subtle divider

    // Light (neutral daylight paper + deep ink alphas)
    val LightVoid = Color(0xFFECECEF)
    val LightBg = Color(0xFFF7F7F8)
    val LightSurface1 = Color(0xFFFFFFFF)
    val LightSurface2 = Color(0xFFEFEFF1)
    val LightSurface3 = Color(0xFFE4E4E7)
    val LightSurfaceHighest = Color(0xFFD8D8DC)

    val LightInk = Color(0xFF0A0A0C)
    val LightInkSecondary = Color(0xB30A0A0C) // ~70% ink
    val LightInkMuted = Color(0x7A0A0A0C)     // ~48% ink
    val LightDefaultAccent = Color(0xFF0A0A0C)

    val LightGlass = Color(0x0F0A0A0C)
    val LightGlassStrong = Color(0x1C0A0A0C)
    val LightGlassStroke = Color(0x240A0A0C)
    val LightGlassStrokeSoft = Color(0x0F0A0A0C)
    val LightHairline = Color(0x120A0A0C)

    // Semantic accents
    val Love = Color(0xFFFF4D6D)
    val Dislike = Color(0xFFFF8A5B)
    val Success = Color(0xFF2DD4BF)
    val Warning = Color(0xFFFBBF24)
    val ErrorDark = Color(0xFFFF8A8A)
    val ErrorLight = Color(0xFFB91C1C)

    // Neutral fallback bloom tones (pure charcoal, zero blue slate)
    val NeutralBloomDarkPrimary = Color(0xFF4A4A50)
    val NeutralBloomDarkSecondary = Color(0xFF26262A)
    val NeutralBloomDarkTertiary = Color(0xFF34343A)
    val NeutralBloomLightPrimary = Color(0xFFC4C4C9)
    val NeutralBloomLightSecondary = Color(0xFFE2E2E6)
    val NeutralBloomLightTertiary = Color(0xFFD2D2D7)
}

object CiaccoAccents {
    val choices: List<String> = listOf(
        "#ffffff",
        "#ff4d6d",
        "#f59e0b",
        "#2dd4bf",
        "#60a5fa",
        "#a78bfa",
        "#f472b6",
        "#fb923c",
    )
}

/** Perceptual OKLCH triplet: lightness [0..1], chroma [0..~0.4], hue degrees [0..360). */
@Immutable
data class Oklch(val l: Float, val c: Float, val h: Float)

/**
 * Rich atmospheric palette derived in OKLCH from the current track's artwork.
 * Drives CoverBloom AGSL shaders, AudioVisualizer gradients, hero halos, and subtle tints.
 */
@Immutable
data class BloomPalette(
    val primary: Color,
    val secondary: Color,
    val tertiary: Color,
    val accent: Color,
    val surfaceTint: Color,
    val isNeutral: Boolean,
) {
    companion object {
        val NeutralDark = BloomPalette(
            primary = CiaccoPalette.NeutralBloomDarkPrimary,
            secondary = CiaccoPalette.NeutralBloomDarkSecondary,
            tertiary = CiaccoPalette.NeutralBloomDarkTertiary,
            accent = CiaccoPalette.DarkDefaultAccent,
            surfaceTint = Color(0xFF101012),
            isNeutral = true,
        )

        val NeutralLight = BloomPalette(
            primary = CiaccoPalette.NeutralBloomLightPrimary,
            secondary = CiaccoPalette.NeutralBloomLightSecondary,
            tertiary = CiaccoPalette.NeutralBloomLightTertiary,
            accent = CiaccoPalette.LightDefaultAccent,
            surfaceTint = Color(0xFFF0F0F2),
            isNeutral = true,
        )

        fun neutral(dark: Boolean): BloomPalette = if (dark) NeutralDark else NeutralLight
    }
}

fun parseHexColor(value: String?): Color? {
    if (value.isNullOrBlank()) return null
    val hex = value.trim().removePrefix("#")
    return try {
        when (hex.length) {
            6 -> Color(0xFF000000L or hex.toLong(16))
            8 -> Color(hex.toLong(16))
            else -> null
        }
    } catch (_: NumberFormatException) {
        null
    }
}

// --- OKLCH conversion (Björn Ottosson exact matrices) ----------------------

private fun srgbToLinear(v: Float): Float =
    if (v <= 0.04045f) v / 12.92f else ((v + 0.055f) / 1.055f).pow(2.4f)

private fun linearToSrgb(v: Float): Float {
    val c = v.coerceIn(0f, 1f)
    return if (c <= 0.0031308f) c * 12.92f else 1.055f * c.pow(1f / 2.4f) - 0.055f
}

fun Color.toOklch(): Oklch {
    val r = srgbToLinear(red)
    val g = srgbToLinear(green)
    val b = srgbToLinear(blue)

    val l = 0.41222147f * r + 0.53633254f * g + 0.05144599f * b
    val m = 0.21190350f * r + 0.68069955f * g + 0.10739696f * b
    val s = 0.08830246f * r + 0.28171884f * g + 0.62997870f * b

    val l_ = cbrt(l)
    val m_ = cbrt(m)
    val s_ = cbrt(s)

    val okL = 0.21045426f * l_ + 0.79361779f * m_ - 0.00407205f * s_
    val okA = 1.97799850f * l_ - 2.42859221f * m_ + 0.45059371f * s_
    val okB = 0.02590404f * l_ + 0.78277177f * m_ - 0.80867577f * s_

    val c = sqrt(okA * okA + okB * okB)
    var h = (atan2(okB, okA) * 180.0 / PI).toFloat()
    if (h < 0f) h += 360f
    return Oklch(l = okL.coerceIn(0f, 1f), c = c.coerceAtLeast(0f), h = h)
}

fun oklchToColor(oklch: Oklch, alpha: Float = 1f): Color {
    val rad = oklch.h * (PI / 180.0)
    val cosH = cos(rad).toFloat()
    val sinH = sin(rad).toFloat()

    var low = 0f
    var high = oklch.c.coerceAtLeast(0f)
    fun toLinear(c: Float): Triple<Float, Float, Float> {
        val a = c * cosH
        val b = c * sinH
        val l_ = oklch.l + 0.39633778f * a + 0.21580376f * b
        val m_ = oklch.l - 0.10556135f * a - 0.06385417f * b
        val s_ = oklch.l - 0.08948418f * a - 1.29148555f * b
        val l = l_ * l_ * l_
        val m = m_ * m_ * m_
        val s = s_ * s_ * s_
        val r = 4.07674166f * l - 3.30771159f * m + 0.23096993f * s
        val g = -1.26843800f * l + 2.60975740f * m - 0.34131940f * s
        val bl = -0.00419609f * l - 0.70341861f * m + 1.70761470f * s
        return Triple(r, g, bl)
    }

    fun inGamut(t: Triple<Float, Float, Float>): Boolean =
        t.first in 0f..1f && t.second in 0f..1f && t.third in 0f..1f

    val direct = toLinear(high)
    val rgb = if (inGamut(direct)) {
        direct
    } else {
        repeat(8) {
            val mid = (low + high) * 0.5f
            if (inGamut(toLinear(mid))) low = mid else high = mid
        }
        toLinear(low)
    }

    return Color(
        red = linearToSrgb(rgb.first),
        green = linearToSrgb(rgb.second),
        blue = linearToSrgb(rgb.third),
        alpha = alpha.coerceIn(0f, 1f),
    )
}

private fun wrapHue(deg: Float): Float {
    var h = deg % 360f
    if (h < 0f) h += 360f
    return h
}

/**
 * Synthesizes a vivid, luminous 3-stop atmospheric bloom palette from 1–3 hex colors.
 * Dark surfaces stay deep carbon (#050506 / #0C0C0E) kissed subtly (5–8%) by the cover hue.
 */
fun deriveBloomPalette(
    accentHex: String?,
    secondaryHex: String? = null,
    tertiaryHex: String? = null,
    dark: Boolean = true,
): BloomPalette {
    val c1 = parseHexColor(accentHex) ?: return BloomPalette.neutral(dark)
    val base = c1.toOklch()
    if (base.c < 0.025f) return BloomPalette.neutral(dark)

    val raw2 = parseHexColor(secondaryHex)?.toOklch()?.takeIf { it.c >= 0.02f }
    val raw3 = parseHexColor(tertiaryHex)?.toOklch()?.takeIf { it.c >= 0.02f }

    val primaryLch = if (dark) {
        Oklch(l = base.l.coerceIn(0.54f, 0.72f), c = base.c.coerceIn(0.14f, 0.25f), h = base.h)
    } else {
        Oklch(l = base.l.coerceIn(0.62f, 0.76f), c = base.c.coerceIn(0.10f, 0.18f), h = base.h)
    }

    val secondaryLch = if (raw2 != null) {
        if (dark) Oklch(raw2.l.coerceIn(0.42f, 0.62f), raw2.c.coerceIn(0.12f, 0.22f), raw2.h)
        else Oklch(raw2.l.coerceIn(0.68f, 0.82f), raw2.c.coerceIn(0.08f, 0.16f), raw2.h)
    } else {
        Oklch(
            l = if (dark) (primaryLch.l - 0.08f).coerceIn(0.36f, 0.58f) else (primaryLch.l + 0.08f).coerceAtMost(0.84f),
            c = (primaryLch.c * 0.92f).coerceIn(0.09f, 0.21f),
            h = wrapHue(primaryLch.h + 34f),
        )
    }

    val tertiaryLch = if (raw3 != null) {
        if (dark) Oklch(raw3.l.coerceIn(0.36f, 0.56f), raw3.c.coerceIn(0.10f, 0.20f), raw3.h)
        else Oklch(raw3.l.coerceIn(0.72f, 0.86f), raw3.c.coerceIn(0.06f, 0.14f), raw3.h)
    } else {
        Oklch(
            l = if (dark) (primaryLch.l - 0.12f).coerceIn(0.32f, 0.54f) else (primaryLch.l + 0.10f).coerceAtMost(0.86f),
            c = (primaryLch.c * 0.82f).coerceIn(0.08f, 0.18f),
            h = wrapHue(primaryLch.h - 42f),
        )
    }

    val accent = readableAccent(c1, dark)
    val surfaceTint = oklchToColor(
        if (dark) Oklch(0.14f, (base.c * 0.18f).coerceAtMost(0.032f), base.h)
        else Oklch(0.96f, (base.c * 0.10f).coerceAtMost(0.018f), base.h),
    )

    return BloomPalette(
        primary = oklchToColor(primaryLch),
        secondary = oklchToColor(secondaryLch),
        tertiary = oklchToColor(tertiaryLch),
        accent = accent,
        surfaceTint = surfaceTint,
        isNeutral = false,
    )
}

// --- WCAG Contrast ---------------------------------------------------------

fun contrastRatio(first: Color, second: Color): Float {
    val a = first.luminance()
    val b = second.luminance()
    return (maxOf(a, b) + 0.05f) / (minOf(a, b) + 0.05f)
}

fun onColorFor(background: Color): Color {
    val ink = CiaccoPalette.DarkVoid
    return when {
        contrastRatio(ink, background) >= 4.5f -> ink
        contrastRatio(Color.White, background) >= 4.5f -> Color.White
        else -> Color.Black
    }
}

/** Preserves the chosen hue while adjusting lightness until text reaches >= 5.5:1 contrast. */
fun readableAccent(source: Color, dark: Boolean): Color {
    val surface = if (dark) CiaccoPalette.DarkSurface2 else CiaccoPalette.LightSurface1
    val color = source.compositeOver(surface)
    val targetContrast = 5.5f
    if (contrastRatio(color, surface) >= targetContrast) return color

    val endpoint = if (dark) CiaccoPalette.DarkInk else CiaccoPalette.LightInk
    var low = 0f
    var high = 1f
    var best = endpoint
    repeat(10) {
        val mix = (low + high) * 0.5f
        val candidate = endpoint.copy(alpha = mix).compositeOver(color)
        if (contrastRatio(candidate, surface) >= targetContrast) {
            best = candidate
            high = mix
        } else {
            low = mix
        }
    }
    return best
}
