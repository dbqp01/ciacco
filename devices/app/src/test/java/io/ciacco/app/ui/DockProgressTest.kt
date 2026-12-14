package io.ciacco.app.ui

import io.ciacco.app.core.ProgressSnapshot
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DockProgressTest {
    private fun sample(position: Long) = ProgressSnapshot.IDLE.copy(
        trackId = 17L, isPlaying = true, positionMs = position, durationMs = 1_000L,
    )

    @Test
    fun notCollectedPausedOrEmptyDoesNotPoll() = runBlocking {
        var reads = 0
        val read: suspend () -> ProgressSnapshot = { reads++; sample(500) }
        dockProgress(17L, playing = true, read)
        assertTrue(dockProgress(17L, playing = false, read).toList().isEmpty())
        assertTrue(dockProgress(null, playing = true, read).toList().isEmpty())
        assertEquals(0, reads)
    }

    @Test
    fun resumesFromFreshNativePositionWithoutWaitingForATick() = runBlocking {
        var position = 100L
        val updates = dockProgress(17L, playing = true) { sample(position) }
        assertEquals(0.1f, updates.first(), 0.001f)
        position = 900L
        assertEquals(0.9f, updates.first(), 0.001f)
        position = 1_500L
        assertEquals(1f, updates.first(), 0.001f)
    }

    @Test
    fun hidingDockCancelsPendingReadAndCannotPublishLateResult() = runBlocking {
        val started = CompletableDeferred<Unit>()
        var cancelled = false
        val received = mutableListOf<Float>()
        val job = launch {
            dockProgress(17L, playing = true) {
                started.complete(Unit)
                try {
                    awaitCancellation()
                } finally {
                    cancelled = true
                }
            }.collect { received += it }
        }
        withTimeout(2_000) { started.await() }
        job.cancelAndJoin()
        assertTrue(cancelled)
        assertTrue(received.isEmpty())
    }
}
