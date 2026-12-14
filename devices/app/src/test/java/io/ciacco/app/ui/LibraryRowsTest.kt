package io.ciacco.app.ui

import io.ciacco.app.core.Artist
import io.ciacco.app.core.SearchPage
import io.ciacco.app.core.parseLibrarySnapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class LibraryRowsTest {
    private val library = parseLibrarySnapshot(
        """
        {
          "tracks": [
            {"id":1, "title":"Zafiro", "albumTitle":"Ámbar", "trackNumber":2, "love":1},
            {"id":2, "title":"brisa", "albumTitle":"Ámbar", "trackNumber":1, "genres":["Fusión"]},
            {"id":3, "title":"Ayer", "albumTitle":"Otro", "artists":["Sofía"], "love":1}
          ],
          "albums":[{"title":"Ámbar","year":2021},{"title":"Otro","year":2024}],
          "artists":[{"name":"Sofía"}],
          "genres":[{"name":"Fusión"}]
        }
        """.trimIndent(),
    )

    @Test
    fun filtersAcrossMetadataWithoutReorderingOrTouchingOtherTabs() {
        val rows = library.sortedTab(0, "album", favoritesOnly = false)
        assertEquals(listOf(2L, 1L), rows.matching(" amBAR  ").tracks.map { it.id })
        assertEquals(3L, rows.matching("SOFIA").tracks.single().id)
        assertEquals(2L, rows.matching("fusio\u0301n").tracks.single().id)
        assertTrue(rows.artists.isEmpty() && rows.albums.isEmpty() && rows.genres.isEmpty())
        assertSame(rows, rows.matching("   "))
    }

    @Test
    fun favoritesOnlyAppliesToTracks() {
        assertEquals(listOf(3L, 1L), library.sortedTab(0, "title", true).tracks.map { it.id })
        assertEquals(listOf(2024, 2021), library.sortedTab(1, "year", true).albums.map { it.year })
        assertEquals("Sofía", library.sortedTab(2, "title", true).matching("sofia").artists.single().name)
        assertEquals("Fusión", library.sortedTab(3, "title", true).matching("fusion").genres.single().name)
    }

    @Test
    fun capsSearchPreviewsButNotTheFullLibrary() {
        val artists = List(20) { Artist("Grupo $it", 1, 1, null) }
        val rows = LibraryRows(artists = artists)
        assertEquals(artists.take(6), rows.matching("grupo", 6).artists)
        assertEquals(artists, rows.matching("grupo").artists)
    }

    @Test
    fun pagingKeepsOrderAndHandlesOverlappingOrEmptyPages() {
        val first = TrackResults().append(SearchPage(8, 0, library.tracks.take(2)))
        val second = first.append(SearchPage(8, 2, library.tracks.drop(1)))
        assertTrue(first.hasMore)
        assertEquals(4, second.offset)
        assertEquals(listOf(1L, 2L, 3L), second.tracks.map { it.id })
        val done = second.append(SearchPage(8, 4, emptyList()))
        assertTrue(!done.hasMore)
        assertEquals(3, done.total)
    }

    @Test
    fun highlightsPreserveTiesAndMatchAFullStableSort() {
        val tracks = List(1_500) { i ->
            library.tracks.first().copy(id = i.toLong(), playCount = (i * 31) % 41)
        }
        val expected = tracks.filter { it.playCount > 0 }.sortedByDescending { it.playCount }.take(6)
        assertEquals(expected, tracks.homeHighlights(6) { it.playCount.toLong() })
        assertTrue(library.tracks.homeHighlights(12) { it.dateLastPlayed }.isEmpty())
        assertEquals(library.tracks.take(2), library.tracks.homeHighlights(2, includeZero = true) { 0L })
    }
}
