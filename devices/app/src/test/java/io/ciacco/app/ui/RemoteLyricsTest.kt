package io.ciacco.app.ui

import io.ciacco.app.core.LyricsLine
import io.ciacco.app.core.LyricWord
import io.ciacco.app.core.PlayerSnapshot
import io.ciacco.app.core.PluginLyricDocumentUi
import io.ciacco.app.core.PlaybackRecording
import io.ciacco.app.core.parsePlayerSnapshot
import io.ciacco.app.ui.screens.asLyricsResult
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RemoteLyricsTest {
    private fun remote(entry: String, remoteId: String): PlayerSnapshot = parsePlayerSnapshot(
        """{"trackId":0,"queueEntryId":"$entry","activePlayback":{"entryId":"$entry","recording":{"kind":"remote","providerId":"fixture","remoteId":"$remoteId"},"lyricsTarget":{"key":"$entry:$remoteId","recording":{"kind":"remote","providerId":"fixture","remoteId":"$remoteId"}},"artworkKey":"stable"}}"""
    )

    @Test
    fun idleAndEngineOnlyEventsDoNotInventLyricsTargets() {
        assertNull(PlayerSnapshot.IDLE.activePlayback)
        assertNull(parsePlayerSnapshot("""{"trackId":27,"queueEntryId":"a"}""").activePlayback)
        assertNull(parsePlayerSnapshot("""{"trackId":0,"queueEntryId":"a"}""").activePlayback)
    }

    @Test
    fun remoteProjectionParsesExactOccurrenceWithoutQueue() {
        val a = remote("entry-a", "RemoteA")
        val b = remote("entry-b", "RemoteB")
        assertEquals(PlaybackRecording.Remote("fixture", "RemoteB"), b.activePlayback?.lyricsTarget?.recording)
        assertNotEquals(a.activePlayback?.lyricsTarget?.key, b.activePlayback?.lyricsTarget?.key)
    }

    @Test
    fun sameRecordingInDifferentOccurrencesUsesCoreKeysAndInvalidWireFailsClosed() {
        val a = remote("occurrence-a", "SameTrack")
        val b = remote("occurrence-b", "SameTrack")
        assertNotEquals(a.activePlayback?.lyricsTarget?.key, b.activePlayback?.lyricsTarget?.key)
        assertNull(parsePlayerSnapshot(
            """{"trackId":0,"queueEntryId":"new","activePlayback":{"entryId":"old","recording":{"kind":"remote","providerId":"fixture","remoteId":"id"},"lyricsTarget":{"key":"old","recording":{"kind":"remote","providerId":"fixture","remoteId":"id"}}}}"""
        ).activePlayback)
    }

    @Test
    fun promotedCopyUsesLocalLyricsWhilePreservingRemoteRecording() {
        val snapshot = parsePlayerSnapshot(
            """{"trackId":29,"queueEntryId":"a","activePlayback":{"entryId":"a","recording":{"kind":"remote","providerId":"fixture","remoteId":"id"},"lyricsTarget":{"key":"a:local:29","recording":{"kind":"local","trackId":29}},"artworkKey":"id:cover"}}"""
        )
        assertEquals("fixture" to "id", snapshot.activePlayback?.remoteRecording)
        assertNull(snapshot.activePlayback?.remoteSource)
        assertEquals(PlaybackRecording.Local(29), snapshot.activePlayback?.lyricsTarget?.recording)
    }

    @Test
    fun providerDocumentKeepsOnlySuppliedTimingWithoutCreatingLocalLrc() {
        val word = LyricWord(300L, 540L, "Fixture")
        val line = LyricsLine(300L, "Fixture", listOf(word))
        val document = PluginLyricDocumentUi(
            text = "Fixture",
            footer = "Source fixture",
            lines = listOf(line),
            isSynced = true,
            hasWordTiming = true,
        )
        val result = document.asLyricsResult()
        assertEquals("plugin", result.source)
        assertEquals(document.text, result.text)
        assertEquals(document.lines, result.lines)
        assertTrue(result.isSynced)
        assertTrue(result.hasWordTiming)
        assertFalse(result.createdLyrics)
        assertNull(result.savedLrcPath)
        assertNull(result.alignmentQuality)

        val plain = document.copy(lines = emptyList(), isSynced = false, hasWordTiming = false).asLyricsResult()
        assertEquals("Fixture", plain.text)
        assertTrue(plain.lines.isEmpty())
        assertFalse(plain.isSynced)
        assertFalse(plain.hasWordTiming)
    }
}
