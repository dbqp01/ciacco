@file:OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)

package io.ciacco.app.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.StarBorder
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.Album
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.core.PlayerSnapshot
import io.ciacco.app.core.Track
import io.ciacco.app.core.formatDuration
import io.ciacco.app.sync.SyncForegroundService
import io.ciacco.app.ui.theme.CoverRadius
import io.ciacco.app.ui.theme.LocalReducedMotion
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

val LocalRepository = staticCompositionLocalOf<CoreRepository> {
    error("CoreRepository not provided")
}

/** Opens the "add this track to a playlist" flow owned by the app root. */
val LocalAddToPlaylist = staticCompositionLocalOf<(Track) -> Unit> { {} }

/** Media permission state and the `/Music` onboarding action, provided by the app root. */
data class LibraryAccess(
    val granted: Boolean,
    val requestAndScan: () -> Unit,
)

val LocalLibraryAccess = staticCompositionLocalOf {
    LibraryAccess(false) {}
}

@Composable
fun ProvideAppLocals(
    repository: CoreRepository,
    libraryAccess: LibraryAccess,
    addToPlaylist: (Track) -> Unit,
    content: @Composable () -> Unit,
) {
    CompositionLocalProvider(
        LocalRepository provides repository,
        LocalLibraryAccess provides libraryAccess,
        LocalAddToPlaylist provides addToPlaylist,
        content = content,
    )
}

// --- Covers ---------------------------------------------------------------

private object ArtworkCache {
    private val paths = LruCache<String, String>(128)
    private val bitmaps = object : LruCache<String, ImageBitmap>(32 * 1024 * 1024) {
        override fun sizeOf(key: String, value: ImageBitmap): Int = value.width * value.height * 4
    }

    suspend fun resolve(repository: CoreRepository, artworkId: String): String? {
        paths.get(artworkId)?.let { return it }
        val path = repository.artworkFile(artworkId) ?: return null
        paths.put(artworkId, path)
        return path
    }

    fun load(path: String, targetPx: Int): ImageBitmap? {
        val key = "$path@$targetPx"
        bitmaps.get(key)?.let { return it }
        val file = File(path)
        if (!file.isFile) return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        var sample = 1
        while (bounds.outWidth / (sample * 2) >= targetPx &&
            bounds.outHeight / (sample * 2) >= targetPx
        ) {
            sample *= 2
        }
        val options = BitmapFactory.Options().apply {
            inSampleSize = sample
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        val decoded: Bitmap = BitmapFactory.decodeFile(path, options) ?: return null
        val image = decoded.asImageBitmap()
        bitmaps.put(key, image)
        return image
    }
}

@Composable
fun rememberArtwork(artworkId: String?, size: Dp): ImageBitmap? {
    val repository = LocalRepository.current
    val px = with(LocalDensity.current) { size.toPx().toInt() }.coerceIn(96, 1200)
    val state = produceState<ImageBitmap?>(initialValue = null, artworkId, px) {
        val id = artworkId
        if (id == null) {
            value = null
            return@produceState
        }
        value = withContext(Dispatchers.IO) {
            val path = ArtworkCache.resolve(repository, id) ?: return@withContext null
            ArtworkCache.load(path, px)
        }
    }
    return state.value
}

@Composable
fun Artwork(
    artworkId: String?,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    size: Dp = 52.dp,
    corner: Dp = CoverRadius,
) {
    val image = rememberArtwork(artworkId, size)
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(corner))
            .background(MaterialTheme.colorScheme.surfaceContainerHigh),
        contentAlignment = Alignment.Center,
    ) {
        if (image != null) {
            androidx.compose.foundation.Image(
                bitmap = image,
                contentDescription = contentDescription,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize().then(if (size >= 90.dp) Modifier.arrive(image) else Modifier),
            )
        } else {
            Icon(
                imageVector = Icons.Rounded.MusicNote,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f),
                modifier = Modifier.size(size * 0.34f),
            )
        }
    }
}

// --- Headers and shells ---------------------------------------------------

