import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "FolderRoutes"

    function initTestCase() {
        win.store.finishOnboarding()
        Theme.motion = false
    }

    function test_open_and_cancel_data() {
        return [
            { tag: "songs", tab: "songs", label: "Añadir carpeta" },
            { tag: "albums", tab: "albums", label: "Añadir carpeta" },
            { tag: "folders", tab: "folders", name: "libraryAddFolder" },
            { tag: "settings", name: "settingsAddFolder" },
            { tag: "search", label: "Añadir carpeta" },
            { tag: "artists", label: "Añadir música" },
            { tag: "genres", label: "Añadir música" }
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
