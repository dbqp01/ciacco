package io.ciacco.app.core

import androidx.compose.runtime.Immutable
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.max
import kotlin.math.min

/**
 * JSON contracts shared with `ciacco-core` (`serde(rename_all = "camelCase")`).
 * Parsing lives here, outside Compose, so the exact wire format is unit-tested
 * without an emulator.
 */

fun JSONArray.stringList(): List<String> =
    (0 until length()).mapNotNull { optString(it).takeIf(String::isNotEmpty) }

fun JSONArray.floatList(): List<Float> =
    (0 until length()).map { optDouble(it, 0.0).toFloat() }

fun JSONObject.stringOrNull(key: String): String? =
    if (!has(key) || isNull(key)) null else optString(key)

fun JSONObject.longOrNull(key: String): Long? =
    if (!has(key) || isNull(key)) null else optLong(key)

@Immutable
data class Track(
    val id: Long,
    val path: String,
    val fileName: String,
    val title: String,
    val artists: List<String>,
    val albumTitle: String,
    val albumArtists: List<String>,
    val albumKey: String,
    val genres: List<String>,
    val trackNumber: Int,
    val trackCount: Int,
    val discNumber: Int,
    val discCount: Int,
    val durationMs: Long,
    val year: Int,
    val bitRate: Int,
    val sampleRate: Int,
    val fileSize: Long,
    val mimeType: String,
    val rating: Int,
    val love: Int,
    val playCount: Int,
    val skipCount: Int,
    val dateAdded: Long,
    val dateLastPlayed: Long,
    val hasLyrics: Boolean,
    val artworkId: String?,
    val artworkUrl: String? = null,
    val lossless: Boolean = false,
    val replayGainTrackGain: Double? = null,
    val replayGainTrackPeak: Double? = null,
    val replayGainAlbumGain: Double? = null,
    val replayGainAlbumPeak: Double? = null,
) {
    val artistLine: String get() = artists.joinToString(", ").ifBlank { "Artista desconocido" }
    val albumLine: String get() = albumTitle.ifBlank { "Álbum desconocido" }
}

fun JSONObject.toTrack(): Track = Track(
    id = optLong("id"),
    path = optString("path"),
    fileName = optString("fileName"),
    title = optString("title").ifBlank { optString("fileName") },
    artists = optJSONArray("artists")?.stringList().orEmpty(),
    albumTitle = optString("albumTitle"),
    albumArtists = optJSONArray("albumArtists")?.stringList().orEmpty(),
    albumKey = optString("albumKey"),
    genres = optJSONArray("genres")?.stringList().orEmpty(),
    trackNumber = optInt("trackNumber"),
    trackCount = optInt("trackCount"),
    discNumber = optInt("discNumber"),
    discCount = optInt("discCount"),
    durationMs = optLong("durationMs"),
    year = optInt("year"),
    bitRate = optInt("bitRate"),
    sampleRate = optInt("sampleRate"),
    fileSize = optLong("fileSize"),
    mimeType = optString("mimeType"),
    rating = optInt("rating"),
    love = optInt("love"),
    playCount = optInt("playCount"),
    skipCount = optInt("skipCount"),
    dateAdded = optLong("dateAdded"),
    dateLastPlayed = optLong("dateLastPlayed"),
    hasLyrics = optBoolean("hasLyrics"),
    artworkId = stringOrNull("artworkId"),
    artworkUrl = stringOrNull("artworkUrl"),
    lossless = optBoolean("lossless"),
    replayGainTrackGain = if (has("replayGainTrackGain") && !isNull("replayGainTrackGain")) optDouble("replayGainTrackGain") else null,
    replayGainTrackPeak = if (has("replayGainTrackPeak") && !isNull("replayGainTrackPeak")) optDouble("replayGainTrackPeak") else null,
    replayGainAlbumGain = if (has("replayGainAlbumGain") && !isNull("replayGainAlbumGain")) optDouble("replayGainAlbumGain") else null,
    replayGainAlbumPeak = if (has("replayGainAlbumPeak") && !isNull("replayGainAlbumPeak")) optDouble("replayGainAlbumPeak") else null,
)

@Immutable
data class TrackAnalysis(
    val bpm: Float,
    val key: String,
    val energy: Float,
    val valence: Float,
    val arousal: Float,
    val instrumentalness: Float,
    val moodLabel: String,
    val moodSource: String,
    val moodConfidence: Float,
    val tags: List<String>,
    val analyzedAt: Long,
)

fun parseTrackAnalysis(json: String): TrackAnalysis? {
    if (json.isBlank() || json == "null") return null
    val root = JSONObject(json)
    return TrackAnalysis(
        bpm = root.optDouble("bpm", 0.0).toFloat(),
        key = root.optString("key"),
        energy = root.optDouble("energy", 0.0).toFloat(),
        valence = root.optDouble("valence", 0.0).toFloat(),
        arousal = root.optDouble("arousal", 0.0).toFloat(),
        instrumentalness = root.optDouble("instrumentalness", 0.0).toFloat(),
        moodLabel = root.optString("moodLabel"),
        moodSource = root.optString("moodSource"),
        moodConfidence = root.optDouble("moodConfidence", 0.0).toFloat(),
        tags = root.optJSONArray("tags")?.stringList().orEmpty(),
        analyzedAt = root.optLong("analyzedAt"),
    )
}

@Immutable
data class Album(
    val albumKey: String,
    val title: String,
    val artists: List<String>,
    val albumArtists: List<String>,
    val year: Int,
    val genres: List<String>,
    val trackCount: Int,
    val durationMs: Long,
    val dateAdded: Long,
    val artworkId: String?,
) {
    val artistLine: String get() = albumArtists.ifEmpty { artists }.joinToString(", ")
}

fun JSONObject.toAlbum(): Album = Album(
    albumKey = optString("albumKey"),
    title = optString("title").ifBlank { "Álbum desconocido" },
    artists = optJSONArray("artists")?.stringList().orEmpty(),
    albumArtists = optJSONArray("albumArtists")?.stringList().orEmpty(),
    year = optInt("year"),
    genres = optJSONArray("genres")?.stringList().orEmpty(),
    trackCount = optInt("trackCount"),
    durationMs = optLong("durationMs"),
    dateAdded = optLong("dateAdded"),
    artworkId = stringOrNull("artworkId"),
)

@Immutable
data class Artist(
    val name: String,
    val albumCount: Int,
    val trackCount: Int,
    val artworkId: String?,
)

fun JSONObject.toArtist(): Artist = Artist(
    name = optString("name"),
    albumCount = optInt("albumCount"),
    trackCount = optInt("trackCount"),
    artworkId = stringOrNull("artworkId"),
)

@Immutable
data class Genre(val name: String, val albumCount: Int, val trackCount: Int)

fun JSONObject.toGenre(): Genre = Genre(
    name = optString("name"),
    albumCount = optInt("albumCount"),
    trackCount = optInt("trackCount"),
)

@Immutable
data class Folder(val id: Long, val path: String, val showInCollection: Boolean)

fun JSONObject.toFolder(): Folder = Folder(
    id = optLong("id"),
    path = optString("path"),
    showInCollection = optBoolean("showInCollection", true),
)

@Immutable
data class Playlist(val name: String, val path: String, val folderName: String, val trackCount: Int)

fun JSONObject.toPlaylist(): Playlist = Playlist(
    name = optString("name"),
    path = optString("path"),
    folderName = optString("folderName"),
    trackCount = optInt("trackCount"),
)

@Immutable
data class CustomPlaylist(
    val name: String,
    val id: String,
    val trackPaths: List<String>,
    val createdAt: Long,
)

fun JSONObject.toCustomPlaylist(): CustomPlaylist = CustomPlaylist(
    name = optString("name"),
    id = optString("id"),
    trackPaths = optJSONArray("trackPaths")?.stringList().orEmpty(),
    createdAt = optLong("createdAt"),
)

@Immutable
data class LibrarySnapshot(
    val folders: List<Folder>,
    val tracks: List<Track>,
    val albums: List<Album>,
    val artists: List<Artist>,
    val genres: List<Genre>,
    val playlists: List<Playlist>,
    val customPlaylists: List<CustomPlaylist>,
) {
    companion object {
        val EMPTY = LibrarySnapshot(
            folders = emptyList(),
            tracks = emptyList(),
            albums = emptyList(),
            artists = emptyList(),
            genres = emptyList(),
            playlists = emptyList(),
            customPlaylists = emptyList(),
        )
    }
}

