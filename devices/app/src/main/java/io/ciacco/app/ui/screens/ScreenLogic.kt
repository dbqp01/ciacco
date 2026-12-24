package io.ciacco.app.ui.screens

import io.ciacco.app.core.Album
import io.ciacco.app.core.AppUiSettings
import io.ciacco.app.core.Artist
import io.ciacco.app.core.Genre
import io.ciacco.app.core.LyricsLine
import io.ciacco.app.core.LyricsResult
import io.ciacco.app.core.PluginInfoUi
import io.ciacco.app.core.QueueItem
import io.ciacco.app.core.Track
import java.util.Locale
import org.json.JSONObject

// --- Navigation & library enums --------------------------------------------

enum class LibraryTab(val label: String) {
    SONGS("Canciones"),
    ALBUMS("Álbumes"),
    ARTISTS("Artistas"),
    GENRES("Géneros"),
    PLAYLISTS("Listas"),
    FOLDERS("Carpetas"),
}

enum class LibrarySortMode(val label: String) {
    TITLE("Título"),
    ARTIST("Artista"),
    RECENT("Recientes"),
    PLAYS("Más escuchadas"),
    YEAR("Año"),
}

enum class SearchFilterKind(val id: String, val label: String, val isRemote: Boolean = false) {
    ALL("all", "Todo"),
    SONGS("songs", "Canciones"),
    ALBUMS("albums", "Álbumes"),
    ARTISTS("artists", "Artistas"),
    GENRES("genres", "Géneros"),
}

data class SearchFilterChip(
    val id: String,
    val label: String,
    val pluginId: String? = null,
) {
    val isRemote: Boolean get() = pluginId != null
}

data class EqPresetDef(
    val id: String,
    val label: String,
    val bands: List<Float>,
)

val EQ_PRESETS: List<EqPresetDef> = listOf(
    EqPresetDef("Flat", "Plano", listOf(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f)),
    EqPresetDef("Rock", "Rock", listOf(4f, 3f, 1.5f, 0f, -1f, 0.5f, 2f, 3.5f, 4f, 3f)),
    EqPresetDef("Pop", "Pop", listOf(-1f, 1.5f, 3.5f, 4f, 2.5f, 0f, -1f, -0.5f, 1.5f, 2f)),
    EqPresetDef("Jazz", "Jazz", listOf(2.5f, 2f, 0.5f, 1.5f, -1f, -1f, 0.5f, 2f, 3f, 3.5f)),
    EqPresetDef("Vocal", "Voz", listOf(-2f, -1f, 0f, 2.5f, 4f, 4f, 2.5f, 0f, -1f, -2f)),
    EqPresetDef("Bass", "Graves", listOf(6f, 5f, 3.5f, 1.5f, 0f, 0f, 0f, 0f, 0f, 0f)),
    EqPresetDef("Treble", "Agudos", listOf(0f, 0f, 0f, 0f, 0f, 1f, 2.5f, 4f, 5.5f, 6f)),
)

val DEFAULT_CONTROLS_LAYOUT: List<String> = listOf(
    "shuffle",
    "previous",
    "play",
    "next",
    "repeat",
    "volume",
)

val CONTROL_LAYOUT_LABELS: List<Pair<String, String>> = listOf(
    "shuffle" to "Aleatorio",
    "previous" to "Anterior",
    "play" to "Reproducir / pausa",
    "next" to "Siguiente",
    "repeat" to "Repetir",
    "volume" to "Volumen",
)

// --- Formatting helpers ----------------------------------------------------

fun formatBytes(bytes: Long): String {
    if (bytes <= 0L) return "0 B"
    val units = listOf("B", "KB", "MB", "GB", "TB")
    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024.0 && unit < units.lastIndex) {
        value /= 1024.0
        unit++
    }
    return if (unit == 0) {
        "${value.toLong()} ${units[unit]}"
    } else {
        String.format(Locale.ROOT, "%.1f %s", value, units[unit])
    }
}