@Composable
fun CiaccoTopBar(
    title: String? = null,
    onBack: (() -> Unit)? = null,
    actions: @Composable RowScope.() -> Unit = {},
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .heightIn(min = 56.dp)
            .padding(start = if (onBack == null) 20.dp else 4.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (onBack != null) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = stringResource(R.string.action_back),
                )
            }
        }
        if (title == null) {
            Text(
                text = "Ciacco",
                style = MaterialTheme.typography.headlineMedium,
                letterSpacing = (-0.6).sp,
                modifier = Modifier.padding(start = 4.dp),
            )
        } else {
            Text(
                text = title,
            style = if (onBack == null) MaterialTheme.typography.headlineMedium else MaterialTheme.typography.titleLarge,
            modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    if (title == null) Spacer(Modifier.weight(1f))
        actions()
    }
}

@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(top = 22.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            modifier = Modifier.weight(1f),
            text = title,
            style = MaterialTheme.typography.titleLarge,
            letterSpacing = (-0.3).sp,
        )
        if (actionLabel != null && onAction != null) {
            TextButton(onClick = onAction) {
                Text(actionLabel, style = MaterialTheme.typography.labelLarge)
            }
        }
    }
}

@Composable
fun EmptyPane(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    title: String,
    body: String,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 28.dp, vertical = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(36.dp),
        )
        Spacer(Modifier.height(14.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(18.dp))
            Button(onClick = onAction, shape = MaterialTheme.shapes.small) { Text(actionLabel) }
        }
    }
}

