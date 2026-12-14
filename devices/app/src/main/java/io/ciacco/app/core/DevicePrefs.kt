package io.ciacco.app.core

import android.content.Context

/**
 * Preferences that intentionally stay on this device and never enter the LAN
 * mirror (sync schedule, lyrics text size, last update check).
 */
class DevicePrefs(context: Context) {
    private val prefs = context.getSharedPreferences("ciacco-device", Context.MODE_PRIVATE)

    var syncScheduleEnabled: Boolean
        get() = prefs.getBoolean("sync.schedule.enabled", false)
        set(value) = prefs.edit().putBoolean("sync.schedule.enabled", value).apply()

    var syncHour: Int
        get() = prefs.getInt("sync.schedule.hour", 4)
        set(value) = prefs.edit().putInt("sync.schedule.hour", value.coerceIn(0, 23)).apply()

    var syncMinute: Int
        get() = prefs.getInt("sync.schedule.minute", 0)
        set(value) = prefs.edit().putInt("sync.schedule.minute", value.coerceIn(0, 59)).apply()

    var lyricsFontSp: Int
        get() = prefs.getInt("lyrics.font.sp", 22)
        set(value) = prefs.edit().putInt("lyrics.font.sp", value.coerceIn(16, 40)).apply()

    var lyricsHighContrast: Boolean
        get() = prefs.getBoolean("lyrics.high.contrast", false)
        set(value) = prefs.edit().putBoolean("lyrics.high.contrast", value).apply()

    var lastSyncAt: Long
        get() = prefs.getLong("sync.last.at", 0L)
        set(value) = prefs.edit().putLong("sync.last.at", value).apply()

    var lastSyncError: String?
        get() = prefs.getString("sync.last.error", null)
        set(value) = prefs.edit().putString("sync.last.error", value).apply()

    var lastUpdateCheckAt: Long
        get() = prefs.getLong("update.last.check", 0L)
        set(value) = prefs.edit().putLong("update.last.check", value).apply()
}