fun parseLibrarySnapshot(json: String): LibrarySnapshot {
    val root = JSONObject(json)
    fun <T> objects(key: String, parse: JSONObject.() -> T): List<T> {
        val array = root.optJSONArray(key) ?: return emptyList()
        return (0 until array.length()).mapNotNull { array.optJSONObject(it)?.parse() }
    }
    return LibrarySnapshot(
        folders = objects("folders") { toFolder() },
        tracks = objects("tracks") { toTrack() },
        albums = objects("albums") { toAlbum() },
        artists = objects("artists") { toArtist() },
        genres = objects("genres") { toGenre() },
        playlists = objects("playlists") { toPlaylist() },
        customPlaylists = objects("customPlaylists") { toCustomPlaylist() },
    )
}

@Immutable
data class SearchPage(val total: Int, val offset: Int, val tracks: List<Track>)

fun parseSearchPage(json: String): SearchPage {
    val root = JSONObject(json)
    val array = root.optJSONArray("tracks")
    val tracks = if (array == null) emptyList() else
        (0 until array.length()).mapNotNull { array.optJSONObject(it)?.toTrack() }
    return SearchPage(
        total = root.optInt("total"),
        offset = root.optInt("offset"),
        tracks = tracks,
    )
}

enum class LoopMode(val wire: String) {
    OFF("off"), ALL("all"), ONE("one");

    fun next(): LoopMode = when (this) {
        OFF -> ALL
        ALL -> ONE
        ONE -> OFF
    }

    companion object {
        fun fromWire(value: String): LoopMode = entries.firstOrNull { it.wire == value } ?: OFF
    }
}

@Immutable
sealed interface SleepTimer {
    data object Off : SleepTimer
    data object EndOfTrack : SleepTimer
    @Immutable
    data class Minutes(val minutes: Int) : SleepTimer
}

fun parseSleepTimer(json: JSONObject?): SleepTimer = when (json?.optString("kind")) {
    "end_of_track" -> SleepTimer.EndOfTrack
    "minutes" -> SleepTimer.Minutes(json.optInt("minutes"))
    else -> SleepTimer.Off
}

/** Wire projection owned by the core; numeric provider track IDs are never identities. */
@Immutable
sealed interface PlaybackRecording {
    data class Local(val trackId: Long) : PlaybackRecording
    data class Remote(val providerId: String, val remoteId: String) : PlaybackRecording
}

@Immutable
data class LyricsTarget(val key: String, val recording: PlaybackRecording)

@Immutable
data class ActivePlayback(
    val entryId: String,
    val recording: PlaybackRecording,
    val lyricsTarget: LyricsTarget,
    val artworkKey: String?,
) {
    val remoteRecording: Pair<String, String>?
        get() = (recording as? PlaybackRecording.Remote)?.let { it.providerId to it.remoteId }
    /** The actual audio source (a verified local copy may be selected). */
    val remoteSource: Pair<String, String>?
        get() = (lyricsTarget.recording as? PlaybackRecording.Remote)?.let { it.providerId to it.remoteId }
}

private fun JSONObject.toPlaybackRecording(): PlaybackRecording? = when (optString("kind")) {
    "local" -> longOrNull("trackId")?.takeIf { it > 0L }?.let { PlaybackRecording.Local(it) }
    "remote" -> {
        val provider = stringOrNull("providerId")?.takeIf(String::isNotBlank)
        val remote = stringOrNull("remoteId")?.takeIf(String::isNotBlank)
        if (provider != null && remote != null) PlaybackRecording.Remote(provider, remote) else null
    }
    else -> null
}

private fun JSONObject.toActivePlayback(): ActivePlayback? {
    val active = optJSONObject("activePlayback") ?: return null
    val entry = active.stringOrNull("entryId")?.takeIf(String::isNotBlank) ?: return null
    if (entry != stringOrNull("queueEntryId")) return null
    val recording = active.optJSONObject("recording")?.toPlaybackRecording() ?: return null
    val target = active.optJSONObject("lyricsTarget") ?: return null
    val targetKey = target.stringOrNull("key")?.takeIf(String::isNotBlank) ?: return null
    val source = target.optJSONObject("recording")?.toPlaybackRecording() ?: return null
    // Parse wire consistency, do not infer a recording from independently arriving queue rows.
    if (when (source) {
        is PlaybackRecording.Local -> longOrNull("trackId") != source.trackId
        is PlaybackRecording.Remote -> longOrNull("trackId") != 0L
    }) return null
    return ActivePlayback(entry, recording, LyricsTarget(targetKey, source), active.stringOrNull("artworkKey"))
}

@Immutable
data class PlayerSnapshot(
    val trackId: Long?,
    val title: String,
    val artist: String,
    val album: String,
    val artworkId: String?,
    val playing: Boolean,
    val paused: Boolean,
    val positionMs: Long,
    val durationMs: Long,
    val volume: Float,
    val shuffle: Boolean,
    val loopMode: LoopMode,
    val sleepTimer: SleepTimer,
    val sleepTimerRemainingSec: Long?,
    val queueIndex: Int,
    val queueLen: Int,
    val artworkUrl: String? = null,
    val lossless: Boolean = false,
    val streamBitrate: Int? = null,
    val streamMime: String? = null,
    val streamSource: String? = null,
    val queueEntryId: String? = null,
    val activePlayback: ActivePlayback? = null,
) {
    val hasTrack: Boolean get() = trackId != null
    val progress: Float
        get() = if (durationMs <= 0L) 0f else
            (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)

    companion object {
        val IDLE = PlayerSnapshot(
            trackId = null,
            title = "",
            artist = "",
            album = "",
            artworkId = null,
            playing = false,
            paused = false,
            positionMs = 0,
            durationMs = 0,
            volume = 0.75f,
            shuffle = false,
            loopMode = LoopMode.OFF,
            sleepTimer = SleepTimer.Off,
            sleepTimerRemainingSec = null,
            queueIndex = 0,
            queueLen = 0,
        )
    }
}

fun parsePlayerSnapshot(json: String): PlayerSnapshot = JSONObject(json).toPlayerSnapshot()

fun JSONObject.toPlayerSnapshot(): PlayerSnapshot = PlayerSnapshot(
    trackId = longOrNull("trackId"),
    title = optString("title"),
    artist = optString("artist"),
    album = optString("album"),
    artworkId = stringOrNull("artworkId"),
    playing = optBoolean("playing"),
    paused = optBoolean("paused"),
    positionMs = optLong("positionMs"),
    durationMs = optLong("durationMs"),
    volume = optDouble("volume", 0.75).toFloat(),
    shuffle = optBoolean("shuffle"),
    loopMode = LoopMode.fromWire(optString("loopMode")),
    sleepTimer = parseSleepTimer(optJSONObject("sleepTimerMode")),
    sleepTimerRemainingSec = longOrNull("sleepTimerRemainingSec"),
    queueIndex = optInt("queueIndex"),
    queueLen = optInt("queueLen"),
    artworkUrl = stringOrNull("artworkUrl"),
    lossless = optBoolean("lossless"),
    streamBitrate = if (has("streamBitrate") && !isNull("streamBitrate")) optInt("streamBitrate") else null,
    streamMime = stringOrNull("streamMime"),
    streamSource = stringOrNull("streamSource"),
    queueEntryId = stringOrNull("queueEntryId")?.takeIf(String::isNotBlank),
    activePlayback = toActivePlayback(),
)

@Immutable
data class QueueItem(
    val trackId: Long,
    val path: String,
    val title: String,
    val artist: String,
    val album: String,
    val durationMs: Long,
    val artworkId: String?,
    val entryId: String? = null,
    val sessionOnly: Boolean = false,
    val autoAdded: Boolean = false,
    val artworkUrl: String? = null,
) {
    val isRemote: Boolean get() = path.startsWith("plugin://")
}

