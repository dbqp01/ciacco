package io.ciacco.app.ui.theme

import android.app.Activity
import android.provider.Settings
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import io.ciacco.app.core.AppUiSettings
import io.ciacco.app.core.CoverPalette

@Immutable
data class CiaccoRadii(
    val xs: Dp = 6.dp,
    val sm: Dp = 10.dp,
    val md: Dp = 14.dp,
    val lg: Dp = 18.dp,
    val xl: Dp = 26.dp,
    val cover: Dp = 12.dp,
    val heroCover: Dp = 20.dp,
    val pill: Dp = 999.dp,
)

@Immutable
data class CiaccoSpacing(
    val screenHorizontal: Dp = 20.dp,
    val sectionGap: Dp = 30.dp,
    val itemGap: Dp = 12.dp,
    val bottomDockHeight: Dp = 62.dp,
    val miniPlayerHeight: Dp = 64.dp,
    val bottomChromeClearance: Dp = 172.dp,
)

@Immutable
data class CiaccoTokens(
    val dark: Boolean,
    val void: Color,
    val bg: Color,
    val surface1: Color,
    val surface2: Color,
    val surface3: Color,
    val surfaceHighest: Color,
    val ink: Color,
    val inkSecondary: Color,
    val inkMuted: Color,
    val glass: Color,
    val glassStrong: Color,
    val glassStroke: Color,
    val glassStrokeSoft: Color,
    val hairline: Color,
    val love: Color,
    val dislike: Color,
    val success: Color,
    val warning: Color,
    val error: Color,
    val radii: CiaccoRadii = CiaccoRadii(),
    val spacing: CiaccoSpacing = CiaccoSpacing(),
) {
    companion object {
        val Dark = CiaccoTokens(
            dark = true,
            void = CiaccoPalette.DarkVoid,
            bg = CiaccoPalette.DarkBg,
            surface1 = CiaccoPalette.DarkSurface1,
            surface2 = CiaccoPalette.DarkSurface2,
            surface3 = CiaccoPalette.DarkSurface3,
            surfaceHighest = CiaccoPalette.DarkSurfaceHighest,
            ink = CiaccoPalette.DarkInk,
            inkSecondary = CiaccoPalette.DarkInkSecondary,
            inkMuted = CiaccoPalette.DarkInkMuted,
            glass = CiaccoPalette.DarkGlass,
            glassStrong = CiaccoPalette.DarkGlassStrong,
            glassStroke = CiaccoPalette.DarkGlassStroke,
            glassStrokeSoft = CiaccoPalette.DarkGlassStrokeSoft,
            hairline = CiaccoPalette.DarkHairline,
            love = CiaccoPalette.Love,
            dislike = CiaccoPalette.Dislike,
            success = CiaccoPalette.Success,
            warning = CiaccoPalette.Warning,
            error = CiaccoPalette.ErrorDark,
        )

        val Light = CiaccoTokens(
            dark = false,
            void = CiaccoPalette.LightVoid,
            bg = CiaccoPalette.LightBg,
            surface1 = CiaccoPalette.LightSurface1,
            surface2 = CiaccoPalette.LightSurface2,
            surface3 = CiaccoPalette.LightSurface3,
            surfaceHighest = CiaccoPalette.LightSurfaceHighest,
            ink = CiaccoPalette.LightInk,
            inkSecondary = CiaccoPalette.LightInkSecondary,
            inkMuted = CiaccoPalette.LightInkMuted,
            glass = CiaccoPalette.LightGlass,
            glassStrong = CiaccoPalette.LightGlassStrong,
            glassStroke = CiaccoPalette.LightGlassStroke,
            glassStrokeSoft = CiaccoPalette.LightGlassStrokeSoft,
            hairline = CiaccoPalette.LightHairline,
            love = CiaccoPalette.Love,
            dislike = CiaccoPalette.Dislike,
            success = CiaccoPalette.Success,
            warning = CiaccoPalette.Warning,
            error = CiaccoPalette.ErrorLight,
        )
    }
}

