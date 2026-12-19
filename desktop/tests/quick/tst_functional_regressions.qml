pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    name: "FunctionalRegressions"
    readonly property var app: win.store
    SignalSpy { id: finished; target: core; signalName: "pluginDownloadFinished" }
    SignalSpy { id: failed; target: core; signalName: "pluginDownloadFailed" }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        win.width = 1410
        win.height = 870
        win.requestActivate()
        tryCompare(win, "active", true)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        verify(app.addFolder(musicFolder))
        tryVerify(() => app.trackCount === 1 && !app.scanning, 10000)
    }

    function install(path, id) {
        verify(app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 8000)
        verify(app.setPluginEnabled(id, true))
        tryVerify(() => !!app.pluginById(id)?.enabled)
    }

    function remote(id) {
        return { _unifiedRemote: true, _pluginId: "native-qa", remoteId: id,
            title: "Remote " + id, artists: ["Fixture"], durationMs: 8000 }
    }

    function clickControl(control) {
        verify(!!control && control.enabled)
        waitForPolish(win)
        control.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(control, "activeFocus", true)
        keyClick(Qt.Key_Return)
    }

    function queueIds() {
        return app.queue.map(row => row.entryId)
    }

    function test_01_previous_and_search_queue() {
        const path = fixture.createNativeHttpPluginFixture(false, true)
        if (!path) skip("Controlled transport fixture is opt-in")
        install(path, "native-qa")
        const disk = app.tracks[0]
        verify(app.playUnifiedTracks([remote("gap"), disk, disk], 1))
        tryVerify(() => app.playing && app.currentId === disk.id && app.currentQueueIndex === 1)
        const original = queueIds()
        clickControl(itemNamed("dockPrevious"))
        tryVerify(() => !core.pluginPlayPending && (itemNamed("appToast")?.message || "").includes("no pudo"), 8000)
        verify(app.playing && app.currentId === disk.id)
        compare(app.currentQueueIndex, 1)
        compare(queueIds(), original)

        // Hold a remote step for 800 ms. Local controls remain responsive and
        // a later transport gesture must not let the old reply replace them.
        verify(app.playUnifiedTracks([remote("last"), disk, disk], 1))
        tryVerify(() => app.currentId === disk.id && app.currentQueueIndex === 1)
        clickControl(itemNamed("dockPrevious"))
        tryCompare(app, "pluginPreviousPending", true)
        verify(app.playing)
        app.pause()
        tryCompare(app, "pluginPreviousPending", false)
        wait(1050)
        verify(app.paused)
        compare(app.currentQueueIndex, 1)

        const before = queueIds()
        verify(app.openPluginSource("native-qa", true))
        app.searchQuery = "Primer"
        verify(app.searchPlugin("native-qa", "Primer", "track", 0) !== false)
        const row = () => visibleItem(i => i.media?.remoteId === "first" && i.kind === "track" && !!i.action)
        tryVerify(() => !!row()?.action.enabled, 8000)
        clickControl(row().action)
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://native-qa/first", 8000)
        compare(app.currentQueueIndex, 2)
        const after = queueIds()
        compare(after.filter((_, index) => index !== 2), before)
        verify(!before.includes(after[2]))
        app.closeSearch()
    }

    function test_02_single_download_per_provider_track() {
        const path = fixture.createUnifiedLibraryFixture(true, true)
        if (!path) skip("Controlled download fixture is opt-in")
        install(path, "fixture-rio")
        verify(app.openPluginSource("fixture-rio", true))
        app.openPluginAlbum("fixture-rio", "record", "Fixture album")
        tryVerify(() => !app.pluginDetailLoading && app.pluginDetail?.tracks?.length === 3, 8000)
        const row = () => visibleItem(i => i.media?.remoteId === "last" && !!i.action)
        tryVerify(() => !!row() && !!itemNamed(row().objectName + "-download")?.enabled)
        const saved = itemNamed(row().objectName + "-download")
        const startCount = app.trackCount
        failed.clear()
        finished.clear()
        clickControl(saved)
        tryCompare(row(), "downloadState", "pending")
        compare(saved.enabled, false)
        // Also bypass the UI lock via the native bridge; album/scripting paths
        // must not issue a second equivalent transfer either.
        verify(core.downloadPluginTrack("fixture-rio", "last", "Tercer pulso", "Fixture", "Fixture album", 8000, "") >= 0)
        tryCompare(failed, "count", 1, 8000)
        tryCompare(finished, "count", 1, 8000)
        tryCompare(row(), "downloadState", "saved", 6000)
        compare(app.trackCount, startCount + 1)
        verify(!!app.downloadedPluginTrack("fixture-rio", "last"))
        compare(app.downloadedPluginTrack("native-qa", "last"), null)
        compare(saved.icon, "check")

        // A normal provider failure must release the same per-track key
        // and keep Retry available. This fixture refuses its first two calls.
        const retryRow = () => visibleItem(i => i.media?.remoteId === "gap" && !!i.action)
        tryVerify(() => !!retryRow())
        const retry = itemNamed(retryRow().objectName + "-download")
        for (let attempt = 0; attempt < 2; ++attempt) {
            clickControl(retry)
            tryCompare(retryRow(), "downloadState", "failed", 8000)
            verify(retry.enabled)
            compare(app.trackCount, startCount + 1)
        }
        clickControl(retry)
        tryCompare(retryRow(), "downloadState", "saved", 8000)
        compare(app.trackCount, startCount + 2)
    }
}
