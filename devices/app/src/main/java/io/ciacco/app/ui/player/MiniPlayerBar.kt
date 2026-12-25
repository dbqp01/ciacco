package io.ciacco.app.ui.player

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.core.PlayerSnapshot
import io.ciacco.app.core.progressMatchesPlayer
import io.ciacco.app.ui.components.ArtworkImage
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.pressScale
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive

/**
 * Compact floating MiniPlayerBar (`58.dp`, `14.dp` radius, `10.dp` horizontal margin)
 * inspired by Apple Music / YouTube Music: softly tinted by the active cover palette,
 * crisp 2.dp hairline progress along the bottom edge, clean floating Play/Pause + Next glyphs.
 */
@Composable
fun MiniPlayerBar(
    player: PlayerSnapshot,
    onOpen: () -> Unit,
    onToggle: () -> Unit,
    onNext: () -> Unit,
    onPrevious: () -> Unit,
    modifier: Modifier = Modifier,
    repository: CoreRepository = LocalRepository.current,
) {
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val reduced = CiaccoTheme.reducedMotion
    val shape = RoundedCornerShape(14.dp)

    var positionMs by remember(player.trackId, player.queueEntryId, player.positionMs) {
        mutableLongStateOf(player.positionMs)
    }

    LaunchedEffect(player.trackId, player.queueEntryId, player.playing) {
        if (!player.playing) return@LaunchedEffect
        while (isActive) {
            delay(350L)
            val snap = repository.readProgress()
            if (snap != null && progressMatchesPlayer(snap, player)) {
                positionMs = snap.positionMs
            }
        }
    }

    val progress = if (player.durationMs <= 0L) 0f
    else (positionMs.toFloat() / player.durationMs.toFloat()).coerceIn(0f, 1f)

    val baseSurface = if (tokens.dark) {
        if (bloom.isNeutral) Color(0xFF16161A)
        else lerp(Color(0xFF141418), bloom.primary, 0.16f)
    } else {
        if (bloom.isNeutral) Color(0xFFFFFFFF)
        else lerp(Color(0xFFFFFFFF), bloom.primary, 0.08f)
    }
    val borderStroke = if (tokens.dark) Color.White.copy(alpha = 0.10f)
    else Color.Black.copy(alpha = 0.08f)
    val progressTrack = if (tokens.dark) Color.White.copy(alpha = 0.12f)
    else Color.Black.copy(alpha = 0.10f)
    val progressFill = if (bloom.isNeutral) tokens.ink else bloom.accent

    var dragX by remember { mutableFloatStateOf(0f) }
    var dragY by remember { mutableFloatStateOf(0f) }
    val interactionSource = remember { MutableInteractionSource() }
    val playInteraction = remember { MutableInteractionSource() }
    val nextInteraction = remember { MutableInteractionSource() }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp)
            .graphicsLayer {
                translationX = (dragX * 0.35f).coerceIn(-48f, 48f)
                translationY = (dragY * 0.28f).coerceIn(-36f, 12f)
            }
            .shadow(
                elevation = if (tokens.dark) 14.dp else 8.dp,
                shape = shape,
                ambientColor = Color.Black.copy(alpha = if (tokens.dark) 0.50f else 0.12f),
                spotColor = Color.Black.copy(alpha = if (tokens.dark) 0.58f else 0.16f),
            )
            .clip(shape)
            .background(baseSurface)
            .border(width = 0.5.dp, color = borderStroke, shape = shape)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                onClick = onOpen,
            )
            .pointerInput(player.trackId, player.queueEntryId) {
                detectHorizontalDragGestures(
                    onHorizontalDrag = { _, delta -> dragX += delta },
                    onDragEnd = {
                        when {
                            dragX < -110f -> onNext()
                            dragX > 110f -> onPrevious()
                        }
                        dragX = 0f
                    },
                    onDragCancel = { dragX = 0f },
                )
            }
            .pointerInput(Unit) {
                detectVerticalDragGestures(
                    onVerticalDrag = { _, delta -> dragY += delta },
                    onDragEnd = {
                        if (dragY < -70f) onOpen()
                        dragY = 0f
                    },
                    onDragCancel = { dragY = 0f },
                )
            },
    ) {
        // Delicate cover-tinted horizontal glow wash.
        if (!bloom.isNeutral) {
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .background(
                        Brush.horizontalGradient(
                            colorStops = arrayOf(
                                0f to bloom.primary.copy(alpha = if (tokens.dark) 0.18f else 0.10f),
                                0.5f to bloom.secondary.copy(alpha = if (tokens.dark) 0.06f else 0.04f),
                                1f to Color.Transparent,
                            ),
                        ),
                    ),
            )
        }

        Column(modifier = Modifier.fillMaxWidth().height(58.dp)) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(start = 8.dp, end = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ArtworkImage(
                    artworkId = player.artworkId,
                    artworkUrl = player.artworkUrl,
                    contentDescription = null,
                    size = 42.dp,
                    corner = 8.dp,
                    showBorder = false,
                )

                Spacer(Modifier.width(11.dp))

                AnimatedContent(
                    targetState = Triple(player.queueEntryId ?: player.trackId?.toString(), player.title, player.artist),
                    transitionSpec = {
                        if (reduced) {
                            fadeIn(CiaccoMotion.FadeSpec) togetherWith fadeOut(CiaccoMotion.FadeSpec)
                        } else {
                            (fadeIn(CiaccoMotion.FadeSpec) + slideInVertically { it / 3 }) togetherWith
                                (fadeOut(CiaccoMotion.FadeSpec) + slideOutVertically { -it / 3 })
                        }
                    },
                    modifier = Modifier.weight(1f),
                    label = "miniMeta",
                ) { (_, title, artist) ->
                    Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                        Text(
                            text = title.ifBlank { "Sin título" },
                            style = MaterialTheme.typography.titleSmall.copy(
                                fontSize = 14.sp,
                                lineHeight = 17.sp,
                                letterSpacing = (-0.15).sp,
                            ),
                            fontWeight = FontWeight.SemiBold,
                            color = tokens.ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (artist.isNotBlank()) {
                            Text(
                                text = artist,
                                style = MaterialTheme.typography.bodySmall.copy(
                                    fontSize = 12.sp,
                                    lineHeight = 15.sp,
                                ),
                                color = tokens.inkSecondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                Spacer(Modifier.width(4.dp))

                // Clean floating Play/Pause glyph (42dp touch target, zero loud circle clutter).
                Box(
                    modifier = Modifier
                        .size(42.dp)
                        .pressScale(playInteraction, pressedScale = 0.86f)
                        .clickable(
                            interactionSource = playInteraction,
                            indication = null,
                            role = Role.Button,
                            onClick = onToggle,
                        )
                        .semantics {
                            contentDescription = if (player.playing) "Pausar" else "Reproducir"
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    AnimatedContent(
                        targetState = player.playing,
                        transitionSpec = {
                            if (reduced) {
                                fadeIn(CiaccoMotion.FadeSpec) togetherWith fadeOut(CiaccoMotion.FadeSpec)
                            } else {
                                (fadeIn(CiaccoMotion.FadeSpec) + scaleIn(initialScale = 0.72f)) togetherWith
                                    (fadeOut(CiaccoMotion.FadeSpec) + scaleOut(targetScale = 0.72f))
                            }
                        },
                        label = "miniPlayIcon",
                    ) { isPlaying ->
                        Icon(
                            imageVector = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = null,
                            tint = tokens.ink,
                            modifier = Modifier.size(28.dp),
                        )
                    }
                }

                // Clean floating Next glyph (42dp touch target).
                Box(
                    modifier = Modifier
                        .size(42.dp)
                        .pressScale(nextInteraction, pressedScale = 0.86f)
                        .clickable(
                            interactionSource = nextInteraction,
                            indication = null,
                            role = Role.Button,
                            onClick = onNext,
                        )
                        .semantics { contentDescription = "Siguiente" },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.SkipNext,
                        contentDescription = null,
                        tint = tokens.ink,
                        modifier = Modifier.size(25.dp),
                    )
                }
            }

            // Ultrathin 2dp hairline progress along bottom edge.
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(2.dp)
                    .background(progressTrack),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(progress)
                        .height(2.dp)
                        .background(progressFill),
                )
            }
        }
    }
}
