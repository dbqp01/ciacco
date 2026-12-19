import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "FolderRoutes"

    function initTestCase() {
        win.store.finishOnboarding()
        Theme.motion = false
        win.requestActivate()
        tryCompare(win, "active", true)
    }

    function test_empty_queue_routes_from_installed_sources() {
        const store = win.store
        const path = fixture.createHomePluginFixture(true)
        verify(path.length > 0 && store.installPluginPath(path))
        tryCompare(store, "pluginInstalling", false, 10000)
        verify(!!store.pluginById("fixture-home"))
        compare(store.pluginById("fixture-home").enabled, false)
        win.width = 960
        win.height = 620
        store.go("home")
        tryVerify(() => itemNamed("homeDiscoverMusic") !== null)
        compare(itemNamed("homeDiscoverMusic").text, "Ver plugins")
        verify(!itemNamed("homeAddFolder").primary)
        capture("home-without-plugin")
        tryVerify(() => itemNamed("dockQueue") !== null)
        mouseClick(itemNamed("dockQueue"))
        tryVerify(() => itemNamed("queueDiscover") !== null)
        waitForRendering(itemNamed("queueDiscover"), 500)
        compare(itemNamed("queueDiscover").text, "Ver fuentes")
        verify(itemNamed("queueDiscover").primary && !itemNamed("queueAddFolder").primary)
        mouseClick(itemNamed("queueDiscover"))
        tryCompare(store, "section", "sources")

        try {
            verify(store.setPluginEnabled("fixture-home", true))
            tryCompare(store, "canFindStreamableMusic", true)
            mouseClick(itemNamed("dockQueue"))
            const action = itemNamed("queueDiscover")
            verify(!!action && action.primary)
            compare(action.text, "Buscar música")
            waitForPolish(win)
            waitForRendering(action, 500)
            mouseClick(action)
            tryCompare(store, "section", "search")
            tryCompare(itemNamed("railSearchField"), "activeFocus", true)
            compare(store.searchLocalOnly, false)
            compare(store.pluginSearchPluginId, "")
            // The fixture has no search implementation and no external access.
            // A request record proves the query actually went to the provider.
            keyClick(Qt.Key_T)
            keyClick(Qt.Key_E)
            keyClick(Qt.Key_S)
            keyClick(Qt.Key_T)
            tryCompare(store, "searchQuery", "test")
            tryVerify(() => !!store.catalogRecord("fixture-home"), 3000)

            win.closeSearchAndRestoreFocus()
            tryCompare(store, "section", "sources")
            verify(!store.queueOpen && !store.searchOpen)

            store.clearSourceResults()
            store.go("home")
            tryVerify(() => itemNamed("homeSearchSources") !== null)
            compare(itemNamed("homeSearch"), null)
            verify(itemNamed("homeSettings").enabled)
            const search = itemNamed("homeSearchSources")
            compare(search.text, "Buscar en Fixture Home")
            // Item creation precedes the first painted layout and its pointer targets.
            verify(waitForRendering(search, 1000), "Search button has rendered on Home")
            capture("home-ready-plugin")
            mouseClick(search)
            tryCompare(store, "section", "search")
            tryCompare(store, "pluginSearchPluginId", "fixture-home")
            tryCompare(store, "searchExplicitSource", true)
            tryCompare(itemNamed("railSearchField"), "activeFocus", true)
            keyClick(Qt.Key_T)
            keyClick(Qt.Key_E)
            keyClick(Qt.Key_S)
            keyClick(Qt.Key_T)
            tryCompare(store, "searchQuery", "test")
            keyClick(Qt.Key_Return)
            tryCompare(store, "pluginSearchQuery", "test")
            compare(store.pluginSearchPluginId, "fixture-home")
            win.closeSearchAndRestoreFocus()
            tryCompare(store, "section", "home")

            verify(store.setSetting("internetEnabled", false))
            tryVerify(() => itemNamed("homeAddFolder")?.primary === true)
            compare(itemNamed("homeSearchSources"), null)
            compare(itemNamed("homeDiscoverMusic"), null)
            const add = itemNamed("homeAddFolder")
            verify(waitForRendering(add, 1000), "Folder button has rendered offline")
            capture("home-offline")
            cancelPicker(openPicker(add))
            compare(store.folders.length, 0)
        } finally {
            verify(store.setSetting("internetEnabled", true))
            store.clearSourceResults()
            store.queueOpen = false
            if (store.searchOpen) win.closeSearchAndRestoreFocus()
            verify(store.setPluginEnabled("fixture-home", false))
        }
    }

    function test_empty_queue_opens_folder_picker() {
        win.store.setLibraryTab("favorites")
        win.store.queueOpen = true
        tryVerify(() => itemNamed("queueAddFolder") !== null)
        const picker = openPicker(itemNamed("queueAddFolder"))
        compare(win.store.libraryTab, "songs")
        verify(!win.store.queueOpen)
        cancelPicker(picker)
        compare(win.store.folders.length, 0)
        compare(win.store.scanJob, null)
    }

    function test_open_and_cancel_data() {
        return [
            { tag: "songs", tab: "songs", name: "songAddFolder" },
            { tag: "albums", tab: "albums", name: "albumAddFolder" },
            { tag: "folders", tab: "folders", name: "libraryAddFolder" },
            { tag: "settings", name: "settingsAddFolder" },
            { tag: "search", label: "Añadir carpeta" },
            { tag: "artists", label: "Añadir música" },
            { tag: "genres", name: "genreAddFolder" }
        ]
    }

    function test_open_and_cancel(data) {
        if (data.tab) win.store.setLibraryTab(data.tab)
        else if (data.tag === "settings") win.store.openSettings(0)
        else if (data.tag === "search") win.store.openSearch()
        else win.store.go(data.tag)
        const section = win.store.section
        const findAction = () => data.name ? itemNamed(data.name) : button(data.label)
        tryVerify(() => findAction() !== null, 1500, data.tag + " has no add action")
        waitForPolish(win)
        capture("empty-" + data.tag)
        const picker = openPicker(findAction())
        cancelPicker(picker)
        compare(win.store.section, section)
        if (data.tab) compare(win.store.libraryTab, data.tab)
        compare(win.store.folders.length, 0)
        compare(win.store.scanJob, null)
    }
}
