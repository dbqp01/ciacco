package io.ciacco.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat

/**
 * Sync/delegation notifications. Playback notifications are owned by Media3's
 * `MediaSessionService` and share the media session with the lockscreen.
 */
object Notifications {
    const val CHANNEL_SYNC = "sync"

    fun ensureChannels(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = context.getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(
            CHANNEL_SYNC,
            context.getString(R.string.notif_channel_sync),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = context.getString(R.string.notif_channel_sync_desc)
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }

    fun build(
        context: Context,
        title: String,
        text: String,
        ongoing: Boolean,
        addCancelAction: Boolean = false,
        cancelAction: String? = null,
    ): Notification {
        val open = PendingIntent.getActivity(
            context,
            0,
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val builder = NotificationCompat.Builder(context, CHANNEL_SYNC)
            .setSmallIcon(R.drawable.ic_stat_ciacco)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(open)
            .setOngoing(ongoing)
            .setOnlyAlertOnce(ongoing)
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setProgress(0, 0, ongoing)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
        if (addCancelAction) {
            val action = cancelAction ?: io.ciacco.app.sync.SyncForegroundService.ACTION_CANCEL
            val requestCode =
                if (action == io.ciacco.app.sync.SyncForegroundService.ACTION_CANCEL_DELEGATE) 2 else 1
            val cancel = PendingIntent.getService(
                context,
                requestCode,
                Intent(context, io.ciacco.app.sync.SyncForegroundService::class.java)
                    .setAction(action),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            val label = if (action == io.ciacco.app.sync.SyncForegroundService.ACTION_CANCEL_DELEGATE) {
                R.string.action_cancel_delegate
            } else {
                R.string.action_cancel_sync
            }
            builder.addAction(0, context.getString(label), cancel)
        }
        return builder.build()
    }

    fun post(context: Context, id: Int, title: String, text: String) {
        context.getSystemService(NotificationManager::class.java)
            .notify(id, build(context, title, text, ongoing = false))
    }
}
