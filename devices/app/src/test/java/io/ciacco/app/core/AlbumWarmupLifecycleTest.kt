package io.ciacco.app.core

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

class AlbumWarmupLifecycleTest {
    @Test
    fun cancellationReachesNativeWhileFinishIsBlocked() = runBlocking {
        val workerScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val entered = CompletableDeferred<Unit>()
        val cancelled = CompletableDeferred<Unit>()
        val release = CountDownLatch(1)
        try {
            val request = launch {
                runAlbumWarmup(workerScope, AlbumWarmupReservations()) {
                    AlbumWarmupWork(
                        finish = {
                            entered.complete(Unit)
                            release.await(8, TimeUnit.SECONDS)
                        },
                        cancel = { cancelled.complete(Unit) },
                    )
                }
            }
            withTimeout(3_000) { entered.await() }
            request.cancelAndJoin()
            // Do not release finish until cancellation has reached the native
            // worker; otherwise this can pass with only coroutine cancellation.
            withTimeout(3_000) { cancelled.await() }
        } finally {
            release.countDown()
            workerScope.cancel()
        }
    }

    @Test
    fun cancellationDuringReservationCancelsWithoutStartingFinish() = runBlocking {
        val workerScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val reserving = CompletableDeferred<Unit>()
        val allowReservation = CompletableDeferred<Unit>()
        val cancelled = CompletableDeferred<Unit>()
        val started = AtomicBoolean(false)
        try {
            val request = launch {
                runAlbumWarmup(workerScope, AlbumWarmupReservations()) {
                    reserving.complete(Unit)
                    allowReservation.await()
                    AlbumWarmupWork(
                        finish = { started.set(true) },
                        cancel = { cancelled.complete(Unit) },
                    )
                }
            }
            withTimeout(3_000) { reserving.await() }
            request.cancelAndJoin()
            allowReservation.complete(Unit)
            withTimeout(3_000) { cancelled.await() }
            assertFalse(started.get())
        } finally {
            workerScope.cancel()
        }
    }

    @Test
    fun lateOldReservationCannotInvalidateNewScreenWarmup() = runBlocking {
        val workerScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val reservations = AlbumWarmupReservations()
        val oldReserving = CompletableDeferred<Unit>()
        val allowOld = CompletableDeferred<Unit>()
        val oldCancelled = CompletableDeferred<Unit>()
        val newFinished = CompletableDeferred<Unit>()
        val oldFinished = AtomicBoolean(false)
        val nativeCurrent = AtomicLong(0)
        try {
            val oldScreen = launch {
                runAlbumWarmup(workerScope, reservations) {
                    oldReserving.complete(Unit)
                    allowOld.await()
                    nativeCurrent.set(1)
                    AlbumWarmupWork(
                        finish = { oldFinished.set(true) },
                        cancel = {
                            nativeCurrent.compareAndSet(1, 0)
                            oldCancelled.complete(Unit)
                        },
                    )
                }
            }
            withTimeout(3_000) { oldReserving.await() }
            oldScreen.cancelAndJoin()
            // Assign the newer intent synchronously before old begin can return.
            val newScreen = launch(start = CoroutineStart.UNDISPATCHED) {
                runAlbumWarmup(workerScope, reservations) {
                    nativeCurrent.set(2)
                    AlbumWarmupWork(
                        finish = { newFinished.complete(Unit) },
                        cancel = { nativeCurrent.compareAndSet(2, 0) },
                    )
                }
            }
            allowOld.complete(Unit)
            withTimeout(3_000) {
                oldCancelled.await()
                newFinished.await()
                newScreen.join()
            }
            assertEquals(2L, nativeCurrent.get())
            assertFalse(oldFinished.get())
        } finally {
            workerScope.cancel()
        }
    }

    @Test
    fun completedWarmupDoesNotCancelReservation() = runBlocking {
        val workerScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val cancelled = AtomicBoolean(false)
        try {
            withTimeout(3_000) {
                runAlbumWarmup(workerScope, AlbumWarmupReservations()) {
                    AlbumWarmupWork(
                        finish = {},
                        cancel = { cancelled.set(true) },
                    )
                }
            }
            assertFalse(cancelled.get())
        } finally {
            workerScope.cancel()
        }
    }
}
