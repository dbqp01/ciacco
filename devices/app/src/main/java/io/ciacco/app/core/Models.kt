package io.ciacco.app.core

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
)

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

data class Genre(val name: String, val albumCount: Int, val trackCount: Int)

fun JSONObject.toGenre(): Genre = Genre(
    name = optString("name"),
    albumCount = optInt("albumCount"),
    trackCount = optInt("trackCount"),
)

data class Folder(val id: Long, val path: String, val showInCollection: Boolean)

fun JSONObject.toFolder(): Folder = Folder(
    id = optLong("id"),
    path = optString("path"),
    showInCollection = optBoolean("showInCollection", true),
)

data class Playlist(val name: String, val path: String, val folderName: String, val trackCount: Int)

fun JSONObject.toPlaylist(): Playlist = Playlist(
    name = optString("name"),
    path = optString("path"),
    folderName = optString("folderName"),
    trackCount = optInt("trackCount"),
)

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

sealed interface SleepTimer {
    data object Off : SleepTimer
    data object EndOfTrack : SleepTimer
    data class Minutes(val minutes: Int) : SleepTimer
}

fun parseSleepTimer(json: JSONObject?): SleepTimer = when (json?.optString("kind")) {
    "end_of_track" -> SleepTimer.EndOfTrack
    "minutes" -> SleepTimer.Minutes(json.optInt("minutes"))
    else -> SleepTimer.Off
}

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
)

data class QueueItem(
    val trackId: Long,
    val path: String,
    val title: String,
    val artist: String,
    val album: String,
    val durationMs: Long,
    val artworkId: String?,
    val entryId: String? = null,
)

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
            )
        }
    }
}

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
) {
    companion object {
        val IDLE = ProgressSnapshot(
            false, false, null, 0, 0, 0f, 0f, 0f, 0f, 0f, 0f,
            AudioMeters(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f),
        )
    }
}

fun parseProgress(json: String): ProgressSnapshot = JSONObject(json).let { root ->
    val meters = root.optJSONObject("meters")
    ProgressSnapshot(
        isPlaying = root.optBoolean("isPlaying"),
        isPaused = root.optBoolean("isPaused"),
        trackId = root.longOrNull("trackId"),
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

data class EqState(
    val enabled: Boolean,
    val preset: String,
    val bands: List<Float>,
    val bassGainDb: Float,
    val bassFrequencyHz: Float,
    val balance: Float,
    val loudness: Boolean,
)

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
    val pluginRegistries: List<String> = emptyList(),
    val raw: JSONObject,
) {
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
        pluginRegistries = root.optJSONArray("pluginRegistries")?.stringList().orEmpty(),
        raw = root,
    )
}

data class LyricWord(val timeMs: Long, val endMs: Long?, val text: String)

data class LyricsLine(val timeMs: Long, val text: String, val words: List<LyricWord>)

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

data class AccentPalette(val accent: String, val secondary: String?, val tertiary: String?)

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

data class SimilarArtist(val name: String, val url: String, val imageUrl: String)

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

data class PluginConfigFieldUi(
    val key: String,
    val label: String,
    val type: String,
    val required: Boolean,
    val secret: Boolean,
)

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
)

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

data class PluginSearchItemUi(
    val kind: String,
    val remoteId: String,
    val title: String,
    val artists: List<String>,
    val album: String,
    val durationMs: Long,
    val artworkUrl: String?,
    val trackCount: Int?,
) {
    val artistLine: String get() = artists.joinToString(", ")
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
