package io.ciacco.app

import android.app.Application
import android.content.Context
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.sync.SyncScheduler
import io.ciacco.app.update.GithubUpdater

class AppContainer(context: Context) {
    val repository = CoreRepository(context)
    val updater = GithubUpdater(context)
}

class CiaccoApplication : Application() {
    lateinit var container: AppContainer
        private set

    override fun onCreate() {
        super.onCreate()
        container = AppContainer(this)
        Notifications.ensureChannels(this)
        SyncScheduler(this).scheduleIfEnabled()
    }
}