fun formatSubscriberCount(count: Long?): String? {
    if (count == null || count <= 0L) return null
    return when {
        count >= 1_000_000L -> String.format(Locale.ROOT, "%.1f M", count / 1_000_000.0)
        count >= 1_000L -> String.format(Locale.ROOT, "%.1f mil", count / 1_000.0)
        else -> count.toString()
    }
}

fun pluralTracks(count: Int): String = if (count == 1) "1 pista" else "$count pistas"

fun pluralAlbums(count: Int): String = if (count == 1) "1 álbum" else "$count álbumes"

fun pluralArtists(count: Int): String = if (count == 1) "1 artista" else "$count artistas"

fun pluralLocalTracks(count: Int): String = if (count == 1) "1 local" else "$count locales"

fun formatClockTime(hour: Int, minute: Int): String =
    String.format(Locale.ROOT, "%02d:%02d", hour.coerceIn(0, 23), minute.coerceIn(0, 59))

fun parseClockTime(raw: String): Pair<Int, Int>? {
    val match = Regex("^([01]?\\d|2[0-3]):([0-5]\\d)$").matchEntire(raw.trim()) ?: return null
    return match.groupValues[1].toInt() to match.groupValues[2].toInt()
}

fun formatTrackMeta(track: Track): String {
    val parts = buildList {
        add(track.artistLine)
        if (track.albumTitle.isNotBlank()) add(track.albumTitle)
    }
    return parts.joinToString(" · ")
}

fun trackQualityBadge(track: Track): String? = when {
    track.lossless -> "FLAC"
    track.mimeType.contains("flac", ignoreCase = true) -> "FLAC"
    track.mimeType.contains("wav", ignoreCase = true) -> "WAV"
    track.bitRate >= 320 -> "320k"
    else -> null
}

// --- Offline & Search filtering helpers ------------------------------------

fun isEffectiveOnline(settings: AppUiSettings): Boolean = settings.internetEnabled

fun searchEnabledPlugins(plugins: List<PluginInfoUi>, online: Boolean): List<PluginInfoUi> {
    if (!online) return emptyList()
    return plugins.filter { it.enabled && "search" in it.capabilities }
}

/**
 * Computes search filter chips without leaving ghost remote plugin filters when offline.
 */
fun availableSearchFilters(
    online: Boolean,
    plugins: List<PluginInfoUi>,
): List<SearchFilterChip> = buildList {
    SearchFilterKind.entries.forEach { kind ->
        add(SearchFilterChip(id = kind.id, label = kind.label, pluginId = null))
    }
    searchEnabledPlugins(plugins, online).forEach { plugin ->
        add(SearchFilterChip(id = "plugin:${plugin.id}", label = plugin.name, pluginId = plugin.id))
    }
}

fun resolveActiveSearchFilter(
    requestedId: String,
    available: List<SearchFilterChip>,
): String = if (available.any { it.id == requestedId }) requestedId else SearchFilterKind.ALL.id