// A zero track ID means provider-owned playback, not a stable track identity.
// Queue occurrence IDs are authoritative even when a remote row plays a verified
// local copy. An absent/stale remote occurrence must never select another zero ID.
internal fun matchingQueueIndex(player: PlayerSnapshot, queue: List<QueueItem>): Int {
    val trackId = player.trackId ?: return -1
    val entryId = player.queueEntryId
    if (!entryId.isNullOrBlank()) {
        val indexed = queue.getOrNull(player.queueIndex)
        if (indexed?.entryId == entryId) return player.queueIndex
        return queue.indexOfFirst { it.entryId == entryId }
    }
    // Backward compatibility with older local snapshots only.
    if (trackId <= 0L) return -1
    if (queue.getOrNull(player.queueIndex)?.trackId == trackId) return player.queueIndex
    val candidates = queue.indices.filter { queue[it].trackId == trackId }
    return candidates.singleOrNull() ?: -1
}

internal fun currentQueueItem(player: PlayerSnapshot, queue: List<QueueItem>): QueueItem? =
    queue.getOrNull(matchingQueueIndex(player, queue))

// Match the core's plugin URI contract without lossy decoding of the remote ID.
internal fun QueueItem.remoteTrackIdentity(): Pair<String, String>? {
    val rest = path.takeIf { isRemote }?.removePrefix("plugin://") ?: return null
    val slash = rest.indexOf('/')
    if (slash <= 0 || slash == rest.lastIndex) return null
    return rest.substring(0, slash) to rest.substring(slash + 1)
}

// A track ID can appear more than once. Reject clicks from an obsolete list
// rather than selecting the new occupant of that index.
internal fun queueSelectionCommand(queue: List<QueueItem>, index: Int, entryId: String?): JSONObject? {
    if (entryId.isNullOrBlank() || queue.getOrNull(index)?.entryId != entryId) return null
    return JSONObject().put("kind", "play_queue_index").put("index", index).put("entry_id", entryId)
}

fun parseQueue(json: String): List<QueueItem> {
    val array = JSONArray(json)
    return (0 until array.length()).mapNotNull { index ->
        array.optJSONObject(index)?.let {
            QueueItem(
                entryId = it.stringOrNull("entryId")?.takeIf { id -> id.isNotBlank() },
                trackId = it.optLong("trackId"),
                path = it.optString("path"),
                title = it.optString("title"),
                artist = it.optString("artist"),
                album = it.optString("album"),
                durationMs = it.optLong("durationMs"),
                artworkId = it.stringOrNull("artworkId"),
                sessionOnly = it.optBoolean("sessionOnly"),
                autoAdded = it.optBoolean("autoAdded"),
                artworkUrl = it.stringOrNull("artworkUrl"),
            )
        }
    }
}

@Immutable
data class AudioMeters(
    val level: Float,
    val levelLow: Float,
    val levelMid: Float,
    val levelHigh: Float,
    val stereoPan: Float,
    val kickImpulse: Float,
    val midLevel: Float,
    val sideLevel: Float,
    val transientStrength: Float,
    val spectralCentroid: Float,
)

@Immutable
data class ProgressSnapshot(
    val isPlaying: Boolean,
    val isPaused: Boolean,
    val trackId: Long?,
    val positionMs: Long,
    val durationMs: Long,
    val level: Float,
    val levelLow: Float,
    val levelMid: Float,
    val levelHigh: Float,
    val stereoPan: Float,
    val kickImpulse: Float,
    val meters: AudioMeters,
    val queueEntryId: String? = null,
) {
    companion object {
        val IDLE = ProgressSnapshot(
            false, false, null, 0, 0, 0f, 0f, 0f, 0f, 0f, 0f,
            AudioMeters(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f),
        )
    }
}

internal fun progressMatchesPlayer(progress: ProgressSnapshot, player: PlayerSnapshot): Boolean {
    val trackId = player.trackId ?: return false
    if (trackId != progress.trackId) return false
    val entryId = player.queueEntryId
    return if (!entryId.isNullOrBlank()) progress.queueEntryId == entryId else trackId > 0L
}

fun parseProgress(json: String): ProgressSnapshot = JSONObject(json).let { root ->
    val meters = root.optJSONObject("meters")
    ProgressSnapshot(
        isPlaying = root.optBoolean("isPlaying"),
        isPaused = root.optBoolean("isPaused"),
        trackId = root.longOrNull("trackId"),
        queueEntryId = root.stringOrNull("queueEntryId")?.takeIf(String::isNotBlank),
        positionMs = root.optLong("positionMs"),
        durationMs = root.optLong("durationMs"),
        level = root.optDouble("level").toFloat(),
        levelLow = root.optDouble("levelLow").toFloat(),
        levelMid = root.optDouble("levelMid").toFloat(),
        levelHigh = root.optDouble("levelHigh").toFloat(),
        stereoPan = root.optDouble("stereoPan").toFloat(),
        kickImpulse = root.optDouble("kickImpulse").toFloat(),
        meters = if (meters == null) ProgressSnapshot.IDLE.meters else AudioMeters(
            level = meters.optDouble("level").toFloat(),
            levelLow = meters.optDouble("levelLow").toFloat(),
            levelMid = meters.optDouble("levelMid").toFloat(),
            levelHigh = meters.optDouble("levelHigh").toFloat(),
            stereoPan = meters.optDouble("stereoPan").toFloat(),
            kickImpulse = meters.optDouble("kickImpulse").toFloat(),
            midLevel = meters.optDouble("midLevel").toFloat(),
            sideLevel = meters.optDouble("sideLevel").toFloat(),
            transientStrength = meters.optDouble("transientStrength").toFloat(),
            spectralCentroid = meters.optDouble("spectralCentroid").toFloat(),
        ),
    )
}

@Immutable
data class SavedArtist(
    val name: String,
    val providerId: String = "",
    val remoteId: String = "",
)

@Immutable
data class EqState(
    val enabled: Boolean,
    val preset: String,
    val bands: List<Float>,
    val bassGainDb: Float,
    val bassFrequencyHz: Float,
    val balance: Float,
    val loudness: Boolean,
)

