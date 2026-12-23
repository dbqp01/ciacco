pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

// Exercise the production dock, live loaders and keyboard route. No private
// player profile, network artwork or assumptions about the elapsed frame rate.
FolderCase {
    id: test
    name: "StageMotionFlow"
    property var tracks: []

    function initTestCase() {
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        verify(store.setSetting("downloadArtistInformation", false))
        verify(store.setSetting("downloadLyricsOnline", false))
        win.requestActivate()
        tryCompare(store, "onboardingOpen", false)
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        tracks = store.albumTracks(store.albums[0].albumKey)
    }

    function init() {
        const store = win.store
        verify(store.setSetting("reducedMotion", true))
        verify(store.setSetting("liteMode", false))
        store.eqOpen = store.queueOpen = store.studioOpen = store.nowPlayingOpen = false
        win.width = 1280
        win.height = 800
        store.go("home")
        store.playTracksList(tracks, 0)
        tryCompare(store, "currentId", tracks[0].id)
        store.pause()
        tryCompare(store, "playing", false)
        verify(store.setSetting("reducedMotion", false))
        waitForPolish(win)
        tryVerify(() => !!itemNamed("dockCover"))
        verify(Theme.motion)
    }

    function rect(item) {
        return item.mapToItem(win.contentItem, 0, 0, item.width, item.height)
    }

    function openFromDock() {
        const dock = itemNamed("dockCover")
        verify(!!dock)
        mouseClick(dock)
        tryCompare(win.store, "nowPlayingOpen", true)
        tryVerify(() => !!itemNamed("nowLayer"))
        return itemNamed("nowLayer").item
    }

    function test_auxiliary_windows_are_lazy_and_reusable() {
        const store = win.store
        const drawer = findChild(win.contentItem, "queueDrawer")
        const floating = findChild(win.contentItem, "floatingPlayerSlot")
        compare(findChild(win.contentItem, "nowLayer").item, null)
        compare(findChild(win.contentItem, "studioSlot").item, null)
        verify(drawer && floating)
        compare(drawer.item, null)
        compare(floating.item, null)
        mouseClick(itemNamed("dockQueue"))
        tryCompare(store, "queueOpen", true)
        tryVerify(() => !!drawer.item)
        tryCompare(itemNamed("queueClose"), "activeFocus", true)

        mouseClick(itemNamed("queueClose"))
        tryCompare(store, "queueOpen", false)
        tryCompare(drawer, "item", null)
        verify(store.setSetting("floatingPlayerEnabled", true))
        tryVerify(() => !!floating.item)
        const mini = floating.item
        compare(mini.transientParent, null)
        tryCompare(mini, "visible", true)
        verify(store.setSetting("floatingPlayerEnabled", false))
        tryCompare(mini, "visible", false)
        compare(floating.item, mini)
        win.requestActivate()
        tryCompare(win, "active", true)
    }

    function test_collection_click_interrupts_departure() {
        const page = openFromDock()
        const stage = itemNamed("collectionStage")
        tryVerify(() => page.contentReveal >= 0.99, 2500)
        const target = itemNamed("rail-songs")
        verify(target && target.enabled)
        verify(!findChild(page, "nowBack"))
        mouseClick(win.contentItem, 1, 1)
        compare(win.store.nowPlayingOpen, false)
        verify(page.arrival > 0, "Expected the cover to still be leaving")
        mouseClick(target)
        compare(stage.route, "songs")
        compare(page.arrival, 0)
    }

    function test_player_back_corner_and_escape() {
        win.width = 960
        win.height = 620
        openFromDock()
        const back = itemNamed("windowCornerBack")
        verify(!!back)
        compare(rect(back), Qt.rect(0, 0, 46, 44))
        back.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(back, "activeFocus", true)
        keyClick(Qt.Key_Escape)
        tryCompare(win.store, "nowPlayingOpen", false)
        if (Qt.platform.os === "windows" && win.contentItem.GraphicsInfo.api === GraphicsInfo.Direct3D11) {
            win.showMaximized()
            tryVerify(() => win.maximized)
            tryVerify(() => !!itemNamed("dockCover"))
            openFromDock()
            const maxBack = itemNamed("windowCornerBack")
            verify(!!maxBack)
            console.info("NATIVE_D3D11_MAXIMIZED_CORNER")
            compare(rect(maxBack), Qt.rect(0, 0, 46, 44))
            mouseClick(win.contentItem, 1, 1)
            tryCompare(win.store, "nowPlayingOpen", false)
            win.showNormal()
            tryVerify(() => !win.maximized)
        }
    }

    function test_collection_surfaces() {
        const page = itemNamed("collectionStage")
        const route = findChild(page, "sectionArrival")
        verify(!!route)
        const before = win.store.currentId
        mouseClick(itemNamed("rail-albums"))
        compare(page.route, "albums")
        const library = page.item
        const turn = findChild(library, "albumSleeveTurn")
        const shelf = findChild(library, "libraryShelfMotion")
        verify(!!turn && !!shelf)
        tryCompare(turn, "progress", 1)
        mouseClick(itemNamed("rail-songs"))
        compare(page.route, "songs")
        compare(page.item, library)
        verify(shelf.running)
        compare(route.running, false)
        mouseClick(itemNamed("rail-albums"))
        compare(page.item, library)
        tryCompare(shelf, "progress", 1)
        mouseClick(itemNamed("rail-artists"))
        compare(page.route, "artists")
        verify(page.offsetY > 0)
        const photo = findChild(page.item, "artistPortraitArrival")
        verify(!!photo)
        tryCompare(photo, "progress", 1)
        mouseClick(itemNamed("rail-settings"))
        compare(page.route, "settings")
        verify(page.offsetX > 0 && !page.offsetY)
        tryCompare(route, "progress", 1)
        // The route transition is independent of the SettingsView async Loader.
        tryVerify(() => page.item && !!findChild(page.item, "settingsPanelMotion")
                  && !!itemNamed("settingsTab-1"))
        const panels = findChild(page.item, "settingsPanelMotion")
        mouseClick(itemNamed("settingsTab-1"))
        verify(panels.running)
        verify(win.store.setSetting("reducedMotion", true))
        compare(panels.running, false)
        compare(panels.progress, 1)
        keyClick(Qt.Key_K, Qt.ControlModifier)
        tryCompare(page, "route", "search")
        compare(route.running, false)
        keyClick(Qt.Key_Escape)
        tryCompare(win.store, "searchOpen", false)
        compare(win.store.currentId, before)
        compare(win.store.playing, false)
    }

    function test_global_search_returns_to_local_song_filter() {
        mouseClick(itemNamed("rail-songs"))
        mouseClick(itemNamed("songFilterButton"))
        itemNamed("songFilter").text = tracks[0].title
        mouseClick(itemNamed("songOrder-duration"))
        keyClick(Qt.Key_K, Qt.ControlModifier)
        tryCompare(win.store, "searchOpen", true)
        keyClick(Qt.Key_Escape)
        tryCompare(win.store, "searchOpen", false)
        tryVerify(() => !!itemNamed("songFilter"))
        compare(itemNamed("songFilter").text, tracks[0].title)
        compare(itemNamed("tracksView").sortBy, "duration")
        compare(itemNamed("tracksView").songCount, 1)

        keyClick(Qt.Key_K, Qt.ControlModifier)
        tryCompare(win.store, "searchOpen", true)
        mouseClick(itemNamed("rail-home"))
        tryCompare(win.store, "searchOpen", false)
        mouseClick(itemNamed("rail-songs"))
        compare(itemNamed("tracksView").sortBy, "title")
        compare(itemNamed("tracksView").filterOpen, false)
    }

    function test_queue_restores_focus_without_a_mouse_outline() {
        const opener = itemNamed("dockQueue")
        const ring = findChild(opener, "glyphKeyFocus")
        const drawer = findChild(win.contentItem, "queueDrawer")
        verify(!!opener && !!ring && !!drawer)
        opener.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(opener, "activeFocus", true)
        mouseClick(opener)
        tryCompare(win.store, "queueOpen", true)
        tryCompare(drawer, "slide", 0)
        mouseClick(itemNamed("queueClose"))
        tryCompare(drawer, "visible", false)
        compare(opener.activeFocus, true)
        compare(ring.visible, false)

        // Same focused opener, now activated from the keyboard. Return the
        // visual cue as well as focus so the next Tab has a visible origin.
        keyClick(Qt.Key_Return)
        tryCompare(win.store, "queueOpen", true)
        keyClick(Qt.Key_Escape)
        tryCompare(win.store, "queueOpen", false)
        tryCompare(opener, "activeFocus", true)
        compare(ring.visible, true)
    }

    function test_rise_reverse_and_resize() {
        const dock = itemNamed("dockCover")
        const from = rect(dock)
        dock.forceActiveFocus(Qt.TabFocusReason)
        const scene = openFromDock()
        const sleeve = itemNamed("coverSleeve")
        verify(!!sleeve)
        tryVerify(() => scene.arrival > .04 && scene.arrival < 1)
        const middle = rect(sleeve)
        verify(middle.y < from.y && middle.width > from.width, JSON.stringify(middle))
        compare(sleeve.parent, scene)
        compare(scene.dockCover.opacity, 0)
        win.width = 960
        win.height = 620
        keyClick(Qt.Key_Escape)
        compare(win.store.nowPlayingOpen, false)
        const reverse = scene.arrival
        win.store.openNowPlaying()
        verify(scene.arrival >= reverse && scene.arrival < 1)
        tryCompare(scene, "arrival", 1)
        tryCompare(scene, "coverInFlight", false)
        compare(sleeve.parent, itemNamed("nowCover"))
        const finalCover = rect(sleeve)
        verify(finalCover.y >= 0 && finalCover.width > from.width * 2)
        verify(finalCover.x + finalCover.width < win.width)
        verify(finalCover.y + finalCover.height < win.height)
        compare(win.store.currentId, tracks[0].id)
        keyClick(Qt.Key_Escape)
        tryCompare(scene, "arrival", 0)
        tryVerify(() => !itemNamed("nowLayer") && !!itemNamed("dockCover"))
        compare(scene.dockCover.opacity, 1)
        tryCompare(dock, "activeFocus", true)
    }

    function test_rest_and_actual_hit_regions() {
        const scene = openFromDock()
        tryCompare(scene, "arrival", 1)
        tryCompare(scene, "canRest", true)
        const controls = itemNamed("nowControls")
        const art = itemNamed("nowCover")
        const restingWidth = rect(art).width
        mouseMove(win.contentItem, 6, 210)
        tryCompare(scene, "resting", true, 2600)
        tryCompare(controls, "opacity", 0)
        tryVerify(() => rect(art).width > restingWidth)
        mouseMove(itemNamed("nowPane"), 100, 220)
        compare(scene.resting, true)
        mouseMove(art, art.width / 2, art.height / 2)
        tryCompare(scene, "resting", false)
        tryCompare(controls, "opacity", 1)
        const clock = itemNamed("nowSleep")
        mouseMove(clock, clock.width / 2, clock.height / 2)
        tryCompare(clock, "hovering", true)
        tryCompare(scene, "chromeHeld", true)
        tryCompare(scene, "resting", false)
        const volume = itemNamed("nowVolume")
        mouseMove(volume, 8, 8)
        tryCompare(scene, "chromeHeld", true)
        mouseClick(volume, 8, 8)
        mouseMove(win.contentItem, 5, 160)
        tryCompare(scene, "chromeHeld", false)
        tryCompare(scene, "resting", true, 2600)
        volume.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(scene, "resting", false)
        tryCompare(controls, "opacity", 1)
    }

    function test_tabs_and_modal_order() {
        const scene = openFromDock()
        tryCompare(scene, "arrival", 1)
        mouseClick(itemNamed("nowTab1"))
        compare(scene.tab, 1)
        mouseClick(itemNamed("nowFullQueue"))
        tryCompare(win.store, "queueOpen", true)
        keyClick(Qt.Key_Escape)
        compare(win.store.queueOpen, false)
        compare(win.store.nowPlayingOpen, true)
        mouseClick(itemNamed("nowTab2"))
        compare(scene.tab, 2)
        mouseClick(itemNamed("nowTab0"))
        compare(scene.tab, 0)
        mouseClick(itemNamed("nowEq"))
        tryCompare(win.store, "eqOpen", true)
        keyClick(Qt.Key_Escape)
        compare(win.store.eqOpen, false)
        compare(win.store.nowPlayingOpen, true)
        keyClick(Qt.Key_Escape)
        tryCompare(scene, "arrival", 0)
        compare(win.store.currentId, tracks[0].id)
    }

    function test_song_switch_does_not_restart_flight() {
        const scene = openFromDock()
        tryCompare(scene, "arrival", 1)
        const cue = findChild(scene, "trackCue")
        const sleeve = itemNamed("coverSleeve")
        const cover = itemNamed("nowCover")
        const held = itemNamed("nowNext")
        mouseClick(held)
        tryCompare(win.store, "currentId", tracks[1].id)
        tryVerify(() => cue.running)
        compare(scene.arrival, 1)
        compare(scene.coverInFlight, false)
        compare(itemNamed("coverSleeve"), sleeve)
        compare(sleeve.parent, cover)
        compare(scene.changedArt, false)
        tryCompare(cue, "progress", 1)
        win.store.pause()
        compare(scene.songDirection, 1)
        win.store.playQueueIndex(0)
        tryCompare(win.store, "currentId", tracks[0].id)
        tryCompare(scene, "songDirection", -1)
        win.store.pause()
        keyClick(Qt.Key_Escape)
        tryCompare(scene, "arrival", 0)
    }

    function test_track_change_and_reduce_in_flight() {
        const scene = openFromDock()
        tryCompare(scene, "coverInFlight", true)
        win.store.next()
        tryCompare(win.store, "currentId", tracks[1].id)
        win.store.pause()
        verify(win.store.setSetting("reducedMotion", true))
        compare(scene.coverInFlight, false)
        compare(scene.arrival, 1)
        compare(itemNamed("coverSleeve").parent, itemNamed("nowCover"))
        compare(scene.canRest, false)
        keyClick(Qt.Key_Escape)
        compare(scene.arrival, 0)
        verify(!itemNamed("nowLayer"))
        compare(itemNamed("dockCover").parent.opacity, 1)
        verify(win.store.setSetting("liteMode", true))
        verify(win.store.setSetting("reducedMotion", false))
        compare(openFromDock().arrival, 1)
        verify(!scene.coverInFlight)
        compare(scene.canRest, false)
    }
}
