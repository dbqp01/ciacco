pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "PlayerShortcuts"
    property var tracks: []

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("downloadArtistInformation", false))
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win.store, "onboardingOpen", false)
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && win.store.addFolder(folder))
        tryCompare(win.store, "trackCount", 2, 10000)
        tryVerify(() => win.store.scanJob?.state === "done", 10000)
        tracks = win.store.albumTracks(win.store.albums[0].albumKey)
    }

    Component { id: neutral; Item { } }

    function init() {
        const store = win.store
        win.width = 1400
        store.go("home")
        store.eqOpen = false
        store.queueOpen = false
        store.playTracksList(tracks, 0)
        tryCompare(store, "currentId", tracks[0].id)
        store.pause()
        tryCompare(store, "playing", false)
        store.setVolume(0.35)
        tryVerify(() => !itemNamed("nowEq") && visibleItem(i => i instanceof EqualizerView) === null)
        waitForPolish(win)
        // A previous destination may retain focus within the window's focus
        // scope. Use a real non-control for global keyboard input.
        const surface = createTemporaryObject(neutral, win.contentItem)
        surface.forceActiveFocus()
        tryCompare(win, "activeFocusItem", surface)
    }

    function test_player_over_search() {
        const store = win.store
        win.width = 960
        keyClick(Qt.Key_K, Qt.ControlModifier)
        const field = itemNamed("railSearchField")
        tryCompare(field, "activeFocus", true)
        keyClick("u")
        compare(store.searchQuery, "u")
        waitForPolish(win)
        mouseClick(itemNamed("dockCover"))
        tryCompare(store, "nowPlayingOpen", true)
        tryVerify(() => !!itemNamed("nowEq"))
        verify(!field.activeFocus)
        keyClick(Qt.Key_E)
        verify(store.eqOpen)
        keyClick(Qt.Key_Escape)
        verify(!store.eqOpen && store.nowPlayingOpen)
        keyClick(Qt.Key_Escape)
        verify(!store.nowPlayingOpen && store.searchOpen)
        tryCompare(field, "activeFocus", true)
        compare(store.searchQuery, "u")
        keyClick(Qt.Key_Escape)
        tryCompare(store, "searchOpen", false)
    }

    function test_settings_return() {
        const store = win.store
        store.openAlbum(tracks[0].albumKey)
        const settings = itemNamed("rail-settings")
        mouseClick(settings)
        compare(store.section, "settings")
        keyClick(Qt.Key_Escape)
        compare(store.section, "library")
        compare(store.libraryTab, "albums")
        compare(store.selectedAlbumKey, tracks[0].albumKey)
        mouseClick(settings)
        compare(store.section, "settings")
        mouseClick(settings)
        compare(store.section, "library")
        compare(store.selectedAlbumKey, tracks[0].albumKey)
        store.openArtist("Darsena")
        store.openSettings(1)
        keyClick(Qt.Key_K, Qt.ControlModifier)
        verify(store.searchOpen)
        keyClick(Qt.Key_Escape)
        tryCompare(store, "section", "settings")
        tryCompare(settings, "activeFocus", true)
        keyClick(Qt.Key_Escape)
        compare(store.section, "artists")
        compare(store.selectedArtist, "Darsena")
    }

    function test_overlay_order() {
        const store = win.store
        keyClick(Qt.Key_F)
        verify(store.nowPlayingOpen)
        tryVerify(() => itemNamed("nowTab1") !== null)
        waitForPolish(win)
        mouseClick(itemNamed("nowTab1"))
        verify(itemNamed("nowTab1").Accessible.selected)
        keyClick(Qt.Key_L)
        verify(itemNamed("nowTab0").Accessible.selected)
        verify(store.nowPlayingOpen && !store.studioOpen && !store.queueOpen)
        const volume = store.player.volume
        const previous = win.activeFocusItem
        const eqBefore = JSON.stringify(store.settings.equalizer)
        keyClick(Qt.Key_E)
        verify(store.eqOpen && store.nowPlayingOpen)
        tryVerify(() => itemNamed("eqDrawer") !== null && itemNamed("eqShade") !== null)
        const drawer = itemNamed("eqDrawer")
        const shade = itemNamed("eqShade")
        verify(drawer.z > shade.z && shade.z > itemNamed("nowLayer").z)
        tryCompare(drawer, "x", Math.round((win.width - drawer.width) / 2))
        compare(shade.x, 0)
        compare(shade.width, win.width)
        compare(shade.height, win.height)
        compare(drawer.y + drawer.height, win.height - Theme.footerHeight - 14)
        verify(drawer.activeFocus)
        tryVerify(() => Math.abs(shade.opacity - 0.60) < 0.001)
        capture("dock-eq")
        keyClick(Qt.Key_Space)
        verify(!store.playing && itemNamed("nowTab0").Accessible.selected)
        // Blank space in the panel belongs to the modal, not the player.
        mouseClick(drawer, 14, 13)
        verify(store.eqOpen && itemNamed("nowTab0").Accessible.selected)
        keyClick(Qt.Key_Tab)
        const first = win.activeFocusItem
        verify(drawer.activeFocus && first !== drawer.item)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        const last = win.activeFocusItem
        const lastName = last.objectName
        verify(drawer.activeFocus && last !== first && last !== drawer.item)
        const y = last.mapToItem(drawer, 0, 0).y
        verify(y >= 0 && y + last.height <= drawer.height + 1)
        keyClick(Qt.Key_Tab)
        compare(win.activeFocusItem, first)
        const slider = visibleItem(i => i instanceof EqBandSlider, drawer)
        verify(!!slider)
        slider.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_M)
        keyClick(Qt.Key_F)
        compare(store.player.volume, volume)
        verify(store.eqOpen && store.nowPlayingOpen)
        keyClick(Qt.Key_Escape)
        verify(!store.eqOpen && store.nowPlayingOpen)
        tryCompare(win, "activeFocusItem", previous)
        tryVerify(() => !itemNamed("eqDrawer") && !itemNamed("eqShade"))
        keyClick(Qt.Key_M)
        compare(store.player.volume, 0)
        keyClick(Qt.Key_M)
        compare(store.player.volume, volume)
        mouseClick(itemNamed("nowEq"))
        verify(store.eqOpen && store.nowPlayingOpen)
        tryCompare(drawer, "x", Math.round((win.width - drawer.width) / 2))
        // The underlying tab is now outside the centered sheet. A single
        // click dismisses EQ, but cannot change the player's active tab.
        const tab = itemNamed("nowTab2")
        const hit = tab.mapToItem(win.contentItem, tab.width / 2, tab.height / 2)
        verify(hit.y < drawer.y || hit.x > drawer.x + drawer.width)
        mouseClick(tab)
        verify(!store.eqOpen && store.nowPlayingOpen)
        verify(itemNamed("nowTab0").Accessible.selected)
        tryVerify(() => !itemNamed("eqDrawer") && !itemNamed("eqShade"))
        keyClick(Qt.Key_E)
        tryCompare(drawer, "x", Math.round((win.width - drawer.width) / 2))
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        compare(win.activeFocusItem?.objectName, lastName)
        mouseClick(itemNamed("eqAutoSearch"))
        const editor = itemNamed("eqAutoQuery")
        tryCompare(win, "activeFocusItem", editor)
        keyClick("e")
        compare(editor.text, "e")
        verify(store.eqOpen && !store.autoEqSearching)
        keyClick(Qt.Key_Escape)
        verify(!store.eqOpen && store.nowPlayingOpen)
        tryVerify(() => !itemNamed("eqDrawer") && !itemNamed("eqShade"))
        compare(JSON.stringify(store.settings.equalizer), eqBefore)
        keyClick(Qt.Key_F)
        verify(!store.nowPlayingOpen)
        keyClick(Qt.Key_L)
        verify(store.nowPlayingOpen && !store.studioOpen)
        verify(itemNamed("nowTab0").Accessible.selected)
        keyClick(Qt.Key_Escape)
        verify(!store.nowPlayingOpen)
        compare(store.currentId, tracks[0].id)
        compare(store.playing, false)
    }

    function test_control_input() {
        const store = win.store
        const mute = itemNamed("dock-mute")
        mute.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(store.player.volume, 0)
        verify(!store.playing)
        const slider = itemNamed("dock-volume")
        slider.forceActiveFocus(Qt.TabFocusReason)
        for (const key of [Qt.Key_M, Qt.Key_F, Qt.Key_E, Qt.Key_L, Qt.Key_Space]) keyClick(key)
        verify(!store.playing && !store.nowPlayingOpen && !store.eqOpen)
        compare(store.player.volume, 0)
        const route = itemNamed("rail-artists")
        route.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(store.section, "artists")
        verify(!store.playing)
        keyClick(Qt.Key_E)
        verify(store.eqOpen)
        keyClick(Qt.Key_E)
        verify(!store.eqOpen)
    }

    function test_dock_skips_tab_and_keeps_transport_shortcuts() {
        const store = win.store
        const dock = itemNamed("dock-center").parent
        const surface = createTemporaryObject(neutral, win.contentItem)
        surface.forceActiveFocus()
        const start = win.activeFocusItem
        for (const forward of [true, false]) {
            const seen = new Set([start])
            for (let candidate = start.nextItemInFocusChain(forward);
                 candidate && !seen.has(candidate);
                 candidate = candidate.nextItemInFocusChain(forward)) {
                seen.add(candidate)
                for (let ancestor = candidate; ancestor; ancestor = ancestor.parent)
                    verify(ancestor !== dock, "Dock is reachable with Tab: " + candidate.objectName)
            }
        }

        mouseClick(itemNamed("dockNext"))
        tryCompare(store, "currentId", tracks[1].id)
        store.pause()
        tryCompare(store, "playing", false)
        keyClick(Qt.Key_Space)
        tryCompare(store, "playing", true)
        keyClick(Qt.Key_Space)
        tryCompare(store, "playing", false)
        keyClick(Qt.Key_Left, Qt.ControlModifier)
        tryCompare(store, "currentId", tracks[0].id)
        keyClick(Qt.Key_Right, Qt.ControlModifier)
        tryCompare(store, "currentId", tracks[1].id)
        store.pause()
    }

    function test_native_desktop_policy_after_pointer_focus() {
        const store = win.store
        // Component-level accessibility tests exercise Qt focus directly;
        // this regression explicitly installs the shipping desktop policy.
        shell.setDesktopKeyboardWindow(win)
        try {
            const focused = win.activeFocusItem
            keyClick(Qt.Key_Tab)
            compare(win.activeFocusItem, focused)
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            compare(win.activeFocusItem, focused)
            store.openNowPlaying()
            tryVerify(() => !!itemNamed("nowTab0"))
            waitForPolish(win)
            const tabs = [itemNamed("nowTab1"), itemNamed("nowTab0")]
            for (const tab of tabs) {
                waitForRendering(tab, 500)
                mouseClick(tab)
                verify(tab.Accessible.selected)
                const previousFocus = win.activeFocusItem
                keyClick(Qt.Key_Tab)
                compare(win.activeFocusItem, previousFocus)
                keyClick(Qt.Key_Space)
                tryCompare(store, "playing", true)
                keyClick(Qt.Key_Space)
                tryCompare(store, "playing", false)
                verify(tab.Accessible.selected)
            }
            store.nowPlayingOpen = false
            win.focusSearch()
            const editor = itemNamed("railSearchField")
            tryCompare(editor, "activeFocus", true)
            keyClick(Qt.Key_A, Qt.ControlModifier)
            keyClick("a")
            keyClick(Qt.Key_Space)
            keyClick("b")
            compare(store.searchQuery, "a b")
            verify(!store.playing)
            keyClick(Qt.Key_Tab)
            compare(win.activeFocusItem, editor)
            keyClick(Qt.Key_Escape)
            tryCompare(store, "searchOpen", false)
            store.openNowPlaying()
            tryVerify(() => !!itemNamed("nowEq"))
            waitForPolish(win)
            mouseClick(itemNamed("nowEq"))
            tryVerify(() => store.eqOpen && itemNamed("eqDrawer")?.activeFocus)
            const modalFocus = win.activeFocusItem
            keyClick(Qt.Key_Tab)
            compare(win.activeFocusItem, modalFocus)
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            compare(win.activeFocusItem, modalFocus)
            keyClick(Qt.Key_Escape)
            tryCompare(store, "eqOpen", false)
        } finally {
            shell.setDesktopKeyboardWindow(null)
        }
    }

    function test_transport() {
        const store = win.store
        const volume = store.player.volume
        keyClick(Qt.Key_M)
        compare(store.player.volume, 0)
        keyClick(Qt.Key_M)
        compare(store.player.volume, volume)
        keyClick(Qt.Key_E)
        verify(store.eqOpen)
        keyClick(Qt.Key_E)
        verify(!store.eqOpen)
        keyClick(Qt.Key_Space)
        tryCompare(store, "playing", true)
        keyClick(Qt.Key_Space)
        tryCompare(store, "playing", false)
        store.seekTo(1200)
        tryCompare(store, "positionMs", 1200)
        keyClick(Qt.Key_Left, Qt.ShiftModifier)
        tryCompare(store, "positionMs", 0)
        keyClick(Qt.Key_Right, Qt.ShiftModifier)
        tryCompare(store, "positionMs", store.durationMs)
        verify(!store.playing)
        store.seekTo(0)
        keyClick(Qt.Key_Right, Qt.ControlModifier)
        tryCompare(store, "currentId", tracks[1].id)
        keyClick(Qt.Key_Left, Qt.ControlModifier)
        tryCompare(store, "currentId", tracks[0].id)
        store.pause()
    }

    Component { id: field; TextField { z: 99; width: 250 } }
    Component { id: area; TextArea { z: 99; width: 250 } }
    Component { id: choices; ComboBox { z: 99; model: ["Azul", "Mar"] } }
    function test_editing() {
        const store = win.store
        store.openSettings(0)
        const volume = store.player.volume
        for (const component of [field, area, choices]) {
            const editor = createTemporaryObject(component, win.contentItem)
            editor.forceActiveFocus()
            tryCompare(editor, "activeFocus", true)
            for (const key of ["m","e","l","f"]) keyClick(key)
            if (component !== choices) {
                keyClick(Qt.Key_Space)
                compare(editor.text, "melf ")
                for (const key of [Qt.Key_Right, Qt.Key_Left, Qt.Key_Down, Qt.Key_Up, Qt.Key_K, Qt.Key_F])
                    keyClick(key, Qt.ControlModifier)
                keyClick(Qt.Key_Right, Qt.ShiftModifier)
                keyClick(Qt.Key_Escape)
            }
            compare(store.section, "settings")
            verify(!store.playing && !store.eqOpen && !store.nowPlayingOpen && !store.searchOpen)
            compare(store.currentId, tracks[0].id)
            compare(store.player.volume, volume)
            editor.visible = false
        }
    }

    function test_modal_priority() {
        const store = win.store
        store.openSettings(0)
        store.openNowPlaying()
        tryVerify(() => itemNamed("nowSleep") !== null)
        waitForPolish(win)
        mouseClick(itemNamed("nowSleep"))
        tryVerify(() => withText("Al final de la pista") !== null)
        const volume = store.player.volume
        keyClick(Qt.Key_M)
        compare(store.player.volume, volume)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !withText("Al final de la pista"))
        verify(store.nowPlayingOpen)
        store.nowPlayingOpen = false
        const picker = findChild(win, "musicFolderDialog")
        picker.popupType = Popup.Item
        const url = String(musicFolder)
        picker.currentFolder = url.slice(0, url.lastIndexOf("/") + 1)
        picker.open()
        tryCompare(picker, "visible", true)
        keyClick(Qt.Key_E)
        keyClick(Qt.Key_L)
        keyClick(Qt.Key_M)
        keyClick(Qt.Key_Escape)
        tryCompare(picker, "visible", false)
        verify(!store.eqOpen && !store.nowPlayingOpen && !store.playing)
        compare(store.section, "settings")
        compare(store.player.volume, volume)
    }
}