// `raw` is treated as an immutable snapshot (callers copy before mutating).
// Custom equals/hashCode compares `raw` structurally so StateFlow deduplicates identical payloads.
@Immutable
data class AppUiSettings(
    val theme: String,
    val accentColor: String,
    val fallbackAccentColor: String,
    val followAlbumCoverColor: Boolean,
    val volume: Float,
    val ambientMode: Boolean,
    val ambientVolume: Float,
    val reducedMotion: Boolean,
    val controlsLayout: List<String>,
    val downloadLyricsOnline: Boolean,
    val saveLyricsToLrc: Boolean,
    val karaokeHeuristic: Boolean,
    val gaplessPlayback: Boolean,
    val crossfadeSeconds: Int,
    val replayGainMode: String,
    val eq: EqState,
    val bloomIntensity: String,
    val bloomStyle: String,
    val liteMode: Boolean,
    val syncEnabled: Boolean,
    val syncPort: Int,
    val syncToken: String,
    val onboardingVersion: Int,
    val autoCheckUpdates: Boolean,
    val infiniteQueue: Boolean = true,
    val internetEnabled: Boolean = true,
    val autoAnalyzeLibrary: Boolean = false,
    val pluginCatalogueOnline: Boolean = true,
    val savedArtists: List<SavedArtist> = emptyList(),
    val hiddenArtists: List<String> = emptyList(),
    val pluginArtistPhotos: Map<String, String> = emptyMap(),
    val pluginRegistries: List<String> = emptyList(),
    val raw: JSONObject,
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is AppUiSettings) return false
        return theme == other.theme &&
            accentColor == other.accentColor &&
            fallbackAccentColor == other.fallbackAccentColor &&
            followAlbumCoverColor == other.followAlbumCoverColor &&
            volume == other.volume &&
            ambientMode == other.ambientMode &&
            ambientVolume == other.ambientVolume &&
            reducedMotion == other.reducedMotion &&
            controlsLayout == other.controlsLayout &&
            downloadLyricsOnline == other.downloadLyricsOnline &&
            saveLyricsToLrc == other.saveLyricsToLrc &&
            karaokeHeuristic == other.karaokeHeuristic &&
            gaplessPlayback == other.gaplessPlayback &&
            crossfadeSeconds == other.crossfadeSeconds &&
            replayGainMode == other.replayGainMode &&
            eq == other.eq &&
            bloomIntensity == other.bloomIntensity &&
            bloomStyle == other.bloomStyle &&
            liteMode == other.liteMode &&
            syncEnabled == other.syncEnabled &&
            syncPort == other.syncPort &&
            syncToken == other.syncToken &&
            onboardingVersion == other.onboardingVersion &&
            autoCheckUpdates == other.autoCheckUpdates &&
            infiniteQueue == other.infiniteQueue &&
            internetEnabled == other.internetEnabled &&
            autoAnalyzeLibrary == other.autoAnalyzeLibrary &&
            pluginCatalogueOnline == other.pluginCatalogueOnline &&
            savedArtists == other.savedArtists &&
            hiddenArtists == other.hiddenArtists &&
            pluginArtistPhotos == other.pluginArtistPhotos &&
            pluginRegistries == other.pluginRegistries &&
            raw.toString() == other.raw.toString()
    }

    override fun hashCode(): Int {
        var result = theme.hashCode()
        result = 31 * result + accentColor.hashCode()
        result = 31 * result + fallbackAccentColor.hashCode()
        result = 31 * result + followAlbumCoverColor.hashCode()
        result = 31 * result + volume.hashCode()
        result = 31 * result + ambientMode.hashCode()
        result = 31 * result + ambientVolume.hashCode()
        result = 31 * result + reducedMotion.hashCode()
        result = 31 * result + controlsLayout.hashCode()
        result = 31 * result + downloadLyricsOnline.hashCode()
        result = 31 * result + saveLyricsToLrc.hashCode()
        result = 31 * result + karaokeHeuristic.hashCode()
        result = 31 * result + gaplessPlayback.hashCode()
        result = 31 * result + crossfadeSeconds
        result = 31 * result + replayGainMode.hashCode()
        result = 31 * result + eq.hashCode()
        result = 31 * result + bloomIntensity.hashCode()
        result = 31 * result + bloomStyle.hashCode()
        result = 31 * result + liteMode.hashCode()
        result = 31 * result + syncEnabled.hashCode()
        result = 31 * result + syncPort
        result = 31 * result + syncToken.hashCode()
        result = 31 * result + onboardingVersion
        result = 31 * result + autoCheckUpdates.hashCode()
        result = 31 * result + infiniteQueue.hashCode()
        result = 31 * result + internetEnabled.hashCode()
        result = 31 * result + autoAnalyzeLibrary.hashCode()
        result = 31 * result + pluginCatalogueOnline.hashCode()
        result = 31 * result + savedArtists.hashCode()
        result = 31 * result + hiddenArtists.hashCode()
        result = 31 * result + pluginArtistPhotos.hashCode()
        result = 31 * result + pluginRegistries.hashCode()
        result = 31 * result + raw.toString().hashCode()
        return result
    }

    companion object {
        val DEFAULT = AppUiSettings(
            theme = "dark",
            accentColor = "#ededed",
            fallbackAccentColor = "#8a8a8a",
            followAlbumCoverColor = true,
            volume = 0.75f,
            ambientMode = false,
            ambientVolume = 0.05f,
            reducedMotion = false,
            controlsLayout = emptyList(),
            downloadLyricsOnline = true,
            saveLyricsToLrc = true,
            karaokeHeuristic = true,
            gaplessPlayback = true,
            crossfadeSeconds = 0,
            replayGainMode = "off",
            eq = EqState(false, "Flat", List(10) { 0f }, 0f, 105f, 0f, true),
            bloomIntensity = "intense",
            bloomStyle = "bokeh",
            liteMode = false,
            syncEnabled = false,
            syncPort = 47_823,
            syncToken = "",
            onboardingVersion = 0,
            autoCheckUpdates = true,
            raw = JSONObject(),
        )
    }
}

fun parseAppSettings(json: String): AppUiSettings {
    val root = JSONObject(json)
    val eq = root.optJSONObject("equalizer") ?: JSONObject()
    val bands = eq.optJSONArray("bands")?.floatList().orEmpty()
    return AppUiSettings(
        theme = root.optString("theme", "dark"),
        accentColor = root.optString("accentColor", "#ededed"),
        fallbackAccentColor = root.optString("fallbackAccentColor", "#8a8a8a"),
        followAlbumCoverColor = root.optBoolean("followAlbumCoverColor", true),
        volume = root.optDouble("volume", 0.75).toFloat(),
        ambientMode = root.optBoolean("ambientMode"),
        ambientVolume = root.optDouble("ambientVolume", 0.05).toFloat(),
        reducedMotion = root.optBoolean("reducedMotion"),
        controlsLayout = root.optJSONArray("controlsLayout")?.stringList().orEmpty(),
        downloadLyricsOnline = root.optBoolean("downloadLyricsOnline", true),
        saveLyricsToLrc = root.optBoolean("saveLyricsToLrc", true),
        karaokeHeuristic = root.optBoolean("karaokeHeuristic", true),
        gaplessPlayback = root.optBoolean("gaplessPlayback", true),
        crossfadeSeconds = root.optInt("crossfadeSeconds"),
        replayGainMode = root.optString("replayGainMode", "off"),
        eq = EqState(
            enabled = eq.optBoolean("enabled"),
            preset = eq.optString("preset", "Flat"),
            bands = if (bands.size == 10) bands else List(10) { 0f },
            bassGainDb = eq.optDouble("bassGainDb").toFloat(),
            bassFrequencyHz = eq.optDouble("bassFrequencyHz", 105.0).toFloat(),
            balance = eq.optDouble("balance").toFloat(),
            loudness = eq.optBoolean("loudness", true),
        ),
        bloomIntensity = root.optString("bloomIntensity", "intense"),
        bloomStyle = root.optString("bloomStyle", "bokeh"),
        liteMode = root.optBoolean("liteMode"),
        syncEnabled = root.optBoolean("syncEnabled"),
        syncPort = root.optInt("syncPort", 47823),
        syncToken = root.optString("syncToken"),
        onboardingVersion = root.optInt("onboardingVersion"),
        autoCheckUpdates = root.optBoolean("autoCheckUpdates", true),
        infiniteQueue = root.optBoolean("infiniteQueue", true),
        internetEnabled = root.optBoolean("internetEnabled", true),
        autoAnalyzeLibrary = root.optBoolean("autoAnalyzeLibrary", false),
        pluginCatalogueOnline = root.optBoolean("pluginCatalogueOnline", true),
        savedArtists = root.optJSONArray("savedArtists")?.let { arr ->
            (0 until arr.length()).mapNotNull { i ->
                val obj = arr.optJSONObject(i) ?: return@mapNotNull null
                val name = obj.optString("name")
                if (name.isBlank()) null
                else SavedArtist(
                    name = name,
                    providerId = obj.optString("providerId"),
                    remoteId = obj.optString("remoteId"),
                )
            }
        }.orEmpty(),
        hiddenArtists = root.optJSONArray("hiddenArtists")?.stringList().orEmpty(),
        pluginArtistPhotos = root.optJSONObject("pluginArtistPhotos")?.let { obj ->
            buildMap {
                obj.keys().forEach { k ->
                    val v = obj.optString(k)
                    if (v.isNotBlank()) put(k, v)
                }
            }
        }.orEmpty(),
        pluginRegistries = root.optJSONArray("pluginRegistries")?.stringList().orEmpty(),
        raw = root,
    )
}

@Immutable
data class LyricWord(val timeMs: Long, val endMs: Long?, val text: String)

@Immutable
data class LyricsLine(val timeMs: Long, val text: String, val words: List<LyricWord>)

@Immutable
data class LyricsResult(
    val source: String,
    val text: String,
    val isSynced: Boolean,
    val lines: List<LyricsLine>,
    val savedLrcPath: String?,
    val hasWordTiming: Boolean,
    val alignmentQuality: Float?,
    val createdLyrics: Boolean,
) {
    companion object {
        val EMPTY = LyricsResult("none", "", false, emptyList(), null, false, null, false)
    }
}

