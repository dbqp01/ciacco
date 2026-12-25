package io.ciacco.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.ciacco.app.R
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import io.ciacco.app.ui.theme.pressScale

/**
 * Clean elevated tonal surface container — no wireframe grey border.
 * Callers may still opt into an explicit [borderColor] when a rare hairline is needed.
 */
@Composable
fun GlassCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = CiaccoTheme.tokens.radii.lg,
    containerColor: Color = CiaccoTheme.tokens.surface1,
    borderColor: Color = Color.Transparent,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(cornerRadius)
    val interaction = remember { MutableInteractionSource() }
    val clickMod = if (onClick != null) {
        Modifier
            .pressScale(interaction, pressedScale = 0.98f)
            .clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick)
    } else Modifier

    Column(
        modifier = modifier
            .then(clickMod)
            .clip(shape)
            .background(containerColor),
        content = content,
    )
}

/** Borderless editorial square album card letting artwork and typography lead. */
@Composable
fun AlbumCard(
    title: String,
    subtitle: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    artworkId: String? = null,
    artworkUrl: String? = null,
    width: Dp = 152.dp,
    badge: String? = null,
    onPlay: (() -> Unit)? = null,
) {
    val tokens = CiaccoTheme.tokens
    val interaction = remember { MutableInteractionSource() }
    val artShape = RoundedCornerShape(tokens.radii.md)

    Column(
        modifier = modifier
            .width(width)
            .pressScale(interaction, pressedScale = 0.96f)
            .clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick),
    ) {
        Box {
            ArtworkImage(
                artworkId = artworkId,
                artworkUrl = artworkUrl,
                contentDescription = title,
                size = width,
                corner = tokens.radii.md,
                showBorder = false,
                placeholderIcon = Icons.Rounded.Album,
                modifier = Modifier.shadow(
                    elevation = if (tokens.dark) 6.dp else 10.dp,
                    shape = artShape,
                    ambientColor = Color.Black.copy(alpha = if (tokens.dark) 0.35f else 0.14f),
                    spotColor = Color.Black.copy(alpha = if (tokens.dark) 0.42f else 0.18f),
                ),
            )
            if (onPlay != null) {
                CiaccoGlassIconButton(
                    icon = Icons.Rounded.PlayArrow,
                    contentDescription = "${stringResource(R.string.action_play)} $title",
                    onClick = onPlay,
                    modifier = Modifier.align(Alignment.BottomEnd).padding(8.dp),
                    size = 42.dp,
                    iconSize = 24.dp,
                    tint = Color.White,
                    showSurface = true,
                    surfaceColor = Color.Black.copy(alpha = 0.72f),
                )
            }
            if (badge != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(8.dp)
                        .clip(RoundedCornerShape(tokens.radii.pill))
                        .background(Color.Black.copy(alpha = 0.72f))
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                ) {
                    Text(
                        text = badge,
                        style = CiaccoType.eyebrow.copy(fontSize = 9.5.sp),
                        color = Color.White,
                        maxLines = 1,
                    )
                }
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
            color = tokens.ink,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = subtitle,
            style = CiaccoType.trackMeta,
            color = tokens.inkSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Borderless circular artist card with clean centered editorial label. */
@Composable
fun ArtistCard(
    name: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    artworkId: String? = null,
    artworkUrl: String? = null,
    size: Dp = 112.dp,
) {
    val tokens = CiaccoTheme.tokens
    val interaction = remember { MutableInteractionSource() }

    Column(
        modifier = modifier
            .width(size + 10.dp)
            .pressScale(interaction, pressedScale = 0.95f)
            .clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        ArtworkImage(
            artworkId = artworkId,
            artworkUrl = artworkUrl,
            contentDescription = name,
            size = size,
            corner = size * 0.5f,
            showBorder = false,
            placeholderIcon = Icons.Rounded.Person,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = name,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
            color = tokens.ink,
            textAlign = TextAlign.Center,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (!subtitle.isNullOrBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = tokens.inkSecondary,
                textAlign = TextAlign.Center,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** Borderless playlist card with optional artwork or soft tonal monogram tile. */
@Composable
fun PlaylistCard(
    title: String,
    subtitle: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    artworkId: String? = null,
    width: Dp = 152.dp,
    icon: ImageVector = Icons.Rounded.QueueMusic,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val interaction = remember { MutableInteractionSource() }

    Column(
        modifier = modifier
            .width(width)
            .pressScale(interaction, pressedScale = 0.96f)
            .clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick),
    ) {
        if (artworkId != null) {
            ArtworkImage(
                artworkId = artworkId,
                contentDescription = title,
                size = width,
                corner = tokens.radii.md,
                showBorder = false,
                placeholderIcon = icon,
            )
        } else {
            Box(
                modifier = Modifier
                    .size(width)
                    .clip(RoundedCornerShape(tokens.radii.md))
                    .background(
                        Brush.linearGradient(
                            listOf(
                                bloom.primary.copy(alpha = if (tokens.dark) 0.24f else 0.16f),
                                tokens.surface2,
                            ),
                        ),
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = tokens.ink.copy(alpha = 0.85f),
                    modifier = Modifier.size(38.dp),
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
            color = tokens.ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = subtitle,
            style = CiaccoType.trackMeta,
            color = tokens.inkSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Clean borderless editorial quick-resume hero card for HomeScreen.
 * Uses crisp elevated tonal contrast with a restrained accent edge and zero wireframe border.
 */
@Composable
fun FeatureResumeCard(
    eyebrow: String,
    title: String,
    subtitle: String,
    playing: Boolean,
    onClick: () -> Unit,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
    artworkId: String? = null,
    artworkUrl: String? = null,
    progress: Float = 0f,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val shape = RoundedCornerShape(tokens.radii.lg)
    val interaction = remember { MutableInteractionSource() }

    val borderColor = if (tokens.dark) Color.White.copy(alpha = 0.08f) else Color.Black.copy(alpha = 0.06f)
    Box(
        modifier = modifier
            .fillMaxWidth()
            .pressScale(interaction, pressedScale = 0.985f)
            .shadow(
                elevation = if (tokens.dark) 0.dp else 8.dp,
                shape = shape,
                ambientColor = Color.Black.copy(alpha = 0.08f),
                spotColor = Color.Black.copy(alpha = 0.12f),
            )
            .clip(shape)
            .background(tokens.surface1),
    ) {
        // Atmospheric bloom wash across the resume hero (vibrant yet readable).
        if (!bloom.isNeutral) {
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .background(
                        Brush.horizontalGradient(
                            colorStops = arrayOf(
                                0f to bloom.primary.copy(alpha = if (tokens.dark) 0.30f else 0.18f),
                                0.55f to bloom.secondary.copy(alpha = if (tokens.dark) 0.14f else 0.08f),
                                1f to borderColor,
                            ),
                        ),
                    ),
            )
        }

        Column(
            Modifier
                .fillMaxWidth()
                .clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ArtworkImage(
                    artworkId = artworkId,
                    artworkUrl = artworkUrl,
                    contentDescription = title,
                    size = 64.dp,
                    corner = 12.dp,
                    showBorder = false,
                )
                Spacer(Modifier.width(14.dp))
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        text = eyebrow.uppercase(),
                        style = CiaccoType.eyebrow,
                        color = bloom.accent,
                        maxLines = 1,
                    )
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = tokens.ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = subtitle,
                        style = CiaccoType.trackMeta,
                        color = tokens.inkSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Spacer(Modifier.width(12.dp))
                PlayPauseMorphButton(
                    playing = playing,
                    onClick = onToggle,
                    size = 46.dp,
                    containerColor = tokens.ink,
                )
            }
            if (progress > 0.005f) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(3.dp)
                        .background(tokens.glassStrong),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(progress.coerceIn(0f, 1f))
                            .height(3.dp)
                            .background(tokens.ink),
                    )
                }
            }
        }
    }
}