val LocalCiaccoTokens = compositionLocalOf { CiaccoTokens.Dark }
val LocalBloomPalette = compositionLocalOf { BloomPalette.NeutralDark }
val LocalReducedMotion = compositionLocalOf { false }

/** Primary design-token accessor for all Ciacco v6 composables. */
object CiaccoTheme {
    val tokens: CiaccoTokens
        @Composable
        @ReadOnlyComposable
        get() = LocalCiaccoTokens.current

    val bloom: BloomPalette
        @Composable
        @ReadOnlyComposable
        get() = LocalBloomPalette.current

    val reducedMotion: Boolean
        @Composable
        @ReadOnlyComposable
        get() = LocalReducedMotion.current
}

private val CiaccoShapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(14.dp),
    large = RoundedCornerShape(18.dp),
    extraLarge = RoundedCornerShape(26.dp),
)

private fun buildDarkScheme(accent: Color): ColorScheme = darkColorScheme(
    primary = accent,
    onPrimary = onColorFor(accent),
    primaryContainer = accent.copy(alpha = 0.16f).compositeOver(CiaccoPalette.DarkSurface1),
    onPrimaryContainer = CiaccoPalette.DarkInk,
    inversePrimary = readableAccent(accent, dark = false),
    secondary = accent,
    onSecondary = onColorFor(accent),
    secondaryContainer = CiaccoPalette.DarkSurface2,
    onSecondaryContainer = CiaccoPalette.DarkInk,
    tertiary = CiaccoPalette.Love,
    onTertiary = Color.White,
    background = CiaccoPalette.DarkBg,
    onBackground = CiaccoPalette.DarkInk,
    surface = CiaccoPalette.DarkBg,
    onSurface = CiaccoPalette.DarkInk,
    surfaceVariant = CiaccoPalette.DarkSurface2,
    onSurfaceVariant = CiaccoPalette.DarkInkSecondary,
    surfaceContainerLowest = CiaccoPalette.DarkVoid,
    surfaceContainerLow = CiaccoPalette.DarkSurface1,
    surfaceContainer = CiaccoPalette.DarkSurface2,
    surfaceContainerHigh = CiaccoPalette.DarkSurface3,
    surfaceContainerHighest = CiaccoPalette.DarkSurfaceHighest,
    surfaceTint = accent,
    inverseSurface = CiaccoPalette.DarkInk,
    inverseOnSurface = CiaccoPalette.DarkBg,
    error = CiaccoPalette.ErrorDark,
    onError = CiaccoPalette.DarkVoid,
    errorContainer = Color(0xFF3A1214),
    onErrorContainer = CiaccoPalette.ErrorDark,
    outline = CiaccoPalette.DarkGlassStroke,
    outlineVariant = CiaccoPalette.DarkHairline,
    scrim = Color.Black,
)

