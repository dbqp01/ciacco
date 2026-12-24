package io.ciacco.app.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Block
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.onColorFor
import io.ciacco.app.ui.theme.pressScale

/**
 * Signature tactile Play/Pause button for Ciacco v6.
 * Luminous solid white circle/squircle in dark OLED mode with crisp #050506 glyph.
 */
@Composable
fun PlayPauseMorphButton(
    playing: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 72.dp,
    containerColor: Color = CiaccoTheme.tokens.ink,
    contentColor: Color = onColorFor(containerColor),
    bloomGlow: Boolean = false,
    playLabel: String = "Reproducir",
    pauseLabel: String = "Pausar",
) {
    val bloom = CiaccoTheme.bloom
    val reduced = CiaccoTheme.reducedMotion
    val interactionSource = remember { MutableInteractionSource() }

    val morph by animateFloatAsState(
        targetValue = if (playing) 1f else 0f,
        animationSpec = if (reduced) androidx.compose.animation.core.snap() else CiaccoMotion.MorphSpring,
        label = "playPauseMorph",
    )
    val cornerRadius by animateDpAsState(
        targetValue = if (playing) size * 0.36f else size * 0.5f,
        animationSpec = if (reduced) androidx.compose.animation.core.snap() else CiaccoMotion.MorphDpSpring,
        label = "playPauseCorner",
    )
    val shape = RoundedCornerShape(cornerRadius)

    Box(
        modifier = modifier.size(size),
        contentAlignment = Alignment.Center,
    ) {
        if (bloomGlow && morph > 0.02f) {
            Canvas(Modifier.size(size * 1.56f)) {
                val glowColor = if (bloom.isNeutral) containerColor else bloom.primary
                drawCircle(
                    brush = Brush.radialGradient(
                        colorStops = arrayOf(
                            0f to glowColor.copy(alpha = 0.38f * morph),
                            0.55f to glowColor.copy(alpha = 0.14f * morph),
                            1f to Color.Transparent,
                        ),
                    ),
                )
            }
        }

        Box(
            modifier = Modifier
                .size(size)
                .pressScale(interactionSource, pressedScale = 0.91f)
                .clip(shape)
                .background(containerColor)
                .clickable(
                    interactionSource = interactionSource,
                    indication = null,
                    role = Role.Button,
                    onClickLabel = if (playing) pauseLabel else playLabel,
                    onClick = onClick,
                )
                .semantics {
                    contentDescription = if (playing) pauseLabel else playLabel
                },
            contentAlignment = Alignment.Center,
        ) {
            val iconSize = size * 0.38f
            val path = remember { Path() }
            Canvas(Modifier.size(iconSize)) {
                val w = this.size.width
                val h = this.size.height

                if (morph < 0.5f) {
                    val p = (morph * 2f).coerceIn(0f, 1f)
                    val leftX = w * (0.18f + 0.02f * p)
                    val rightX = w * (0.90f - 0.12f * p)
                    val tipSpread = h * 0.38f * p
                    path.reset()
                    path.moveTo(leftX, h * 0.08f)
                    path.lineTo(rightX, h * 0.5f - tipSpread)
                    path.lineTo(rightX, h * 0.5f + tipSpread)
                    path.lineTo(leftX, h * 0.92f)
                    path.close()
                    drawPath(path = path, color = contentColor)
                } else {
                    val p = ((morph - 0.5f) * 2f).coerceIn(0f, 1f)
                    val barW = w * (0.28f - 0.02f * p)
                    val gap = w * (0.04f + 0.14f * p)
                    val barH = h * 0.82f
                    val top = (h - barH) * 0.5f
                    val center = w * 0.5f
                    val cr = CornerRadius(barW * 0.34f)
                    drawRoundRect(
                        color = contentColor,
                        topLeft = Offset(center - gap * 0.5f - barW, top),
                        size = Size(barW, barH),
                        cornerRadius = cr,
                    )
                    drawRoundRect(
                        color = contentColor,
                        topLeft = Offset(center + gap * 0.5f, top),
                        size = Size(barW, barH),
                        cornerRadius = cr,
                    )
                }
            }
        }
    }
}

