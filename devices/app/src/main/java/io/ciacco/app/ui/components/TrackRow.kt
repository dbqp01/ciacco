package io.ciacco.app.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.ciacco.app.core.Track
import io.ciacco.app.core.formatDuration
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import kotlin.math.abs
import kotlin.math.sin
import kotlinx.coroutines.isActive

/**
 * Clean, borderless, high-contrast Ciacco v6 track row.
 * Zero scroll entrance animations; subtle tonal highlight only for active/selected rows.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TrackRow(
    title: String,
    subtitle: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    artworkId: String? = null,
    artworkUrl: String? = null,
    trackNumber: Int? = null,
    durationMs: Long? = null,
    active: Boolean = false,
    playing: Boolean = false,
    loved: Boolean = false,
    selected: Boolean? = null,
    badge: String? = null,
    onLongClick: (() -> Unit)? = null,
    onMoreClick: (() -> Unit)? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val shape = RoundedCornerShape(tokens.radii.md)

    val rowBg by animateColorAsState(
        targetValue = when {
            selected == true -> tokens.glassStrong
            active -> tokens.glass
            else -> Color.Transparent
        },
        animationSpec = CiaccoMotion.FadeColorSpec,
        label = "trackRowBg",
    )
    val titleColor = if (active) bloom.accent else tokens.ink

    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 66.dp)
            .clip(shape)
            .background(rowBg)
            .combinedClickable(
                onClick = onClick,
                onLongClick = onLongClick,
            )
            .semantics {
                if (selected != null) this.selected = selected
            }
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (selected != null) {
            Icon(
                imageVector = if (selected) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked,
                contentDescription = null,
                tint = if (selected) bloom.accent else tokens.inkSecondary,
                modifier = Modifier.padding(end = 10.dp).size(22.dp),
            )
        }

        if (trackNumber != null) {
            Box(
                modifier = Modifier.width(34.dp),
                contentAlignment = Alignment.Center,
            ) {
                if (active) {
                    MiniEqBars(
                        playing = playing,
                        color = bloom.accent,
                        size = 16.dp,
                    )
                } else {
                    Text(
                        text = trackNumber.toString(),
                        style = CiaccoType.timecode,
                        color = tokens.inkSecondary,
                    )
                }
            }
            Spacer(Modifier.width(8.dp))
        } else {
            Box(contentAlignment = Alignment.Center) {
                ArtworkImage(
                    artworkId = artworkId,
                    artworkUrl = artworkUrl,
                    contentDescription = null,
                    size = 50.dp,
                    corner = 8.dp,
                    showBorder = false,
                )
                if (active) {
                    Box(
                        modifier = Modifier
                            .size(50.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color.Black.copy(alpha = 0.52f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        MiniEqBars(
                            playing = playing,
                            color = Color.White,
                            size = 18.dp,
                        )
                    }
                }
            }
            Spacer(Modifier.width(14.dp))
        }

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = title,
                    style = CiaccoType.trackTitle,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                    color = titleColor,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (badge != null) {
                    CiaccoBadge(label = badge)
                }
            }
            Text(
                text = subtitle,
                style = CiaccoType.trackMeta,
                color = tokens.inkSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        Spacer(Modifier.width(8.dp))

        if (loved) {
            Icon(
                imageVector = Icons.Rounded.Favorite,
                contentDescription = null,
                tint = tokens.love,
                modifier = Modifier.padding(end = 6.dp).size(14.dp),
            )
        }

        if (durationMs != null && durationMs > 0L) {
            Text(
                text = formatDuration(durationMs),
                style = CiaccoType.timecode,
                color = tokens.inkSecondary.copy(alpha = 0.72f),
                modifier = Modifier.padding(end = if (trailing != null || onMoreClick != null) 4.dp else 2.dp),
            )
        }

        if (trailing != null) {
            trailing()
        } else if (onMoreClick != null) {
            CiaccoGlassIconButton(
                icon = Icons.Rounded.MoreVert,
                contentDescription = "Más opciones",
                onClick = onMoreClick,
                size = 44.dp,
                iconSize = 20.dp,
                showSurface = false,
                tint = tokens.inkSecondary,
            )
        }
    }
}

/** Convenience overload for local [Track] models. */
@Composable
fun TrackRow(
    track: Track,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    trackNumber: Int? = null,
    active: Boolean = false,
    playing: Boolean = false,
    selected: Boolean? = null,
    showAlbum: Boolean = false,
    badge: String? = null,
    onLongClick: (() -> Unit)? = null,
    onMoreClick: (() -> Unit)? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    val meta = if (showAlbum && track.albumTitle.isNotBlank()) {
        "${track.artistLine} · ${track.albumLine}"
    } else {
        track.artistLine
    }
    TrackRow(
        title = track.title,
        subtitle = meta,
        onClick = onClick,
        modifier = modifier,
        artworkId = track.artworkId,
        artworkUrl = track.artworkUrl,
        trackNumber = trackNumber,
        durationMs = track.durationMs,
        active = active,
        playing = playing,
        loved = track.love > 0,
        selected = selected,
        badge = badge,
        onLongClick = onLongClick,
        onMoreClick = onMoreClick,
        trailing = trailing,
    )
}

/** Minimal 3-bar equalizer indicator. Static and 0% CPU when paused or under reduced motion. */
@Composable
fun MiniEqBars(
    playing: Boolean,
    color: Color = CiaccoTheme.bloom.accent,
    size: Dp = 16.dp,
    modifier: Modifier = Modifier,
) {
    val reduced = CiaccoTheme.reducedMotion
    val animate = playing && !reduced
    val clock = remember { mutableFloatStateOf(0f) }

    LaunchedEffect(animate) {
        if (!animate) return@LaunchedEffect
        val start = withFrameNanos { it }
        while (isActive) {
            clock.floatValue = (withFrameNanos { it } - start) / 1_000_000_000f
        }
    }

    Canvas(modifier = modifier.size(size)) {
        val t = clock.floatValue
        val barW = this.size.width * 0.22f
        val gap = (this.size.width - barW * 3f) * 0.5f
        val fractions = if (!animate) {
            floatArrayOf(0.45f, 0.85f, 0.6f)
        } else {
            floatArrayOf(
                0.28f + 0.68f * abs(sin(t * 4.4f)),
                0.35f + 0.62f * abs(sin(t * 5.6f + 1.1f)),
                0.25f + 0.68f * abs(sin(t * 3.9f + 2.3f)),
            )
        }
        val radius = CornerRadius(barW * 0.5f)
        for (i in 0..2) {
            val h = this.size.height * fractions[i]
            drawRoundRect(
                color = color,
                topLeft = Offset(i * (barW + gap), this.size.height - h),
                size = Size(barW, h),
                cornerRadius = radius,
            )
        }
    }
}
