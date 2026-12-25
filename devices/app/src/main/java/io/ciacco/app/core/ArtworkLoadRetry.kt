package io.ciacco.app.core

import kotlinx.coroutines.delay

/**
 * One cancellation-aware retry for an active renderer that got a transient
 * native cache miss. Wait past the core's two-second failure cooldown.
 */
internal suspend fun <T : Any> retryMissingArtwork(
    resolve: suspend () -> T?,
    waitForCooldown: suspend () -> Unit = { delay(2_200L) },
): T? = resolve() ?: run {
    waitForCooldown()
    resolve()
}