private fun buildLightScheme(accent: Color): ColorScheme = lightColorScheme(
    primary = accent,
    onPrimary = onColorFor(accent),
    primaryContainer = accent.copy(alpha = 0.12f).compositeOver(CiaccoPalette.LightSurface1),
    onPrimaryContainer = CiaccoPalette.LightInk,
    inversePrimary = readableAccent(accent, dark = true),
    secondary = accent,
    onSecondary = onColorFor(accent),
    secondaryContainer = CiaccoPalette.LightSurface2,
    onSecondaryContainer = CiaccoPalette.LightInk,
    tertiary = CiaccoPalette.Love,
    onTertiary = Color.White,
    background = CiaccoPalette.LightBg,
    onBackground = CiaccoPalette.LightInk,
    surface = CiaccoPalette.LightBg,
    onSurface = CiaccoPalette.LightInk,
    surfaceVariant = CiaccoPalette.LightSurface2,
    onSurfaceVariant = CiaccoPalette.LightInkSecondary,
    surfaceContainerLowest = CiaccoPalette.LightSurface1,
    surfaceContainerLow = CiaccoPalette.LightSurface1,
    surfaceContainer = CiaccoPalette.LightSurface2,
    surfaceContainerHigh = CiaccoPalette.LightSurface3,
    surfaceContainerHighest = CiaccoPalette.LightSurfaceHighest,
    surfaceTint = accent,
    inverseSurface = CiaccoPalette.LightInk,
    inverseOnSurface = CiaccoPalette.LightBg,
    error = CiaccoPalette.ErrorLight,
    onError = Color.White,
    errorContainer = Color(0xFFFEE2E2),
    onErrorContainer = Color(0xFF7F1D1D),
    outline = CiaccoPalette.LightGlassStroke,
    outlineVariant = CiaccoPalette.LightHairline,
    scrim = Color.Black,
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

/** Convenience overload accepting a single hex cover accent string. */
@Composable
fun CiaccoTheme(
    settings: AppUiSettings,
    coverAccent: String?,
    content: @Composable () -> Unit,
) {
    val palette = remember(coverAccent) {
        coverAccent?.let { CoverPalette(accent = it, secondary = null, tertiary = null, ramp = null) }
    }
    CiaccoTheme(settings = settings, coverPalette = palette, content = content)
}

/** Full Ciacco v6 theme with live OKLCH-derived bloom palette crossfade. */
@Composable
fun CiaccoTheme(
    settings: AppUiSettings,
    coverPalette: CoverPalette?,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (settings.theme) {
        "light" -> false
        "system" -> systemDark
        else -> true
    }

    val tokens = if (dark) CiaccoTokens.Dark else CiaccoTokens.Light
    val defaultAccent = if (dark) CiaccoPalette.DarkDefaultAccent else CiaccoPalette.LightDefaultAccent

    val activeCoverPalette = if (settings.followAlbumCoverColor) coverPalette else null
    val rawBloom = remember(dark, activeCoverPalette, settings.accentColor) {
        if (activeCoverPalette != null) {
            deriveBloomPalette(
                accentHex = activeCoverPalette.accent,
                secondaryHex = activeCoverPalette.secondary,
                tertiaryHex = activeCoverPalette.tertiary,
                dark = dark,
            )
        } else {
            val chosen = if (!dark && settings.accentColor.equals("#ededed", ignoreCase = true)) null
            else settings.accentColor
            deriveBloomPalette(chosen, dark = dark)
        }
    }

    val targetAccent = remember(dark, activeCoverPalette, settings.accentColor) {
        val raw = when {
            activeCoverPalette != null -> parseHexColor(activeCoverPalette.accent) ?: defaultAccent
            !dark && settings.accentColor.equals("#ededed", ignoreCase = true) -> defaultAccent
            else -> parseHexColor(settings.accentColor) ?: defaultAccent
        }
        readableAccent(raw, dark)
    }

    val systemReduced = rememberSystemReducedMotion()
    val reduced = settings.reducedMotion || settings.liteMode || systemReduced

    // Animate palette transitions smoothly across track skips; snap immediately under reduced motion.
    val colorSpec = if (reduced) snap() else CiaccoMotion.BloomColorSpec
    val animPrimary by animateColorAsState(rawBloom.primary, colorSpec, label = "bloomPrimary")
    val animSecondary by animateColorAsState(rawBloom.secondary, colorSpec, label = "bloomSecondary")
    val animTertiary by animateColorAsState(rawBloom.tertiary, colorSpec, label = "bloomTertiary")
    val animAccent by animateColorAsState(targetAccent, colorSpec, label = "bloomAccent")
    val animTint by animateColorAsState(rawBloom.surfaceTint, colorSpec, label = "bloomTint")

    val bloom = BloomPalette(
        primary = animPrimary,
        secondary = animSecondary,
        tertiary = animTertiary,
        accent = animAccent,
        surfaceTint = animTint,
        isNeutral = rawBloom.isNeutral,
    )

    val scheme = remember(dark, targetAccent) {
        if (dark) buildDarkScheme(targetAccent) else buildLightScheme(targetAccent)
    }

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
        typography = CiaccoType.materialTypography,
        shapes = CiaccoShapes,
    ) {
        CompositionLocalProvider(
            LocalCiaccoTokens provides tokens,
            LocalBloomPalette provides bloom,
            LocalReducedMotion provides reduced,
            LocalContentColor provides tokens.ink,
            content = content,
        )
    }
}
