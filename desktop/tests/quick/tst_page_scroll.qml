pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "PageScroll"
    readonly property var app: win.store
    property var previousBundledPlugins: []

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
    }
    function init() {
        previousBundledPlugins = app.bundledPlugins
        app.go("home")
        Theme.motion = false
        waitForPolish(win)
    }
    function cleanup() { app.bundledPlugins = previousBundledPlugins }
    function test_reading_page_detent_data() {
        return ["home", "sources", "settings"].map(tab => ({tag:tab, tab}))
    }
    function test_reading_page_detent(d) {
        if (d.tab === "home") {
            // The empty welcome screen may fit without scrolling on a
            // different font or display. Use a real, populated reading page.
            verify(app.setSetting("downloadLyricsOnline", false))
            verify(app.setSetting("downloadArtistInformation", false))
            const folder = fixture.createHighlightsFixture()
            verify(folder && app.addFolder(folder), "Add the synthetic Home album")
            tryCompare(app, "trackCount", 2, 10000)
            // A two-track Home is intentionally compact. Index a second real
            // folder tree and save its tracks, without inflating the UI to test scrolling.
            const tree = fixture.createFolderTreeFixture()
            verify(tree && app.addFolder(tree))
            tryCompare(app, "trackCount", 6, 10000)
            for (const song of app.tracks) app.toggleLove(song)
            tryVerify(() => app.favoriteTracks.length === 6)
        }
        if (d.tab === "sources") {
            win.height = 400
            // The main grid fits the viewport. Only read the long details.
            app.bundledPlugins = [{
                id: "wheel-fixture", name: "Plugin de prueba",
                description: ("Descripción sintética de un plugin. ").repeat(120), sessionOnly: true,
                capabilities: ["search"]
            }]
        }
        const rail = itemNamed("collectionRail")
        const button = itemNamed("rail-" + d.tab)
        rail.reveal(button)
        waitForPolish(win)
        mouseClick(button)
        if (d.tab === "sources") {
            tryVerify(() => !!itemNamed("sourceDetails-wheel-fixture"))
            const details = itemNamed("sourceDetails-wheel-fixture")
            verify(waitForRendering(details))
            mouseClick(details)
            tryVerify(() => !!itemNamed("sourceTechnical-wheel-fixture"))
            mouseClick(itemNamed("sourceTechnical-wheel-fixture"))
        }
        const id = ({sources:"sourcesScroll",home:"homeScroll",settings:"settingsContent"})[d.tab]
        tryVerify(() => !!itemNamed(id), 2000, "Missing scroll surface: " + id)
        const v = itemNamed(id)
        if (d.tab === "home")
            tryVerify(() => !!itemNamed("homeRecent0"), 2000, "Populated Home did not finish loading")
        if (d.tab === "settings") {
            tryVerify(() => !!itemNamed("settingsTab-1"))
            mouseClick(itemNamed("settingsTab-1"))
            tryVerify(() => !!itemNamed("settingsPanel-1"))
        }
        waitForPolish(win)
        const lines = Application.styleHints.wheelScrollLines
        if (lines <= 0) skip("System wheel scrolling disabled")
        tryVerify(() => v.contentHeight - v.height >= 120, 2000,
                  d.tab + " needs at least 120 px of real content overflow")
        // Send through the window: check both the page margin and the content.
        for (const x of [3, Math.round(v.width * 0.46)]) {
            v.cancelFlick()
            v.contentY = v.originY
            waitForPolish(win)
            const initial = v.contentY
            const distance = Math.min(40 * lines, v.height, v.contentHeight - v.height)
            mouseWheel(v, x, Math.min(v.height - 5, 130), 0, -120, Qt.NoButton, Qt.NoModifier, 0)
            tryVerify(() => v.contentY > initial, 2000, d.tab + " ignored its wheel detent at x=" + x)
            wait(250)
            fuzzyCompare(v.contentY, initial + distance, 1, d.tab + " wheel distance at x=" + x)
        }
    }

    function test_pending_settings_navigation_yields_to_wheel() {
        app.openSettings(1)
        tryVerify(() => !!itemNamed("settingsPanel-1") && !!itemNamed("settingsPanel-2"))
        const v = itemNamed("settingsContent")
        tryVerify(() => v.contentHeight > v.height + 120)
        const lines = Application.styleHints.wheelScrollLines
        if (lines <= 0) skip("System wheel scrolling disabled")
        // Queue placement within the already mounted Audio group, then
        // scroll before the defer runs, as can happen when a panel appears.
        app.openSettings(2)
        app.openSettings(1)
        v.contentY = v.originY
        mouseWheel(v, 3, 130, 0, -120, Qt.NoButton, Qt.NoModifier, 0)
        const target = v.originY + Math.min(40 * lines, v.height, v.contentHeight - v.height)
        tryVerify(() => Math.abs(v.contentY - target) < 1)
        wait(200)
        fuzzyCompare(v.contentY, target, 1)
        // Later deliberate navigation still reveals its requested destination.
        mouseClick(itemNamed("settingsTab-1"))
        tryCompare(v, "contentY", v.originY)
    }
}
