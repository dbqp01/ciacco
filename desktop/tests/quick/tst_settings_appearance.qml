import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "SettingsAppearance"
    readonly property var app: win.store
    readonly property var prefs: app.settings
    readonly property var presets: [
        ["Ciacco", "#f2f2f2", "#ededed"], ["Zune", "#f78f1e", "#f0266f"],
        ["Naughty", "#f5004a", "#f5004a"], ["Nord", "#5e81ac", "#88c0d0"],
        ["Palenight", "#c792ea", "#a682ff"], ["Sunset", "#ff7b54", "#f26a4b"],
        ["Emerald", "#10b981", "#10b981"], ["Rosé Pine", "#ebbcba", "#e0869a"]
    ]
    readonly property var backups: ["#ededed", "#6260e3", "#f0266f", "#f5004a",
                                    "#f78f1e", "#10b981", "#3fdcdd", "#88c0d0"]
    readonly property string pair: prefs.accentColor + "/" + prefs.followAlbumCoverColor
    property var changes: []
    onPairChanged: changes.push(pair)

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        win.width = 960
        win.height = 620
        win.requestActivate()
    }

    function init() {
        if (app.section === "settings") app.toggleSettings()
        verify(app.saveSettings(Object.assign({}, app.settings, {
            accentColor: "#ededed", fallbackAccentColor: "#ededed",
            followAlbumCoverColor: true, theme: "dark", reducedMotion: true
        })))
        core.refreshAll()
        app.toggleSettings()
        tryVerify(() => !!itemNamed("themePalette-0"))
        compare(app.settingsTab, 3)
        waitForPolish(win)
        changes = []
    }

    function cleanup() {
        if (app.section === "settings") app.toggleSettings()
    }

    function reveal(name) {
        const item = itemNamed(name)
        verify(!!item, name)
        const view = itemNamed("settingsContent")
        waitForPolish(win)
        const p = item.mapToItem(view.contentItem, 0, 0)
        verify(p.x >= 0 && p.x + item.width <= view.width, name)
        if (p.y < view.contentY || p.y + item.height > view.contentY + view.height)
            view.contentY = Math.max(0, Math.min(view.contentHeight - view.height, p.y - 16))
        waitForPolish(view)
        const top = item.mapToItem(view, 0, 0).y
        verify(top >= 0 && top + item.height <= view.height, name)
        return item
    }

    function click(name) {
        mouseClick(reveal(name))
    }

    function test_presets_data() {
        return presets.map((entry, index) => ({tag: entry[0], index: index, entry: entry}))
    }

    function test_presets(data) {
        const chip = reveal("themePalette-" + data.index)
        compare(chip.Accessible.role, Accessible.RadioButton)
        compare(chip.Accessible.name, data.entry[0])
        compare(chip.modelData.chip, data.entry[1])
        compare(chip.width, 30)
        mouseClick(chip)
        compare(pair, data.entry[2] + "/false")
        compare(changes.join(","), pair)
        compare(itemNamed("themeFollowAlbum").checked, false)
        compare(String(Theme.accent), data.entry[2])
        app.toggleSettings()
        core.refreshAll()
        app.openSettings()
        tryVerify(() => !!itemNamed("themePalette-" + data.index))
        verify(itemNamed("themePalette-" + data.index).Accessible.checked)
        compare(pair, data.entry[2] + "/false")
        compare(changes.length, 1)
        compare(prefs.fallbackAccentColor, "#ededed")
    }

    function test_appearance_route_and_keyboard() {
        verify(!!withText("Tema y color"))
        const theme = reveal("themeMode-0")
        theme.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Right)
        compare(prefs.theme, "light")
        compare(Theme.light, true)
        compare(itemNamed("themeMode-1").activeFocus, true)
        keyClick(Qt.Key_End)
        compare(prefs.theme, "system")
        keyClick(Qt.Key_Home)
        compare(prefs.theme, "dark")
        keyClick(Qt.Key_Tab)
        tryCompare(itemNamed("themePalette-0"), "activeFocus", true)
        keyClick(Qt.Key_Left)
        compare(pair, "#e0869a/false")
        keyClick(Qt.Key_Right)
        compare(pair, "#ededed/false")
        keyClick(Qt.Key_Down)
        compare(pair, "#f0266f/false")
        keyClick(Qt.Key_Space)
        compare(changes.length, 3)
        compare(app.currentId, -1)
        keyClick(Qt.Key_Tab)
        tryCompare(itemNamed("themeFollowAlbum"), "activeFocus", true)
        keyClick(Qt.Key_Space)
        compare(pair, "#f0266f/true")
        compare(String(Theme.accent), "#ededed")
        keyClick(Qt.Key_Tab)
        tryCompare(itemNamed("themeFallback-0"), "activeFocus", true)
        for (let i = 1; i <= 8; ++i) {
            keyClick(Qt.Key_Right)
            const hex = backups[i % 8]
            compare(prefs.fallbackAccentColor, hex)
            compare(String(Theme.accent), hex)
            compare(pair, "#f0266f/true")
        }
        click("themePalette-1")
        compare(itemNamed("themeFollowAlbum").checked, false)
        compare(pair, "#f0266f/false")
        click("themeMode-1")
        capture("settings-zune-light")
    }

    function test_manual_hex_and_disclosure() {
        click("themeCustom")
        tryVerify(() => !!itemNamed("accentHex"))
        const accent = reveal("accentHex")
        const fallback = reveal("fallbackHex")
        accent.forceActiveFocus(Qt.TabFocusReason)
        accent.text = "#ggg000"
        keyClick(Qt.Key_Return)
        compare(changes.length, 0)
        compare(pair, "#ededed/true")
        keyClick(Qt.Key_Escape)
        compare(app.section, "settings")
        compare(accent.text, "#ededed")
        accent.text = "#eDEdeC"
        click("applyAccentHex")
        compare(pair, "#ededec/false")
        compare(changes.join(","), pair)
        verify(!!withText("Personalizada"))
        for (let i = 0; i < presets.length; ++i)
            verify(!itemNamed("themePalette-" + i).Accessible.checked)
        fallback.forceActiveFocus(Qt.TabFocusReason)
        fallback.text = " #12CC99 "
        keyClick(Qt.Key_Return)
        core.refreshAll()
        compare(prefs.fallbackAccentColor, "#12cc99")
        compare(String(Theme.accent), "#ededec")
        click("themeFollowAlbum")
        compare(String(Theme.accent), "#12cc99")
        click("themeCustom")
        tryVerify(() => !itemNamed("accentHex"))
        click("themeCustom")
        tryVerify(() => !!itemNamed("accentHex"))
        compare(itemNamed("accentHex").text, "#ededec")
        compare(itemNamed("fallbackHex").text, "#12cc99")
    }

    function test_unsaved_hex_is_not_applied() {
        click("themeCustom")
        tryVerify(() => !!itemNamed("accentHex"))
        const field = reveal("accentHex")
        field.text = "#1199cc"
        field.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Tab)
        compare(changes.length, 0)
        verify(app.setSetting("accentColor", "#3588ee"))
        compare(field.text, "#3588ee")
        app.toggleSettings()
        core.refreshAll()
        app.toggleSettings()
        tryVerify(() => !!itemNamed("themePalette-0"))
        compare(pair, "#3588ee/true")
        compare(changes.join(","), pair)
        verify(!itemNamed("themePalette-0").Accessible.checked)
        verify(!itemNamed("accentHex"))
    }
}