fun filterAndSortTracks(
    tracks: List<Track>,
    query: String,
    favoritesOnly: Boolean,
    sortMode: LibrarySortMode,
    excludedPaths: Set<String> = emptySet(),
): List<Track> {
    val q = query.trim().lowercase(Locale.ROOT)
    val filtered = tracks.filter { track ->
        if (favoritesOnly && track.love <= 0) return@filter false
        if (track.path in excludedPaths && q.isEmpty()) return@filter true
        if (q.isEmpty()) return@filter true
        track.title.lowercase(Locale.ROOT).contains(q) ||
            track.artistLine.lowercase(Locale.ROOT).contains(q) ||
            track.albumTitle.lowercase(Locale.ROOT).contains(q) ||
            track.genres.any { it.lowercase(Locale.ROOT).contains(q) }
    }
    return when (sortMode) {
        LibrarySortMode.TITLE -> filtered.sortedBy { it.title.lowercase(Locale.ROOT) }
        LibrarySortMode.ARTIST -> filtered.sortedWith(
            compareBy<Track> { it.artistLine.lowercase(Locale.ROOT) }
                .thenBy { it.albumTitle.lowercase(Locale.ROOT) }
                .thenBy { it.discNumber }
                .thenBy { it.trackNumber },
        )
        LibrarySortMode.RECENT -> filtered.sortedByDescending { it.dateAdded }
        LibrarySortMode.PLAYS -> filtered.sortedWith(
            compareByDescending<Track> { it.playCount }.thenByDescending { it.dateLastPlayed },
        )
        LibrarySortMode.YEAR -> filtered.sortedWith(
            compareByDescending<Track> { it.year }.thenBy { it.albumTitle.lowercase(Locale.ROOT) },
        )
    }
}

fun filterAlbums(albums: List<Album>, query: String, sortMode: LibrarySortMode): List<Album> {
    val q = query.trim().lowercase(Locale.ROOT)
    val filtered = if (q.isEmpty()) albums else albums.filter { album ->
        album.title.lowercase(Locale.ROOT).contains(q) ||
            album.artistLine.lowercase(Locale.ROOT).contains(q)
    }
    return when (sortMode) {
        LibrarySortMode.TITLE -> filtered.sortedBy { it.title.lowercase(Locale.ROOT) }
        LibrarySortMode.ARTIST -> filtered.sortedBy { it.artistLine.lowercase(Locale.ROOT) }
        LibrarySortMode.RECENT -> filtered.sortedByDescending { it.dateAdded }
        LibrarySortMode.YEAR -> filtered.sortedByDescending { it.year }
        LibrarySortMode.PLAYS -> filtered.sortedByDescending { it.trackCount }
    }
}

fun filterArtists(artists: List<Artist>, query: String): List<Artist> {
    val q = query.trim().lowercase(Locale.ROOT)
    val filtered = if (q.isEmpty()) artists else artists.filter {
        it.name.lowercase(Locale.ROOT).contains(q)
    }
    return filtered.sortedBy { it.name.lowercase(Locale.ROOT) }
}

fun filterGenres(genres: List<Genre>, query: String): List<Genre> {
    val q = query.trim().lowercase(Locale.ROOT)
    val filtered = if (q.isEmpty()) genres else genres.filter {
        it.name.lowercase(Locale.ROOT).contains(q)
    }
    return filtered.sortedByDescending { it.trackCount }
}

fun foldKey(raw: String): String {
    val normalized = java.text.Normalizer.normalize(raw.trim(), java.text.Normalizer.Form.NFD)
    return normalized
        .replace(Regex("\\p{InCombiningDiacriticalMarks}+"), "")
        .lowercase(Locale.ROOT)
}

fun resolveArtistAvatar(
    artistName: String,
    localArtworkId: String?,
    cachedPhotos: Map<String, String>,
): Pair<String?, String?> {
    val photoUrl = cachedPhotos[artistName]
        ?: cachedPhotos[artistName.lowercase(Locale.ROOT)]
        ?: cachedPhotos[foldKey(artistName)]
    return localArtworkId to photoUrl?.takeIf { it.isNotBlank() }
}

// --- Queue pure helpers ----------------------------------------------------

data class QueueOriginSummary(
    val autoCount: Int,
    val remoteAutoCount: Int,
    val label: String?,
)

