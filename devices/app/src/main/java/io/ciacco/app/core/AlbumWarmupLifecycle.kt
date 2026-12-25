package io.ciacco.app.core

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.util.concurrent.atomic.AtomicLong
import kotlin.coroutines.resume

/** Ownership of a reserved native warmup token stays with the callbacks. */
internal data class AlbumWarmupWork(
    val finish: () -> Unit,
    val cancel: () -> Unit,
)

/**
 * Only the brief native reservation is serialized, never the blocking warmup.
 * The sequence is assigned before workers dispatch, so an older navigation
 * cannot replace a newer target even when IO workers arrive out of order.
 */
internal class AlbumWarmupReservations {
    private val sequence = AtomicLong()
    private val mutex = Mutex()

    fun next(): Long = sequence.incrementAndGet()
    fun isCurrent(generation: Long): Boolean = sequence.get() == generation

    suspend fun reserve(
        generation: Long,
        active: () -> Boolean,
        begin: suspend () -> AlbumWarmupWork,
    ): AlbumWarmupWork? = mutex.withLock {
        if (isCurrent(generation) && active()) begin() else null
    }
}

/**
 * A synchronous FFI worker cannot observe Kotlin cancellation on its own.
 * Signal its native cancellation on a separate worker rather than waiting for
 * the blocking finish call. The callbacks only retain this reservation.
 */
internal suspend fun runAlbumWarmup(
    workerScope: CoroutineScope,
    reservations: AlbumWarmupReservations,
    begin: suspend () -> AlbumWarmupWork,
) {
    val generation = reservations.next()
    suspendCancellableCoroutine<Unit> { continuation ->
        workerScope.launch {
            try {
                val work = reservations.reserve(generation, { continuation.isActive }, begin)
                    ?: return@launch
                continuation.invokeOnCancellation {
                    workerScope.launch { runCatching { work.cancel() } }
                }
                if (!continuation.isActive) return@launch
                if (!reservations.isCurrent(generation)) {
                    work.cancel()
                    return@launch
                }
                work.finish()
            } catch (cancelled: CancellationException) {
                continuation.cancel(cancelled)
                throw cancelled
            } catch (_: Exception) {
                // Advisory only; explicit Play follows the ordinary native path.
            } finally {
                if (continuation.isActive) continuation.resume(Unit)
            }
        }
    }
}
