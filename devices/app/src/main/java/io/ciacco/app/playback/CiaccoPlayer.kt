package io.ciacco.app.playback

import android.os.Looper
import android.os.SystemClock
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.core.LoopMode
import io.ciacco.app.core.PlayerSnapshot
import io.ciacco.app.core.ProgressSnapshot
import io.ciacco.app.core.progressMatchesPlayer
import io.ciacco.app.core.QueueItem
import io.ciacco.app.core.matchingQueueIndex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs

/**
 * Media3 façade over the Rust player. It never decodes audio: every command is
 * forwarded to `ciacco-core`, and the core's `PlayerSnapshot` is the only state
 * Media3 renders in the notification, lockscreen, and HyperOS Dynamic Island.
 */
@UnstableApi
class CiaccoPlayer(
    looper: Looper,
    private val repository: CoreRepository,
    private val scope: CoroutineScope,
) : SimpleBasePlayer(looper) {
    @Volatile private var snapshot: PlayerSnapshot = repository.player.value
    @Volatile private var positionAnchorMs: Long = snapshot.positionMs
    @Volatile private var positionAnchorElapsedMs: Long = SystemClock.elapsedRealtime()
    // Retain the occurrence identifiers that correspond to Media3's last timeline.
    private var presentedQueue: List<QueueItem> = emptyList()

    private var activeArtworkKey: String? = null
    @Volatile private var activeArtworkBytes: ByteArray? = null
    private var artworkJob: Job? = null
    private val artworkCache = object : LinkedHashMap<String, ByteArray>(8, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, ByteArray>?): Boolean =
            size > ARTWORK_CACHE_LIMIT
    }

    fun update(next: PlayerSnapshot) {
        snapshot = next
        positionAnchorMs = next.positionMs
        positionAnchorElapsedMs = SystemClock.elapsedRealtime()
        ensureArtworkLoaded(next)
        invalidateState()
    }

    fun updatePosition(progress: ProgressSnapshot) {
        if (!progressMatchesPlayer(progress, snapshot)) return
        val positionMs = progress.positionMs
        val durationMs = progress.durationMs
        val isPlaying = progress.isPlaying
        val now = SystemClock.elapsedRealtime()
        val expected = effectivePositionMs(snapshot, now)
        val drift = abs(positionMs - expected)
        if (drift >= POSITION_DRIFT_SYNC_MS || (durationMs > 0 && snapshot.durationMs != durationMs) || snapshot.playing != isPlaying) {
            snapshot = snapshot.copy(
                positionMs = positionMs,
                durationMs = if (durationMs > 0) durationMs else snapshot.durationMs,
                playing = isPlaying,
            )
            positionAnchorMs = positionMs
            positionAnchorElapsedMs = now
            invalidateState()
        }
    }

    fun invalidate() {
        invalidateState()
    }

    /** Retry an unresolved local cache path when artwork services become ready. */
    fun refreshArtwork() {
        val current = snapshot
        ensureArtworkLoaded(current, retryMissing = true)
        invalidateState()
    }

    private fun ensureArtworkLoaded(player: PlayerSnapshot, retryMissing: Boolean = false) {
        val key = player.activePlayback?.artworkKey
        val artworkId = player.artworkId
        val artworkUrl = player.artworkUrl
        if (key == null) {
            artworkJob?.cancel()
            artworkJob = null
            activeArtworkKey = null
            activeArtworkBytes = null
            return
        }
        if (key == activeArtworkKey && (!retryMissing || activeArtworkBytes != null)) return
        artworkJob?.cancel()
        activeArtworkKey = key
        val cached = artworkCache[key]
        if (cached != null) {
            activeArtworkBytes = cached
            return
        }
        // Clear previous track art immediately so SystemUI doesn't display the
        // wrong cover under the new title while decoding on IO.
        activeArtworkBytes = null
        artworkJob = scope.launch {
            val bytes = repository.artworkBytes(
                artworkId = artworkId,
                artworkUrl = artworkUrl,
                maxSizePx = ARTWORK_MAX_PX,
            )
            if (activeArtworkKey == key && bytes != null && bytes.isNotEmpty()) {
                artworkCache[key] = bytes
                activeArtworkBytes = bytes
                invalidateState()
            }
        }
    }

    private fun effectivePositionMs(current: PlayerSnapshot, nowElapsedMs: Long): Long {
        if (current.durationMs <= 0) {
            return positionAnchorMs.coerceAtLeast(0L)
        }
        val extrapolated = if (current.playing) {
            positionAnchorMs + (nowElapsedMs - positionAnchorElapsedMs).coerceAtLeast(0L)
        } else {
            positionAnchorMs
        }
        return extrapolated.coerceIn(0L, current.durationMs)
    }

    override fun getState(): State {
        val current = snapshot
        val queue = repository.queue.value
        val currentArtworkKey = current.activePlayback?.artworkKey
        val currentArtworkBytes = if (currentArtworkKey != null && currentArtworkKey == activeArtworkKey) {
            activeArtworkBytes
        } else {
            null
        }

        val matchingQueueIndex = matchingQueueIndex(current, queue)
        val useSingleItem = current.trackId != null && (queue.isEmpty() || matchingQueueIndex == C.INDEX_UNSET)

        val playlist: List<MediaItemData>
        val index: Int
        if (useSingleItem) {
            presentedQueue = emptyList()
            playlist = listOf(singleItem(current, currentArtworkBytes))
            index = 0
        } else {
            presentedQueue = queue
            index = if (queue.isEmpty()) {
                C.INDEX_UNSET
            } else {
                matchingQueueIndex.coerceIn(0, queue.lastIndex)
            }
            playlist = queue.mapIndexed { itemIndex, item ->
                // Attach artworkData only to the active item to stay well within
                // Binder transaction size limits on large queues.
                val art = if (itemIndex == index) currentArtworkBytes else null
                mediaItem(
                    uid = item.entryId?.let { "queue:$it" } ?: "queue:$itemIndex:${item.trackId}",
                    mediaId = if (item.isRemote) item.entryId?.let { "remote:$it" } ?: "remote-index:$itemIndex" else item.trackId.toString(),
                    title = if (itemIndex == index && current.title.isNotBlank()) current.title else item.title,
                    artist = if (itemIndex == index && current.artist.isNotBlank()) current.artist else item.artist,
                    album = if (itemIndex == index && current.album.isNotBlank()) current.album else item.album,
                    durationMs = if (itemIndex == index && current.durationMs > 0) current.durationMs else item.durationMs,
                    artworkData = art,
                )
            }
        }

        val position = if (playlist.isEmpty()) {
            C.TIME_UNSET
        } else {
            effectivePositionMs(current, SystemClock.elapsedRealtime())
        }
        val positionSupplier = if (playlist.isNotEmpty() && current.playing && current.durationMs > 0) {
            PositionSupplier.getExtrapolating(position, 1f)
        } else {
            PositionSupplier.getConstant(position)
        }

        return State.Builder()
            .setAvailableCommands(COMMANDS)
            .setAudioAttributes(MUSIC_AUDIO_ATTRIBUTES)
            .setPlayWhenReady(current.playing, Player.PLAYBACK_SUPPRESSION_REASON_NONE)
            .setPlaybackState(if (playlist.isEmpty()) Player.STATE_IDLE else Player.STATE_READY)
            .setIsLoading(false)
            .setRepeatMode(
                when (current.loopMode) {
                    LoopMode.OFF -> Player.REPEAT_MODE_OFF
                    LoopMode.ALL -> Player.REPEAT_MODE_ALL
                    LoopMode.ONE -> Player.REPEAT_MODE_ONE
                },
            )
            .setShuffleModeEnabled(current.shuffle)
            .setVolume(current.volume.coerceIn(0f, 1f))
            .setPlaylist(playlist)
            .setCurrentMediaItemIndex(index)
            .setContentPositionMs(positionSupplier)
            .setContentBufferedPositionMs(PositionSupplier.getConstant(position))
            .setPlaylistMetadata(
                MediaMetadata.Builder()
                    .setTitle("Ciacco")
                    .setIsBrowsable(false)
                    .setIsPlayable(false)
                    .build(),
            )
            .build()
    }

    private fun singleItem(current: PlayerSnapshot, artworkData: ByteArray?): MediaItemData =
        mediaItem(
            uid = "single:${current.queueEntryId ?: current.trackId}",
            mediaId = when (val source = current.activePlayback?.lyricsTarget?.recording) {
                is io.ciacco.app.core.PlaybackRecording.Local -> source.trackId.toString()
                is io.ciacco.app.core.PlaybackRecording.Remote -> "remote:${current.activePlayback?.entryId ?: current.queueEntryId}"
                null -> "single:${current.queueEntryId ?: "unresolved"}"
            },
            title = current.title,
            artist = current.artist,
            album = current.album,
            durationMs = current.durationMs,
            artworkData = artworkData,
        )

    private fun mediaItem(
        uid: Any,
        mediaId: String,
        title: String,
        artist: String,
        album: String,
        durationMs: Long,
        artworkData: ByteArray?,
    ): MediaItemData {
        val metadata = MediaMetadata.Builder()
            .setTitle(title)
            .setDisplayTitle(title)
            .setArtist(artist)
            .setAlbumTitle(album)
            .setAlbumArtist(artist)
            .setIsBrowsable(false)
            .setIsPlayable(true)
            .apply {
                if (durationMs > 0) setDurationMs(durationMs)
                if (artworkData != null && artworkData.isNotEmpty()) {
                    setArtworkData(artworkData, MediaMetadata.PICTURE_TYPE_FRONT_COVER)
                }
            }
            .build()
        return MediaItemData.Builder(uid)
            .setMediaItem(MediaItem.Builder().setMediaId(mediaId).build())
            .setMediaMetadata(metadata)
            .setDurationUs(if (durationMs > 0) durationMs * 1000 else C.TIME_UNSET)
            .setIsSeekable(durationMs > 0)
            .build()
    }

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
        if (playWhenReady) repository.resume() else repository.pause()
        return Futures.immediateVoidFuture()
    }

    override fun handlePrepare(): ListenableFuture<*> = Futures.immediateVoidFuture()

    override fun handleStop(): ListenableFuture<*> {
        repository.stop()
        return Futures.immediateVoidFuture()
    }

    override fun handleRelease(): ListenableFuture<*> {
        artworkJob?.cancel()
        artworkJob = null
        return Futures.immediateVoidFuture()
    }

    override fun handleSetVolume(volume: Float): ListenableFuture<*> {
        repository.setVolume(volume)
        return Futures.immediateVoidFuture()
    }

    override fun handleSetRepeatMode(repeatMode: Int): ListenableFuture<*> {
        repository.setLoop(
            when (repeatMode) {
                Player.REPEAT_MODE_ALL -> LoopMode.ALL
                Player.REPEAT_MODE_ONE -> LoopMode.ONE
                else -> LoopMode.OFF
            },
        )
        return Futures.immediateVoidFuture()
    }

    override fun handleSetShuffleModeEnabled(shuffleModeEnabled: Boolean): ListenableFuture<*> {
        repository.setShuffle(shuffleModeEnabled)
        return Futures.immediateVoidFuture()
    }

    override fun handleSeek(
        mediaItemIndex: Int,
        positionMs: Long,
        seekCommand: Int,
    ): ListenableFuture<*> {
        val queue = presentedQueue
        when (seekCommand) {
            Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM ->
                repository.next()
            Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM ->
                repository.previous()
            Player.COMMAND_SEEK_TO_MEDIA_ITEM -> {
                val requested = queue.getOrNull(mediaItemIndex)
                val currentIndex = matchingQueueIndex(snapshot, queue)
                if (requested != null && mediaItemIndex != currentIndex) {
                    repository.playQueueIndex(mediaItemIndex, requested.entryId)
                } else if (positionMs != C.TIME_UNSET &&
                    (mediaItemIndex == C.INDEX_UNSET || mediaItemIndex == currentIndex ||
                        (queue.isEmpty() && mediaItemIndex == 0))
                ) {
                    repository.seek(positionMs)
                }
            }
            else -> {
                if (positionMs != C.TIME_UNSET) {
                    repository.seek(positionMs)
                } else if (seekCommand == Player.COMMAND_SEEK_TO_DEFAULT_POSITION) {
                    repository.seek(0)
                }
            }
        }
        return Futures.immediateVoidFuture()
    }

    private companion object {
        const val ARTWORK_MAX_PX = 512
        const val ARTWORK_CACHE_LIMIT = 8
        const val POSITION_DRIFT_SYNC_MS = 1_500L

        val MUSIC_AUDIO_ATTRIBUTES: AudioAttributes = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()

        val COMMANDS: Player.Commands = Player.Commands.Builder()
            .addAll(
                Player.COMMAND_PLAY_PAUSE,
                Player.COMMAND_PREPARE,
                Player.COMMAND_STOP,
                Player.COMMAND_RELEASE,
                Player.COMMAND_SEEK_TO_DEFAULT_POSITION,
                Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM,
                Player.COMMAND_SEEK_TO_PREVIOUS,
                Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                Player.COMMAND_SEEK_TO_NEXT,
                Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                Player.COMMAND_SEEK_TO_MEDIA_ITEM,
                Player.COMMAND_SEEK_BACK,
                Player.COMMAND_SEEK_FORWARD,
                Player.COMMAND_SET_SHUFFLE_MODE,
                Player.COMMAND_SET_REPEAT_MODE,
                Player.COMMAND_GET_CURRENT_MEDIA_ITEM,
                Player.COMMAND_GET_TIMELINE,
                Player.COMMAND_GET_METADATA,
                Player.COMMAND_GET_AUDIO_ATTRIBUTES,
                Player.COMMAND_GET_VOLUME,
                Player.COMMAND_SET_VOLUME,
            )
            .build()
    }
}
