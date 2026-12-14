package io.ciacco.app

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import io.ciacco.app.playback.PlaybackService
import io.ciacco.app.ui.CiaccoRoot

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val container = (application as CiaccoApplication).container
        // Starts the media session (notification/lockscreen) without forcing a
        // foreground service until playback actually starts.
        runCatching { startService(Intent(this, PlaybackService::class.java)) }
        setContent { CiaccoRoot(container) }
    }
}
