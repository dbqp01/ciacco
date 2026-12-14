pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "CollectionRail"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        Theme.motion = false
        win.requestActivate()
        tryVerify(() => itemNamed("collectionRail") !== null)
    }

    function init() {
        win.contentItem.forceActiveFocus()
        win.store.go("home")
        win.width = 1280
        win.height = 800
        itemNamed("railScroll").contentY = 0
        waitForPolish(win)
    }

    function point(item) {
        return item.mapToItem(win.contentItem, 0, 0)
    }

    function test_rail_at_breakpoint_data() {
        return [960, 999, 1000, 1001, 1400].map(w => ({ tag: String(w), w: w }))
    }

    function test_rail_at_breakpoint(data) {
        win.width = data.w
        win.height = 620
        const compact = data.w <= 1000
        const rail = itemNamed("collectionRail")
        tryCompare(rail, "width", compact ? 64 : 216)
        waitForPolish(win)
        compare(rail.compact, compact)
        compare(!!itemNamed("railSearchButton"), compact)
        compare(!!itemNamed("railSearchField"), !compact)
        const home = itemNamed("rail-home")
        const album = itemNamed("rail-albums")
        const lyrics = itemNamed("rail-lyrics")
        compare(home.width, compact ? 44 : 191)
        compare(home.height, compact ? 44 : 38)
        fuzzyCompare(point(home).y, compact ? 112 : 143.4, 1)
        verify(point(album).y > point(home).y + home.height)
        verify(point(lyrics).y + lyrics.height <= rail.height + 0.5)
        verify(lyrics.glyphVisible)
        // At minimum height, Ajustes is below the fold, not over the footer art.
        verify(!itemNamed("rail-settings").glyphVisible)
        const marker = itemNamed("railIndicator")
        tryVerify(() => Math.abs(point(marker).y - point(home).y) < 0.5)
        verify(itemNamed("homeAddFolder").visible)
        verify(waitForRendering(rail))
        capture("rail-" + data.w)
    }

    function test_routes_data() {
        return ["home", "favorites", "albums", "artists", "songs", "genres", "folders", "playlists", "lyrics", "settings"]
            .map(route => ({ tag: route, route: route }))
    }

    function test_routes(data) {
        const store = win.store
        const button = itemNamed("rail-" + data.route)
        verify(button && button.enabled && button.visible)
        mouseClick(button)
        const tab = ["favorites", "albums", "songs", "folders", "playlists"].includes(data.route)
        compare(store.section, tab ? "library" : data.route)
        if (tab) compare(store.libraryTab, data.route)
        tryCompare(button, "active", true)
        tryVerify(() => Math.abs(point(itemNamed("railIndicator")).y - point(button).y) < 0.5)
        verify(!store.searchOpen && !store.nowPlayingOpen)
    }

    function test_keyboard_reaches_every_destination_in_short_window() {
        win.width = 960
        win.height = 620
        waitForPolish(win)
        const home = itemNamed("rail-home")
        home.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(home, "activeFocus", true)
        for (const route of ["favorites", "albums", "artists", "songs", "genres", "folders", "playlists", "lyrics", "settings"]) {
            keyClick(Qt.Key_Tab)
            const button = itemNamed("rail-" + route)
            tryCompare(button, "activeFocus", true)
            verify(button.glyphVisible)
            const pos = point(button)
            verify(pos.y >= 110 && pos.y + button.height <= 532.5, "offscreen " + route)
        }
        keyClick(Qt.Key_Return)
        compare(win.store.section, "settings")
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        tryCompare(itemNamed("rail-lyrics"), "activeFocus", true)
        keyClick(Qt.Key_Space)
        compare(win.store.section, "lyrics")
        verify(!win.store.playing)
    }

    // Route plug-ins and personal lists through an inert store: no network,
    // local playlist files, or imports needed just to exercise these links.
    Component {
        id: withExtras
        Sidebar {
            width: 216
            height: win.height - Theme.footerHeight
            z: 80
            store: QtObject {
                property string section: "home"
                property string libraryTab: "albums"
                property string selectedPlaylistPath: ""
                property bool searchOpen: false
                property string searchQuery: ""
                property string pluginSearchPluginId: ""
                property string imported: ""
                property bool playing: false
                property bool lyricsAligning: false
                property bool analyzing: false
                property bool installingMood: false
                property var meters: ({ level: 0 })
                property var syncInfo: ({ running: false })
                property var streamingSources: [{id: "abc", name: "Fuente"}]
                property var likesImportSources: [{id: "abc", name: "Fuente"}]
                property var customPlaylists: [{id: "saved", name: "Lista personal"}]
                property var playlists: [{path: "disk", name: "Lista local"}]

                function openPluginSource(id) { pluginSearchPluginId = id; searchOpen = true }
                function importPluginLikes(id) { imported = id }
                function openPlaylist(item) {
                    searchOpen = false
                    libraryTab = "playlists"
                    selectedPlaylistPath = item.path
                    section = "library"
                }
            }
        }
    }

    function test_optional_routes_and_compact_list_selection() {
        const rail = createTemporaryObject(withExtras, win.contentItem)
        verify(rail !== null)
        waitForPolish(win)
        const click = route => {
            const entry = findChild(rail, "rail-" + route)
            verify(entry !== null && entry.visible, route)
            rail.reveal(entry)
            mouseClick(entry)
        }
        click("stream-abc")
        compare(rail.store.pluginSearchPluginId, "abc")
        click("import-abc")
        compare(rail.store.imported, "abc")
        for (const key of ["saved", "disk"]) {
            click("playlist-" + key)
            compare(rail.store.selectedPlaylistPath, key)
            compare(rail.activeEntry.route, "playlist-" + key)
        }
        rail.width = 64
        tryCompare(rail, "currentRoute", "playlists")
        tryVerify(() => rail.activeEntry && rail.activeEntry.route === "playlists")
        rail.width = 216
        tryVerify(() => rail.activeEntry && rail.activeEntry.route === "playlist-disk")
    }
}
