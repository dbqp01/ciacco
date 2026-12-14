package io.ciacco.app.playback

import android.os.Looper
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
import io.ciacco.app.core.QueueItem

/**
 * Media3 façade over the Rust player. It never decodes audio: every command is
 * forwarded to `ciacco-core`, and the core's `PlayerSnapshot` is the only state
 * Media3 renders in the notification / lockscreen.
 */
@UnstableApi
class CiaccoPlayer(
    looper: Looper,
    private val repository: CoreRepository,
) : SimpleBasePlayer(looper) {
    @Volatile private var snapshot: PlayerSnapshot = repository.player.value
    // Retain the occurrence identifiers that correspond to Media3's last timeline.
    private var presentedQueue: List<QueueItem> = emptyList()

    fun update(next: PlayerSnapshot) {
        snapshot = next
        invalidateState()
    }

    fun invalidate() {
        invalidateState()
    }

    override fun getState(): State {
        val current = snapshot
        val queue = repository.queue.value
        presentedQueue = queue
        val playlist = if (queue.isEmpty() && current.trackId != null) {
            listOf(singleItem(current))
        } else {
            queue.mapIndexed { index, item ->
                mediaItem(
                    item.entryId?.let { "queue:$it" } ?: "queue:$index:${item.trackId}",
                    item.trackId,
                    item.title,
                    item.artist,
                    item.album,
                    item.durationMs,
                )
            }
        }
        val index = if (playlist.isEmpty()) {
            C.INDEX_UNSET
        } else {
            current.queueIndex.coerceIn(0, playlist.lastIndex)
        }
        val position = when {
            playlist.isEmpty() -> C.TIME_UNSET
            current.durationMs > 0 -> current.positionMs.coerceIn(0, current.durationMs)
            else -> current.positionMs.coerceAtLeast(0)
        }
        val builder = State.Builder()
            .setAvailableCommands(COMMANDS)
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
            .setContentPositionMs(position)
            .setContentBufferedPositionMs(SimpleBasePlayer.PositionSupplier.getConstant(position))
            .setPlaylistMetadata(
                MediaMetadata.Builder()
                    .setTitle("Ciacco")
                    .setIsBrowsable(false)
                    .setIsPlayable(false)
                    .build(),
            )
        return builder.build()
    }

    private fun singleItem(current: PlayerSnapshot): MediaItemData =
        mediaItem(
            "single:${current.trackId}",
            current.trackId ?: 0L,
            current.title,
            current.artist,
            current.album,
            current.durationMs,
        )

    private fun mediaItem(
        uid: Any,
        trackId: Long,
        title: String,
        artist: String,
        album: String,
        durationMs: Long,
    ): MediaItemData {
        val metadata = MediaMetadata.Builder()
            .setTitle(title)
            .setArtist(artist)
            .setAlbumTitle(album)
            .setIsBrowsable(false)
            .setIsPlayable(true)
            .build()
        return MediaItemData.Builder(uid)
            .setMediaItem(MediaItem.Builder().setMediaId(trackId.toString()).build())
            .setMediaMetadata(metadata)
            .setDurationUs(if (durationMs > 0) durationMs * 1000 else C.TIME_UNSET)
            .setIsSeekable(true)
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

    override fun handleRelease(): ListenableFuture<*> = Futures.immediateVoidFuture()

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
                val current = snapshot.queueIndex
                if (mediaItemIndex != C.INDEX_UNSET && mediaItemIndex != current &&
                    mediaItemIndex in queue.indices
                ) {
                    repository.playQueueIndex(mediaItemIndex, queue[mediaItemIndex].entryId)
                } else if (positionMs != C.TIME_UNSET) {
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
                Player.COMMAND_GET_VOLUME,
                Player.COMMAND_SET_VOLUME,
            )
            .build()
    }
}