fun summarizeQueueOrigin(queue: List<QueueItem>, infiniteQueue: Boolean): QueueOriginSummary {
    val autoItems = queue.filter { it.autoAdded }
    if (autoItems.isEmpty()) {
        return QueueOriginSummary(
            autoCount = 0,
            remoteAutoCount = 0,
            label = if (infiniteQueue) "Radio automática activa" else null,
        )
    }
    val remoteCount = autoItems.count { it.isRemote }
    val label = when {
        remoteCount > 0 && remoteCount == autoItems.size -> "Automático · Streaming"
        remoteCount > 0 -> "Automático · Mix híbrido"
        else -> "Automático · Biblioteca local"
    }
    return QueueOriginSummary(
        autoCount = autoItems.size,
        remoteAutoCount = remoteCount,
        label = label,
    )
}

fun <T> moveListItem(items: List<T>, from: Int, to: Int): List<T> {
    if (from == to || from !in items.indices || to !in items.indices) return items
    val copy = items.toMutableList()
    val moved = copy.removeAt(from)
    copy.add(to, moved)
    return copy
}

// --- Lyrics pure helpers ---------------------------------------------------

/** Inclusive upper bound so duplicate timestamps activate the last matching line. */
class LyricTimeline(private val lines: List<LyricsLine>) {
    private val sorted = (1 until lines.size).all { lines[it - 1].timeMs <= lines[it].timeMs }

    fun activeAt(positionMs: Long): Int {
        if (lines.isEmpty()) return -1
        if (!sorted) return lines.indexOfLast { it.timeMs <= positionMs }
        var low = 0
        var high = lines.size
        while (low < high) {
            val middle = low + (high - low) / 2
            if (lines[middle].timeMs <= positionMs) low = middle + 1 else high = middle
        }
        return low - 1
    }
}

/** Caps veil blur layers around the active verse; never blurs the active line. */
fun lyricVeilRadius(index: Int, active: Int, enabled: Boolean): Float =
    if (!enabled || active < 0) 0f else when (index - active) {
        -1, 1 -> 1.1f
        -2, 2 -> 1.8f
        else -> 0f
    }

fun needsSpaceBetweenWords(current: String, next: String): Boolean {
    if (current.isEmpty() || next.isEmpty()) return false
    val last = current.last()
    val first = next.first()
    if (last.isWhitespace() || first.isWhitespace()) return false
    if (first in ",.;:!?)]}") return false
    if (last in "([{") return false
    fun isCjk(ch: Char): Boolean =
        ch.code in 0x3040..0x30FF ||
            ch.code in 0x3400..0x4DBF ||
            ch.code in 0x4E00..0x9FFF ||
            ch.code in 0xF900..0xFAFF
    return !(isCjk(last) || isCjk(first))
}

fun formatLrcTimestamp(ms: Long): String {
    val safe = ms.coerceAtLeast(0L)
    val minutes = safe / 60_000L
    val seconds = (safe % 60_000L) / 1_000L
    val centis = (safe % 1_000L) / 10L
    return String.format(Locale.ROOT, "[%02d:%02d.%02d]", minutes, seconds, centis)
}

fun reconstructLrc(lyrics: LyricsResult): String =
    if (lyrics.isSynced && lyrics.lines.isNotEmpty()) {
        lyrics.lines.joinToString("\n") { "${formatLrcTimestamp(it.timeMs)}${it.text}" }
    } else {
        lyrics.text.ifBlank { lyrics.lines.joinToString("\n") { it.text } }
    }

fun insertLrcTimestampLine(draft: String, positionMs: Long): String {
    val stamp = formatLrcTimestamp(positionMs)
    if (draft.isBlank()) return stamp
    return if (draft.endsWith("\n")) "$draft$stamp" else "$draft\n$stamp"
}

// --- Album cover palette sampling (pure JVM, zero Android deps) ------------

/**
 * Picks up to 3 vivid, well-separated dominant hex colors from sampled ARGB pixels
 * (e.g. a 48x48 downsampled album cover). Returns `null` for neutral/grayscale art
 * so callers fall back cleanly to neutral bloom tones.
 */