fun parseLyrics(json: String): LyricsResult {
    val root = JSONObject(json)
    val linesArray = root.optJSONArray("lines")
    val lines = if (linesArray == null) emptyList() else
        (0 until linesArray.length()).mapNotNull { index ->
            val line = linesArray.optJSONObject(index) ?: return@mapNotNull null
            val wordsArray = line.optJSONArray("words")
            val words = if (wordsArray == null) emptyList() else
                (0 until wordsArray.length()).mapNotNull { wordIndex ->
                    val word = wordsArray.optJSONObject(wordIndex) ?: return@mapNotNull null
                    LyricWord(
                        timeMs = word.optLong("timeMs"),
                        endMs = word.longOrNull("endMs"),
                        text = word.optString("text"),
                    )
                }
            LyricsLine(
                timeMs = line.optLong("timeMs"),
                text = line.optString("text"),
                words = words,
            )
        }
    return LyricsResult(
        source = root.optString("source", "none"),
        text = root.optString("text"),
        isSynced = root.optBoolean("isSynced"),
        lines = lines,
        savedLrcPath = root.stringOrNull("savedLrcPath"),
        hasWordTiming = root.optBoolean("hasWordTiming"),
        alignmentQuality = if (root.isNull("alignmentQuality")) null
        else root.optDouble("alignmentQuality").toFloat(),
        createdLyrics = root.optBoolean("createdLyrics"),
    )
}

@Immutable
data class JobInfo(
    val id: String,
    val kind: String,
    val state: String,
    val progress: Float,
    val message: String,
    val error: String?,
    val trackId: Long?,
    val audioHash: String?,
)

fun parseJobs(json: String): List<JobInfo> {
    val array = JSONArray(json)
    return (0 until array.length()).mapNotNull { index ->
        val job = array.optJSONObject(index) ?: return@mapNotNull null
        JobInfo(
            id = job.optString("id"),
            kind = job.optString("kind"),
            state = job.optString("state"),
            progress = job.optDouble("progress").toFloat(),
            message = job.optString("message"),
            error = job.stringOrNull("error"),
            trackId = job.longOrNull("trackId"),
            audioHash = job.stringOrNull("audioHash"),
        )
    }
}

@Immutable
data class SyncPairing(val url: String, val token: String, val remoteUrl: String?, val pendingSync: Boolean)

fun parsePairing(json: String): SyncPairing? {
    if (json.isBlank() || json == "null") return null
    val root = JSONObject(json)
    val url = root.optString("url")
    val token = root.optString("token")
    if (url.isBlank() || token.isBlank()) return null
    return SyncPairing(
        url = url,
        token = token,
        remoteUrl = root.stringOrNull("remoteUrl"),
        pendingSync = root.optBoolean("pendingSync"),
    )
}

@Immutable
data class DiscoveredServer(val name: String, val url: String, val token: String, val version: Int)

fun parseDiscoveredServers(json: String): List<DiscoveredServer> {
    val array = JSONArray(json)
    return (0 until array.length()).mapNotNull { index ->
        val server = array.optJSONObject(index) ?: return@mapNotNull null
        DiscoveredServer(
            name = server.optString("name"),
            url = server.optString("url"),
            token = server.optString("token"),
            version = server.optInt("version"),
        )
    }
}

@Immutable
data class RemoteNowPlaying(
    val device: String,
    val isPlaying: Boolean,
    val isPaused: Boolean,
    val title: String?,
    val artist: String?,
    val album: String?,
    val positionMs: Long,
    val durationMs: Long,
    val updatedAt: Long,
)

fun parseRemoteNowPlaying(json: String): RemoteNowPlaying? {
    if (json.isBlank() || json == "null") return null
    val root = JSONObject(json)
    return RemoteNowPlaying(
        device = root.optString("device"),
        isPlaying = root.optBoolean("isPlaying"),
        isPaused = root.optBoolean("isPaused"),
        title = root.stringOrNull("title"),
        artist = root.stringOrNull("artist"),
        album = root.stringOrNull("album"),
        positionMs = root.optLong("positionMs"),
        durationMs = root.optLong("durationMs"),
        updatedAt = root.optLong("updatedAt"),
    )
}

@Immutable
data class SyncResultOut(
    val copied: Int,
    val skipped: Int,
    val deleted: Int,
    val playlistsApplied: Int,
    val statsApplied: Int,
)

fun parseSyncResult(json: String): SyncResultOut {
    val root = JSONObject(json)
    return SyncResultOut(
        copied = root.optInt("copied"),
        skipped = root.optInt("skipped"),
        deleted = root.optInt("deleted"),
        playlistsApplied = root.optInt("playlistsApplied"),
        statsApplied = root.optInt("statsApplied"),
    )
}

@Immutable
data class AccentPalette(val accent: String, val secondary: String?, val tertiary: String?)

@Immutable
data class ThemeRamp(
    val bg: String,
    val elevated: String,
    val hero: String,
    val text: String,
    val textSecondary: String,
    val muted: String,
    val accent: String,
    val accentSoft: String,
    val onAccent: String,
    val border: String,
    val love: String,
    val success: String,
)

@Immutable
data class CoverPalette(
    val accent: String,
    val secondary: String?,
    val tertiary: String?,
    val ramp: ThemeRamp?,
)

fun JSONObject.toThemeRamp(): ThemeRamp = ThemeRamp(
    bg = optString("bg"),
    elevated = optString("elevated"),
    hero = optString("hero"),
    text = optString("text"),
    textSecondary = optString("textSecondary"),
    muted = optString("muted"),
    accent = optString("accent"),
    accentSoft = optString("accentSoft"),
    onAccent = optString("onAccent"),
    border = optString("border"),
    love = optString("love"),
    success = optString("success"),
)

fun parseThemeRamp(json: String): ThemeRamp? {
    if (json.isBlank() || json == "null") return null
    val root = JSONObject(json)
    return if (root.optString("accent").isBlank()) null else root.toThemeRamp()
}

fun parseCoverPalette(json: String): CoverPalette? {
    if (json.isBlank() || json == "null") return null
    val root = JSONObject(json)
    val accent = root.optString("accent")
    if (accent.isBlank()) return null
    val ramp = root.optJSONObject("ramp")?.toThemeRamp()
    return CoverPalette(
        accent = accent,
        secondary = root.stringOrNull("secondary"),
        tertiary = root.stringOrNull("tertiary"),
        ramp = ramp,
    )
}

fun parseAccentPalette(json: String): AccentPalette? {
    if (json.isBlank() || json == "null") return null
    val root = JSONObject(json)
    val accent = root.optString("accent")
    if (accent.isBlank()) return null
    return AccentPalette(
        accent = accent,
        secondary = root.stringOrNull("secondary"),
        tertiary = root.stringOrNull("tertiary"),
    )
}

@Immutable
data class SimilarArtist(val name: String, val url: String, val imageUrl: String)

@Immutable
data class ArtistInfo(
    val name: String,
    val biography: String,
    val url: String,
    val imageUrl: String,
    val imagePath: String,
    val similarArtists: List<SimilarArtist>,
)

fun parseArtistInfo(json: String): ArtistInfo {
    val root = JSONObject(json)
    val array = root.optJSONArray("similarArtists")
    val similar = if (array == null) emptyList() else
        (0 until array.length()).mapNotNull { index ->
            val item = array.optJSONObject(index) ?: return@mapNotNull null
            SimilarArtist(
                name = item.optString("name"),
                url = item.optString("url"),
                imageUrl = item.optString("imageUrl"),
            )
        }
    return ArtistInfo(
        name = root.optString("name"),
        biography = root.optString("biography"),
        url = root.optString("url"),
        imageUrl = root.optString("imageUrl"),
        imagePath = root.optString("imagePath"),
        similarArtists = similar,
    )
}

sealed interface CoreEvent {
    data class Playback(val snapshot: PlayerSnapshot) : CoreEvent
    data object SettingsChanged : CoreEvent
    data object LibraryUpdated : CoreEvent
    data class SyncProgress(val stage: String, val current: Long, val total: Long) : CoreEvent
    data class JobProgress(val jobId: String, val state: String, val progress: Float) : CoreEvent
    data class MediaControlAction(val action: String) : CoreEvent
}