// --- Track rows -----------------------------------------------------------

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TrackRow(
    track: Track,
    current: Boolean,
    canDelegate: Boolean,
    selected: Boolean = false,
    onPlay: () -> Unit,
    onLongClick: (() -> Unit)? = null,
    onRemoveFromPlaylist: (() -> Unit)? = null,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val addToPlaylist = LocalAddToPlaylist.current
    var menuOpen by remember(track.id) { mutableStateOf(false) }
    var ratingOpen by remember(track.id) { mutableStateOf(false) }
    val background = when {
        selected -> MaterialTheme.colorScheme.primaryContainer
        current -> MaterialTheme.colorScheme.primary.copy(alpha = 0.08f)
        else -> MaterialTheme.colorScheme.surface.copy(alpha = 0f)
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .background(background)
            .combinedClickable(
                onClickLabel = stringResource(R.string.action_play),
                onLongClickLabel = stringResource(R.string.action_select),
                onLongClick = onLongClick,
                onClick = onPlay,
            )
            .semantics {
                if (current) stateDescription = "En reproducción"
            }
            .padding(horizontal = 8.dp, vertical = 7.dp)
            .heightIn(min = 56.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Artwork(
            artworkId = track.artworkId,
            contentDescription = null,
            size = 52.dp,
            corner = 6.dp,
        )
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = track.title,
                style = MaterialTheme.typography.titleSmall,
                color = if (current) MaterialTheme.colorScheme.primary
                else MaterialTheme.colorScheme.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = track.artistLine,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (track.love > 0) {
                    Spacer(Modifier.width(6.dp))
                    Icon(
                        imageVector = Icons.Rounded.Favorite,
                        contentDescription = stringResource(R.string.action_love),
                        tint = MaterialTheme.colorScheme.tertiary,
                        modifier = Modifier.size(12.dp),
                    )
                }
            }
        }
        Spacer(Modifier.width(8.dp))
        Text(
            text = formatDuration(track.durationMs),
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Box {
            IconButton(onClick = { menuOpen = true }) {
                Icon(
                    imageVector = Icons.Rounded.MoreVert,
                    contentDescription = stringResource(R.string.action_more),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            TrackMenu(
                track = track,
                expanded = menuOpen,
                canDelegate = canDelegate,
                onDismiss = { menuOpen = false },
                onPlay = {
                    menuOpen = false
                    onPlay()
                },
                onQueue = {
                    menuOpen = false
                    repository.enqueue(listOf(track.id))
                },
                onPlaylist = {
                    menuOpen = false
                    addToPlaylist(track)
                },
                onLove = {
                    menuOpen = false
                    repository.setLove(track)
                },
                onRate = {
                    menuOpen = false
                    ratingOpen = true
                },
                onOpen = {
                    menuOpen = false
                    openExternally(context, repository, track)
                },
                onCopy = {
                    menuOpen = false
                    copyMetadata(context, repository, track)
                },
                onDelegate = { kind ->
                    menuOpen = false
                    SyncForegroundService.delegate(context, kind, track.id, track.title)
                },
                onRemoveFromPlaylist = onRemoveFromPlaylist?.let {
                    {
                        menuOpen = false
                        it()
                    }
                },
            )
        }
    }
    if (ratingOpen) {
        RatingDialog(
            track = track,
            onDismiss = { ratingOpen = false },
            onRate = { stars ->
                ratingOpen = false
                repository.setRating(track, stars * 2)
            },
        )
    }
}

@Composable
private fun TrackMenu(
    track: Track,
    expanded: Boolean,
    canDelegate: Boolean,
    onDismiss: () -> Unit,
    onPlay: () -> Unit,
    onQueue: () -> Unit,
    onPlaylist: () -> Unit,
    onLove: () -> Unit,
    onRate: () -> Unit,
    onOpen: () -> Unit,
    onCopy: () -> Unit,
    onDelegate: (String) -> Unit,
    onRemoveFromPlaylist: (() -> Unit)?,
) {
    DropdownMenu(expanded = expanded, onDismissRequest = onDismiss) {
        DropdownMenuItem(
            text = { Text(stringResource(R.string.action_play)) },
            onClick = onPlay,
        )
        DropdownMenuItem(
            text = { Text(stringResource(R.string.action_add_to_queue)) },
            onClick = onQueue,
        )
        DropdownMenuItem(
            text = { Text(stringResource(R.string.action_add_to_playlist)) },
            onClick = onPlaylist,
        )
        DropdownMenuItem(
            text = {
                Text(
                    if (track.love > 0) stringResource(R.string.action_unlove)
                    else stringResource(R.string.action_love),
                )
            },
            onClick = onLove,
        )
        DropdownMenuItem(
            text = { Text(stringResource(R.string.action_rate)) },
            onClick = onRate,
        )
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        DropdownMenuItem(
            text = { Text(stringResource(R.string.action_open_with)) },
            onClick = onOpen,
        )
        DropdownMenuItem(
            text = { Text(stringResource(R.string.action_copy_metadata)) },
            onClick = onCopy,
        )
        if (canDelegate) {
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            DropdownMenuItem(
                text = { Text(stringResource(R.string.action_align_on_pc)) },
                onClick = { onDelegate("align") },
            )
            DropdownMenuItem(
                text = { Text(stringResource(R.string.action_analyze_on_pc)) },
                onClick = { onDelegate("mood") },
            )
        }
        if (onRemoveFromPlaylist != null) {
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            DropdownMenuItem(
                text = { Text(stringResource(R.string.action_remove_from_playlist)) },
                onClick = onRemoveFromPlaylist,
            )
        }
    }
}

@Composable
fun RatingDialog(track: Track, onDismiss: () -> Unit, onRate: (Int) -> Unit) {
    var stars by remember(track.id) { mutableStateOf((track.rating / 2).coerceIn(0, 5)) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(track.title, maxLines = 2, overflow = TextOverflow.Ellipsis) },
        text = {
            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                for (value in 1..5) {
                    IconButton(onClick = { stars = value }) {
                        Icon(
                            imageVector = if (value <= stars) Icons.Rounded.Star
                            else Icons.Rounded.StarBorder,
                            contentDescription = stringResource(R.string.rating_stars, value * 2),
                            tint = if (value <= stars) MaterialTheme.colorScheme.primary
                            else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { onRate(stars) }) {
                Text(stringResource(R.string.action_save))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}

private fun copyMetadata(context: Context, repository: CoreRepository, track: Track) {
    val text = buildString {
        appendLine(track.title)
        appendLine(track.artistLine)
        appendLine(track.albumLine)
        append(track.path)
    }
    val clipboard = context.getSystemService(ClipboardManager::class.java)
    clipboard.setPrimaryClip(ClipData.newPlainText("Ciacco", text))
    repository.notify(context.getString(R.string.copied_metadata))
}

private fun openExternally(context: Context, repository: CoreRepository, track: Track) {
    try {
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            File(track.path),
        )
        val mime = track.mimeType.ifBlank { "audio/*" }
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, mime)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        context.startActivity(Intent.createChooser(intent, context.getString(R.string.action_open_with)))
    } catch (t: Throwable) {
        repository.notify(context.getString(R.string.error_open_file, t.message ?: ""))
    }
}

// --- Mini player ----------------------------------------------------------

@Composable
fun MiniPlayerBar(
    player: PlayerSnapshot,
    onOpen: () -> Unit,
    onToggle: () -> Unit,
    onNext: () -> Unit,
) {
    val artworkId = player.artworkId
    Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
        Column {
            MiniProgress(player)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 64.dp)
                    .combinedClickable(
                        onClickLabel = stringResource(R.string.now_playing),
                        onLongClick = null,
                        onClick = onOpen,
                    )
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Artwork(
                    artworkId = artworkId,
                    contentDescription = null,
                    size = 48.dp,
                    corner = 6.dp,
                )
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f).arrive(player.trackId)) {
                    Text(
                        text = player.title,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = player.artist,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                IconButton(onClick = onToggle, modifier = Modifier.playbackScale(player.playing)) {
                    Icon(
                        imageVector = if (player.playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        modifier = Modifier.size(38.dp).background(MaterialTheme.colorScheme.primary, CircleShape).padding(7.dp),
                        tint = MaterialTheme.colorScheme.onPrimary,
                        contentDescription = stringResource(
                            if (player.playing) R.string.action_pause else R.string.action_play,
                        ),
                    )
                }
                IconButton(onClick = onNext) {
                    Icon(
                        imageVector = Icons.Rounded.SkipNext,
                        contentDescription = stringResource(R.string.action_next),
                    )
                }
            }
        }
    }
}

// --- Album / tile visual --------------------------------------------------

@Composable
fun AlbumGridCard(album: Album, onClick: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .combinedClickable(onClickLabel = stringResource(R.string.action_open), onClick = onClick),
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .clip(RoundedCornerShape(CoverRadius))
                .background(MaterialTheme.colorScheme.surfaceContainerHigh),
        ) {
            val image = rememberArtwork(album.artworkId, 220.dp)
            if (image != null) {
                androidx.compose.foundation.Image(
                    bitmap = image,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize().arrive(image),
                )
            } else {
                Icon(
                    imageVector = Icons.Rounded.Album,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f),
                    modifier = Modifier.align(Alignment.Center).size(34.dp),
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = album.title,
            style = MaterialTheme.typography.titleSmall,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = album.artistLine.ifBlank { album.year.toString() },
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun TrackTile(track: Track, onClick: () -> Unit, size: Dp = 156.dp) {
    Column(
        modifier = Modifier
            .width(size)
            .combinedClickable(onClickLabel = stringResource(R.string.action_play), onClick = onClick),
    ) {
        Artwork(
            artworkId = track.artworkId,
            contentDescription = null,
            size = size,
            corner = CoverRadius,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = track.title,
            style = MaterialTheme.typography.titleSmall,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = track.artistLine,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun CurrentBadge() {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Icon(
            imageVector = Icons.Rounded.QueueMusic,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.size(14.dp),
        )
        Spacer(Modifier.width(4.dp))
        Text(
            text = stringResource(R.string.now_playing),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.primary,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

// Draw-only transforms: no relayout while the transition is running.
@Composable
internal fun Modifier.arrive(key: Any?): Modifier {
    if (LocalReducedMotion.current) return this
    val phase = remember(key) { Animatable(0f) }
    LaunchedEffect(phase) { phase.animateTo(1f, tween(290)) }
    return graphicsLayer {
        alpha = phase.value
        translationY = 14.dp.toPx() * (1f - phase.value)
    }
}

@Composable
internal fun Modifier.playbackScale(active: Boolean): Modifier {
    if (LocalReducedMotion.current) return this
    val scale = animateFloatAsState(if (active) 1f else 0.93f, label = "playback")
    return graphicsLayer { scaleX = scale.value; scaleY = scale.value }
}

@Composable
internal fun SelectionLine(active: Boolean, width: Dp) {
    val amount = animateFloatAsState(if (active) 1f else 0f,
        tween(if (LocalReducedMotion.current) 0 else 210), label = "selection")
    Box(Modifier.width(width).height(2.dp).graphicsLayer {
        scaleX = amount.value
        alpha = amount.value
    }.background(MaterialTheme.colorScheme.primary))
}

@Composable
private fun MiniProgress(player: PlayerSnapshot) {
    val progress = LocalRepository.current.progress.collectAsStateWithLifecycle()
    val ink = MaterialTheme.colorScheme.primary
    Canvas(Modifier.fillMaxWidth().height(2.dp).background(MaterialTheme.colorScheme.outlineVariant)) {
        val p = progress.value
        val fraction = if (p.trackId == player.trackId && p.durationMs > 0)
            (p.positionMs.toFloat() / p.durationMs).coerceIn(0f, 1f) else player.progress
        drawRect(ink, size = size.copy(width = size.width * fraction))
    }
}
