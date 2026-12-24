package io.ciacco.app.playback

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import io.ciacco.app.CiaccoApplication
import io.ciacco.app.MainActivity
import io.ciacco.app.R
import io.ciacco.app.core.CoreRepository
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/**
 * Hosts the Media3 session over [CiaccoPlayer] so Android draws the media
 * notification, lockscreen controls, and Xiaomi HyperOS Dynamic Island without
 * a second audio pipeline. Core audio uses Oboe directly, so this service
 * also owns audio focus and the headphone-unplug pause.
 */
@UnstableApi
class PlaybackService : MediaSessionService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private lateinit var repository: CoreRepository
    private lateinit var player: CiaccoPlayer
    private var session: MediaSession? = null
    private lateinit var audioManager: AudioManager
    private lateinit var focusRequest: AudioFocusRequest
    private var hasFocus = false
    private var resumeOnGain = false

    private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
        when (change) {
            AudioManager.AUDIOFOCUS_GAIN -> {
                hasFocus = true
                if (resumeOnGain) {
                    resumeOnGain = false
                    repository.resume()
                }
            }
            AudioManager.AUDIOFOCUS_LOSS -> {
                hasFocus = false
                resumeOnGain = false
                repository.pause()
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK,
            -> {
                hasFocus = false
                resumeOnGain = repository.player.value.playing
                repository.pause()
            }
        }
    }

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                resumeOnGain = false
                repository.pause()
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        ensurePlaybackChannel()
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider.Builder(this)
                .setChannelId(CHANNEL_PLAYBACK)
                .setChannelName(R.string.notif_channel_playback)
                .setNotificationId(NOTIFICATION_ID)
                .build()
                .apply {
                    setSmallIcon(R.drawable.ic_stat_ciacco)
                },
        )

        repository = (application as CiaccoApplication).container.repository
        player = CiaccoPlayer(Looper.getMainLooper(), repository, scope)
        val builtSession = MediaSession.Builder(this, player)
            .setSessionActivity(openAppIntent())
            .setId("ciacco")
            .build()
        session = builtSession
        addSession(builtSession)

        audioManager = getSystemService(AudioManager::class.java)
        focusRequest = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                android.media.AudioAttributes.Builder()
                    .setUsage(android.media.AudioAttributes.USAGE_MEDIA)
                    .setContentType(android.media.AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build(),
            )
            .setWillPauseWhenDucked(true)
            .setOnAudioFocusChangeListener(focusListener, Handler(Looper.getMainLooper()))
            .build()

        ContextCompat.registerReceiver(
            this,
            noisyReceiver,
            IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )

        scope.launch {
            repository.player.collect { snapshot ->
                player.update(snapshot)
                if (snapshot.playing && !hasFocus) {
                    requestFocus()
                } else if (!snapshot.playing && !resumeOnGain) {
                    abandonFocus()
                }
            }
        }
        scope.launch {
            repository.queue.collect { player.invalidate() }
        }
        // Keep the system progress bar synced against real core playback if the
        // extrapolated clock ever drifts during buffering or output stalls.
        scope.launch {
            repository.player
                .map { it.playing }
                .distinctUntilChanged()
                .collectLatest { isPlaying ->
                    if (!isPlaying) return@collectLatest
                    while (isActive) {
                        delay(POSITION_SYNC_INTERVAL_MS)
                        val progress = repository.readProgress() ?: continue
                        player.updatePosition(
                            positionMs = progress.positionMs,
                            durationMs = progress.durationMs,
                            isPlaying = progress.isPlaying,
                        )
                    }
                }
        }
        repository.refreshQueue()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

    override fun onUpdateNotification(session: MediaSession, startInForegroundRequired: Boolean) {
        try {
            super.onUpdateNotification(session, startInForegroundRequired)
        } catch (t: Throwable) {
            Log.w(TAG, "onUpdateNotification failed (fg=$startInForegroundRequired)", t)
        }
    }

    private fun ensurePlaybackChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(
            CHANNEL_PLAYBACK,
            getString(R.string.notif_channel_playback),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            setShowBadge(false)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        manager.createNotificationChannel(channel)
    }

    private fun requestFocus() {
        val result = audioManager.requestAudioFocus(focusRequest)
        hasFocus = result == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        if (!hasFocus) repository.pause()
    }

    private fun abandonFocus() {
        if (!hasFocus) return
        audioManager.abandonAudioFocusRequest(focusRequest)
        hasFocus = false
    }

    private fun openAppIntent(): PendingIntent = PendingIntent.getActivity(
        this,
        0,
        Intent(this, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    override fun onTaskRemoved(rootIntent: Intent?) {
        // Music keeps playing when the task is swiped away; the media session
        // stays foreground. Paused sessions release the service as usual.
        if (!repository.player.value.playing) stopSelf()
    }

    override fun onDestroy() {
        session?.let {
            removeSession(it)
            it.release()
        }
        session = null
        player.release()
        runCatching { unregisterReceiver(noisyReceiver) }
        abandonFocus()
        scope.cancel()
        super.onDestroy()
    }

    private companion object {
        const val TAG = "PlaybackService"
        const val CHANNEL_PLAYBACK = "playback"
        const val NOTIFICATION_ID = 1001
        const val POSITION_SYNC_INTERVAL_MS = 5_000L
    }
}