fun parseCoreEvent(json: String): CoreEvent? = try {
    val root = JSONObject(json)
    when (root.optString("event")) {
        "playback_changed" -> CoreEvent.Playback(root.toPlayerSnapshot())
        "settings_changed" -> CoreEvent.SettingsChanged
        "library_updated" -> CoreEvent.LibraryUpdated
        "sync_progress" -> CoreEvent.SyncProgress(
            stage = root.optString("stage"),
            current = root.optLong("current"),
            total = root.optLong("total"),
        )
        "job_progress" -> CoreEvent.JobProgress(
            jobId = root.optString("job_id").ifBlank { root.optString("jobId") },
            state = root.optString("state"),
            progress = root.optDouble("progress").toFloat(),
        )
        "media_control_action" -> CoreEvent.MediaControlAction(root.optString("action"))
        else -> null
    }
} catch (_: Exception) {
    null
}

fun formatDuration(ms: Long): String {
    val total = max(0L, ms / 1000)
    val minutes = total / 60
    val seconds = total % 60
    return "$minutes:${seconds.toString().padStart(2, '0')}"
}

fun audioFrequencies(): List<String> =
    listOf("31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k")

fun clampBandGain(db: Float): Float = max(-12f, min(12f, db))

@Immutable
data class PluginConfigFieldUi(
    val key: String,
    val label: String,
    val type: String,
    val required: Boolean,
    val secret: Boolean,
)

// `config` is treated as an immutable snapshot; equals/hashCode compares it structurally.
@Immutable
data class PluginInfoUi(
    val id: String,
    val name: String,
    val version: String,
    val runtime: String,
    val capabilities: List<String>,
    val allowedDomains: List<String>,
    val allowLocalhost: Boolean,
    val configSchema: List<PluginConfigFieldUi>,
    val enabled: Boolean,
    val config: JSONObject,
    val installedAt: Long,
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is PluginInfoUi) return false
        return id == other.id &&
            name == other.name &&
            version == other.version &&
            runtime == other.runtime &&
            capabilities == other.capabilities &&
            allowedDomains == other.allowedDomains &&
            allowLocalhost == other.allowLocalhost &&
            configSchema == other.configSchema &&
            enabled == other.enabled &&
            installedAt == other.installedAt &&
            config.toString() == other.config.toString()
    }

    override fun hashCode(): Int {
        var result = id.hashCode()
        result = 31 * result + name.hashCode()
        result = 31 * result + version.hashCode()
        result = 31 * result + runtime.hashCode()
        result = 31 * result + capabilities.hashCode()
        result = 31 * result + allowedDomains.hashCode()
        result = 31 * result + allowLocalhost.hashCode()
        result = 31 * result + configSchema.hashCode()
        result = 31 * result + enabled.hashCode()
        result = 31 * result + installedAt.hashCode()
        result = 31 * result + config.toString().hashCode()
        return result
    }
}

@Immutable
data class RegistryEntryUi(
    val id: String,
    val name: String,
    val description: String,
    val version: String,
    val runtime: String,
    val capabilities: List<String>,
    val allowedDomains: List<String>,
    val allowLocalhost: Boolean,
    val downloadUrl: String,
    val sha256: String,
    val homepage: String?,
)

@Immutable
data class SimilarTrackUi(val track: Track, val score: Float)

fun parseSimilarTracks(json: String): List<SimilarTrackUi> {
    val array = JSONArray(json)
    return (0 until array.length()).mapNotNull { i ->
        val obj = array.optJSONObject(i) ?: return@mapNotNull null
        val trackObj = obj.optJSONObject("track") ?: obj
        SimilarTrackUi(
            track = trackObj.toTrack(),
            score = obj.optDouble("score", 0.0).toFloat(),
        )
    }
}

@Immutable
data class RecommendationExclusions(
    val tracks: List<String>,
    val artists: List<String>,
) {
    companion object {
        val EMPTY = RecommendationExclusions(emptyList(), emptyList())
    }
}

fun parseRecommendationExclusions(json: String): RecommendationExclusions {
    val root = JSONObject(json)
    return RecommendationExclusions(
        tracks = root.optJSONArray("tracks")?.stringList().orEmpty(),
        artists = root.optJSONArray("artists")?.stringList().orEmpty(),
    )
}

data class VoteHintPayload(
    val title: String,
    val artists: List<String> = emptyList(),
    val album: String = "",
    val durationMs: Long = 0L,
) {
    fun toJson(): String = JSONObject()
        .put("title", title)
        .put("artists", JSONArray(artists))
        .put("album", album)
        .put("durationMs", durationMs.coerceAtLeast(0L))
        .toString()
}

sealed interface UnifiedQueueRowInput {
    fun toJsonObject(): JSONObject

    data class Local(val trackId: Long) : UnifiedQueueRowInput {
        override fun toJsonObject(): JSONObject = JSONObject()
            .put("local", true)
            .put("trackId", trackId)
    }

    data class Remote(val pluginId: String, val item: PluginSearchItemUi) : UnifiedQueueRowInput {
        override fun toJsonObject(): JSONObject = JSONObject()
            .put("local", false)
            .put("pluginId", pluginId)
            .put("remoteId", item.remoteId)
            .put("title", item.title)
            .put("artists", JSONArray(item.artists))
            .put("album", item.album)
            .put("durationMs", item.durationMs.coerceAtLeast(0L))
            .put("artworkUrl", item.artworkUrl ?: JSONObject.NULL)
    }
}

@Immutable
data class PluginSearchItemUi(
    val kind: String,
    val remoteId: String,
    val title: String,
    val artists: List<String>,
    val album: String,
    val durationMs: Long,
    val artworkUrl: String?,
    val trackCount: Int?,
    val mimeType: String? = null,
    val bitrate: Int? = null,
    val lossless: Boolean? = null,
) {
    val artistLine: String get() = artists.joinToString(", ")

    fun toPluginTrackJsonObject(): JSONObject = JSONObject()
        .put("remoteId", remoteId)
        .put("title", title)
        .put("artists", JSONArray(artists))
        .put("album", album)
        .put("durationMs", durationMs.coerceAtLeast(0L))
        .put("artworkUrl", artworkUrl ?: JSONObject.NULL)
        .apply {
            if (mimeType != null) put("mimeType", mimeType)
            if (bitrate != null) put("bitrate", bitrate)
            if (lossless != null) put("lossless", lossless)
        }
}

@Immutable
data class PluginAlbumUi(
    val remoteId: String,
    val title: String,
    val artists: List<String>,
    val year: Int?,
    val trackCount: Int?,
    val artworkUrl: String?,
) {
    val artistLine: String get() = artists.joinToString(", ")
}

@Immutable
data class PluginPlaylistUi(
    val remoteId: String,
    val title: String,
    val owner: String?,
    val trackCount: Int?,
    val artworkUrl: String?,
)

@Immutable
data class PluginArtistUi(
    val remoteId: String,
    val name: String,
    val artworkUrl: String?,
    val subscriberCount: Long?,
)

@Immutable
data class ResolvedArtistCatalogUi(
    val artistKey: String,
    val artistName: String,
    val pluginId: String,
    val remoteId: String,
    val artworkUrl: String,
    val description: String,
    val subscriberCount: Long?,
    val albums: List<PluginAlbumUi>,
    val tracks: List<PluginSearchItemUi>,
    val playlists: List<PluginPlaylistUi>,
    val similarArtists: List<PluginArtistUi>,
    val fetchedAt: Long,
    val fromCache: Boolean,
    val resolved: Boolean,
)

@Immutable
data class PluginArtistDetailUi(
    val artist: PluginArtistUi,
    val description: String?,
    val tracks: List<PluginSearchItemUi>,
    val albums: List<PluginAlbumUi>,
    val playlists: List<PluginPlaylistUi>,
    val similarArtists: List<PluginArtistUi>,
    val radioId: String?,
)

@Immutable
data class PluginArtistTracksPageUi(
    val tracks: List<PluginSearchItemUi>,
    val nextPage: Int?,
    val coverage: String,
    val incomplete: Boolean,
)

@Immutable
data class PluginAlbumDetailUi(
    val album: PluginAlbumUi,
    val tracks: List<PluginSearchItemUi>,
    val incomplete: Boolean,
    val nextPage: Int?,
)

@Immutable
data class PluginPlaylistDetailUi(
    val playlist: PluginPlaylistUi,
    val tracks: List<PluginSearchItemUi>,
    val incomplete: Boolean,
)

