package io.ciacco.app.ui.components

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.core.Track
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext

// --- App-level CompositionLocals -------------------------------------------

val LocalRepository = staticCompositionLocalOf<CoreRepository> {
    error("CoreRepository not provided")
}

/** Opens the "add this track to a playlist" flow owned by the app root. */
val LocalAddToPlaylist = staticCompositionLocalOf<(Track) -> Unit> { {} }

/** Media permission state and the `/Music` scan action provided by the app root. */
@Immutable
data class LibraryAccess(
    val granted: Boolean,
    val requestAndScan: () -> Unit,
)

val LocalLibraryAccess = staticCompositionLocalOf {
    LibraryAccess(granted = false, requestAndScan = {})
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

// --- Memory-bounded local & remote artwork loader --------------------------

private object ArtworkCache {
    private const val MAX_REMOTE_BYTES = 4 * 1024 * 1024
    private const val MIN_CACHE_BYTES = 16 * 1024 * 1024
    private const val MAX_CACHE_BYTES = 48 * 1024 * 1024

    private val cacheBytes: Int = (Runtime.getRuntime().maxMemory() / 8L)
        .toInt()
        .coerceIn(MIN_CACHE_BYTES, MAX_CACHE_BYTES)

    private val paths = LruCache<String, String>(512)
    private val bitmaps = object : LruCache<String, ImageBitmap>(cacheBytes) {
        override fun sizeOf(key: String, value: ImageBitmap): Int =
            value.width * value.height * 4
    }

    // Tracks in-flight decodes so identical thumbnails visible in the same frame decode once.
    private val inFlight = ConcurrentHashMap<String, CompletableDeferred<ImageBitmap?>>()

    /** Maps raw pixel requests into shared tiers so similar card sizes reuse one bitmap. */
    fun bucketPx(rawPx: Int): Int = when {
        rawPx <= 128 -> 128
        rawPx <= 192 -> 192
        rawPx <= 256 -> 256
        rawPx <= 512 -> 512
        rawPx <= 768 -> 768
        else -> 1024
    }

    /** O(1) main-thread memory hit: avoids placeholder flashes and IO coroutines on scroll. */
    fun getCachedLocal(artworkId: String, bucketPx: Int): ImageBitmap? {
        val path = paths.get(artworkId) ?: return null
        return bitmaps.get("file:$path@$bucketPx")
    }

    /** O(1) main-thread memory hit for remote URLs. */
    fun getCachedRemote(urlString: String, bucketPx: Int): ImageBitmap? =
        bitmaps.get("url:$urlString@$bucketPx")

    suspend fun resolveLocalPath(repository: CoreRepository, artworkId: String): String? {
        paths.get(artworkId)?.let { return it }
        val resolved = repository.artworkFile(artworkId) ?: return null
        paths.put(artworkId, resolved)
        return resolved
    }

    suspend fun decodeFileCoalesced(path: String, bucketPx: Int): ImageBitmap? {
        val key = "file:$path@$bucketPx"
        bitmaps.get(key)?.let { return it }
        return coalesce(key) {
            decodeFile(path, bucketPx, key)
        }
    }

    suspend fun decodeRemoteCoalesced(urlString: String, bucketPx: Int): ImageBitmap? {
        val key = "url:$urlString@$bucketPx"
        bitmaps.get(key)?.let { return it }
        return coalesce(key) {
            decodeRemote(urlString, bucketPx, key)
        }
    }

    private suspend fun coalesce(
        key: String,
        loader: () -> ImageBitmap?,
    ): ImageBitmap? {
        while (true) {
            val existing = inFlight[key]
            if (existing != null) {
                try {
                    return existing.await()
                } catch (c: CancellationException) {
                    if (!currentCoroutineContext().isActive) throw c
                    // Creator cancelled while we are still active; retry to take over.
                    continue
                }
            }
            val created = CompletableDeferred<ImageBitmap?>()
            if (inFlight.putIfAbsent(key, created) == null) {
                try {
                    val result = withContext(Dispatchers.IO) { loader() }
                    created.complete(result)
                    return result
                } catch (t: Throwable) {
                    created.completeExceptionally(t)
                    throw t
                } finally {
                    inFlight.remove(key, created)
                }
            }
        }
    }

    private fun decodeFile(path: String, targetPx: Int, key: String): ImageBitmap? {
        bitmaps.get(key)?.let { return it }
        val file = File(path)
        if (!file.isFile) return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val options = BitmapFactory.Options().apply {
            inSampleSize = computeSampleSize(bounds.outWidth, bounds.outHeight, targetPx)
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        val decoded: Bitmap = BitmapFactory.decodeFile(path, options) ?: return null
        val bounded = downscaleIfOversized(decoded, targetPx)
        return bounded.asImageBitmap().also { bitmaps.put(key, it) }
    }

    private fun decodeRemote(urlString: String, targetPx: Int, key: String): ImageBitmap? {
        bitmaps.get(key)?.let { return it }
        if (!urlString.startsWith("https://", ignoreCase = true) &&
            !urlString.startsWith("http://", ignoreCase = true)
        ) {
            return null
        }
        val bytes = fetchBytesBounded(urlString) ?: return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val options = BitmapFactory.Options().apply {
            inSampleSize = computeSampleSize(bounds.outWidth, bounds.outHeight, targetPx)
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        val decoded = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options) ?: return null
        val bounded = downscaleIfOversized(decoded, targetPx)
        return bounded.asImageBitmap().also { bitmaps.put(key, it) }
    }

    /**
     * `inSampleSize` only steps by powers of two, so a 1500px image targeting 512px
     * stays 750px–1500px. Trim strictly oversized results off the main thread to keep
     * GPU uploads and cache residency small on 120 Hz lists.
     */
    private fun downscaleIfOversized(bitmap: Bitmap, targetPx: Int): Bitmap {
        val maxDim = maxOf(bitmap.width, bitmap.height)
        val ceiling = (targetPx * 1.35f).toInt()
        if (maxDim <= ceiling || targetPx <= 0) return bitmap
        val scale = targetPx.toFloat() / maxDim.toFloat()
        val dstW = (bitmap.width * scale).toInt().coerceAtLeast(1)
        val dstH = (bitmap.height * scale).toInt().coerceAtLeast(1)
        val scaled = Bitmap.createScaledBitmap(bitmap, dstW, dstH, true)
        if (scaled !== bitmap) bitmap.recycle()
        return scaled
    }

    private fun computeSampleSize(width: Int, height: Int, targetPx: Int): Int {
        var sample = 1
        while (width / (sample * 2) >= targetPx && height / (sample * 2) >= targetPx) {
            sample *= 2
        }
        return sample
    }

    private fun fetchBytesBounded(urlString: String): ByteArray? = runCatching {
        val conn = (URL(urlString).openConnection() as HttpURLConnection).apply {
            connectTimeout = 5000
            readTimeout = 7000
            instanceFollowRedirects = true
        }
        try {
            if (conn.responseCode !in 200..299) return@runCatching null
            conn.inputStream.use { input ->
                val out = ByteArrayOutputStream()
                val buf = ByteArray(16 * 1024)
                var total = 0
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    total += read
                    if (total > MAX_REMOTE_BYTES) return@runCatching null
                    out.write(buf, 0, read)
                }
                out.toByteArray()
            }
        } finally {
            conn.disconnect()
        }
    }.getOrNull()
}

private class ArtworkLoadState(
    initial: ImageBitmap?,
    val wasCacheHit: Boolean,
    initialFinished: Boolean,
) {
    var bitmap by mutableStateOf(initial)
    var finished by mutableStateOf(initialFinished)
}

@Composable
private fun rememberArtworkState(artworkId: String?, size: Dp): ArtworkLoadState {
    val repository = LocalRepository.current
    val px = ArtworkCache.bucketPx(with(LocalDensity.current) { size.toPx().toInt() }.coerceIn(96, 1024))
    val id = artworkId?.takeIf { it.isNotBlank() }
    val state = remember(repository, id, px) {
        val cached = if (id != null) ArtworkCache.getCachedLocal(id, px) else null
        ArtworkLoadState(
            initial = cached,
            wasCacheHit = cached != null,
            initialFinished = id == null || cached != null,
        )
    }
    LaunchedEffect(repository, id, px) {
        if (id == null || state.bitmap != null) {
            state.finished = true
            return@LaunchedEffect
        }
        val loaded = withContext(Dispatchers.IO) {
            val path = ArtworkCache.resolveLocalPath(repository, id) ?: return@withContext null
            ArtworkCache.decodeFileCoalesced(path, px)
        }
        state.bitmap = loaded
        state.finished = true
    }
    return state
}

@Composable
private fun rememberRemoteArtworkState(artworkUrl: String?, size: Dp, enabled: Boolean): ArtworkLoadState {
    val px = ArtworkCache.bucketPx(with(LocalDensity.current) { size.toPx().toInt() }.coerceIn(96, 1024))
    val url = if (enabled) artworkUrl?.takeIf { it.isNotBlank() } else null
    val state = remember(url, px) {
        val cached = if (url != null) ArtworkCache.getCachedRemote(url, px) else null
        ArtworkLoadState(
            initial = cached,
            wasCacheHit = cached != null,
            initialFinished = url == null || cached != null,
        )
    }
    LaunchedEffect(url, px) {
        if (url == null || state.bitmap != null) {
            state.finished = true
            return@LaunchedEffect
        }
        state.bitmap = ArtworkCache.decodeRemoteCoalesced(url, px)
        state.finished = true
    }
    return state
}

/**
 * Decodes a local core artwork id off the main thread.
 * Hits the memory [ArtworkCache] synchronously to prevent placeholder flashes during scroll.
 */
@Composable
fun rememberArtwork(artworkId: String?, size: Dp): ImageBitmap? =
    rememberArtworkState(artworkId, size).bitmap

/** Loads a remote artwork URL (used by plugin search results and hybrid artist profiles). */
@Composable
fun rememberRemoteArtwork(artworkUrl: String?, size: Dp): ImageBitmap? =
    rememberRemoteArtworkState(artworkUrl, size, enabled = true).bitmap

/**
 * Signature Ciacco artwork tile with memory-first decoding, strict sample sizing,
 * soft atmospheric placeholder, and zero animation overhead on scroll rows or cache hits.
 */
@Composable
fun ArtworkImage(
    artworkId: String?,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    artworkUrl: String? = null,
    size: Dp = 52.dp,
    corner: Dp = CiaccoTheme.tokens.radii.cover,
    showBorder: Boolean = true,
    placeholderIcon: ImageVector = Icons.Rounded.MusicNote,
    placeholderTint: Color = CiaccoTheme.tokens.inkMuted,
) {
    val tokens = CiaccoTheme.tokens
    val reduced = CiaccoTheme.reducedMotion
    val localState = rememberArtworkState(artworkId, size)
    val remoteState = rememberRemoteArtworkState(
        artworkUrl = artworkUrl,
        size = size,
        enabled = localState.bitmap == null && localState.finished,
    )
    val image = localState.bitmap ?: remoteState.bitmap
    val wasCacheHit = (localState.bitmap != null && localState.wasCacheHit) ||
        (localState.bitmap == null && remoteState.bitmap != null && remoteState.wasCacheHit)
    val shouldReveal = image != null && !wasCacheHit && !reduced && size >= 80.dp
    val shape = remember(corner) { RoundedCornerShape(corner) }
    val placeholderBrush = remember(tokens.surface2, tokens.surface1) {
        Brush.linearGradient(listOf(tokens.surface2, tokens.surface1))
    }

    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .background(placeholderBrush)
            .then(
                if (showBorder) Modifier.border(0.75.dp, tokens.glassStrokeSoft, shape)
                else Modifier,
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (image != null) {
            if (shouldReveal) {
                val revealAlpha = remember(image) { Animatable(0f) }
                LaunchedEffect(image) {
                    revealAlpha.animateTo(1f, tween(220, easing = CiaccoMotion.EaseOutQuint))
                }
                Image(
                    bitmap = image,
                    contentDescription = contentDescription,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .fillMaxSize()
                        .graphicsLayer { alpha = revealAlpha.value },
                )
            } else {
                Image(
                    bitmap = image,
                    contentDescription = contentDescription,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            }
        } else {
            Icon(
                imageVector = placeholderIcon,
                contentDescription = contentDescription,
                tint = placeholderTint.copy(alpha = 0.55f),
                modifier = Modifier.size((size * 0.36f).coerceIn(16.dp, 64.dp)),
            )
        }
    }
}
