pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

// Opt in with CIACCO_TEST_NATIVE_BROWSER_PORT pointing at a fresh instance of
// tests/fixtures/native_music_source.py --delay-last-ms 550. Do not share the port with
// PluginNativeFlow: each run exercises its own sequence of failures.
FolderCase {
    id: qa
    name: "SourcePlayback"
    readonly property var app: win.store
    readonly property string sourceId: "native-qa"

    function entry(id) {
        return visibleItem(it => it.media?.remoteId === id && it.action !== undefined)
    }

    function queueIds() {
        return Array.from(app.queue).map(item => item.entryId).join("|")
    }

    function verifyAlbumAndSuggestions() {
        const expected = ["first", "gap", "last", "radio-a", "radio-b"]
            .map(id => "plugin://" + sourceId + "/" + id)
        tryVerify(() => app.queue.length === expected.length, 10000, "Exactly two suggestions after the three album tracks")
        compare(Array.from(app.queue).map(item => item.path), expected)
    }

    function clickButton(name) {
        tryVerify(() => !!itemNamed(name)?.enabled, 8000, "Expected an enabled " + name)
        waitForPolish(win)
        mouseClick(itemNamed(name))
    }

    function test_browse_play_and_lyrics() {
        const path = fixture.createNativeHttpPluginFixture(true)
        if (!path) {
            skip("Requires a dedicated loopback CIACCO_TEST_NATIVE_BROWSER_PORT")
            return
        }

        verify(app.isReady, app.bootError)
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        Theme.motion = false

        verify(app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(!app.pluginById(sourceId).enabled)
        verify(app.setPluginEnabled(sourceId, true))
        tryCompare(app, "pluginHomeStatus", "ready", 10000)
        app.go("home")
        compare(app.trackCount, 0)
        app.go("sources")
        tryVerify(() => !!itemNamed("pluginExplore-" + sourceId))
        clickButton("pluginExplore-" + sourceId)
        tryVerify(() => !!itemNamed("pluginBrowser") && !!entry("record"))
        compare(app.pluginSearchQuery, "")
        verify(!app.pluginSearching)

        // A transient catalog failure should not eject the user or hide
        // the last known album. Nothing is imported into the local library.
        clickButton("pluginExploreRefresh")
        tryCompare(app, "pluginHomeStatus", "unavailable", 10000)
        verify(!!entry("record"))
        clickButton("pluginDiscoveryRetry")
        tryCompare(app, "pluginHomeStatus", "ready", 10000)
        tryVerify(() => !!entry("record"))
        waitForPolish(win)
        mouseClick(entry("record"))
        tryVerify(() => app.pluginDetail?.kind === "album" && !app.pluginDetailLoading && !!entry("gap"))
        verify(!itemNamed("pluginDetailLyrics"))
        verify(!itemNamed("pluginImportPlaylist"))
        verify(!itemNamed("pluginEntry-0-0-download"))
        compare(app.pluginDetail.tracks.length, 3)
        compare(app.queue.length, 0)
        const browser = itemNamed("pluginBrowser")
        tryVerify(() => itemNamed("pluginDetail").mapToItem(browser, 0, 0).y >= 0)
        capture("source-album")

        clickButton("pluginPlayCollection")
        tryVerify(() => app.playing && app.currentTrack.path === "plugin://native-qa/first", 10000)
        tryVerify(() => entry("first").current && !entry("gap").current)
        verify(!itemNamed("pluginPlayCollection").visualFocus)
        verifyAlbumAndSuggestions()
        compare(app.currentQueueIndex, 0)
        compare(app.trackCount, 0)
        tryVerify(() => app.coverUrlForTrack(app.currentTrack).endsWith("/art.svg"))
        const before = queueIds()
        capture("source-playing")
        clickButton("pluginDetailLyrics")
        tryCompare(app, "nowPlayingOpen", true)
        tryVerify(() => app.hasSyncedLyrics && app.lyricsData.hasWordTiming, 10000)
        compare(app.lyricLines[1].words[1].timeMs, 2400)
        compare(queueIds(), before)
        capture("source-lyrics")
        clickButton("nowFloat")
        const slot = findChild(win, "floatingPlayerSlot")
        tryVerify(() => !!slot.item?.visible)
        const mini = slot.item
        const miniToggle = findChild(mini.contentItem, "floatingLyricsToggle")
        verify(waitForRendering(miniToggle))
        verify(fixture.clickFloatingControl(miniToggle))
        tryCompare(mini, "showLyric", true)
        tryCompare(mini, "hasTimedLyrics", true)
        const miniClock = findChild(mini.contentItem, "floatingTime")
        verify(miniClock.visible)
        win.requestActivate()
        tryCompare(win, "active", true)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.nowPlayingOpen && app.searchOpen && !!entry("gap"))
        verify(app.playing)
        compare(queueIds(), before)

        // The second track fails twice. Direct selection and retry leave
        // the playing track alone until resolution actually succeeds.
        waitForPolish(win)
        mouseClick(entry("gap"))
        tryVerify(() => app.pluginPlaybackRetry?.remoteId === "gap", 10000)
        compare(queueIds(), before)
        verify(app.playing && app.currentTrack.path === "plugin://native-qa/first")
        capture("source-retry")
        app.showToast("Library update")
        itemNamed("pluginPlaybackRetry").triggerAction()
        compare(itemNamed("appToast")?.message, "Library update")
        tryVerify(() => app.pluginPlaybackRetry?.remoteId === "gap" && !core.pluginPlayPending, 10000)
        compare(queueIds(), before)
        tryVerify(() => itemNamed("appToast")?.failedSelection === app.failedPluginPlayback)
        clickButton("pluginPlaybackRetry")
        tryVerify(() => app.playing && app.currentTrack.path === "plugin://native-qa/gap", 10000)
        tryVerify(() => !itemNamed("appToast"), 1000)
        verifyAlbumAndSuggestions()
        compare(app.currentQueueIndex, 1)
        tryVerify(() => entry("gap").current && !itemNamed("pluginPlaybackRetry"))
        capture("source-recovered")
        tryCompare(findChild(mini.contentItem, "floatingTrackTitle"), "text", "Segundo pulso")
        tryVerify(() => !app.lyricsLoading && !mini.hasTimedLyrics, 5000)
        compare(findChild(mini.contentItem, "floatingLyricLine").text, "Sin letra sincronizada.")
        verify(miniClock.visible)
        verify(fixture.clickFloatingControl(findChild(mini.contentItem, "floatingClose")))
        tryCompare(mini, "visible", false)

        // The delayed final track lets the user cancel without losing the
        // current song. A late reply must not replace the playing queue.
        const recoveredQueue = queueIds()
        clickButton("dockNext")
        tryCompare(app, "pluginNextSourceId", sourceId)
        verify(!itemNamed("pluginPlayCollection").enabled)
        verify(!entry("gap").action.enabled)
        verify(!itemNamed("pluginPlaybackRetry"))
        verify(app.playing && app.currentQueueIndex === 1)
        capture("source-preparing-next")
        clickButton("cancel-plugin-play")
        tryCompare(app, "pluginNextPending", false)
        tryVerify(() => itemNamed("pluginPlayCollection").enabled && entry("gap").action.enabled)
        wait(700) // longer than the controlled response from the cancelled request
        compare(app.currentQueueIndex, 1)
        compare(queueIds(), recoveredQueue)
        verify(app.playing)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.pluginDetail && !!entry("record"))
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.searchOpen && app.section === "sources")
        app.go("home")
        compare(app.trackCount, 0)
        verify(app.playing)
        clickButton("dockNext")
        tryVerify(() => !!itemNamed("pluginHomeCancelNext")?.enabled)
        verify(!itemNamed("pluginHomePlaybackRetry"))
        compare(app.currentQueueIndex, 1)
        tryVerify(() => app.currentQueueIndex === 2 && !app.pluginNextPending && app.playing, 10000)
        compare(app.currentTrack.path, "plugin://native-qa/last")
        verify(!itemNamed("pluginHomeCancelNext"))
        clickButton("dockTitle")
        tryCompare(app, "nowPlayingOpen", true)
        tryVerify(() => !app.lyricsLoading && !!itemNamed("lyricsEmptyMessage") && !!itemNamed("retryLyrics"), 8000)
        verify(!app.lyricsData.text)
        compare(itemNamed("retryLyrics").text, "Actualizar letra de la fuente")
        compare(itemNamed("lyricsEmptyMessage").text, "La letra no corresponde a esta pista")
        capture("letras-fuente-sin-letra")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.nowPlayingOpen && app.section === "home")
        verify(app.playing)
        compare(app.currentQueueIndex, 2)
        // Radio was already prepared before the last album track. Advancing
        // to it must not add a second copy or mutate any queue occurrence.
        verifyAlbumAndSuggestions()
        compare(queueIds(), recoveredQueue)
        const extendedQueue = queueIds()
        app.togglePlay()
        tryCompare(app, "playing", false)

        // A different catalog must not borrow the first provider's results,
        // change the playing queue or trigger library imports.
        verify(app.installPluginPath(fixture.createHomePluginFixture(false)))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.setPluginEnabled("fixture-home", true))
        function firstCard(id) {
            const feed = itemNamed("homePluginFeed")
            return feed && visibleItem(it => it.pluginId === id
                && /^pluginHomeItem\d+-0$/.test(it.objectName), feed)
        }
        tryVerify(() => app.pluginHomeFor("fixture-home").feed.pluginId === "fixture-home"
            && firstCard("fixture-home")?.item.remoteId === "who"
            && firstCard("fixture-home")?.pluginId === "fixture-home", 10000)
        tryVerify(() => app.pluginHomeFor(sourceId).feed.pluginId === sourceId
            && firstCard(sourceId)?.item.remoteId === "record"
            && firstCard(sourceId)?.pluginId === sourceId, 10000)
        compare(app.trackCount, 0)
        compare(queueIds(), extendedQueue)
        verify(!app.playing)

        // Same queue, one file and one source. A repeated local track remains a
        // distinct occurrence, and the native transport crosses both directions.
        verify(app.addFolder(musicFolder))
        tryCompare(app, "trackCount", 1, 10000)
        const disk = app.tracks[0]
        const network = { _unifiedRemote: true, _pluginId: sourceId, remoteId: "first",
            title: "Primer pulso", artists: ["Fixture Artist"], durationMs: 8000 }
        verify(app.playUnifiedTracks([disk, network, disk], 0))
        tryVerify(() => app.playing && app.currentId === disk.id)
        compare(app.currentQueueIndex, 0)
        compare(app.queue.length, 3)
        const mixed = queueIds()
        clickButton("dockQueue")
        tryVerify(() => !!itemNamed("queueTrackOrigin-1"))
        const local = itemNamed("queueTrackOrigin-0")
        const remote = itemNamed("queueTrackOrigin-1")
        verify(local.text.startsWith("En tu equipo · "))
        verify(remote.text.startsWith("Synthetic Source · "))
        compare(itemNamed("queueTrack-1").Accessible.description, remote.text)
        verify(local.width > 0 && remote.width > 0)
        verify(itemNamed("queueTrackOrigin-2").text.startsWith("En tu equipo · "))
        capture("cola-mixta")
        clickButton("dockNext")
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://native-qa/first", 10000)
        compare(app.currentQueueIndex, 1)
        // Let the loopback fixture respond: an early radio extension must not
        // add to a queue that already has an explicitly selected local next item.
        wait(250)
        compare(queueIds(), mixed)
        clickButton("dockNext")
        tryVerify(() => app.playing && app.currentId === disk.id && app.currentQueueIndex === 2, 8000)
        compare(queueIds(), mixed)
    }
}