@Immutable
data class PluginRelatedUi(
    val tracks: List<PluginSearchItemUi>,
    val otherVersions: List<PluginSearchItemUi>,
    val albums: List<PluginAlbumUi>,
    val artists: List<PluginArtistUi>,
    val playlists: List<PluginPlaylistUi>,
)

@Immutable
data class PluginTracksPageUi(
    val tracks: List<PluginSearchItemUi>,
    val nextPage: Int?,
)

@Immutable
data class PluginPlaylistsPageUi(
    val playlists: List<PluginPlaylistUi>,
    val nextPage: Int?,
)

@Immutable
data class PluginHomeShelfUi(
    val title: String,
    val items: List<PluginSearchItemUi>,
)

@Immutable
data class PluginHomeFeedUi(
    val shelves: List<PluginHomeShelfUi>,
)

@Immutable
data class PluginAuthStatusUi(
    val authenticated: Boolean,
    val libraryImportAvailable: Boolean?,
    val method: String?,
    val state: String,
    val verificationUrl: String?,
    val userCode: String?,
    val message: String?,
)

@Immutable
data class RemoteLibraryTrackUi(
    val pluginUri: String,
    val pluginId: String,
    val remoteId: String,
    val title: String,
    val artist: String,
    val album: String,
    val durationMs: Long,
    val artworkUrl: String?,
    val mimeType: String,
    val bitrate: Int,
    val lossless: Boolean,
)

@Immutable
data class PluginLyricDocumentUi(
    val text: String,
    val footer: String,
    val lines: List<LyricsLine>,
    val isSynced: Boolean,
    val hasWordTiming: Boolean,
)

fun JSONObject.toPluginTrackUi(): PluginSearchItemUi {
    val remoteId = optString("remoteId")
    return PluginSearchItemUi(
        kind = optString("kind", "track"),
        remoteId = remoteId,
        title = optString("title").ifBlank { remoteId },
        artists = optJSONArray("artists")?.stringList().orEmpty(),
        album = optString("album"),
        durationMs = optLong("durationMs"),
        artworkUrl = stringOrNull("artworkUrl"),
        trackCount = if (has("trackCount") && !isNull("trackCount")) optInt("trackCount") else null,
        mimeType = stringOrNull("mimeType"),
        bitrate = if (has("bitrate") && !isNull("bitrate")) optInt("bitrate") else null,
        lossless = if (has("lossless") && !isNull("lossless")) optBoolean("lossless") else null,
    )
}

fun JSONObject.toPluginAlbumUi(): PluginAlbumUi = PluginAlbumUi(
    remoteId = optString("remoteId"),
    title = optString("title"),
    artists = optJSONArray("artists")?.stringList().orEmpty(),
    year = if (has("year") && !isNull("year")) optInt("year") else null,
    trackCount = if (has("trackCount") && !isNull("trackCount")) optInt("trackCount") else null,
    artworkUrl = stringOrNull("artworkUrl"),
)

fun JSONObject.toPluginPlaylistUi(): PluginPlaylistUi = PluginPlaylistUi(
    remoteId = optString("remoteId"),
    title = optString("title"),
    owner = stringOrNull("owner"),
    trackCount = if (has("trackCount") && !isNull("trackCount")) optInt("trackCount") else null,
    artworkUrl = stringOrNull("artworkUrl"),
)

fun JSONObject.toPluginArtistUi(): PluginArtistUi = PluginArtistUi(
    remoteId = optString("remoteId"),
    name = optString("name"),
    artworkUrl = stringOrNull("artworkUrl"),
    subscriberCount = longOrNull("subscriberCount"),
)

private fun <T> JSONArray?.mapObjects(mapper: (JSONObject) -> T?): List<T> =
    if (this == null) emptyList()
    else (0 until length()).mapNotNull { optJSONObject(it)?.let(mapper) }

fun parseResolvedArtistCatalog(json: String): ResolvedArtistCatalogUi {
    val root = JSONObject(json)
    return ResolvedArtistCatalogUi(
        artistKey = root.optString("artistKey"),
        artistName = root.optString("artistName"),
        pluginId = root.optString("pluginId"),
        remoteId = root.optString("remoteId"),
        artworkUrl = root.optString("artworkUrl"),
        description = root.optString("description"),
        subscriberCount = root.longOrNull("subscriberCount"),
        albums = root.optJSONArray("albums").mapObjects { it.toPluginAlbumUi() },
        tracks = root.optJSONArray("tracks").mapObjects { it.toPluginTrackUi() },
        playlists = root.optJSONArray("playlists").mapObjects { it.toPluginPlaylistUi() },
        similarArtists = root.optJSONArray("similarArtists").mapObjects { it.toPluginArtistUi() },
        fetchedAt = root.optLong("fetchedAt"),
        fromCache = root.optBoolean("fromCache"),
        resolved = root.optBoolean("resolved"),
    )
}

fun parsePluginArtistDetail(json: String): PluginArtistDetailUi {
    val root = JSONObject(json)
    return PluginArtistDetailUi(
        artist = (root.optJSONObject("artist") ?: JSONObject()).toPluginArtistUi(),
        description = root.stringOrNull("description"),
        tracks = root.optJSONArray("tracks").mapObjects { it.toPluginTrackUi() },
        albums = root.optJSONArray("albums").mapObjects { it.toPluginAlbumUi() },
        playlists = root.optJSONArray("playlists").mapObjects { it.toPluginPlaylistUi() },
        similarArtists = root.optJSONArray("similarArtists").mapObjects { it.toPluginArtistUi() },
        radioId = root.stringOrNull("radioId"),
    )
}

fun parsePluginArtistTracksPage(json: String): PluginArtistTracksPageUi {
    val root = JSONObject(json)
    return PluginArtistTracksPageUi(
        tracks = root.optJSONArray("tracks").mapObjects { it.toPluginTrackUi() },
        nextPage = if (root.has("nextPage") && !root.isNull("nextPage")) root.optInt("nextPage") else null,
        coverage = root.optString("coverage", "popular"),
        incomplete = root.optBoolean("incomplete"),
    )
}

fun parsePluginAlbumDetail(json: String): PluginAlbumDetailUi {
    val root = JSONObject(json)
    return PluginAlbumDetailUi(
        album = (root.optJSONObject("album") ?: JSONObject()).toPluginAlbumUi(),
        tracks = root.optJSONArray("tracks").mapObjects { it.toPluginTrackUi() },
        incomplete = root.optBoolean("incomplete"),
        nextPage = if (root.has("nextPage") && !root.isNull("nextPage")) root.optInt("nextPage") else null,
    )
}

fun parsePluginPlaylistDetail(json: String): PluginPlaylistDetailUi {
    val root = JSONObject(json)
    return PluginPlaylistDetailUi(
        playlist = (root.optJSONObject("playlist") ?: JSONObject()).toPluginPlaylistUi(),
        tracks = root.optJSONArray("tracks").mapObjects { it.toPluginTrackUi() },
        incomplete = root.optBoolean("incomplete"),
    )
}

fun parsePluginRelated(json: String): PluginRelatedUi {
    val root = JSONObject(json)
    return PluginRelatedUi(
        tracks = root.optJSONArray("tracks").mapObjects { it.toPluginTrackUi() },
        otherVersions = root.optJSONArray("otherVersions").mapObjects { it.toPluginTrackUi() },
        albums = root.optJSONArray("albums").mapObjects { it.toPluginAlbumUi() },
        artists = root.optJSONArray("artists").mapObjects { it.toPluginArtistUi() },
        playlists = root.optJSONArray("playlists").mapObjects { it.toPluginPlaylistUi() },
    )
}

fun parsePluginTracksPage(json: String): PluginTracksPageUi {
    val root = JSONObject(json)
    return PluginTracksPageUi(
        tracks = root.optJSONArray("tracks").mapObjects { it.toPluginTrackUi() },
        nextPage = if (root.has("nextPage") && !root.isNull("nextPage")) root.optInt("nextPage") else null,
    )
}

