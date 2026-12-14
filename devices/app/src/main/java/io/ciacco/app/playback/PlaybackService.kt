package io.ciacco.app.playback

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import io.ciacco.app.CiaccoApplication
import io.ciacco.app.MainActivity
import io.ciacco.app.core.CoreRepository
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * Hosts the Media3 session over [CiaccoPlayer] so Android draws the media
 * notification and lockscreen controls without a second audio pipeline.
 * Core audio uses Oboe directly, so this service also owns audio focus and the
 * headphone-unplug pause.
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
        repository = (application as CiaccoApplication).container.repository
        player = CiaccoPlayer(Looper.getMainLooper(), repository)
        session = MediaSession.Builder(this, player)
            .setSessionActivity(openAppIntent())
            .setId("ciacco")
            .build()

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
        repository.refreshQueue()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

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
        session?.release()
        session = null
        player.release()
        runCatching { unregisterReceiver(noisyReceiver) }
        abandonFocus()
        scope.cancel()
        super.onDestroy()
    }
}
