import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: testCase
    name: "SettingsAudio"
    readonly property var app: win.store
    readonly property var live: app.settings
    // Count the command, not settingsChanged: Rust also publishes a delayed
    // settings echo whose f32 JSON can differ slightly from the immediate reply.
    SignalSpy { id: commits; signalName: "committed" }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
    }

    function init() {
        verify(core.patchSettings({ambientMode: false, volume: 0.75, ambientVolume: 0.05, crossfadeMs: 0}))
        core.refreshAll()
        fuzzyCompare(live.volume, 0.75, 0.000001)
        fuzzyCompare(live.ambientVolume, 0.05, 0.000001)
        compare(live.crossfadeSeconds, 0)
        app.openSettings(2)
        tryVerify(() => !!itemNamed("settingsAmbientVolume"))
        waitForPolish(win)
    }

    function cleanup() {
        commits.target = null
        if (app.section === "settings") app.toggleSettings()
        tryVerify(() => app.section !== "settings")
    }

    function reveal(ambient) {
        const item = itemNamed(ambient ? "settingsAmbientVolume" : "settingsCrossfade")
        verify(!!item)
        let scroll = item.parent
        while (scroll && !(scroll instanceof Flickable)) scroll = scroll.parent
        verify(!!scroll)
        scroll.contentY = Math.max(0, Math.min(scroll.contentHeight - scroll.height,
                                      item.mapToItem(scroll.contentItem, 0, 0).y - 20))
        waitForPolish(scroll)
        const pos = item.mapToItem(scroll, 0, 0)
        verify(pos.y >= 0 && pos.y + item.height <= scroll.height)
        commits.target = item
        verify(commits.valid)
        commits.clear()
        return item
    }

    function controls() {
        return [{tag: "ambient", ambient: true, key: "ambientVolume", start: 0.05, finalValue: 0.3, other: 0.14},
                {tag: "crossfade", ambient: false, key: "crossfadeSeconds", start: 0, finalValue: 10, other: 4}]
    }

    function test_drag_data() { return controls() }
    function test_drag(data) {
        if (!data.ambient) {
            // The visual explanation follows the draft, but only after opening it.
            const preview = itemNamed("settingsTransitionPreview")
            verify(!!preview)
            preview.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => !!itemNamed("settingsConvergence"))
        }
        const item = reveal(data.ambient)
        const y = item.height - 8
        mousePress(item, item.width * 0.25, y)
        mouseMove(item, item.width - 1, y)
        tryCompare(item, "editing", true)
        fuzzyCompare(item.value, data.finalValue, 0.000001)
        if (!data.ambient) {
            const sketch = itemNamed("settingsConvergence")
            verify(!!sketch)
            compare(sketch.settings.crossfadeSeconds, data.finalValue)
        }
        // Deliberately outlast the old 350 ms timer: a held drag is not a commit.
        wait(390)
        const during = live[data.key]
        const changesBeforeRelease = commits.count
        mouseRelease(item, item.width - 1, y)
        fuzzyCompare(during, data.start, 0.000001)
        compare(changesBeforeRelease, 0)
        compare(commits.count, 1)
        app.toggleSettings()
        core.refreshAll()
        fuzzyCompare(live[data.key], data.finalValue, 0.000001)
        fuzzyCompare(live.volume, 0.75, 0.000001)
        compare(live.ambientMode, false)
    }

    function test_click_then_close() {
        const item = reveal(false)
        mouseClick(item, item.width - 1, item.height - 8)
        app.toggleSettings()
        compare(commits.count, 1)
        core.refreshAll()
        compare(live.crossfadeSeconds, 10)
        app.openSettings(2)
        tryVerify(() => !!itemNamed("settingsCrossfade"))
        compare(reveal(false).value, 10)
    }

    function test_keys_and_wheel_data() { return controls() }
    function test_keys_and_wheel(data) {
        const item = reveal(data.ambient)
        const y = item.height - 8
        compare(item.Accessible.role, Accessible.Slider)
        verify(item.Accessible.name.length > 0)
        item.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Right)
        fuzzyCompare(live[data.key], data.ambient ? 0.06 : 1, 0.000001)
        compare(commits.count, 1)
        core.refreshAll()
        fuzzyCompare(live[data.key], data.ambient ? 0.06 : 1, 0.000001)
        mouseWheel(item, item.width / 2, y, 0, -120)
        fuzzyCompare(live[data.key], data.start, 0.000001)
        compare(commits.count, 2)
        core.refreshAll()
        fuzzyCompare(live[data.key], data.start, 0.000001)
        mouseClick(item, 1, y)
        fuzzyCompare(item.value, data.ambient ? 0.01 : 0, 0.000001)
        commits.clear()
        keyClick(Qt.Key_Left)
        compare(commits.count, 0)
        compare(live.volume, 0.75)
    }

    function test_exit_mid_drag_data() { return controls() }
    function test_exit_mid_drag(data) {
        const item = reveal(data.ambient)
        const y = item.height - 8
        const pos = item.mapToItem(win.contentItem, item.width - 1, y)
        mousePress(item, item.width - 1, y)
        tryCompare(item, "editing", true)
        if (data.ambient) keyClick(Qt.Key_Escape)
        else app.toggleSettings()
        tryVerify(() => app.section !== "settings")
        mouseRelease(win.contentItem, pos.x, pos.y)
        compare(commits.count, 0)
        core.refreshAll()
        fuzzyCompare(live[data.key], data.start, 0.000001)
    }

    function test_external_update_data() { return controls() }
    function test_external_update(data) {
        const item = reveal(data.ambient)
        const y = item.height - 8
        mousePress(item, item.width / 2, y)
        tryCompare(item, "editing", true)
        verify(core.patchSettings(data.ambient ? {ambientVolume: data.other} : {crossfadeMs: data.other * 1000}))
        commits.clear()
        mouseMove(item, item.width - 1, y)
        mouseRelease(item, item.width - 1, y)
        compare(commits.count, 0)
        core.refreshAll()
        fuzzyCompare(item.value, data.other, 0.000001)
        fuzzyCompare(live[data.key], data.other, 0.000001)
        compare(live.volume, 0.75)
    }

    function test_unrelated_change_data() { return controls() }
    function test_unrelated_change(data) {
        const item = reveal(data.ambient)
        const y = item.height - 8
        mousePress(item, item.width / 2, y)
        verify(core.patchSettings({volume: 0.625}))
        commits.clear()
        mouseMove(item, item.width - 1, y)
        mouseRelease(item, item.width - 1, y)
        compare(commits.count, 1)
        core.refreshAll()
        fuzzyCompare(live[data.key], data.finalValue, 0.000001)
        compare(live.volume, 0.625)
    }

    function test_external_non_grid_value_is_not_a_gesture() {
        const item = reveal(true)
        for (const volume of [0.1825, 0.625]) {
            verify(app.setAmbientVolume(volume))
            commits.clear()
            item.forceActiveFocus(Qt.TabFocusReason)
            waitForPolish(win)
            core.refreshAll()
            fuzzyCompare(item.value, volume, 0.000001)
            compare(commits.count, 0)
            fuzzyCompare(live.ambientVolume, volume, 0.000001)
            compare(live.volume, 0.75)
        }
    }

    function test_seconds_to_narrow_patch() {
        const before = JSON.parse(JSON.stringify(live))
        for (const [seconds, expected] of [[-4, 0], [3.49, 3], [3.5, 4], [25, 10]]) {
            verify(app.setCrossfade(seconds))
            core.refreshAll()
            compare(live.crossfadeSeconds, expected)
            const snapshot = JSON.parse(JSON.stringify(live))
            snapshot.crossfadeSeconds = before.crossfadeSeconds
            compare(snapshot, before)
        }
        for (const invalid of [NaN, Infinity, "3", null])
            verify(!app.setCrossfade(invalid))
        core.refreshAll()
        compare(live.crossfadeSeconds, 10)
    }

    function test_ambient_mode_preserves_normal_volume() {
        verify(app.setAmbientMode(true))
        const item = reveal(true)
        commits.clear()
        mouseClick(item, item.width - 1, item.height - 8)
        compare(commits.count, 1)
        core.refreshAll()
        compare(live.ambientMode, true)
        fuzzyCompare(live.ambientVolume, 0.30, 0.000001)
        compare(item.valueText, "30 %")
        compare(live.volume, 0.75)
        verify(app.setAmbientMode(false))
        core.refreshAll()
        compare(live.volume, 0.75)
        fuzzyCompare(live.ambientVolume, 0.30, 0.000001)
    }
}
