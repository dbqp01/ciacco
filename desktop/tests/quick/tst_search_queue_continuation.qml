pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    name: "SearchQueueContinuation"
    readonly property var app: win.store
    readonly property string seed: "plugin://native-qa/first"
    readonly property string firstSuggestion: "plugin://native-qa/radio-a"

    function activate(item) {
        verify(item && item.enabled)
        waitForPolish(win)
        item.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(item, "activeFocus", true)
        keyClick(Qt.Key_Return)
    }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        win.width = 1410
        win.height = 870
        win.requestActivate()
        tryCompare(win, "active", true)
        const path = fixture.createNativeHttpPluginFixture()
        if (!path) skip("Controlled provider fixture is opt-in")
        verify(app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.setPluginEnabled("native-qa", true))
        tryVerify(() => !!app.pluginById("native-qa")?.enabled)
    }

    function test_global_search_radio_policy_data() {
        return [
            {tag: "repeat-off", loop: "off", shuffle: false, wantRadio: true},
            {tag: "repeat-all-shuffled", loop: "all", shuffle: true, wantRadio: true},
            {tag: "repeat-one", loop: "one", shuffle: false, wantRadio: false},
            {tag: "sleep-end-of-track", loop: "all", shuffle: false, sleep: true, wantRadio: false},
            {tag: "repeat-all-manual-up-next", loop: "all", shuffle: false, manual: true, wantRadio: false}
        ]
    }

    function test_global_search_radio_policy(data) {
        app.queueClear()
        tryCompare(app, "queue", [])
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: data.loop}))
        verify(core.command({kind: "set_shuffle", enabled: data.shuffle}))
        tryCompare(app, "loopMode", data.loop)
        tryCompare(app, "shuffle", data.shuffle)

        let manualIds = []
        if (data.manual) {
            verify(app.playPluginTracks("native-qa", [
                {remoteId: "last", title: "Tercer pulso", durationMs: 8000},
                {remoteId: "radio-b", title: "Elegida manualmente", durationMs: 8000}
            ], 0))
            tryVerify(() => app.playing && app.currentTrack?.path === "plugin://native-qa/last", 8000)
            compare(app.queue.length, 2)
            manualIds = app.queue.map(row => row.entryId)
        }
        if (data.sleep) app.sleepEndOfTrack()
        app.go("home")
        win.focusSearch()
        tryVerify(() => itemNamed("railSearchField")?.activeFocus === true)
        for (const letter of "Primer") keyClick(letter)
        compare(app.trimmedQuery, "Primer")
        verify(itemNamed("catalogAllSources").selected)
        const row = () => itemNamed("catalogResult-native-qa-track-first")
        tryVerify(() => !!row()?.action.enabled, 8000)
        activate(row().action)
        tryVerify(() => app.playing && app.currentTrack?.path === seed, 8000)
        const occurrence = app.queue[app.currentQueueIndex].entryId
        verify(!!occurrence)

        app.openNowPlaying()
        tryVerify(() => !!itemNamed("nowTab1"))
        waitForPolish(win)
        mouseClick(itemNamed("nowTab1"))
        tryVerify(() => !!itemNamed("nowFullQueue"))
        if (data.wantRadio) {
            tryVerify(() => app.queue.some(track => track.path === firstSuggestion), 3200,
                      "Global Search seed never received a radio successor")
            compare(app.queue[0].entryId, occurrence)
            compare(app.queue.slice(0, 3).map(track => track.path.split("/").pop()),
                    ["first", "radio-a", "radio-b"])
            verify(!withText("No hay más pistas en la cola."))
            activate(itemNamed("nowNext"))
            tryVerify(() => app.playing && app.currentTrack?.path === firstSuggestion, 8000)
        } else {
            wait(900)
            if (data.manual) {
                compare(app.queue.map(row => row.entryId), [manualIds[0], occurrence, manualIds[1]])
                verify(!withText("No hay más pistas en la cola."))
            } else {
                compare(app.queue.length, 1)
                compare(app.queue[0].entryId, occurrence)
                verify(!!withText("No hay más pistas en la cola."))
            }
        }
        app.closeOverlays()
        app.closeSearch()
    }

    function test_repeat_all_refills_across_batches_and_plays_next() {
        app.queueClear()
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: "all"}))
        verify(core.command({kind: "set_shuffle", enabled: false}))
        verify(app.playPluginTrack("native-qa", {
            remoteId: "continuous-seed", title: "Continuous seed", durationMs: 8000
        }, true))
        tryVerify(() => app.playing && app.queue.length > 1, 8000)
        // The provider gives 50 at once, but playback publishes only a small
        // chunk and keeps the unused part of page 0 for subsequent refills.
        verify(app.queue.length <= 17, "Do not expose a full provider page on the first refill")
        const current = app.queue[0].entryId
        for (let refill = 0; app.queue.length < 53 && refill < 6; ++refill) {
            const previousLength = app.queue.length
            const index = Math.max(1, previousLength - 8)
            verify(app.playQueueIndex(index))
            tryVerify(() => app.playing && app.currentQueueIndex === index, 8000)
            tryVerify(() => app.queue.length > previousLength, 8000,
                      "The next refill should advance through the saved cursor and pending page")
            verify(app.queue.length <= previousLength + 16)
        }
        compare(app.queue.length, 53)
        compare(app.queue[0].entryId, current)
        const ids = app.queue.map(track => track.path.split("/").pop())
        compare(new Set(ids).size, ids.length)
        verify(ids.indexOf("alternate-recording-id") === -1)
        compare(ids.slice(-2), ["continuation-50", "continuation-51"])

        verify(app.playQueueIndex(50))
        tryVerify(() => app.playing && app.currentQueueIndex === 50, 8000)
        // The integration bridge runs without output hardware. Exercise
        // native Next through the first recommendation of the second batch.
        verify(app.next())
        tryVerify(() => app.playing
            && app.currentTrack?.path === "plugin://native-qa/continuation-50", 8000)
    }

    function test_single_remote_seed_can_reach_the_first_unique_track_on_page_four() {
        app.queueClear()
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: "off"}))
        verify(core.command({kind: "set_shuffle", enabled: false}))
        verify(app.playPluginTrack("native-qa", {
            remoteId: "sparse-radio-seed", title: "Solo seed", durationMs: 8000
        }, true))
        tryVerify(() => app.playing
            && app.currentTrack?.path === "plugin://native-qa/sparse-radio-seed"
            && app.queue[0]?.path === app.currentTrack.path, 8000)
        const occurrence = app.queue[0].entryId
        tryVerify(() => app.queue.some(row => row.path === "plugin://native-qa/sparse-radio-next"),
                  6000, "Unique recommendations must not be stranded on page four")
        compare(app.queue.length, 2)
        compare(app.queue[0].entryId, occurrence)
        verify(app.next())
        tryVerify(() => app.playing
            && app.currentTrack?.path === "plugin://native-qa/sparse-radio-next", 8000)
    }

    function test_radio_refill_does_not_open_media_until_selected() {
        app.queueClear()
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: "off"}))
        // The long advertised duration qualifies for normal speculative warm-up.
        verify(app.playPluginTrack("native-qa", {
            remoteId: "radio-probe-seed", title: "Network probe seed", durationMs: 180000
        }, true))
        tryVerify(() => app.playing && app.queue.length === 2, 8000)
        verify(app.durationMs >= 15000)
        wait(650)
        verify(app.searchPlugin("native-qa", "radio-probe-before", "track", 0))
        tryVerify(() => !app.pluginSearching && app.pluginSearchResults.length === 1, 8000)
        compare(app.pluginSearchResults[0].title, "0:0",
                "Publishing a recommendation cannot open its stream or fetch media bytes")
        verify(app.next())
        tryVerify(() => app.playing
            && app.currentTrack?.path === "plugin://native-qa/radio-probe-recommendation", 8000)
        verify(app.searchPlugin("native-qa", "radio-probe-after", "track", 0))
        tryVerify(() => !app.pluginSearching && app.pluginSearchResults.length === 1, 8000)
        const counts = app.pluginSearchResults[0].title.split(":").map(Number)
        compare(counts[0], 1)
        verify(counts[1] > 0)
    }

    function test_pause_discards_delayed_radio_and_resume_refills() {
        app.queueClear()
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: "off"}))
        verify(app.playPluginTrack("native-qa", {
            remoteId: "radio-delayed", title: "Delayed seed", durationMs: 8000
        }, true))
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://native-qa/radio-delayed", 8000)
        app.pause()
        tryCompare(app, "playing", false)
        wait(1100) // Longer than the in-flight provider response.
        compare(app.queue.length, 1)
        app.resume()
        tryVerify(() => app.playing && app.queue.some(row =>
            row.path === "plugin://native-qa/delayed-recommendation"), 8000)
    }

    function test_repeat_off_preserves_programmed_order_before_radio() {
        app.queueClear()
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: "off"}))
        verify(core.command({kind: "set_shuffle", enabled: false}))
        verify(app.playPluginTracks("native-qa", [
            {remoteId: "first", title: "Primer pulso", durationMs: 8000},
            {remoteId: "last", title: "Tercer pulso", durationMs: 8000}
        ], 0))
        tryVerify(() => app.playing && app.queue.length === 4, 8000)
        compare(app.queue.map(row => row.path.split("/").pop()), ["first", "last", "radio-a", "radio-b"])
        const programmed = app.queue.slice(0, 2).map(row => row.entryId)
        verify(app.next())
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://native-qa/last", 8000)
        compare(app.queue.map(row => row.path.split("/").pop()), ["first", "last", "radio-a", "radio-b"])
        compare(app.queue.slice(0, 2).map(row => row.entryId), programmed)
        verify(app.next())
        tryVerify(() => app.playing && app.currentTrack?.path === firstSuggestion, 8000)
    }

    function test_repeat_all_keeps_a_programmed_single_track() {
        app.queueClear()
        app.sleepOff()
        verify(core.command({kind: "set_loop", mode: "all"}))
        verify(core.command({kind: "set_shuffle", enabled: false}))
        // An album/list that happens to contain one track remains an
        // intentional program. Only Search's play-now can bootstrap radio.
        verify(app.playPluginTracks("native-qa", [
            {remoteId: "first", title: "Primer pulso", durationMs: 8000}
        ], 0))
        tryVerify(() => app.playing && app.currentTrack?.path === seed, 8000)
        const entryId = app.queue[0].entryId
        wait(900)
        compare(app.queue.map(row => row.entryId), [entryId])
    }
}