fun parsePluginPlaylistsPage(json: String): PluginPlaylistsPageUi {
    val root = JSONObject(json)
    return PluginPlaylistsPageUi(
        playlists = root.optJSONArray("playlists").mapObjects { it.toPluginPlaylistUi() },
        nextPage = if (root.has("nextPage") && !root.isNull("nextPage")) root.optInt("nextPage") else null,
    )
}

fun parsePluginHomeFeed(json: String): PluginHomeFeedUi {
    val root = JSONObject(json)
    val shelves = root.optJSONArray("shelves").mapObjects { shelf ->
        PluginHomeShelfUi(
            title = shelf.optString("title"),
            items = shelf.optJSONArray("items").mapObjects { it.toPluginTrackUi() },
        )
    }
    return PluginHomeFeedUi(shelves = shelves)
}

fun parsePluginAuthStatus(json: String): PluginAuthStatusUi {
    val root = JSONObject(json)
    return PluginAuthStatusUi(
        authenticated = root.optBoolean("authenticated"),
        libraryImportAvailable = if (root.has("libraryImportAvailable") && !root.isNull("libraryImportAvailable")) root.optBoolean("libraryImportAvailable") else null,
        method = root.stringOrNull("method"),
        state = root.optString("state"),
        verificationUrl = root.stringOrNull("verificationUrl"),
        userCode = root.stringOrNull("userCode"),
        message = root.stringOrNull("message"),
    )
}

fun parsePluginLyricDocument(json: String): PluginLyricDocumentUi {
    val root = JSONObject(json)
    val lines = root.optJSONArray("lines").mapObjects { line ->
        val words = line.optJSONArray("words").mapObjects { w ->
            LyricWord(w.optLong("timeMs"), w.longOrNull("endMs"), w.optString("text"))
        }
        LyricsLine(line.optLong("timeMs"), line.optString("text"), words)
    }
    return PluginLyricDocumentUi(
        text = root.optString("text"),
        footer = root.optString("footer"),
        lines = lines,
        isSynced = root.optBoolean("isSynced"),
        hasWordTiming = root.optBoolean("hasWordTiming"),
    )
}

fun parseRemoteLibraryTracks(json: String): List<RemoteLibraryTrackUi> {
    val array = JSONArray(json)
    return array.mapObjects { obj ->
        val uri = obj.optString("pluginUri")
        val withoutScheme = uri.removePrefix("plugin://")
        val sep = withoutScheme.indexOf('/')
        val pluginId = if (sep > 0) withoutScheme.substring(0, sep) else ""
        val remoteId = if (sep > 0) withoutScheme.substring(sep + 1) else ""
        RemoteLibraryTrackUi(
            pluginUri = uri,
            pluginId = pluginId,
            remoteId = remoteId,
            title = obj.optString("title"),
            artist = obj.optString("artist"),
            album = obj.optString("album"),
            durationMs = obj.optLong("durationMs"),
            artworkUrl = obj.stringOrNull("artworkUrl"),
            mimeType = obj.optString("mimeType"),
            bitrate = obj.optInt("bitrate"),
            lossless = obj.optBoolean("lossless"),
        )
    }
}

fun parseArtistPhotosMap(json: String): Map<String, String> {
    val root = JSONObject(json)
    return buildMap {
        root.keys().forEach { key ->
            val value = root.optString(key)
            if (value.isNotBlank()) put(key, value)
        }
    }
}

fun parseReactionsMap(json: String): Map<String, String> {
    val root = JSONObject(json)
    return buildMap {
        root.keys().forEach { key ->
            val value = root.optString(key)
            if (value.isNotBlank()) put(key, value)
        }
    }
}

fun JSONObject.toPluginInfoUi(): PluginInfoUi {
    val manifest = optJSONObject("manifest") ?: JSONObject()
    val schemaArray = manifest.optJSONArray("configSchema")
    val schema = if (schemaArray == null) emptyList() else
        (0 until schemaArray.length()).mapNotNull { idx ->
            val field = schemaArray.optJSONObject(idx) ?: return@mapNotNull null
            PluginConfigFieldUi(
                key = field.optString("key"),
                label = field.optString("label").ifBlank { field.optString("key") },
                type = field.optString("type", "string"),
                required = field.optBoolean("required"),
                secret = field.optBoolean("secret"),
            )
        }
    return PluginInfoUi(
        id = manifest.optString("id"),
        name = manifest.optString("name").ifBlank { manifest.optString("id") },
        version = manifest.optString("version"),
        runtime = manifest.optString("runtime", "js"),
        capabilities = manifest.optJSONArray("capabilities")?.stringList().orEmpty(),
        allowedDomains = manifest.optJSONArray("allowedDomains")?.stringList().orEmpty(),
        allowLocalhost = manifest.optBoolean("allowLocalhost"),
        configSchema = schema,
        enabled = optBoolean("enabled", true),
        config = optJSONObject("config") ?: JSONObject(),
        installedAt = optLong("installedAt"),
    )
}

fun parsePluginList(json: String): List<PluginInfoUi> {
    val array = JSONArray(json)
    return (0 until array.length()).mapNotNull { idx ->
        array.optJSONObject(idx)?.toPluginInfoUi()?.takeIf { it.id.isNotBlank() }
    }
}

fun parseRegistryEntries(json: String): List<RegistryEntryUi> {
    val array = JSONArray(json)
    return (0 until array.length()).mapNotNull { idx ->
        val obj = array.optJSONObject(idx) ?: return@mapNotNull null
        val id = obj.optString("id")
        if (id.isBlank()) return@mapNotNull null
        RegistryEntryUi(
            id = id,
            name = obj.optString("name").ifBlank { id },
            description = obj.optString("description"),
            version = obj.optString("version"),
            runtime = obj.optString("runtime", "js"),
            capabilities = obj.optJSONArray("capabilities")?.stringList().orEmpty(),
            allowedDomains = obj.optJSONArray("allowedDomains")?.stringList().orEmpty(),
            allowLocalhost = obj.optBoolean("allowLocalhost"),
            downloadUrl = obj.optString("downloadUrl"),
            sha256 = obj.optString("sha256"),
            homepage = obj.stringOrNull("homepage"),
        )
    }
}

@Immutable
data class ProviderSearchUi(
    val providerId: String,
    val providerName: String,
    val status: String,
    val items: List<PluginSearchItemUi>,
    val nextPage: Int?,
    val truncated: Boolean,
    val error: String?,
)

@Immutable
data class FederatedSearchUi(val providers: List<ProviderSearchUi>, val done: Boolean) {
    companion object { val EMPTY = FederatedSearchUi(emptyList(), true) }
}

fun parseFederatedSearch(json: String): FederatedSearchUi {
    val root = JSONObject(json)
    val array = root.optJSONArray("providers")
    val providers = if (array == null) emptyList() else
        (0 until array.length()).mapNotNull { index ->
            val provider = array.optJSONObject(index) ?: return@mapNotNull null
            ProviderSearchUi(
                providerId = provider.optString("providerId"),
                providerName = provider.optString("providerName"),
                status = provider.optString("status"),
                items = parsePluginSearchItems(provider.toString()),
                nextPage = if (provider.has("nextPage") && !provider.isNull("nextPage")) provider.optInt("nextPage") else null,
                truncated = provider.optBoolean("truncated"),
                error = provider.stringOrNull("error"),
            )
        }
    return FederatedSearchUi(providers, root.optBoolean("done"))
}

fun parsePluginSearchItems(json: String): List<PluginSearchItemUi> {
    val root = JSONObject(json)
    val items = root.optJSONArray("items") ?: return emptyList()
    return (0 until items.length()).mapNotNull { idx ->
        val obj = items.optJSONObject(idx) ?: return@mapNotNull null
        val remoteId = obj.optString("remoteId")
        if (remoteId.isBlank()) return@mapNotNull null
        PluginSearchItemUi(
            kind = obj.optString("kind", "track"),
            remoteId = remoteId,
            title = obj.optString("title").ifBlank { remoteId },
            artists = obj.optJSONArray("artists")?.stringList().orEmpty(),
            album = obj.optString("album"),
            durationMs = obj.optLong("durationMs"),
            artworkUrl = obj.stringOrNull("artworkUrl"),
            trackCount = if (obj.has("trackCount") && !obj.isNull("trackCount")) obj.optInt("trackCount") else null,
        )
    }
}