/** Luminous high-contrast pill primary action button. */
@Composable
fun CiaccoPrimaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    loading: Boolean = false,
    containerColor: Color = CiaccoTheme.tokens.ink,
    contentColor: Color = onColorFor(containerColor),
) {
    val interactionSource = remember { MutableInteractionSource() }
    val alpha = if (enabled) 1f else 0.42f
    val shape = RoundedCornerShape(CiaccoTheme.tokens.radii.pill)

    Row(
        modifier = modifier
            .heightIn(min = 46.dp)
            .pressScale(interactionSource, pressedScale = 0.96f)
            .graphicsLayer { this.alpha = alpha }
            .clip(shape)
            .background(containerColor)
            .clickable(
                enabled = enabled && !loading,
                interactionSource = interactionSource,
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = 22.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (loading) {
            CircularProgressIndicator(
                strokeWidth = 2.dp,
                color = contentColor,
                modifier = Modifier.size(16.dp),
            )
            Spacer(Modifier.width(9.dp))
        } else if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = contentColor,
                modifier = Modifier.size(18.dp),
            )
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.SemiBold,
            color = contentColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Translucent white-alpha secondary pill button (zero slate gray box). */
@Composable
fun CiaccoTonalButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    contentColor: Color = CiaccoTheme.tokens.ink,
) {
    val tokens = CiaccoTheme.tokens
    val interactionSource = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(tokens.radii.pill)

    Row(
        modifier = modifier
            .heightIn(min = 44.dp)
            .pressScale(interactionSource, pressedScale = 0.96f)
            .graphicsLayer { alpha = if (enabled) 1f else 0.42f }
            .clip(shape)
            .background(tokens.glassStrong)
            .clickable(
                enabled = enabled,
                interactionSource = interactionSource,
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = 18.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = contentColor,
                modifier = Modifier.size(17.dp),
            )
            Spacer(Modifier.width(7.dp))
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.SemiBold,
            color = contentColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Minimal borderless ghost action button. */
@Composable
fun CiaccoGhostButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    contentColor: Color = CiaccoTheme.tokens.inkSecondary,
) {
    val interactionSource = remember { MutableInteractionSource() }
    Row(
        modifier = modifier
            .heightIn(min = 40.dp)
            .pressScale(interactionSource, pressedScale = 0.95f)
            .graphicsLayer { alpha = if (enabled) 1f else 0.4f }
            .clip(RoundedCornerShape(CiaccoTheme.tokens.radii.pill))
            .clickable(
                enabled = enabled,
                interactionSource = interactionSource,
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = contentColor,
                modifier = Modifier.size(17.dp),
            )
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = contentColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Pure floating icon glyph button — no grey circle clutter by default.
 * Optional subtle translucent surface when explicitly requested.
 */
@Composable
fun CiaccoGlassIconButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 44.dp,
    iconSize: Dp = 22.dp,
    active: Boolean = false,
    showSurface: Boolean = false,
    showActiveDot: Boolean = false,
    tint: Color = if (active) CiaccoTheme.tokens.ink else CiaccoTheme.tokens.inkSecondary,
    surfaceColor: Color = if (active) CiaccoTheme.tokens.glassStrong else CiaccoTheme.tokens.glass,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val bg by animateColorAsState(
        targetValue = if (showSurface) surfaceColor else Color.Transparent,
        animationSpec = CiaccoMotion.FadeColorSpec,
        label = "glassBtnBg",
    )

    Box(
        modifier = modifier
            .size(size)
            .pressScale(interactionSource, pressedScale = 0.88f)
            .clip(CircleShape)
            .background(bg)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                role = Role.Button,
                onClickLabel = contentDescription,
                onClick = onClick,
            )
            .semantics {
                this.contentDescription = contentDescription
                if (active) selected = true
            },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(iconSize),
        )
        if (showActiveDot && active) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 5.dp)
                    .size(4.5.dp)
                    .clip(CircleShape)
                    .background(tint),
            )
        }
    }
}

/**
 * Paired Love + Smart Dislike controls floating cleanly as pure crisp glyphs (zero grey circles).
 */
@Composable
fun ReactionPairButtons(
    loved: Boolean,
    disliked: Boolean,
    onLove: () -> Unit,
    onDislike: (() -> Unit)?,
    modifier: Modifier = Modifier,
    buttonSize: Dp = 42.dp,
) {
    val tokens = CiaccoTheme.tokens
    val loveScale by animateFloatAsState(
        targetValue = if (loved) 1.16f else 1f,
        animationSpec = CiaccoMotion.MorphSpring,
        label = "lovePop",
    )

    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (onDislike != null) {
            CiaccoGlassIconButton(
                icon = Icons.Rounded.Block,
                contentDescription = if (disliked) "No me gusta marcado" else "No me gusta (saltar)",
                onClick = onDislike,
                size = buttonSize,
                iconSize = 21.dp,
                active = disliked,
                showSurface = false,
                showActiveDot = disliked,
                tint = if (disliked) tokens.dislike else tokens.inkSecondary,
            )
        }
        CiaccoGlassIconButton(
            icon = if (loved) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
            contentDescription = if (loved) "Quitar de favoritos" else "Me gusta",
            onClick = onLove,
            size = buttonSize,
            iconSize = 23.dp,
            active = loved,
            showSurface = false,
            tint = if (loved) tokens.love else tokens.ink,
            modifier = Modifier.graphicsLayer {
                scaleX = loveScale
                scaleY = loveScale
            },
        )
    }
}

/** Clean translucent pill filter chip with luminous active contrast. */
@Composable
fun CiaccoFilterChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    leadingIcon: ImageVector? = null,
    count: Int? = null,
) {
    val tokens = CiaccoTheme.tokens
    val interactionSource = remember { MutableInteractionSource() }
    val bg by animateColorAsState(
        targetValue = if (selected) tokens.ink else tokens.glassStrong,
        animationSpec = CiaccoMotion.FadeColorSpec,
        label = "chipBg",
    )
    val fg by animateColorAsState(
        targetValue = if (selected) onColorFor(tokens.ink) else tokens.inkSecondary,
        animationSpec = CiaccoMotion.FadeColorSpec,
        label = "chipFg",
    )
    val shape = RoundedCornerShape(tokens.radii.pill)

    Row(
        modifier = modifier
            .height(36.dp)
            .pressScale(interactionSource, pressedScale = 0.95f)
            .clip(shape)
            .background(bg)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                role = Role.Tab,
                onClick = onClick,
            )
            .semantics { this.selected = selected }
            .padding(horizontal = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (leadingIcon != null) {
            Icon(
                imageVector = leadingIcon,
                contentDescription = null,
                tint = fg,
                modifier = Modifier.size(15.dp),
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            color = fg,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (count != null) {
            Text(
                text = count.toString(),
                style = MaterialTheme.typography.labelSmall,
                color = fg.copy(alpha = if (selected) 0.72f else 0.78f),
                maxLines = 1,
            )
        }
    }
}
