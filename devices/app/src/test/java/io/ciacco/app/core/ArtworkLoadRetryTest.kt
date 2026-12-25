package io.ciacco.app.core

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ArtworkLoadRetryTest {
    @Test fun cacheHitNeverWaits() = runBlocking {
        var attempts = 0
        val path = retryMissingArtwork(
            resolve = { attempts++; "cached" },
            waitForCooldown = { error("cache hit must not wait") },
        )
        assertEquals("cached", path)
        assertEquals(1, attempts)
    }

    @Test fun missRetriesExactlyOnce() = runBlocking {
        var attempts = 0
        var waits = 0
        val path = retryMissingArtwork<String>(
            resolve = { attempts++; null },
            waitForCooldown = { waits++ },
        )
        assertNull(path)
        assertEquals(2, attempts)
        assertEquals(1, waits)
    }

    @Test fun transientMissCanRecover() = runBlocking {
        var attempts = 0
        val path = retryMissingArtwork(
            resolve = { if (++attempts == 2) "recovered" else null },
            waitForCooldown = {},
        )
        assertEquals("recovered", path)
        assertEquals(2, attempts)
    }

    @Test fun leavingRendererCancelsPendingRetry() = runBlocking {
        var attempts = 0
        val entered = CompletableDeferred<Unit>()
        val never = CompletableDeferred<Unit>()
        val job = launch {
            retryMissingArtwork<String>(
                resolve = { attempts++; null },
                waitForCooldown = {
                    entered.complete(Unit)
                    never.await()
                },
            )
        }
        entered.await()
        job.cancelAndJoin()
        assertEquals(1, attempts)
    }
}
