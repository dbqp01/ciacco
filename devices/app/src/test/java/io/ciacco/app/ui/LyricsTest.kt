package io.ciacco.app.ui

import io.ciacco.app.core.LyricsLine
import io.ciacco.app.core.LyricsResult
import org.junit.Assert.assertEquals
import org.junit.Test

class LyricsTest {
    private fun line(ms: Long, text: String = "") = LyricsLine(ms, text, emptyList())

    @Test
    fun activeLineFollowsBoundariesDuplicateTimesAndBackwardSeeks() {
        val timeline = LyricTimeline(listOf(line(100), line(200), line(200), line(400)))
        assertEquals(-1, timeline.activeAt(99))
        assertEquals(0, timeline.activeAt(100))
        assertEquals(2, timeline.activeAt(200))
        assertEquals(3, timeline.activeAt(999))
        assertEquals(0, timeline.activeAt(199))
        assertEquals(-1, LyricTimeline(emptyList()).activeAt(0))
        assertEquals(1, LyricTimeline(listOf(line(500), line(100))).activeAt(200))
    }

    @Test
    fun veilOnlySoftensNearbyVersesInFollowMode() {
        assertEquals(listOf(0f, 1.6f, 1f, 0f, 1f, 1.6f, 0f),
            (0..6).map { lyricVeilRadius(it, 3, true) })
        assertEquals(0f, lyricVeilRadius(1, 0, false))
        assertEquals(0f, lyricVeilRadius(1, -1, true))
    }

    @Test
    fun studioDoesNotInventTimestampsForUnsyncedText() {
        val lyrics = LyricsResult.EMPTY.copy(
            lines = listOf(line(0L, "Hola"), line(61_270L, "Ciacco")),
        )
        assertEquals("Hola\nCiacco", reconstructLrc(lyrics))
        assertEquals("Texto original", reconstructLrc(lyrics.copy(text = "Texto original")))
        assertEquals("[00:00.00]Hola\n[01:01.27]Ciacco", reconstructLrc(lyrics.copy(isSynced = true)))
    }
}
