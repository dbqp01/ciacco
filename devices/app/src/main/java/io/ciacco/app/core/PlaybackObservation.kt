package io.ciacco.app.core

/** The native cache key is stable across bridge restarts; the original URL
 * is only a resolver input, not the request identity. */
internal class CoverPaletteRequest(
    val key: String, val artworkId: String?, val remoteSource: String?, val dark: Boolean,
) {
    override fun equals(other: Any?): Boolean =
        other is CoverPaletteRequest && key == other.key && dark == other.dark

    override fun hashCode(): Int = 31 * key.hashCode() + dark.hashCode()

    companion object {
        fun from(player: PlayerSnapshot, dark: Boolean, follow: Boolean): CoverPaletteRequest? {
            if (!follow) return null
            val key = player.activePlayback?.artworkKey ?: return null
            val artworkId = player.artworkId?.takeIf(String::isNotBlank)
            if (artworkId != null) return CoverPaletteRequest(key, artworkId, null, dark)
            return player.artworkUrl?.takeIf(String::isNotBlank)?.let { CoverPaletteRequest(key, null, it, dark) }
        }
    }
}

/** Engine wakeups carry no queue occurrence; authoritative snapshots do. */
internal fun queueNeedsRefresh(snapshot: PlayerSnapshot, rows: List<QueueItem>): Boolean {
    if (snapshot.queueLen != rows.size) return true
    val entry = snapshot.queueEntryId?.takeIf(String::isNotBlank) ?: return false
    return rows.getOrNull(snapshot.queueIndex)?.entryId != entry
}

/** One clock observation per exact remote queue occurrence; never expose its identifier. */
internal class RemoteFirstProgress {
    private var occurrence: String? = null
    private var emitted = false

    @Synchronized fun observePlayer(player: PlayerSnapshot) {
        val entry = player.activePlayback?.takeIf { it.remoteSource != null }?.entryId
        if (entry != occurrence) {
            occurrence = entry
            emitted = false
        }
    }

    @Synchronized fun shouldEmit(progress: ProgressSnapshot, player: PlayerSnapshot): Boolean {
        observePlayer(player)
        if (occurrence == null || emitted || !player.playing || !progress.isPlaying || progress.positionMs <= 0L ||
            !progressMatchesPlayer(progress, player)
        ) return false
        emitted = true
        return true
    }
}
