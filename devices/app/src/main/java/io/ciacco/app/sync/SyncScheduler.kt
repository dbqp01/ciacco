package io.ciacco.app.sync

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import io.ciacco.app.core.DevicePrefs
import java.util.Calendar
import java.util.concurrent.TimeUnit

/** Schedule periodic LAN sync with a one-day interval; execution depends on network and battery constraints. */
class SyncScheduler(context: Context) {
    private val appContext = context.applicationContext
    private val prefs = DevicePrefs(appContext)

    fun scheduleIfEnabled() {
        if (prefs.syncScheduleEnabled) enqueue() else cancel()
    }

    fun update(enabled: Boolean, hour: Int, minute: Int) {
        prefs.syncScheduleEnabled = enabled
        prefs.syncHour = hour
        prefs.syncMinute = minute
        if (enabled) enqueue() else cancel()
    }

    fun cancel() {
        WorkManager.getInstance(appContext).cancelUniqueWork(WORK_NAME)
    }

    private fun enqueue() {
        val now = System.currentTimeMillis()
        val next = Calendar.getInstance().apply {
            timeInMillis = now
            set(Calendar.HOUR_OF_DAY, prefs.syncHour)
            set(Calendar.MINUTE, prefs.syncMinute)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
            if (timeInMillis <= now) add(Calendar.DAY_OF_YEAR, 1)
        }
        val request = PeriodicWorkRequestBuilder<SyncWorker>(1, TimeUnit.DAYS)
            .setInitialDelay(next.timeInMillis - now, TimeUnit.MILLISECONDS)
            .setConstraints(
                Constraints.Builder()
                    .setRequiredNetworkType(NetworkType.CONNECTED)
                    .setRequiresBatteryNotLow(true)
                    .build(),
            )
            .build()
        WorkManager.getInstance(appContext).enqueueUniquePeriodicWork(
            WORK_NAME,
            ExistingPeriodicWorkPolicy.UPDATE,
            request,
        )
    }

    private companion object {
        const val WORK_NAME = "ciacco-daily-sync"
    }
}
