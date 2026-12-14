package io.ciacco.app.sync

import android.content.Context
import android.content.pm.ServiceInfo
import android.os.Build
import androidx.work.CoroutineWorker
import androidx.work.ForegroundInfo
import androidx.work.WorkerParameters
import io.ciacco.app.CiaccoApplication
import io.ciacco.app.Notifications
import io.ciacco.app.R

class SyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val app = applicationContext as? CiaccoApplication ?: return Result.failure()
        val repository = app.container.repository
        if (!repository.hasPairing()) return Result.success()

        val notification = Notifications.build(
            applicationContext,
            applicationContext.getString(R.string.sync_notification_title),
            applicationContext.getString(R.string.sync_preparing),
            ongoing = true,
        )
        setForeground(
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                ForegroundInfo(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
            } else {
                ForegroundInfo(NOTIFICATION_ID, notification)
            },
        )

        val result = repository.syncNow()
        val failure = result.exceptionOrNull()
        if (failure != null) {
            Notifications.post(
                applicationContext,
                NOTIFICATION_ID,
                applicationContext.getString(R.string.sync_notification_title),
                applicationContext.getString(
                    R.string.notif_sync_failed,
                    failure.message ?: failure.javaClass.simpleName,
                ),
            )
            // The core already retries each transfer with backoff. Do not stack
            // WorkManager retries on top: wait for the next scheduled run.
            return Result.failure()
        }
        val summary = result.getOrNull()
        if (summary != null) {
            Notifications.post(
                applicationContext,
                NOTIFICATION_ID,
                applicationContext.getString(R.string.sync_notification_title),
                applicationContext.getString(
                    R.string.sync_done,
                    summary.copied,
                    summary.skipped,
                    summary.deleted,
                ),
            )
        }
        return Result.success()
    }

    private companion object {
        const val NOTIFICATION_ID = 2101
    }
}
