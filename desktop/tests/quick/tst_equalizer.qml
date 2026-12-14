import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: testCase
    name: "Equalizer"
    property var fixtureEq
    readonly property var live: win.store.settings.equalizer

    // Background settings refreshes can independently normalize ambientVolume.
    readonly property string eqState: JSON.stringify(live)
    SignalSpy { id: changes; target: testCase; signalName: "eqStateChanged" }

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        const filter = {kind: "peak", frequency: 850, gainDb: 2, q: 1}
        fixtureEq = clone(live)
        fixtureEq.enabled = false
        fixtureEq.preset = "Flat"
        fixtureEq.bands = Array(10).fill(0)
        fixtureEq.autoEq = {name: "Auriculares de prueba", preampDb: -4.5, filters: [filter]}
        fixtureEq.autoEqEnabled = true
        fixtureEq.bassGainDb = 2.5
        fixtureEq.bassFrequencyHz = 103
        fixtureEq.balance = -0.125
        fixtureEq.loudness = true
        fixtureEq.parametricBands = [filter]
    }

    function init() {
        verify(win.store.saveEqualizer(fixtureEq))
        tryCompare(live, "bassFrequencyHz", 103)
        win.store.eqOpen = true
        tryVerify(() => itemNamed("eqPreset") !== null)
        waitForPolish(win)
    }

    function cleanup() {
        const preset = itemNamed("eqPreset")
        if (preset && preset.popup.visible) preset.popup.close()
        win.store.eqOpen = false
        tryVerify(() => itemNamed("eqDrawer") === null)
    }

    function clone(value) { return JSON.parse(JSON.stringify(value)) }

    function otherControls(value) {
        const eq = clone(value)
        delete eq.enabled
        delete eq.preset
        delete eq.bands
        return JSON.stringify(eq)
    }

    function reveal(name) {
        const scroll = itemNamed("eqScroll")
        const item = itemNamed(name)
        verify(!!item && !!scroll, name)
        waitForPolish(win)
        const y = item.mapToItem(scroll.contentItem, 0, 0).y
        scroll.contentY = Math.max(0, Math.min(scroll.contentHeight - scroll.height, y - 12))
        waitForPolish(scroll)
        const at = item.mapToItem(scroll, 0, 0)
        verify(at.y >= 0 && at.y + item.height <= scroll.height, name)
        return item
    }

    // Canonical v4.6.2 curves, plus the four distinct profiles shipped by v5.
    function test_presets_data() {
        return [
            {tag: "Flat", index: 0, label: "Plano", bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]},
            {tag: "Bass Boost", index: 1, label: "Más graves", bands: [6, 5, 4, 2, 0.5, 0, 0, 0.5, 1, 1.5]},
            {tag: "Rock", index: 2, label: "Rock", bands: [4.5, 3.5, 2, 0.5, -1, -0.5, 1.5, 3, 4, 4.5]},
            {tag: "Pop", index: 3, label: "Pop", bands: [-1, 1.5, 3.5, 4, 2.5, 0, -1, -1, 1, 2]},
            {tag: "Electronic", index: 4, label: "Electrónica", bands: [5, 4, 1.5, 0, -1.5, 1, 2.5, 3.5, 4.5, 5]},
            {tag: "Acoustic", index: 5, label: "Acústica", bands: [2.5, 2, 1, 1, 2, 1.5, 2.5, 3, 2.5, 1.5]},
            {tag: "Vocal", index: 6, label: "Voces", bands: [-2, -1.5, 0, 2.5, 4.5, 4.5, 3, 1.5, 0, -1]},
            {tag: "Jazz", index: 7, label: "Jazz", bands: [3, 2, 1, 2, -1, -1, 0, 1.5, 2.5, 3]},
            {tag: "Cálido", index: 8, label: "Cálido", bands: [4, 3, 1.5, 0.5, 0, -0.5, -1, -1, 0, 0.5]},
            {tag: "Voz", index: 9, label: "Voz", bands: [-1.5, -1, 0, 1.5, 2.5, 2.5, 1.5, 0.5, -0.5, -1]},
            {tag: "Graves", index: 10, label: "Graves", bands: [5, 4, 2.5, 1, 0, -1, -1.5, -1, 0, 0]},
            {tag: "Agudos", index: 11, label: "Agudos", bands: [-1, -1, -0.5, 0, 0.5, 1, 2, 3, 3.5, 3]}
        ]
    }

    function test_presets(data) {
        const before = otherControls(live)
        const preset = reveal("eqPreset")
        mouseClick(preset)
        tryCompare(preset.popup, "visible", true)
        const list = preset.popup.contentItem
        tryCompare(list, "count", 12)
        list.positionViewAtIndex(data.index, ListView.Contain)
        waitForPolish(list)
        tryVerify(() => list.itemAtIndex(data.index) !== null)
        const choice = list.itemAtIndex(data.index)
        compare(choice.text, data.label)
        if (data.index === 1) capture("eq-profiles")
        mouseClick(choice)
        tryCompare(preset.popup, "visible", false)
        compare(live.preset, data.tag)
        compare(live.bands.join(","), data.bands.join(","))
        verify(live.enabled)
        compare(preset.displayText, data.label)
        compare(preset.currentIndex, data.index)
        compare(otherControls(live), before)
        verify(win.store.eqOpen)
        core.refreshAll()
        compare(live.preset, data.tag)
        compare(live.bands.join(","), data.bands.join(","))
    }

    function test_existing_profiles_data() {
        return [
            {tag: "Personalizada", display: "Personalizado"},
            {tag: "Custom", display: "Personalizado"},
            {tag: "Vocal", display: "Vocal"},
            {tag: "Mi estudio: <azul>", display: "Mi estudio: <azul>"}
        ]
    }

    function test_existing_profiles(data) {
        const saved = clone(live)
        saved.preset = data.tag
        saved.bands[4] = -2.75
        verify(win.store.saveEqualizer(saved))
        const before = JSON.stringify(live)
        changes.clear()
        const preset = reveal("eqPreset")
        compare(preset.currentIndex, -1)
        compare(preset.displayText, data.display)
        mouseClick(preset)
        tryCompare(preset.popup, "visible", true)
        keyClick(Qt.Key_Escape)
        tryCompare(preset.popup, "visible", false)
        verify(win.store.eqOpen)
        keyClick(Qt.Key_Escape)
        tryCompare(win.store, "eqOpen", false)
        win.store.eqOpen = true
        tryVerify(() => itemNamed("eqPreset") !== null)
        compare(JSON.stringify(live), before)
        compare(changes.count, 0)
    }

    function test_preset_keyboard() {
        const before = otherControls(live)
        const preset = reveal("eqPreset")
        preset.forceActiveFocus(Qt.TabFocusReason)
        changes.clear()
        keyClick(Qt.Key_Space)
        tryCompare(preset.popup, "visible", true)
        keyClick(Qt.Key_Home)
        keyClick(Qt.Key_Down)
        tryCompare(preset, "highlightedIndex", 1)
        compare(changes.count, 0)
        keyClick(Qt.Key_Return)
        tryCompare(preset.popup, "visible", false)
        compare(preset.currentIndex, 1)
        compare(live.preset, "Bass Boost")
        compare(changes.count, 1)
        verify(preset.activeFocus && win.store.eqOpen)
        compare(otherControls(live), before)
    }

    function test_edited_profile_data() {
        return [
            {tag: "same", sameProfile: true, reset: false},
            {tag: "same-reset", sameProfile: true, reset: true},
            {tag: "different", sameProfile: false, reset: false},
            {tag: "different-reset", sameProfile: false, reset: true},
            {tag: "same-name-new-filters", sameProfile: false, reset: false},
            {tag: "different-preset", sameProfile: false, reset: false}
        ]
    }

    function test_edited_profile(data) {
        const panel = itemNamed("eqDrawer").item
        const band = reveal("eqBand-4")
        band.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Up)
        compare(band.gainDb, 0.5)
        verify(panel.draftEq !== null)
        // Mimic a settings refresh arriving before the pending edit is saved.
        const updated = clone(live)
        updated.autoEq.preampDb = -8.5
        updated.autoEqEnabled = false
        updated.loudness = false
        updated.bands[7] = -2.5
        if (data.tag === "same-name-new-filters") updated.autoEq.filters[0].frequency = 630
        else if (data.tag === "different-preset") updated.preset = "Otro ajuste"
        else if (!data.sameProfile) updated.autoEq.name = "Otra referencia"
        verify(win.store.saveEqualizer(updated))
        const expected = clone(live)
        changes.clear()
        if (data.reset) {
            mouseClick(reveal("eqResetBands"))
            expected.preset = "Flat"
            expected.bands = Array(10).fill(0)
        } else if (data.sameProfile) {
            expected.preset = "Custom"
            expected.enabled = true
            expected.bands[4] = 0.5
        }
        tryVerify(() => panel.draftEq === null)
        compare(changes.count, data.sameProfile || data.reset ? 1 : 0)
        compare(JSON.stringify(live), JSON.stringify(expected))
        win.store.eqOpen = false
        core.refreshAll()
        compare(JSON.stringify(live), JSON.stringify(expected))
    }

    function test_deferred_multiband() {
        const panel = itemNamed("eqDrawer").item
        panel.updateMultibandBand("mid", "thresholdDb", -24)
        panel.updateMultiband("enabled", true)
        const updated = clone(live)
        updated.multiband.mid.ratio = 2.5
        verify(win.store.saveEqualizer(updated))
        tryVerify(() => panel.draftEq === null)
        compare(live.multiband.mid.thresholdDb, -24)
        compare(live.multiband.mid.ratio, 2.5)
        verify(live.multiband.enabled)
        verify(!live.enabled)
    }

    function test_advanced_focus() {
        const next = clone(live)
        next.parametricBands[0].frequency = 850.375
        next.parametricBands[0].gainDb = 2.125
        next.parametricBands[0].q = 1.125
        next.multiband.lowCrossoverHz = 225.5
        verify(win.store.saveEqualizer(next))
        const before = eqState
        changes.clear()
        for (const name of ["eqLowFrequency", "eqHighFrequency", "eqThreshold-mid", "eqRatio-mid",
                            "eqMakeup-low", "eqParamFrequency-0", "eqParamGain-0", "eqParamQ-0"]) {
            const field = reveal(name)
            field.forceActiveFocus(Qt.TabFocusReason)
            verify(field.activeFocus)
            keyClick(Qt.Key_Tab)
        }
        tryVerify(() => itemNamed("eqDrawer").item.draftEq === null)
        compare(changes.count, 0)
        compare(eqState, before)
    }

    function test_advanced_input_data() {
        return [
            {tag: "enter", field: "eqParamFrequency-0", input: "960", key: Qt.Key_Return},
            {tag: "tab", field: "eqLowFrequency", input: "345,5", key: Qt.Key_Tab},
            {tag: "escape", field: "eqLowFrequency", input: "345", key: Qt.Key_Escape},
            {tag: "invalid", field: "eqParamFrequency-0", input: "45x", key: Qt.Key_Return},
            {tag: "out-of-range", field: "eqLowFrequency", input: "99999", key: Qt.Key_Tab},
            {tag: "same-field", field: "eqLowFrequency", input: "345", key: Qt.Key_Tab},
            {tag: "same-field-parametric", field: "eqParamFrequency-0", input: "900", key: Qt.Key_Tab},
            {tag: "new-profile-parametric", field: "eqParamFrequency-0", input: "900", key: Qt.Key_Return},
            {tag: "new-profile", field: "eqLowFrequency", input: "345", key: Qt.Key_Return}
        ]
    }

    function test_advanced_input(data) {
        const editor = reveal(data.field)
        editor.forceActiveFocus(Qt.TabFocusReason)
        editor.selectAll()
        for (const ch of data.input)
            keyClick(ch === "," ? Qt.Key_Comma : ch.toUpperCase().charCodeAt(0))
        compare(editor.text, data.input)
        if (data.tag.startsWith("new-profile") || data.tag.startsWith("same-field")) {
            const next = clone(live)
            if (data.tag.startsWith("new-profile")) next.autoEq.name = "Auriculares B"
            else if (data.tag === "same-field-parametric") next.parametricBands[0].frequency = 885.5
            else next.multiband.lowCrossoverHz = 445.5
            verify(win.store.saveEqualizer(next))
        }
        const expected = clone(live)
        changes.clear()
        keyClick(data.key)
        verify(win.store.eqOpen)
        if (data.tag === "enter") expected.parametricBands[0].frequency = 960
        if (data.tag === "tab") expected.multiband.lowCrossoverHz = 345.5
        const field = itemNamed(data.field)
        compare(field.text, field.formatted)
        itemNamed("eqResetBands").forceActiveFocus(Qt.TabFocusReason)
        tryVerify(() => itemNamed("eqDrawer").item.draftEq === null)
        compare(changes.count, data.tag === "enter" || data.tag === "tab" ? 1 : 0)
        compare(eqState, JSON.stringify(expected))
    }

    function test_reset_and_custom() {
        const saved = clone(live)
        saved.preset = "Mi perfil"
        saved.bands = Array(10).fill(0.5)
        verify(win.store.saveEqualizer(saved))
        const before = otherControls(live)
        mouseClick(reveal("eqResetBands"))
        compare(live.preset, "Flat")
        compare(live.bands.join(","), Array(10).fill(0).join(","))
        verify(!live.enabled)
        compare(otherControls(live), before)
        const band = reveal("eqBand-3")
        band.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Up)
        tryVerify(() => live.preset === "Custom")
        compare(live.bands[3], 0.5)
        verify(live.enabled)
        compare(itemNamed("eqPreset").displayText, "Personalizado")
        compare(otherControls(live), before)
        keyClick(Qt.Key_Down)
        mouseClick(reveal("eqResetBands"))
        compare(live.preset, "Flat")
        compare(live.bands.join(","), Array(10).fill(0).join(","))
        verify(live.enabled)
        compare(otherControls(live), before)
        win.store.eqOpen = false
        core.refreshAll()
        compare(live.preset, "Flat")
    }

    function test_bass_and_balance() {
        const frequency = reveal("eqBassFrequency")
        compare(frequency.value, 103)
        const x = Math.round(frequency.width * 0.34)
        const y = frequency.height - 8
        mouseClick(frequency, x, y)
        compare(frequency.value, 110)
        keyClick(Qt.Key_Right)
        compare(frequency.value, 115)
        mousePress(frequency, x, y)
        mouseMove(frequency, frequency.width - 1, y)
        mouseRelease(frequency, frequency.width - 1, y)
        compare(frequency.value, 250)
        keyClick(Qt.Key_Right)
        compare(frequency.value, 250)
        mouseClick(frequency, 1, y)
        compare(frequency.value, 40)
        keyClick(Qt.Key_Left)
        compare(frequency.value, 40)
        const gain = reveal("eqBassGain")
        mouseClick(gain, gain.width / 2, y)
        keyClick(Qt.Key_Right)
        compare(gain.value, 1)
        const balance = reveal("eqBalance")
        mouseClick(balance, balance.width / 2, y)
        keyClick(Qt.Key_Left)
        fuzzyCompare(balance.value, -0.05, 0.00001)
        capture("eq-tone")
        win.store.eqOpen = false
        tryVerify(() => live.bassFrequencyHz === 40)
        compare(live.bassGainDb, 1)
        fuzzyCompare(live.balance, -0.05, 0.00001)
        compare(live.autoEq.preampDb, -4.5)
        verify(!live.enabled && live.autoEqEnabled)
        compare(live.preset, "Flat")
    }

    Component {
        id: defaultSlider
        ValueSlider {
            id: slider
            width: 300; x: 20; y: 80; z: 110
            minimum: 13; maximum: 113; value: 62.25
            onMoved: v => slider.value = v
        }
    }

    function test_unrelated_slider() {
        const slider = createTemporaryObject(defaultSlider, win.contentItem)
        compare(slider.step, 5)
        slider.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Up)
        compare(slider.value, 67.25)
        mouseClick(slider, 61, 26)
        fuzzyCompare(slider.value, 13 + 61 / 3, 0.0001)
        slider.stepSize = 5
        compare(slider.value, 13 + 61 / 3)
        mouseClick(slider, 61, 26)
        compare(slider.value, 33)
    }
}
