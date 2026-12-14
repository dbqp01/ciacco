package io.ciacco.app.ui.theme

import android.app.Activity
import android.content.Context
import android.provider.Settings
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import io.ciacco.app.core.AppUiSettings

/** Warm neutral surfaces shared with the desktop player. */
object CiaccoColors {
    val DarkBg = Color(0xFF151412)
    val DarkSide = Color(0xFF211F1C)
    val DarkElevated = Color(0xFF292724)
    val DarkHighest = Color(0xFF3A3834)
    val DarkHero = Color(0xFF1C1B19)
    val DarkText = Color(0xFFF4F3EC)
    val DarkTextSecondary = Color(0xFFCAC6C0)
    val DarkMuted = Color(0xFFACA69F)
    val DarkDefaultAccent = Color(0xFFEDEDED)
    val DarkBorder = Color.White.copy(alpha = 0.13f)
    val DarkBorderSoft = Color.White.copy(alpha = 0.06f)

    val LightBg = Color(0xFFEEEDEF)
    val LightSide = Color(0xFFF8F8FA)
    val LightElevated = Color(0xFFFDFDFE)
    val LightHighest = Color(0xFFE5E8F0)
    val LightHero = Color(0xFFFDFDFE)
    val LightText = Color(0xFF14151A)
    val LightTextSecondary = Color(0xFF5C5E63)
    val LightMuted = Color(0xFF596664)
    val LightDefaultAccent = Color(0xFF1C1B1A)
    val LightBorder = Color(0xFF14151A).copy(alpha = 0.14f)
    val LightBorderSoft = Color(0xFF14151A).copy(alpha = 0.075f)

    val Love = Color(0xFFF43F5E)
    val Success = Color(0xFF10B981)
    val Error = Color(0xFFEF4444)
    val ErrorDark = Color(0xFFFCA5A5)
}

object CiaccoAccents {
    val choices = listOf(
        "#ededed", "#f43f5e", "#f59e0b", "#10b981",
        "#3b82f6", "#8b5cf6", "#ec4899", "#14b8a6",
    )
}

val LocalReducedMotion = compositionLocalOf { false }

val CoverRadius = 10.dp

fun parseAccent(value: String): Color? = try {
    val hex = value.trim().removePrefix("#")
    when (hex.length) {
        6 -> Color(0xFF000000L or hex.toLong(16))
        8 -> Color(hex.toLong(16))
        else -> null
    }
} catch (_: NumberFormatException) {
    null
}

internal fun contrastRatio(first: Color, second: Color): Float {
    val a = first.luminance()
    val b = second.luminance()
    return (maxOf(a, b) + 0.05f) / (minOf(a, b) + 0.05f)
}

internal fun onColorFor(background: Color): Color {
    val ink = Color(0xFF111114)
    return when {
        contrastRatio(ink, background) >= 4.5f -> ink
        contrastRatio(Color.White, background) >= 4.5f -> Color.White
        else -> Color.Black
    }
}

/** Preserve the chosen hue; only lift/lower its tone when text would disappear on a surface. */
internal fun readableAccent(source: Color, dark: Boolean): Color {
    val surface = if (dark) CiaccoColors.DarkHighest else CiaccoColors.LightHighest
    val color = source.compositeOver(surface)
    if (contrastRatio(color, surface) >= 4.5f) return color

    val endpoint = if (dark) Color.White else Color.Black
    var low = 0f
    var high = 1f
    var best = endpoint
    repeat(9) {
        val mix = (low + high) / 2f
        val candidate = endpoint.copy(alpha = mix).compositeOver(color)
        if (contrastRatio(candidate, surface) >= 4.5f) {
            best = candidate
            high = mix
        } else {
            low = mix
        }
    }
    return best
}

private fun darkScheme(accent: Color): ColorScheme = darkColorScheme(
    primary = accent,
    onPrimary = onColorFor(accent),
    primaryContainer = accent.copy(alpha = 0.18f).compositeOver(CiaccoColors.DarkBg),
    onPrimaryContainer = CiaccoColors.DarkText,
    inversePrimary = readableAccent(accent, dark = false),
    secondary = accent,
    onSecondary = onColorFor(accent),
    secondaryContainer = CiaccoColors.DarkElevated,
    onSecondaryContainer = CiaccoColors.DarkText,
    tertiary = CiaccoColors.DarkTextSecondary,
    onTertiary = CiaccoColors.DarkBg,
    background = CiaccoColors.DarkBg,
    onBackground = CiaccoColors.DarkText,
    surface = CiaccoColors.DarkBg,
    onSurface = CiaccoColors.DarkText,
    surfaceVariant = CiaccoColors.DarkElevated,
    onSurfaceVariant = CiaccoColors.DarkTextSecondary,
    surfaceContainerLowest = CiaccoColors.DarkBg,
    surfaceContainerLow = CiaccoColors.DarkSide,
    surfaceContainer = CiaccoColors.DarkElevated,
    surfaceContainerHigh = Color(0xFF302E2B),
    surfaceContainerHighest = CiaccoColors.DarkHighest,
    surfaceTint = accent,
    inverseSurface = CiaccoColors.DarkText,
    inverseOnSurface = CiaccoColors.DarkBg,
    error = CiaccoColors.ErrorDark,
    onError = CiaccoColors.DarkBg,
    errorContainer = Color(0xFF3A1112),
    onErrorContainer = CiaccoColors.ErrorDark,
    outline = CiaccoColors.DarkBorder,
    outlineVariant = CiaccoColors.DarkBorderSoft,
    scrim = Color.Black,
)

