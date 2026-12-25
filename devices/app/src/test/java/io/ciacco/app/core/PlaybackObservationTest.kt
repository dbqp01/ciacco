package io.ciacco.app.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PlaybackObservationTest {
    private fun playing(entry: String): PlayerSnapshot {
        val source = PlaybackRecording.Remote("fixture", "track")
        return PlayerSnapshot.IDLE.copy(
            trackId = 0L, queueEntryId = entry, playing = true,
            activePlayback = ActivePlayback(entry, source, LyricsTarget(entry, source), null),
        )
    }

    private fun progress(entry: String, position: Long = 250, playing: Boolean = true): ProgressSnapshot =
        ProgressSnapshot.IDLE.copy(trackId = 0L, queueEntryId = entry, positionMs = position, isPlaying = playing)

    @Test fun firstProgressRequiresExactRemoteOccurrenceAndPositiveClock() {
        val tracker = RemoteFirstProgress()
        val a = playing("a")
        assertFalse(tracker.shouldEmit(progress("old"), a))
        assertFalse(tracker.shouldEmit(progress("a", 0), a))
        assertFalse(tracker.shouldEmit(progress("a", playing = false), a))
        assertTrue(tracker.shouldEmit(progress("a"), a))
        assertFalse(tracker.shouldEmit(progress("a", 1000), a))
        val b = playing("b")
        tracker.observePlayer(b)
        assertFalse(tracker.shouldEmit(progress("a"), b))
        assertTrue(tracker.shouldEmit(progress("b"), b))
        tracker.observePlayer(PlayerSnapshot.IDLE)
        assertTrue(tracker.shouldEmit(progress("a"), a))
    }

    @Test fun coverRequestsPassOpaqueSourceAndThemeButPreferLocalArt() {
        val playing = playing("a")
        val source = playing.copy(
            artworkUrl = "http://127.0.0.1:41033/v1/artwork/a1234567890abcdef?v=2",
            activePlayback = playing.activePlayback?.copy(artworkKey = "stable-hash"),
        )
        val expected = CoverPaletteRequest("stable-hash", null, source.artworkUrl, true)
        assertEquals(expected, CoverPaletteRequest.from(source, true, true))
        assertEquals(expected, CoverPaletteRequest.from(source.copy(artworkUrl = source.artworkUrl?.replace("41033", "41999")), true, true))
        assertNotEquals(expected, CoverPaletteRequest.from(source, false, true))
        val local = source.copy(artworkId = "local", activePlayback = source.activePlayback?.copy(artworkKey = "id:local"))
        assertEquals(CoverPaletteRequest("id:local", "local", null, true), CoverPaletteRequest.from(local, true, true))
        assertNull(CoverPaletteRequest.from(source.copy(artworkUrl = null), true, true))
        assertNull(CoverPaletteRequest.from(source.copy(activePlayback = null), true, true))
        assertNull(CoverPaletteRequest.from(source, true, false))
    }

    @Test fun canonicalQueueMismatchUsesOccurrenceAndLengthNotRemoteTrackId() {
        val rows = listOf("a", "b").map { QueueItem(0L, "plugin://test/$it", "", "", "", 1000, null, entryId = it) }
        assertFalse(queueNeedsRefresh(playing("b").copy(queueIndex = 1, queueLen = 2), rows))
        assertTrue(queueNeedsRefresh(playing("b").copy(queueIndex = 0, queueLen = 2), rows))
        assertTrue(queueNeedsRefresh(playing("b").copy(queueIndex = 1, queueLen = 3), rows))
        assertTrue(queueNeedsRefresh(PlayerSnapshot.IDLE, rows))
        assertFalse(queueNeedsRefresh(PlayerSnapshot.IDLE, emptyList()))
    }
}
