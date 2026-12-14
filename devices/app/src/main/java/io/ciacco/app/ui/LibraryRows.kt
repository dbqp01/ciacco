package io.ciacco.app.ui

import io.ciacco.app.core.Album
import io.ciacco.app.core.Artist
import io.ciacco.app.core.Genre
import io.ciacco.app.core.LibrarySnapshot
import io.ciacco.app.core.SearchPage
import io.ciacco.app.core.Track
import java.text.Normalizer
import java.util.Locale

private val combiningMarks = Regex("\\p{M}+")

internal fun normalizeQuery(value: String): String =
    Normalizer.normalize(value, Normalizer.Form.NFD)
        .replace(combiningMarks, "")
        .lowercase(Locale.ROOT)
        .trim()

/** Only the visible tab is sorted. Filtering a new term never sorts the library again. */
internal data class LibraryRows(
    val tracks: List<Track> = emptyList(),
    val albums: List<Album> = emptyList(),
    val artists: List<Artist> = emptyList(),
    val genres: List<Genre> = emptyList(),
) {
    fun matching(term: String, groupLimit: Int = Int.MAX_VALUE): LibraryRows {
        val needle = normalizeQuery(term)
        if (needle.isEmpty()) return this
        fun contains(text: String) = normalizeQuery(text).contains(needle)
        return LibraryRows(
            tracks = tracks.filter { track ->
                contains(track.title) || track.artists.any(::contains) ||
                    contains(track.albumTitle) || track.genres.any(::contains)
            },
            albums = albums.asSequence().filter { contains(it.title) || contains(it.artistLine) }
                .take(groupLimit).toList(),
            artists = artists.asSequence().filter { contains(it.name) }.take(groupLimit).toList(),
            genres = genres.asSequence().filter { contains(it.name) }.take(groupLimit).toList(),
        )
    }
}

internal fun LibrarySnapshot.sortedTab(tab: Int, sort: String, favoritesOnly: Boolean): LibraryRows {
    val alphabetic = String.CASE_INSENSITIVE_ORDER
    return when (tab) {
        0 -> {
            val base = if (favoritesOnly) tracks.filter { it.love > 0 } else tracks
            val order = when (sort) {
                "artist" -> compareBy<Track, String>(alphabetic) { it.artistLine }
                    .thenBy(alphabetic) { it.albumTitle }.thenBy { it.discNumber }.thenBy { it.trackNumber }
                "album" -> compareBy<Track, String>(alphabetic) { it.albumTitle }
                    .thenBy { it.discNumber }.thenBy { it.trackNumber }.thenBy(alphabetic) { it.title }
                "added" -> compareByDescending<Track> { it.dateAdded }
                "duration" -> compareBy<Track> { it.durationMs }
                else -> compareBy<Track, String>(alphabetic) { it.title }
            }
            LibraryRows(tracks = base.sortedWith(order))
        }
        1 -> {
            val order = when (sort) {
                "year" -> compareByDescending<Album> { it.year }.thenBy(alphabetic) { it.title }
                "added" -> compareByDescending<Album> { it.dateAdded }
                else -> compareBy<Album, String>(alphabetic) { it.title }
            }
            LibraryRows(albums = albums.sortedWith(order))
        }
        2 -> LibraryRows(artists = artists.sortedWith(compareBy(alphabetic) { it.name }))
        else -> LibraryRows(genres = genres.sortedWith(compareBy(alphabetic) { it.name }))
    }
}

/** Page by raw result offset, even if a scan changed the order between two requests. */
internal data class TrackResults(
    val tracks: List<Track> = emptyList(),
    val total: Int = 0,
    val offset: Int = 0,
) {
    val hasMore: Boolean get() = offset < total

    fun append(page: SearchPage): TrackResults {
        val merged = (tracks + page.tracks).distinctBy { it.id }
        val next = offset + page.tracks.size
        val count = if (page.tracks.isEmpty()) merged.size else maxOf(merged.size, page.total)
        return TrackResults(merged, count, next)
    }
}

/** Stable, bounded ranking for the two home rails. Do not sort/copy a whole library for six songs. */
internal inline fun List<Track>.homeHighlights(
    limit: Int,
    includeZero: Boolean = false,
    score: (Track) -> Long,
): List<Track> {
    if (limit <= 0) return emptyList()
    val result = ArrayList<Track>(minOf(size, limit))
    for (track in this) {
        val value = score(track)
        if (!includeZero && value <= 0) continue
        if (result.size == limit && value <= score(result.last())) continue
        var index = result.size
        while (index > 0 && value > score(result[index - 1])) index--
        if (result.size == limit) result.removeAt(result.lastIndex)
        result.add(index, track)
    }
    return result
}
