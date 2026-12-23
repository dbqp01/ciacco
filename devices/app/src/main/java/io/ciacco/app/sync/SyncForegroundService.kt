package io.ciacco.app.sync

import android.app.Notification
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import io.ciacco.app.CiaccoApplication
import io.ciacco.app.Notifications
import io.ciacco.app.R
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.core.SyncState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * Runs the long LAN mirror or a delegated desktop analysis while the UI is gone.
 * Daily runs use WorkManager's own foreground path instead.
 */
class SyncForegroundService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private lateinit var repository: CoreRepository
    private var progressJob: Job? = null

    override fun onCreate() {
        super.onCreate()
        repository = (application as CiaccoApplication).container.repository
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val action = intent?.action ?: return stopNow(startId)
        if (action == ACTION_CANCEL || action == ACTION_CANCEL_DELEGATE) {
            if (action == ACTION_CANCEL_DELEGATE) repository.cancelDelegate() else repository.cancelSync()
            return stopNow(startId)
        }

        val title = when (action) {
            ACTION_DELEGATE -> getString(R.string.notif_delegate)
            else -> getString(R.string.sync_notification_title)
        }
        val text = when (action) {
            ACTION_DELEGATE -> getString(R.string.delegate_preparing)
            else -> getString(R.string.sync_preparing)
        }
        val foreground = Notifications.build(
            this,
            title,
            text,
            ongoing = true,
            addCancelAction = true,
            cancelAction = if (action == ACTION_DELEGATE) ACTION_CANCEL_DELEGATE else ACTION_CANCEL,
        )
        startForegroundCompat(NOTIFICATION_ID, foreground)

        when (action) {
            ACTION_SYNC -> scope.launch { runSync(startId) }
            ACTION_DELEGATE -> {
                val kind = intent.getStringExtra(EXTRA_KIND) ?: "align"
                val trackId = intent.getLongExtra(EXTRA_TRACK_ID, -1L)
                val trackTitle = intent.getStringExtra(EXTRA_TITLE).orEmpty()
                if (trackId < 0) return stopNow(startId)
                scope.launch { runDelegation(kind, trackId, trackTitle, startId) }
            }
            else -> return stopNow(startId)
        }
        return START_NOT_STICKY
    }

    private suspend fun runSync(startId: Int) {
        progressJob = scope.launch {
            repository.syncState.collect { state ->
                if (state is SyncState.Running) {
                    updateNotification(
                        getString(
                            R.string.sync_running,
                            state.current.toInt().coerceAtLeast(0),
                            state.total.toInt().coerceAtLeast(0),
                        ),
                    )
                }
            }
        }
        val result = repository.syncNow()
        progressJob?.cancel()
        val summary = result.getOrNull()
        val text = if (summary != null) {
            getString(R.string.sync_done, summary.copied, summary.skipped, summary.deleted)
        } else {
            getString(
                R.string.notif_sync_failed,
                result.exceptionOrNull()?.message ?: getString(R.string.sync_cancelled),
            )
        }
        // Post the summary under a different id: stopForeground(REMOVE) would
        // otherwise delete it along with the progress notification.
        Notifications.post(this, FINAL_NOTIFICATION_ID, getString(R.string.sync_notification_title), text)
        finish(startId)
    }

    private suspend fun runDelegation(kind: String, trackId: Long, trackTitle: String, startId: Int) {
        val result = repository.delegateTrack(kind, trackId, trackTitle)
        val text = result.fold(
            onSuccess = { getString(R.string.sync_delegate_done) },
            onFailure = { getString(R.string.error_generic, it.message ?: it.javaClass.simpleName) },
        )
        Notifications.post(this, FINAL_NOTIFICATION_ID, getString(R.string.notif_delegate), text)
        finish(startId)
    }

    // Android 15 stops a dataSync foreground service after its daily budget;
    // stop cleanly and tell the user instead of being killed mid-mirror.
    override fun onTimeout(startId: Int, fgsType: Int) {
        repository.cancelSync()
        repository.cancelDelegate()
        progressJob?.cancel()
        scope.cancel()
        Notifications.post(
            this,
            FINAL_NOTIFICATION_ID,
            getString(R.string.sync_notification_title),
            getString(R.string.notif_sync_failed, getString(R.string.sync_cancelled)),
        )
        stopNow(startId)
    }

    private fun updateNotification(text: String) {
        val updated = Notifications.build(
            this,
            getString(R.string.sync_notification_title),
            text,
            ongoing = true,
            addCancelAction = true,
        )
        getSystemService(android.app.NotificationManager::class.java).notify(NOTIFICATION_ID, updated)
    }

    private fun finish(startId: Int) {
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelfResult(startId)
    }

    private fun stopNow(startId: Int): Int {
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelfResult(startId)
        return START_NOT_STICKY
    }

    private fun startForegroundCompat(id: Int, notification: Notification) {
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
        } else {
            0
        }
        ServiceCompat.startForeground(this, id, notification, type)
    }

    override fun onDestroy() {
        progressJob?.cancel()
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        const val ACTION_SYNC = "io.ciacco.app.action.SYNC"
        const val ACTION_DELEGATE = "io.ciacco.app.action.DELEGATE"
        const val ACTION_CANCEL = "io.ciacco.app.action.CANCEL_SYNC"
        const val ACTION_CANCEL_DELEGATE = "io.ciacco.app.action.CANCEL_DELEGATE"
        const val EXTRA_KIND = "kind"
        const val EXTRA_TRACK_ID = "trackId"
        const val EXTRA_TITLE = "title"
        private const val NOTIFICATION_ID = 2100
        private const val FINAL_NOTIFICATION_ID = 2101

        fun startSync(context: Context) {
            ContextCompat.startForegroundService(
                context,
                Intent(context, SyncForegroundService::class.java).setAction(ACTION_SYNC),
            )
        }

        fun delegate(context: Context, kind: String, trackId: Long, trackTitle: String) {
            ContextCompat.startForegroundService(
                context,
                Intent(context, SyncForegroundService::class.java)
                    .setAction(ACTION_DELEGATE)
                    .putExtra(EXTRA_KIND, kind)
                    .putExtra(EXTRA_TRACK_ID, trackId)
                    .putExtra(EXTRA_TITLE, trackTitle),
            )
        }
    }
}
