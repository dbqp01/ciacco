package io.ciacco.app.core

import androidx.compose.runtime.Immutable
import org.json.JSONArray
import org.json.JSONObject

@Immutable
data class LocalArtistPresentationUi(
    val artist: Artist?,
    val tracks: List<Track>,
    val albums: List<Album>,
    val genres: List<String>,
)

@Immutable
data class LocalAlbumPresentationUi(
    val album: Album?,
    val tracks: List<Track>,
)

@Immutable
data class HybridArtistSourceUi(
    val providerId: String,
    val providerName: String,
    val remoteArtistId: String,
    val status: String,
    val detail: PluginArtistDetailUi?,
    val localTrackIds: Map<String, Long>,
    val fromCache: Boolean,
    val albumsIncomplete: Boolean,
    val tracksCoverage: String,
    val tracksIncomplete: Boolean,
    val tracksNextPage: Int?,
    val loadingPage: Boolean,
)

@Immutable
data class HybridArtistSnapshotUi(
    val revision: ULong,
    val local: LocalArtistPresentationUi,
    val sources: List<HybridArtistSourceUi>,
    val info: ArtistInfo?,
    val infoLoading: Boolean,
    val online: Boolean,
    val finished: Boolean,
    val saved: Boolean,
)

@Immutable
data class HybridRemoteAlbumUi(
    val detail: PluginAlbumDetailUi,
    // Positional alternatives preserve repeated provider occurrences.
    val localTracks: List<Track?>,
)

private fun <T> JSONArray?.objects(mapper: (JSONObject) -> T): List<T> =
    if (this == null) emptyList()
    else (0 until length()).mapNotNull { optJSONObject(it)?.let(mapper) }

internal fun parseLocalAlbumPresentation(raw: String): LocalAlbumPresentationUi {
    val root = JSONObject(raw)
    return LocalAlbumPresentationUi(
        album = root.optJSONObject("album")?.toAlbum(),
        tracks = root.optJSONArray("tracks").objects { it.toTrack() },
    )
}

internal fun parseHybridArtistSnapshot(raw: String): HybridArtistSnapshotUi {
    val root = JSONObject(raw)
    val local = root.getJSONObject("local")
    return HybridArtistSnapshotUi(
        revision = root.getLong("revision").toULong(),
        local = LocalArtistPresentationUi(
            artist = local.optJSONObject("artist")?.toArtist(),
            tracks = local.optJSONArray("tracks").objects { it.toTrack() },
            albums = local.optJSONArray("albums").objects { it.toAlbum() },
            genres = local.optJSONArray("genres")?.stringList().orEmpty(),
        ),
        sources = root.optJSONArray("sources").objects { source ->
            val ids = source.optJSONObject("localTrackIds") ?: JSONObject()
            HybridArtistSourceUi(
                providerId = source.getString("providerId"),
                providerName = source.getString("providerName"),
                remoteArtistId = source.getString("remoteArtistId"),
                status = source.getString("status"),
                detail = source.optJSONObject("detail")?.let { parsePluginArtistDetail(it.toString()) },
                localTrackIds = ids.keys().asSequence().associateWith { ids.getLong(it) },
                fromCache = source.getBoolean("fromCache"),
                albumsIncomplete = source.getBoolean("albumsIncomplete"),
                tracksCoverage = source.getString("tracksCoverage"),
                tracksIncomplete = source.getBoolean("tracksIncomplete"),
                tracksNextPage = if (source.isNull("tracksNextPage")) null else source.getInt("tracksNextPage"),
                loadingPage = source.getBoolean("loadingPage"),
            )
        },
        info = root.optJSONObject("info")?.let { parseArtistInfo(it.toString()) },
        infoLoading = root.getBoolean("infoLoading"),
        online = root.getBoolean("online"),
        finished = root.getBoolean("finished"),
        saved = root.getBoolean("saved"),
    )
}

internal fun parseHybridRemoteAlbum(raw: String): HybridRemoteAlbumUi {
    val root = JSONObject(raw)
    val detail = parsePluginAlbumDetail(raw)
    val local = root.getJSONArray("localTracks")
    require(local.length() == detail.tracks.size) { "Misaligned album projection" }
    return HybridRemoteAlbumUi(
        detail = detail,
        localTracks = (0 until local.length()).map { local.optJSONObject(it)?.toTrack() },
    )
}

internal fun parseCertifiedAlbumCopies(raw: String): List<Track> =
    JSONArray(raw).objects { it.toTrack() }
