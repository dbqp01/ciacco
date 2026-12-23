import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "SettingsShell"
    readonly property var app: win.store
    readonly property var titles: ["Apariencia", "Audio", "Biblioteca y Letras", "Conexiones y Sistema"]
    readonly property var symbols: ["palette", "sliders-horizontal", "library", "wifi"]
    readonly property var starts: [3, 1, 0, 5]
    readonly property var groups: [2, 1, 1, 0, 2, 3, 3, 3, 3]

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
    }

    function init() {
        win.width = 960
        win.height = 620
        win.requestActivate()
        app.go("home")
    }

    function cleanup() {
        if (app.section === "settings") app.toggleSettings()
        win.requestActivate()
    }

    function openSettings(tab) {
        app.openSettings(tab)
        tryVerify(() => !!itemNamed("settingsNavigation"))
        waitForPolish(win)
        const page = visibleItem(x => x instanceof SettingsView)
        tryCompare(page, "settingsContentReady", true)
        return page
    }

    function settingsSnapshot() {
        const snapshot = JSON.parse(JSON.stringify(app.settings))
        // Rust persists ambientVolume as f32. The write response can spell
        // it as an expanded f64, while the async read uses the shortest
        // f32 round-trip value. They must still represent the same f32.
        if (typeof snapshot.ambientVolume === "number")
            snapshot.ambientVolume = Math.fround(snapshot.ambientVolume)
        return snapshot
    }

    function compareSettings(before) {
        const after = settingsSnapshot()
        const keys = [...new Set([...Object.keys(before), ...Object.keys(after)])].sort()
        const changed = keys.filter(key => JSON.stringify(before[key]) !== JSON.stringify(after[key]))
        compare(changed, [], "Navigation changed settings: " + changed.join(", "))
    }

    function tabAt(index) {
        return itemNamed("settingsTab-" + index)
    }

    function verifyTab(index, page) {
        const button = visibleItem(x => x.objectName === "settingsTab-" + index, page)
        verify(button && button.enabled)
        compare(button.Accessible.role, Accessible.PageTab)
        compare(button.Accessible.name, titles[index])
        compare(button.Accessible.selected, groups[app.settingsTab] === index)
        const glyph = visibleItem(x => x.objectName === "settingsTabIcon-" + index, button)
        compare(glyph.name, symbols[index])
        compare(glyph.width, 16)
        verify(glyph.pathData.length > 0 && glyph.pathData !== glyph.iconPath("unknown"))
        const title = visibleItem(x => x.text === titles[index], button)
        verify(title && !title.truncated, titles[index])
    }

    function test_geometry_data() {
        return [960, 1001, 1056, 1400, 1917].map(width => ({tag: String(width), width: width}))
    }

    function test_geometry(data) {
        win.width = data.width
        if (data.width === 1001 || data.width === 1400) win.height = 900
        if (data.width === 1917) win.height = 1023
        const page = openSettings()
        const nav = itemNamed("settingsNavigation")
        const content = itemNamed("settingsContent")
        const padding = page.width < 720 ? 16 : Math.round(Math.min(60, page.width * .035))
        const margin = Math.max(padding, (page.width - 1240) / 2)
        const rail = itemNamed("settingsRail")
        const origin = nav.mapToItem(page, 0, 0)
        compare(nav.Accessible.role, Accessible.PageTabList)
        compare(nav.Accessible.name, "Secciones de ajustes")
        // The header has its own search row, below the window chrome and
        // above the persistent category tabs.
        const search = itemNamed("settingsSearch")
        const at = search.mapToItem(page, 0, 0)
        verify(at.x >= margin && at.x + search.width <= page.width - margin)
        verify(at.y >= 25 && at.y + search.height < origin.y)
        compare(search.Accessible.name, "Buscar en ajustes")
        compare(rail.x, margin)
        compare(rail.width, page.width - 2 * margin)
        verify(origin.x >= margin)
        verify(origin.y >= 25, "Window title bar must not steal tab clicks")
        compare(origin.x + nav.width, page.width - margin)
        compare(nav.height, 40)
        verify(origin.y + nav.height < content.y)
        compare(content.x, margin)
        compare(content.x + content.width, page.width - margin)
        for (let i = 0; i < 4; i++) {
            verifyTab(i, page)
            const tab = tabAt(i)
            const left = tab.mapToItem(nav, 0, 0).x
            verify(left >= 0 && left + tab.width <= nav.width, "Tab clipped: " + i)
        }
        for (const group of ["themeMode", "themePalette", "themeFallback"]) {
            const first = itemNamed(group + "-0").mapToItem(content, 0, 0).y
            for (let i = 0; i < (group === "themeMode" ? 3 : 8); i++) {
                const chip = itemNamed(group + "-" + i)
                verify(chip && chip.visible && chip.enabled)
                const p = chip.mapToItem(content, 0, 0)
                compare(p.y, first, "Unexpected second row: " + chip.objectName)
                verify(chip.width >= 24 && chip.height >= 24)
                verify(p.x >= 0 && p.x + chip.width <= content.width, "Clipped: " + chip.objectName)
                verify(p.y >= 0 && p.y + chip.height <= content.height, "Below fold: " + chip.objectName)
            }
        }
        compare(itemNamed("settingsBack").Accessible.name, "Volver a la biblioteca")
        compare(app.settingsTab, 3)
        const theme = itemNamed("settingsThemeSection")
        const motion = itemNamed("settingsMotionSection")
        const themePos = theme.mapToItem(content, 0, 0)
        const motionPos = motion.mapToItem(content, 0, 0)
        if (data.width >= 1400) {
            // Both lanes still have room for a readable label and its control.
            verify(theme.width >= 475 && motion.width >= 475)
            verify(theme.width <= 620 && motion.width <= 620)
            compare(themePos.y, motionPos.y)
            verify(motionPos.x >= themePos.x + theme.width + 18)
            verify(!itemNamed("settingsJumpMotion"))
        } else {
            // A 960px window is not 960px of settings: it shares the app rail.
            compare(themePos.x, motionPos.x)
            verify(theme.width >= content.width - 12)
            verify(motionPos.y >= themePos.y + theme.height + 18)
            verify(!!itemNamed("settingsJumpMotion"))
            verify(!itemNamed("settingsLens"))
        }
        if (data.width === 1056) {
            const custom = itemNamed("themeCustom")
            // Custom colors can scroll but must remain discoverable by focus.
            custom.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => custom.mapToItem(content, 0, 0).y + custom.height <= content.height)
        }
        if (data.width === 960 || data.width === 1400)
            capture(data.width === 960 ? "settings-compact" : "settings-normal")
    }

    function test_search_finds_destinations_without_changing_preferences() {
        openSettings(3)
        const search = itemNamed("settingsSearch")
        const settings = settingsSnapshot()
        const update = JSON.stringify(app.updateInfo)
        search.forceActiveFocus(Qt.TabFocusReason)
        for (const [query, tab] of [["actualizacion", 7], ["permiso", 6], ["ecualizador", 1],
                                    ["CARPETA", 0], ["Whisper", 4], ["flotante", 2]]) {
            search.text = query
            const name = "settingsSearchResult-" + tab
            tryVerify(() => !!itemNamed(name), 1000, query)
            const item = itemNamed(name)
            compare(item.Accessible.name, app.settingsSections[tab])
            verify(item.Accessible.description.length > item.Accessible.name.length)
        }
        search.text = "no hay coincidencia xyz"
        tryVerify(() => !!withText("No hay resultados"))
        keyClick(Qt.Key_Escape)
        compare(search.text, "")
        compare(app.section, "settings")
        compare(app.settingsTab, 3)
        search.text = "actualización GitHub"
        tryVerify(() => !!itemNamed("settingsSearchResult-7"))
        capture("settings-search")
        keyClick(Qt.Key_Down)
        tryCompare(itemNamed("settingsSearchResult-7"), "activeFocus", true)
        keyClick(Qt.Key_Space)
        compare(app.settingsTab, 7)
        compare(search.text, "")
        tryVerify(() => !!itemNamed("settingsPanel-7"))
        const panel = itemNamed("settingsPanel-7")
        const content = itemNamed("settingsContent")
        tryVerify(() => {
            const y = panel.mapToItem(content, 0, 0).y
            return y >= 0 && y + 28 <= content.height
        })
        compare(JSON.stringify(app.updateInfo), update)
        compareSettings(settings)
    }

    function test_silent_samples_are_opt_in() {
        const savedReduced = app.settings.reducedMotion === true
        const savedLite = app.settings.liteMode === true
        const savedIntensity = app.settings.bloomIntensity || "intense"
        verify(app.setSetting("reducedMotion", false))
        verify(app.setSetting("liteMode", false))
        verify(app.setSetting("bloomIntensity", "intense"))
        try {
            openSettings(3)
            const prefs = settingsSnapshot()
            const jump = itemNamed("settingsJumpMotion")
            const content = itemNamed("settingsContent")
            verify(!!jump && jump.mapToItem(content, 0, 0).y + jump.height <= content.height)
            // The shortcut is reachable without looking below the Theme controls.
            jump.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            const backToTheme = itemNamed("settingsJumpTheme")
            tryCompare(backToTheme, "activeFocus", true)
            tryVerify(() => {
                const section = itemNamed("settingsMotionSection")
                const top = section.mapToItem(content.contentItem, 0, 0).y
                const maxY = Math.max(content.originY, content.originY + content.contentHeight - content.height)
                // At some font metrics the last section cannot align at the
                // top without scrolling past the end of the page.
                const expected = Math.min(maxY, Math.max(content.originY, top))
                const headerY = backToTheme.mapToItem(content, 0, 0).y
                return Math.abs(content.contentY - expected) <= 3
                    && headerY >= -3 && headerY + backToTheme.height <= content.height
            })
            compare(app.settingsTab, 3)
            compareSettings(prefs)
            verify(!itemNamed("settingsLens"))
            capture("settings-motion-compact")
            const lava = itemNamed("bloomStyle-lava")
            verify(!!lava)
            lava.forceActiveFocus(Qt.TabFocusReason)
            verify(!itemNamed("settingsLens"), "A focused style must not mount the preview")
            const show = itemNamed("settingsShowAppearancePreview")
            verify(!!show)
            show.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => !!itemNamed("settingsLens"))
            const sample = () => visibleItem(x => x.objectName.startsWith("bloomField-"))
            verify(!sample(), "Opening the preview mounts only the still")
            tryVerify(() => !!itemNamed("settingsPlayPreview")?.enabled)
            const play = itemNamed("settingsPlayPreview")
            play.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => !!sample(), 1800)
            keyClick(Qt.Key_Return)
            tryVerify(() => !sample(), 1800)
            show.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => !itemNamed("settingsLens"))
            backToTheme.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryCompare(jump, "activeFocus", true)
            tryVerify(() => content.contentY < 3)
            compare(app.playing, false)
        } finally {
            verify(app.setSetting("reducedMotion", savedReduced))
            verify(app.setSetting("liteMode", savedLite))
            verify(app.setSetting("bloomIntensity", savedIntensity))
        }

        openSettings(2)
        verify(!itemNamed("settingsConvergence"))
        const preview = itemNamed("settingsTransitionPreview")
        verify(!!preview && preview.enabled)
        preview.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => !!itemNamed("settingsConvergence"), 1800)
        keyClick(Qt.Key_Return)
        tryVerify(() => !itemNamed("settingsConvergence"), 1800)
        compare(app.playing, false)
    }

    function test_task_order_and_direct_plugins_link() {
        win.width = 1400
        win.height = 900
        openSettings(1)
        const output = withText("Salida de audio")
        const eq = itemNamed("settingsProfilePlot")
        const doc = itemNamed("settingsContent")
        verify(!!output && !!eq)
        verify(output.mapToItem(doc, 0, 0).y < eq.mapToItem(doc, 0, 0).y)
        capture("settings-audio-task-order")
        app.openSettings(0)
        tryVerify(() => !!itemNamed("settingsLibraryPlugins"))
        const plugins = itemNamed("settingsLibraryPlugins")
        const wantInternet = app.internetEnabled
        plugins.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(app, "section", "sources")
        compare(app.internetEnabled, wantInternet)
        compare(app.marketplaceLoading, false)
    }

    function test_back_and_general_entry() {
        app.openAlbum("Álbum de prueba")
        openSettings(0)
        verify(!!itemNamed("settingsAddFolder"))
        // The asynchronous Settings loader can expose both controls before it
        // sizes the rail: the search field then covers the Back hit target.
        const back = itemNamed("settingsBack"), search = itemNamed("settingsSearch")
        verify(!!back && !!search)
        tryVerify(() => back.mapToItem(win.contentItem, back.width, 0).x
                  <= search.mapToItem(win.contentItem, 0, 0).x,
                  3000, "Back must be laid out to the left of the search field")
        mouseClick(back)
        tryCompare(app, "section", "library")
        compare(app.libraryTab, "albums")
        compare(app.selectedAlbumKey, "Álbum de prueba")
        app.toggleSettings()
        tryCompare(app, "settingsTab", 3)
        // Reopening can expose the tab before the async rail gives it a hit target.
        tryVerify(() => {
            const audio = tabAt(1), rail = itemNamed("settingsNavigation")
            if (!audio || !rail || !audio.enabled || audio.width <= 0 || audio.height <= 0)
                return false
            const pos = audio.mapToItem(rail, 0, 0)
            return pos.x >= 0 && pos.x + audio.width <= rail.width
                    && pos.y >= 0 && pos.y + audio.height <= rail.height
                    && itemNamed("settingsPanel-3") !== null
        })
        mouseClick(tabAt(1))
        compare(app.settingsTab, 1)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "section", "library")
        compare(app.selectedAlbumKey, "Álbum de prueba")
        app.runCommand("settings")
        tryCompare(app, "settingsTab", 3)
        tryVerify(() => !!itemNamed("settingsPanel-3"))
    }

    function test_destination_links_and_no_requests() {
        const before = JSON.stringify(app.updateInfo)
        const sync = app.syncInfo.running
        app.marketplaceError = "Conservar hasta la siguiente consulta"
        const page = openSettings()
        const content = itemNamed("settingsContent")
        for (const i of [0, 1, 2, 3, 4, 5, 6, 7, 8, 5, 3]) {
            app.openSettings(i)
            tryVerify(() => !!itemNamed("settingsPanel-" + i), 1800)
            const panel = itemNamed("settingsPanel-" + i)
            verify(!!panel, "Destination " + i)
            tryVerify(() => {
                const y = panel.mapToItem(content, 0, 0).y
                return y >= 0 && y + 28 <= content.height
            }, 1800, "Destination not in the viewport: " + i)
            compare(panel.Accessible.role, Accessible.Pane)
            compare(panel.Accessible.name, app.settingsSections[i])
            for (let k = 0; k < 4; k++) verifyTab(k, page)
            compare(app.marketplaceLoading, false)
            compare(app.marketplaceError, "Conservar hasta la siguiente consulta")
            compare(app.syncInfo.running, sync)
            compare(JSON.stringify(app.updateInfo), before)
        }
        app.marketplaceError = ""
    }

    function test_updates_link_stays_visible_when_previous_row_finishes_layout() {
        openSettings(6)
        const content = itemNamed("settingsContent")
        const earlier = itemNamed("settingsPanel-6")
        app.openSettings(7)
        tryVerify(() => !!itemNamed("settingsPanel-7"))
        const updates = itemNamed("settingsPanel-7")
        const destinationVisible = () => {
            const y = updates.mapToItem(content, 0, 0).y
            return y >= 0 && y + 28 <= content.height
        }
        tryVerify(destinationVisible, 1800, "Updates must start in the viewport")
        const start = updates.mapToItem(content.contentItem, 0, 0).y
        // Emulate an earlier section growing after Updates was placed.
        const block = Qt.createQmlObject('import QtQuick; Item { width: 1 }', earlier, "lateSettingsBlock")
        verify(block)
        try {
            block.height = content.height + 180
            tryVerify(() => updates.mapToItem(content.contentItem, 0, 0).y > start + content.height)
            tryVerify(destinationVisible, 1800, "Actualizaciones must stay visible after late layout")

            const aligned = content.contentY
            mouseWheel(content, 2, content.height / 2, 0, 120, Qt.NoButton, Qt.NoModifier, 0)
            tryVerify(() => content.contentY < aligned)
            tryCompare(content, "moving", false)
            const manual = content.contentY
            const afterFirstLayout = updates.mapToItem(content.contentItem, 0, 0).y
            block.height += 180
            tryVerify(() => updates.mapToItem(content.contentItem, 0, 0).y > afterFirstLayout + 150)
            // Flush the queued reveal without waiting for a now-clipped item to render.
            let settled = false
            Qt.callLater(() => { settled = true })
            tryVerify(() => settled)
            compare(content.contentY, manual, "A later reflow must not undo deliberate scrolling")
        } finally {
            block.destroy()
        }
    }

    function test_lyrics_lookup_explains_blocked_internet_without_changing_consent() {
        const originalInternet = app.settings.internetEnabled !== false
        const originalLookup = app.settings.downloadLyricsOnline === true
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("internetEnabled", false))
        tryCompare(win, "active", true)
        openSettings(4)
        tryVerify(() => !!itemNamed("settingsLyricsInternet"))
        const lookup = itemNamed("settingsLyricsLookup")
        verify(lookup && !lookup.checked && !lookup.enabled)
        const link = itemNamed("settingsLyricsInternet")
        const region = itemNamed("settingsContent")
        // A static offscreen view need not repaint. Wait for settled hit
        // geometry, then let the real click prove this link can be used.
        waitForPolish(region)
        tryVerify(() => {
            const point = link.mapToItem(region, 0, 0)
            return link.visible && link.enabled && !region.moving && link.width > 0 && link.height > 0
                && point.x >= 0 && point.x + link.width <= region.width
                && point.y >= 0 && point.y + link.height <= region.height
        }, 2000, "Internet link should be fully clickable at 960×620")
        mouseClick(link)
        tryCompare(app, "settingsTab", 6)
        tryVerify(() => !!itemNamed("settingsInternetEnabled"))
        verify(!itemNamed("settingsInternetEnabled").checked)
        verify(!app.settings.downloadLyricsOnline)
        verify(!app.internetEnabled)

        verify(app.setSetting("internetEnabled", true))
        openSettings(4)
        tryVerify(() => !!itemNamed("settingsLyricsLookup")?.enabled)
        verify(!itemNamed("settingsLyricsLookup").checked)
        verify(!itemNamed("settingsLyricsInternet"))
        verify(app.setSetting("downloadLyricsOnline", originalLookup))
        verify(app.setSetting("internetEnabled", originalInternet))
    }

    function test_examples_follow_settings_without_starting_services() {
        openSettings(2)
        const levels = itemNamed("settingsLevelPair")
        verify(!!levels)
        const original = app.settings.ambientMode === true
        try {
            verify(app.setAmbientMode(true))
            tryVerify(() => levels.Accessible.name.includes("Activo: Ambiente"))
            compare(app.playing, false)

            app.openSettings(4)
            tryVerify(() => !!itemNamed("settingsLyricRoute"), 1800)
            const flow = itemNamed("settingsLyricRoute")
            verify(!!flow)
            const plan = app.settings.localSyncPlan || "lite"
            try {
                verify(app.setSetting("localSyncPlan", "lite"))
                tryVerify(() => flow.Accessible.name.includes("Letra existente"))
                verify(app.setSetting("localSyncPlan", "basic"))
                tryVerify(() => flow.Accessible.name.includes("Transcribir"))
                compare(app.localAlignBusy, false)
            } finally {
                app.setSetting("localSyncPlan", plan)
            }
            app.openSettings(6)
            tryVerify(() => !!itemNamed("settingsLibraryReach"), 1800)
            const sources = itemNamed("settingsLibraryReach")
            verify(sources.Accessible.name.includes("Tu biblioteca"))
            compare(app.marketplaceLoading, false)
        } finally {
            app.setAmbientMode(original)
        }
    }

    function test_keyboard() {
        openSettings()
        const back = itemNamed("settingsBack")
        back.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Tab)
        tryCompare(itemNamed("settingsSearch"), "activeFocus", true)
        keyClick(Qt.Key_Tab)
        tryCompare(tabAt(0), "activeFocus", true)
        for (const [key, index] of [[Qt.Key_Right, 1], [Qt.Key_Down, 2], [Qt.Key_End, 3],
                                     [Qt.Key_Right, 0], [Qt.Key_Up, 3], [Qt.Key_Left, 2],
                                     [Qt.Key_Home, 0], [Qt.Key_Return, 0], [Qt.Key_Space, 0]]) {
            keyClick(key)
            compare(app.settingsTab, starts[index])
            tryCompare(tabAt(index), "activeFocus", true)
        }
        keyClick(Qt.Key_Tab)
        const content = itemNamed("settingsContent")
        tryVerify(() => !!visibleItem(x => x.activeFocus && x.activeFocusOnTab, content))
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        tryCompare(tabAt(0), "activeFocus", true)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        tryCompare(itemNamed("settingsSearch"), "activeFocus", true)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        tryCompare(back, "activeFocus", true)
        keyClick(Qt.Key_Return)
        tryCompare(app, "section", "home")
    }

    function test_keyboard_reveals_audio_controls() {
        openSettings(1)
        tabAt(1).forceActiveFocus(Qt.TabFocusReason)
        const content = itemNamed("settingsContent")
        let reached = false
        for (let i = 0; i < 60; ++i) {
            keyClick(Qt.Key_Tab)
            const current = win.activeFocusItem
            verify(current && visibleItem(x => x === current, content), "Lost focus at " + i)
            tryVerify(() => {
                const y = current.mapToItem(content, 0, 0).y
                return y >= 0 && y + current.height <= content.height
            }, 700, "Clipped focus at " + i)
            if (current === itemNamed("settingsAmbientVolume")) {
                reached = true
                break
            }
        }
        verify(reached)
        verify(content.contentY > 0)
        for (let step = 0; step < 60 && !tabAt(1).activeFocus; ++step) {
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            const focused = win.activeFocusItem
            if (focused !== tabAt(1)) {
                tryVerify(() => {
                    const top = focused.mapToItem(content, 0, 0).y
                    return top >= 0 && top + focused.height <= content.height
                }, 700, "Backtab clipping at " + step)
            }
        }
        compare(tabAt(1).activeFocus, true)
    }

    // A separate viewport exercises the compact rule below Main's 960 px
    // minimum, without changing the real application's window constraints.
    Component {
        id: viewport
        Window {
            width: 720
            height: 500
            visible: true
            flags: Qt.FramelessWindowHint | Qt.Window
            color: Theme.bg
            SettingsView {
                x: 64
                y: 34
                width: parent.width - x
                height: parent.height - y - 88
                store: qa.app
            }
        }
    }

    function test_wrapped_navigation_data() {
        return [720, 432].map(width => ({tag: String(width), width: width}))
    }

    function test_wrapped_navigation(data) {
        app.settingsTab = 3
        const frame = createTemporaryObject(viewport, null, {width: data.width})
        verify(!!frame)
        tryCompare(frame, "visible", true)
        tryVerify(() => !!visibleItem(x => x instanceof SettingsView, frame.contentItem))
        const page = visibleItem(x => x instanceof SettingsView, frame.contentItem)
        tryVerify(() => !!visibleItem(x => x.objectName === "settingsNavigation", page))
        const nav = visibleItem(x => x.objectName === "settingsNavigation", page)
        waitForPolish(frame)
        compare(nav.width, page.width - 32)
        compare(nav.height, data.width === 720 ? 40 : 88)
        for (let i = 0; i < 4; i++) {
            verifyTab(i, page)
            const button = visibleItem(x => x.objectName === "settingsTab-" + i, page)
            const p = button.mapToItem(page, 0, 0)
            verify(p.x >= 16 && p.x + button.width <= page.width - 16)
            verify(p.y >= 0 && p.y + button.height <= page.height)
            mouseClick(button)
            compare(app.settingsTab, starts[i])
        }
        frame.requestActivate()
        const back = visibleItem(x => x.objectName === "settingsBack", page)
        back.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(back, "activeFocus", true)
        keyClick(Qt.Key_Tab)
        tryCompare(visibleItem(x => x.objectName === "settingsSearch", page), "activeFocus", true)
        keyClick(Qt.Key_Tab)
        tryVerify(() => frame.activeFocusItem?.objectName === "settingsTab-3", 900)
        keyClick(Qt.Key_Right)
        compare(app.settingsTab, 3)
        keyClick(Qt.Key_Tab)
        tryVerify(() => !!visibleItem(x => x === frame.activeFocusItem,
                    visibleItem(x => x.objectName === "settingsPanel-3", page)), 900)
        frame.close()
    }
}
