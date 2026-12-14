import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "IconFamilies"
    readonly property var app: win.store
    readonly property var families: ["line", "solid", "duo"]
    readonly property var labels: ["Línea", "Sólido", "Dúo"]
    readonly property var icons: [
        "home", "library", "artists", "genres", "arrow-left", "palette", "sliders-horizontal",
        "wifi", "settings", "search", "play", "pause", "next", "prev", "shuffle", "repeat",
        "repeat-one", "queue", "volume", "volume-low", "volume-mute", "eq", "moon", "sun",
        "expand", "floating", "close", "minimize", "maximize", "restore", "folder", "refresh",
        "scan", "lyrics", "sparkle", "heart", "star", "more", "chevron-left", "chevron-right",
        "chevron-down", "plus", "trash", "edit", "check", "external", "music", "album", "timer",
        "clock", "sleep", "info", "warning", "upload", "download", "sync", "discord", "list",
        "grid", "radio", "mood"
    ]

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
        compare(shell.iconFamily, "line")
        verify(!shell.saveIconFamily("unknown"))
        compare(Theme.iconFamily, "line")
    }

    function cleanup() {
        if (app.section === "settings") app.toggleSettings()
        verify(shell.saveIconFamily("line"))
    }

    function option(key) { return itemNamed("iconFamily-" + key) }

    function checkSelection(key) {
        compare(shell.iconFamily, key)
        compare(Theme.iconFamily, key)
        compare(itemNamed("settingsTabIcon-0").family, key)
        for (let i = 0; i < families.length; i++) {
            const choice = option(families[i])
            compare(choice.Accessible.name, labels[i])
            compare(choice.Accessible.role, Accessible.RadioButton)
            compare(choice.Accessible.checked, key === families[i])
            compare(choice.activeFocusOnTab, key === families[i])
            const sample = visibleItem(x => x instanceof AppIcon && x.name === "album", choice)
            verify(sample !== null)
            compare(sample.family, families[i]) // Previews never follow the global change.
            verify(sample.width >= 16 && sample.height === sample.width)
        }
    }

    function test_catalog() {
        const glyph = visibleItem(x => x instanceof AppIcon)
        verify(glyph !== null)
        const seen = {}
        for (const key of families) {
            verify(shell.saveIconFamily(key))
            compare(glyph.family, key)
            const missing = glyph.iconPath("unknown")
            for (const icon of icons) {
                const path = glyph.iconPath(icon)
                verify(path.length > 0 && path !== missing, key + "/" + icon)
                if (icon !== "sleep") {
                    verify(!seen[path], key + "/" + icon + " duplicates " + seen[path])
                    seen[path] = key + "/" + icon
                }
            }
            compare(glyph.iconPath("sleep"), glyph.iconPath("clock"))
        }
    }

    function test_picker_data() {
        return [{tag: "dark", width: 960, height: 620}, {tag: "light", width: 1360, height: 820}]
    }

    function test_picker(data) {
        win.width = data.width
        win.height = data.height
        win.requestActivate()
        verify(app.setSetting("theme", data.tag))
        app.openSettings(3)
        tryVerify(() => !!option("line"))
        waitForPolish(win)
        checkSelection("line")
        const content = itemNamed("settingsContent")
        const picker = itemNamed("settingsIcons")
        compare(picker.Accessible.name, "Iconos")
        option("line").forceActiveFocus(Qt.TabFocusReason)
        tryVerify(() => {
            const y = picker.mapToItem(content, 0, 0).y
            return y >= 0 && y + picker.height <= content.height
        })
        mouseClick(option("solid"))
        checkSelection("solid")
        capture("icons-" + data.tag + "-solid")
        for (const [key, selected] of [[Qt.Key_Right, "duo"], [Qt.Key_Right, "line"],
                                      [Qt.Key_Left, "duo"], [Qt.Key_Up, "solid"],
                                      [Qt.Key_Home, "line"], [Qt.Key_End, "duo"],
                                      [Qt.Key_Space, "duo"], [Qt.Key_Return, "duo"]]) {
            keyClick(key)
            checkSelection(selected)
            verify(option(selected).activeFocus)
        }
        capture("icons-" + data.tag + "-duo")
        app.toggleSettings()
        app.openSettings(3)
        tryVerify(() => !!option("duo"))
        checkSelection("duo")
    }
}
