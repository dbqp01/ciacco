pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "CollectionRail"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.requestActivate()
        tryVerify(() => itemNamed("collectionRail") !== null)
        // Use the real first-run tour. The saved settings event following
        // finishOnboarding() may legitimately close a simulated second tour.
        verify(win.store.onboardingOpen)
        for (const key of [Qt.Key_K, Qt.Key_F]) {
            keyClick(key, Qt.ControlModifier)
            verify(win.store.onboardingOpen && !win.store.searchOpen)
        }
        win.store.finishOnboarding()
        tryCompare(win.store, "onboardingOpen", false)
        Theme.motion = false
    }

    function init() {
        Theme.motion = false
        win.contentItem.forceActiveFocus()
        win.store.searchQuery = ""
        win.store.queueOpen = false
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
        // A wide-to-wide resize can keep the 216 px width while the rail
        // still has the old 800 px window's height for one event cycle.
        tryCompare(win, "width", data.w)
        tryCompare(win, "height", 620)
        tryCompare(rail, "width", compact ? 64 : 216)
        tryCompare(rail, "height", 532)
        const viewport = itemNamed("railScroll")
        tryCompare(viewport, "height", compact ? 319 : 322)
        waitForPolish(win)
        compare(rail.compact, compact)
        compare(!!itemNamed("railSearchButton"), compact)
        compare(!!itemNamed("railSearchField"), !compact)
        verify(!itemNamed("rail-highlights"))
        verify(itemNamed("rail-genres"))
        verify(itemNamed("rail-folders"))
        compare(itemNamed("rail-genres").glyph, "genres")
        verify(!itemNamed("rail-lyrics"))
        verify(!itemNamed("railServicesHeading"))
        const home = itemNamed("rail-home")
        const album = itemNamed("rail-albums")
        const plugins = itemNamed("rail-sources")
        const settings = itemNamed("rail-settings")
        verify(home && album && plugins && settings)
        compare(home.width, compact ? 60 : 191)
        compare(home.height, compact ? 44 : 38)
        fuzzyCompare(point(home).y, compact ? 112 : 143.4, 1)
        verify(point(album).y > point(home).y + home.height)
        const footerY = point(viewport).y + viewport.height
        const pluginsY = point(plugins).y
        const settingsY = point(settings).y
        verify(plugins.glyphVisible && settings.glyphVisible)
        verify(pluginsY >= footerY && settingsY > pluginsY)
        verify(settingsY + settings.height <= rail.height)
        const scrollbar = findChild(viewport, "railScrollbar")
        verify(scrollbar)
        compare(scrollbar.policy,
            viewport.contentHeight > viewport.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff)
        const marker = itemNamed("railIndicator")
        tryVerify(() => Math.abs(point(marker).y - point(home).y) < 0.5)
        verify(itemNamed("homeAddFolder").visible)
        verify(waitForRendering(rail))
        capture("rail-" + data.w)
    }

    function test_routes_data() {
        return ["home", "albums", "artists", "songs", "playlists", "favorites", "genres", "folders", "sources", "settings"]
            .map(route => ({ tag: route, route: route }))
    }

    function test_routes(data) {
        const store = win.store
        const button = itemNamed("rail-" + data.route)
        verify(button && button.enabled && button.visible)
        mouseClick(button)
        const tab = ["favorites", "albums", "songs", "playlists", "genres", "folders"].includes(data.route)
        compare(store.section, tab ? "library" : data.route)
        if (tab) compare(store.libraryTab, data.route)
        if (data.route === "sources") {
            compare(win.sectionLabel, "Plugins")
            verify(itemNamed("sourcesView") !== null)
        }
        tryCompare(button, "active", true)
        tryVerify(() => Math.abs(point(itemNamed("railIndicator")).y - point(button).y) < 0.5)
        verify(!store.searchOpen && !store.nowPlayingOpen)
    }

    function test_deep_links_and_library_subnav() {
        const store = win.store
        store.go("highlights")
        tryVerify(() => itemNamed("highlightsView") !== null)
        compare(win.sectionLabel, "Destacados")
        store.go("lyrics")
        compare(store.section, "lyrics")
        compare(win.sectionLabel, "Letras")
        store.go("genres")
        tryVerify(() => itemNamed("genresView") !== null)
        compare(win.sectionLabel, "Géneros")
        store.go("folders")
        tryCompare(store, "section", "library")
        tryCompare(store, "libraryTab", "folders")
        tryVerify(() => itemNamed("foldersView") !== null)

        // Single navigation: no duplicate library top bar; Géneros and Carpetas live in the sidebar.
        store.setLibraryTab("albums")
        waitForPolish(win)
        verify(!itemNamed("librarySubNav"))
        const genresRail = itemNamed("rail-genres")
        const foldersRail = itemNamed("rail-folders")
        verify(genresRail && foldersRail && genresRail.visible && foldersRail.visible)
        mouseClick(genresRail)
        tryCompare(store, "libraryTab", "genres")
        tryVerify(() => itemNamed("genresView") !== null)
        mouseClick(foldersRail)
        tryCompare(store, "libraryTab", "folders")
        tryVerify(() => itemNamed("foldersView") !== null)
    }

    function test_leaving_search_clears_sidebar_query() {
        win.width = 1280
        tryCompare(itemNamed("collectionRail"), "compact", false)
        const field = itemNamed("railSearchField")
        verify(field)
        win.focusSearch()
        keyClick("x")
        compare(win.store.searchQuery, "x")
        compare(field.text, "x")
        mouseClick(itemNamed("rail-home"))
        tryCompare(win.store, "searchOpen", false)
        compare(win.store.searchQuery, "")
        compare(field.text, "")
    }

    function test_settings_focus_after_pointer_data() {
        return [960, 1400].map(w => ({tag: String(w), w: w}))
    }

    function test_settings_focus_after_pointer(data) {
        win.width = data.w
        win.height = 620
        waitForPolish(win)
        const rail = itemNamed("collectionRail")
        const button = itemNamed("rail-settings")
        const previousRoute = itemNamed("rail-sources")
        const cue = findChild(button, "railSettingsKeyCue")
        const previous = rail.preferHighContrast
        try {
            for (const highContrast of [false, true]) {
                rail.preferHighContrast = highContrast
                previousRoute.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Tab)
                tryCompare(button, "activeFocus", true)
                verify(button.keyboardCue)
                compare(cue.visible, !highContrast)
                compare(button.background.border.width, highContrast ? 3 : 0)
                mouseClick(button)
                verify(!button.keyboardCue && !cue.visible)
                compare(button.background.border.width, 0)
                // Tab must still work after a pointer action on the same item.
                keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
                tryCompare(previousRoute, "activeFocus", true)
                verify(previousRoute.keyboardCue && previousRoute.background.border.width >= 2)
            }
        } finally {
            rail.preferHighContrast = previous
        }
    }

    function test_keyboard_reaches_every_destination_in_short_window() {
        win.width = 960
        win.height = 620
        waitForPolish(win)
        const home = itemNamed("rail-home")
        home.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(home, "activeFocus", true)
        for (const route of ["albums", "artists", "songs", "playlists", "favorites", "genres", "folders", "sources", "settings"]) {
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
        tryCompare(itemNamed("rail-sources"), "activeFocus", true)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        tryCompare(itemNamed("rail-folders"), "activeFocus", true)
        keyClick(Qt.Key_Space)
        compare(win.store.section, "library")
        compare(win.store.libraryTab, "folders")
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

                function go(route) { section = route; searchOpen = false }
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
        verify(!findChild(rail, "rail-stream-abc"))
        verify(!findChild(rail, "rail-import-abc"))
        compare(rail.hasConnectedPlugin, true)
        compare(findChild(rail, "rail-sources").showDot, true)
        click("sources")
        compare(rail.store.section, "sources")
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

    SignalSpy {
        id: searchTransitions
        target: win.store
        signalName: "searchOpenChanged"
    }

    function test_shortcut_once_data() {
        return [
            {tag: "Ctrl+K wide", width: 1001, key: Qt.Key_K},
            {tag: "Ctrl+F wide", width: 1280, key: Qt.Key_F},
            {tag: "Ctrl+K compact", width: 1000, key: Qt.Key_K},
            {tag: "Ctrl+F compact", width: 960, key: Qt.Key_F}
        ]
    }

    function test_shortcut_once(data) {
        win.width = data.width
        tryCompare(itemNamed("collectionRail"), "compact", data.width <= 1000)
        win.store.setLibraryTab("albums")
        const origin = itemNamed("rail-albums")
        origin.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(origin, "activeFocus", true)
        searchTransitions.clear()
        keyClick(data.key, Qt.ControlModifier)
        compare(searchTransitions.count, 1)
        const field = itemNamed("railSearchField")
        verify(field && field.activeFocus)
        keyClick("a")
        keyClick("b")
        compare(win.store.searchQuery, "ab")
        keyClick(data.key, Qt.ControlModifier)
        compare(searchTransitions.count, 1)
        compare(field.selectedText, "ab")
        keyClick(Qt.Key_Escape)
        tryCompare(origin, "activeFocus", true)
        compare(searchTransitions.count, 2)
        compare(win.store.section, "library")
        compare(win.store.libraryTab, "albums")
        compare(win.store.searchQuery, "")
    }

    function test_resize_while_editing_and_select_first_result() {
        win.width = 1000
        tryVerify(() => itemNamed("railSearchButton") !== null)
        const launcher = itemNamed("railSearchButton")
        mouseClick(launcher)
        const field = itemNamed("railSearchField")
        verify(field && field.activeFocus)
        keyClick(">")
        for (const c of "settings") keyClick(c)
        compare(win.store.searchCommandResults.length, 1)
        field.select(1, 5)
        for (const w of [1001, 1000]) {
            win.width = w
            tryCompare(itemNamed("collectionRail"), "compact", w <= 1000)
            waitForPolish(win)
            compare(itemNamed("railSearchField"), field)
            verify(field.activeFocus && field.width > 30)
            compare(field.selectedText, "sett")
            compare(win.store.searchQuery, ">settings")
        }
        capture("rail-search-compact")
        keyClick(Qt.Key_Return)
        tryVerify(() => win.activeFocusItem && win.activeFocusItem.modelData?.id === "settings", 800)
        compare(win.store.section, "search")
        keyClick(Qt.Key_Escape)
        compare(win.store.section, "home")
        tryCompare(launcher, "activeFocus", true, 700)
    }

    function test_escapes_close_queue_then_search() {
        win.width = 960
        tryCompare(itemNamed("collectionRail"), "compact", true)
        const origin = itemNamed("rail-home")
        origin.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_K, Qt.ControlModifier)
        keyClick("x")
        win.store.queueOpen = true
        keyClick(Qt.Key_Escape)
        verify(!win.store.queueOpen && win.store.searchOpen)
        compare(win.store.searchQuery, "x")
        tryVerify(() => visibleItem(item => item instanceof QueuePanel) === null)
        mouseClick(itemNamed("railClearSearch"))
        compare(win.store.searchQuery, "")
        verify(itemNamed("railSearchField").activeFocus)
        mouseClick(itemNamed("railCancelSearch"))
        tryCompare(origin, "activeFocus", true, 700)
        verify(!win.store.searchOpen)
    }

    function test_return_from_now_playing_and_detached_origin() {
        const start = itemNamed("homeAddFolder")
        start.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_K, Qt.ControlModifier)
        verify(win.store.searchOpen)
        keyClick(Qt.Key_Escape)
        // The page was unloaded, so its old button cannot be focused.
        tryCompare(itemNamed("rail-home"), "activeFocus", true, 700)
        win.store.nowPlayingOpen = true
        keyClick(Qt.Key_K, Qt.ControlModifier)
        verify(win.store.searchOpen && !win.store.nowPlayingOpen)
        verify(itemNamed("railSearchField").activeFocus)
    }

    Component {
        id: draft
        TextInput { text: "Edición en curso" }
    }

    function test_editors_and_studio_are_not_search_targets() {
        const editor = createTemporaryObject(draft, win.contentItem)
        editor.forceActiveFocus()
        for (const key of [Qt.Key_K, Qt.Key_F]) keyClick(key, Qt.ControlModifier)
        verify(editor.activeFocus && !win.store.searchOpen)
        compare(editor.text, "Edición en curso")
        win.contentItem.forceActiveFocus()
        win.store.studioOpen = true
        tryVerify(() => itemNamed("lyricsStudio") !== null)
        for (const key of [Qt.Key_K, Qt.Key_F]) {
            keyClick(key, Qt.ControlModifier)
            verify(win.store.studioOpen && !win.store.searchOpen)
        }
        win.store.studioOpen = false
        // A settings refresh can re-enable motion. Don't let the next test
        // click through a Studio overlay that's still fading out.
        tryVerify(() => itemNamed("lyricsStudio") === null)
    }
}
