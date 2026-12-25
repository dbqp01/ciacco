package io.ciacco.app.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RemotePlaybackIdentityTest {
    private fun remote(entry: String, id: String = entry) = QueueItem(
        trackId = 0L,
        path = "plugin://test/$id",
        title = "Synthetic",
        artist = "Fixture",
        album = "Fixture album",
        durationMs = 1_000L,
        artworkId = null,
        entryId = entry,
    )

    @Test fun zeroIdNeverFallsBackToAnotherRemoteRow() {
        val queue = listOf(remote("first"), remote("second"))
        val missing = PlayerSnapshot.IDLE.copy(trackId = 0L, queueIndex = 0)
        assertNull(currentQueueItem(missing, queue))
        val stale = missing.copy(queueEntryId = "deleted")
        assertNull(currentQueueItem(stale, queue))
        assertEquals(queue[1], currentQueueItem(stale.copy(queueEntryId = "second"), queue))
    }

    @Test fun repeatedRemoteRecordingStillHasDistinctOccurrences() {
        val a = remote("one", "recording")
        val b = remote("two", "recording")
        val state = PlayerSnapshot.IDLE.copy(trackId = 0, queueIndex = 0, queueEntryId = "two")
        assertEquals(b, currentQueueItem(state, listOf(a, b)))
        assertEquals(0, matchingQueueIndex(state, listOf(b, a)))
        assertEquals("test" to "recording", b.remoteTrackIdentity())
        assertEquals("test" to "a/b", remote("one", "a/b").remoteTrackIdentity())
    }

    @Test fun exactEntrySurvivesVerifiedLocalSubstitution() {
        val item = remote("one")
        val state = PlayerSnapshot.IDLE.copy(trackId = 8L, queueEntryId = "one")
        assertEquals(item, currentQueueItem(state, listOf(item)))
    }

    @Test fun remoteProgressRejectsStaleZeroIdAndUnattributedTicks() {
        val active = PlayerSnapshot.IDLE.copy(trackId = 0L, queueEntryId = "new")
        val progress = ProgressSnapshot.IDLE.copy(trackId = 0L, queueEntryId = "old", positionMs = 999L)
        assertFalse(progressMatchesPlayer(progress, active))
        assertFalse(progressMatchesPlayer(progress.copy(queueEntryId = null), active))
        assertFalse(progressMatchesPlayer(progress, active.copy(queueEntryId = null)))
        assertTrue(progressMatchesPlayer(progress.copy(queueEntryId = "new"), active))
        assertFalse(progressMatchesPlayer(progress.copy(queueEntryId = "new", trackId = 8L), active))
    }

    @Test fun oldLocalSnapshotStillWorksWithoutAnOccurrenceId() {
        val item = remote("one").copy(trackId = 42L, path = "/fixture.aac")
        val player = PlayerSnapshot.IDLE.copy(trackId = 42L)
        assertEquals(item, currentQueueItem(player, listOf(item)))
        assertTrue(progressMatchesPlayer(ProgressSnapshot.IDLE.copy(trackId = 42L), player))
        assertFalse(progressMatchesPlayer(ProgressSnapshot.IDLE, player))
    }

    @Test fun remoteArtworkAndEntryIdentitySurviveWireParsing() {
        val path = "http://127.0.0.1:12345/v1/artwork/a0123456789abcdef?v=2"
        val queue = parseQueue("""[{"trackId":0,"entryId":"entry","path":"plugin://test/id","artworkUrl":"$path"}]""")
        val player = parsePlayerSnapshot("""{"trackId":0,"queueEntryId":"entry"}""")
        val progress = parseProgress("""{"trackId":0,"queueEntryId":"entry","durationMs":1000}""")
        assertEquals(path, currentQueueItem(player, queue)?.artworkUrl)
        assertTrue(progressMatchesPlayer(progress, player))
        assertNull(parsePlayerSnapshot("""{"trackId":0}""").queueEntryId)
    }
}
