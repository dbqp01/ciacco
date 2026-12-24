package io.ciacco.app

import android.content.ComponentName
import android.os.Bundle
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.core.content.ContextCompat
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import io.ciacco.app.playback.PlaybackService
import io.ciacco.app.ui.CiaccoRoot

class MainActivity : ComponentActivity() {
    private var mediaControllerFuture: ListenableFuture<MediaController>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val container = (application as CiaccoApplication).container
        connectMediaController()
        setContent { CiaccoRoot(container) }
    }

    /**
     * Binds a Media3 controller to [PlaybackService] so the MediaSessionService
     * stays active and promotes the system media notification / HyperOS Dynamic
     * Island foreground service as soon as playback starts.
     */
    private fun connectMediaController() {
        val token = SessionToken(
            applicationContext,
            ComponentName(applicationContext, PlaybackService::class.java),
        )
        val future = MediaController.Builder(applicationContext, token).buildAsync()
        mediaControllerFuture = future
        future.addListener(
            {
                runCatching {
                    val controller = future.get()
                    if (isDestroyed || isFinishing) {
                        MediaController.releaseFuture(future)
                        return@runCatching
                    }
                    // Reading state ensures the binder subscription is active.
                    controller.playbackState
                }.onFailure { err ->
                    Log.w(TAG, "Failed to connect MediaController to PlaybackService", err)
                }
            },
            ContextCompat.getMainExecutor(this),
        )
    }

    override fun onDestroy() {
        mediaControllerFuture?.let { MediaController.releaseFuture(it) }
        mediaControllerFuture = null
        super.onDestroy()
    }

    private companion object {
        const val TAG = "MainActivity"
    }
}