fun extractDominantHexPalette(pixels: IntArray): Triple<String, String?, String?>? {
    if (pixels.isEmpty()) return null
    val bucketCount = 12
    val weightSum = FloatArray(bucketCount)
    val rSum = FloatArray(bucketCount)
    val gSum = FloatArray(bucketCount)
    val bSum = FloatArray(bucketCount)
    var totalChromaWeight = 0f

    for (argb in pixels) {
        val a = (argb ushr 24) and 0xFF
        if (a < 180) continue
        val r = ((argb shr 16) and 0xFF) / 255f
        val g = ((argb shr 8) and 0xFF) / 255f
        val b = (argb and 0xFF) / 255f
        val maxC = maxOf(r, g, b)
        val minC = minOf(r, g, b)
        val delta = maxC - minC
        val lum = (maxC + minC) * 0.5f
        // Skip near-black, near-white, and flat greys.
        if (lum < 0.08f || lum > 0.94f || delta < 0.10f) continue
        val sat = delta / (1f - kotlin.math.abs(2f * lum - 1f)).coerceAtLeast(0.001f)
        val hue = when {
            maxC == r -> 60f * (((g - b) / delta + 6f) % 6f)
            maxC == g -> 60f * ((b - r) / delta + 2f)
            else -> 60f * ((r - g) / delta + 4f)
        }
        val bucket = ((hue / 30f).toInt()).coerceIn(0, bucketCount - 1)
        // Emphasize saturated mid-tones so album mood dominates over dark borders.
        val exposureBoost = 1f - kotlin.math.abs(lum - 0.52f)
        val weight = (sat * delta * (0.4f + exposureBoost)).coerceAtLeast(0.01f)
        weightSum[bucket] += weight
        rSum[bucket] += r * weight
        gSum[bucket] += g * weight
        bSum[bucket] += b * weight
        totalChromaWeight += weight
    }

    if (totalChromaWeight < 0.8f) return null

    fun bucketHex(idx: Int): String {
        val w = weightSum[idx].coerceAtLeast(0.0001f)
        val ri = ((rSum[idx] / w) * 255f).toInt().coerceIn(0, 255)
        val gi = ((gSum[idx] / w) * 255f).toInt().coerceIn(0, 255)
        val bi = ((bSum[idx] / w) * 255f).toInt().coerceIn(0, 255)
        return String.format(Locale.ROOT, "#%02x%02x%02x", ri, gi, bi)
    }

    fun circularDistance(a: Int, b: Int): Int {
        val d = kotlin.math.abs(a - b)
        return minOf(d, bucketCount - d)
    }

    val ranked = (0 until bucketCount)
        .filter { weightSum[it] > 0.25f }
        .sortedByDescending { weightSum[it] }
    val primaryIdx = ranked.firstOrNull() ?: return null
    val secondaryIdx = ranked.firstOrNull { circularDistance(it, primaryIdx) >= 2 }
    val tertiaryIdx = ranked.firstOrNull {
        circularDistance(it, primaryIdx) >= 2 &&
            (secondaryIdx == null || circularDistance(it, secondaryIdx) >= 2)
    }

    return Triple(
        bucketHex(primaryIdx),
        secondaryIdx?.let(::bucketHex),
        tertiaryIdx?.let(::bucketHex),
    )
}

// --- QR Pairing payload parser ---------------------------------------------

fun parsePairingPayload(raw: String): Pair<String, String?>? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return null
    if (trimmed.startsWith("{")) {
        val root = runCatching { JSONObject(trimmed) }.getOrNull() ?: return null
        val url = root.optString("pairingUrl").ifBlank { root.optString("url") }
        if (url.isBlank()) return null
        val token = root.optString("token").takeIf(String::isNotBlank)
        return url to token
    }
    if (trimmed.startsWith("http://", ignoreCase = true) ||
        trimmed.startsWith("https://", ignoreCase = true) ||
        trimmed.startsWith("ciacco-sync://", ignoreCase = true)
    ) {
        return trimmed to null
    }
    return null
}