private fun lightScheme(accent: Color): ColorScheme = lightColorScheme(
    primary = accent,
    onPrimary = onColorFor(accent),
    primaryContainer = accent.copy(alpha = 0.12f).compositeOver(CiaccoColors.LightBg),
    onPrimaryContainer = CiaccoColors.LightText,
    inversePrimary = readableAccent(accent, dark = true),
    secondary = accent,
    onSecondary = onColorFor(accent),
    secondaryContainer = CiaccoColors.LightElevated,
    onSecondaryContainer = CiaccoColors.LightText,
    tertiary = CiaccoColors.LightTextSecondary,
    onTertiary = Color.White,
    background = CiaccoColors.LightBg,
    onBackground = CiaccoColors.LightText,
    surface = CiaccoColors.LightBg,
    onSurface = CiaccoColors.LightText,
    surfaceVariant = CiaccoColors.LightElevated,
    onSurfaceVariant = CiaccoColors.LightTextSecondary,
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = CiaccoColors.LightSide,
    surfaceContainer = CiaccoColors.LightElevated,
    surfaceContainerHigh = Color(0xFFECEFF5),
    surfaceContainerHighest = CiaccoColors.LightHighest,
    surfaceTint = accent,
    inverseSurface = CiaccoColors.LightText,
    inverseOnSurface = CiaccoColors.LightBg,
    error = Color(0xFFB91C1C),
    onError = Color.White,
    errorContainer = Color(0xFFFEE2E2),
    onErrorContainer = Color(0xFF7F1D1D),
    outline = CiaccoColors.LightBorder,
    outlineVariant = CiaccoColors.LightBorderSoft,
    scrim = Color.Black,
)

private val CiaccoTypography = Typography(
    displayLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 44.sp,
        lineHeight = 50.sp,
        letterSpacing = (-0.5).sp,
    ),
    displaySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 32.sp,
        lineHeight = 38.sp,
        letterSpacing = (-0.3).sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 26.sp,
        lineHeight = 32.sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 20.sp,
        lineHeight = 26.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
    ),
    titleSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 16.sp,
        lineHeight = 24.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 21.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 17.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 15.sp,
    ),
)

private val CiaccoShapes = Shapes(
    extraSmall = androidx.compose.foundation.shape.RoundedCornerShape(4.dp),
    small = androidx.compose.foundation.shape.RoundedCornerShape(6.dp),
    medium = androidx.compose.foundation.shape.RoundedCornerShape(8.dp),
    large = androidx.compose.foundation.shape.RoundedCornerShape(12.dp),
    extraLarge = androidx.compose.foundation.shape.RoundedCornerShape(16.dp),
)

@Composable
fun rememberSystemReducedMotion(): Boolean {
    val context = LocalContext.current
    return remember(context) {
        runCatching {
            Settings.Global.getFloat(
                context.contentResolver,
                Settings.Global.ANIMATOR_DURATION_SCALE,
                1f,
            ) == 0f
        }.getOrDefault(false)
    }
}

@Composable
fun CiaccoTheme(
    settings: AppUiSettings,
    coverAccent: String?,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (settings.theme) {
        "light" -> false
        "system" -> systemDark
        else -> true
    }
    val accent = when {
        settings.followAlbumCoverColor && coverAccent != null ->
            parseAccent(coverAccent) ?: defaultAccent(dark)
        !dark && settings.accentColor.equals("#ededed", ignoreCase = true) -> defaultAccent(false)
        else -> parseAccent(settings.accentColor) ?: defaultAccent(dark)
    }
    val scheme = remember(dark, accent) {
        val readable = readableAccent(accent, dark)
        if (dark) darkScheme(readable) else lightScheme(readable)
    }
    val systemReduced = rememberSystemReducedMotion()
    val reduced = settings.reducedMotion || settings.liteMode || systemReduced

    val view = LocalView.current
    val context = LocalContext.current
    SideEffect {
        val window = (context as? Activity)?.window ?: return@SideEffect
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }

    MaterialTheme(
        colorScheme = scheme,
        typography = CiaccoTypography,
        shapes = CiaccoShapes,
    ) {
        // Onboarding, lyrics and the full player live outside Scaffold. Give them the same
        // foreground as the shell instead of inheriting Compose's default black in dark mode.
        CompositionLocalProvider(
            LocalReducedMotion provides reduced,
            LocalContentColor provides scheme.onBackground,
            content = content,
        )
    }
}

private fun defaultAccent(dark: Boolean): Color =
    if (dark) CiaccoColors.DarkDefaultAccent else CiaccoColors.LightDefaultAccent
