import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: testCase
    name: "Equalizer"
    win.minimumWidth: 360
    win.minimumHeight: 360
    property var fixtureEq
    readonly property var live: win.store.settings.equalizer

    // Background settings refreshes can independently normalize ambientVolume.
    readonly property string eqState: JSON.stringify(live)
    SignalSpy { id: changes; target: testCase; signalName: "eqStateChanged" }

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        const coldDrawer = findChild(win.contentItem, "eqDrawer")
        verify(!!coldDrawer)
        compare(coldDrawer.item, null, "The mixer is not instantiated at cold start")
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
        win.width = 960
        win.height = 620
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
        showAdvanced()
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

    function showAdvanced() {
        const more = reveal("eqAdvance")
        more.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(itemNamed("eqDrawer").item, "advancedOpen", true)
        waitForPolish(win)
        tryVerify(() => itemNamed("eqParamFrequency-0") !== null)
    }

    function test_band_orientation() {
        const panel = itemNamed("eqDrawer").item
        const band = reveal("eqBand-0")
        const thumb = findChild(band, "eqBandThumb")
        const rail = findChild(band, "eqBandRail")
        verify(!!rail && !!thumb)
        compare(rail.height, 126)
        compare(thumb.width, 13)
        const center = () => thumb.y + thumb.height / 2
        compare(center(), rail.height / 2)
        mousePress(rail, rail.width / 2, 1)
        compare(band.gainDb, 12)
        compare(center(), 0)
        mouseMove(rail, rail.width / 2, rail.height - 1)
        compare(band.gainDb, -12)
        compare(center(), rail.height)
        mouseRelease(rail, rail.width / 2, rail.height - 1)
        mouseClick(rail, rail.width / 2, 39)
        compare(band.gainDb, 4.5)
        fuzzyCompare(center(), 39.375, 0.001)
        tryVerify(() => panel.draftEq === null)
        compare(live.bands[0], 4.5)
        verify(live.enabled)
        verify(itemNamed("eqPower").isOn)
    }

    function test_advanced_focus() {
        showAdvanced()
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
        showAdvanced()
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

    function test_modal_bounds_data() {
        return [
            {tag: "normal", w: 1400, h: 926, mode: "dark"},
            {tag: "light", w: 1280, h: 800, mode: "light"},
            {tag: "compact", w: 960, h: 620, mode: "dark"},
            {tag: "compact-light", w: 960, h: 620, mode: "light"},
            {tag: "sheet", w: 720, h: 500, mode: "dark"},
            {tag: "narrow", w: 432, h: 480, mode: "light"}
        ]
    }

    function test_modal_bounds(data) {
        // Widths below the desktop limit exercise only the narrow EQ fallback.
        win.width = data.w
        win.height = data.h
        verify(win.store.setSetting("theme", data.mode))
        verify(win.store.setSetting("accentColor", data.mode === "light" ? "#2563eb" : "#ededed"))
        const next = clone(live)
        next.enabled = true
        next.preset = "Rock"
        next.bands = test_presets_data()[2].bands
        next.bassGainDb = 3
        next.bassFrequencyHz = 110
        next.balance = -0.2
        verify(win.store.saveEqualizer(next))
        core.refreshAll()
        tryCompare(win, "width", data.w)
        tryCompare(win, "height", data.h)
        tryCompare(Theme, "light", data.mode === "light")
        waitForPolish(win)
        const panel = itemNamed("eqDrawer")
        const scroll = itemNamed("eqScroll")
        const shade = itemNamed("eqShade")
        const small = data.w <= 768
        const compact = !small && data.h <= 680
        compare(panel.width, small ? data.w : 640)
        compare(panel.x, (data.w - panel.width) / 2)
        compare(panel.height, small ? Math.floor(data.h * 0.86) : Math.min(compact ? 466 : 539, data.h - 126))
        compare(panel.y + panel.height, data.h - (small ? 0 : 102))
        compare(shade.width, data.w)
        compare(shade.height, data.h)
        verify(panel.activeFocus)
        const px = name => itemNamed(name).mapToItem(panel, 0, 0)
        if (!small) {
            compare(px("eqHeader").y, compact ? 11 : 19)
            compare(px("eqAuto").y, compact ? 47 : 63)
            compare(px("eqPreset").y, compact ? 91 : 120)
            compare(px("eqBands").y, compact ? 129 : 166)
            compare(itemNamed("eqBands").height, compact ? 182 : 193)
            compare(itemNamed("eqBand-0").width, 51.5)
            compare(px("eqBassGain").x, 163)
            compare(itemNamed("eqBassGain").width, 221)
        }
        for (const name of ["eqHeader", "eqAuto", "eqPreset", "eqResetBands", "eqAdvance"]) {
            const pos = px(name)
            verify(pos.x >= 0 && pos.x + itemNamed(name).width <= panel.width, name)
        }
        verify(px("eqPreset").x + itemNamed("eqPreset").width < px("eqResetBands").x)
        verify(px("eqLoudness").x + itemNamed("eqLoudness").width < px("eqAdvance").x)
        if (!small) capture("eq-" + data.tag)
        const before = eqState
        if (small) {
            itemNamed("eqBand-0").forceActiveFocus(Qt.TabFocusReason)
            for (let i = 1; i < 10; ++i) {
                keyClick(Qt.Key_Tab)
                compare(win.activeFocusItem, itemNamed("eqBand-" + i))
            }
            const rail = itemNamed("eqBands")
            const last = win.activeFocusItem
            const end = last.mapToItem(rail, last.width, last.height)
            verify(end.x <= rail.width + 1 && end.y <= rail.height + 1)
        }
        keyClick(Qt.Key_Escape)
        tryCompare(win.store, "eqOpen", false)
        compare(eqState, before)
    }

    function test_switches() {
        const autoPower = itemNamed("eqAutoPower")
        const power = itemNamed("eqPower")
        mouseClick(power)
        verify(power.isOn && live.enabled)
        mouseClick(autoPower)
        verify(!autoPower.isOn && !live.autoEqEnabled && power.isOn)
        mouseClick(reveal("eqLoudness"))
        verify(!live.loudness)
        mouseClick(reveal("eqAutoRemove"))
        verify(!autoPower.enabled && !live.autoEqEnabled && !live.autoEq)
        verify(live.enabled)
        mouseClick(reveal("eqPower"))
        verify(!live.enabled)
        mouseClick(itemNamed("eqClose"))
        tryCompare(win.store, "eqOpen", false)
    }

    function test_advanced_keyboard() {
        const before = eqState
        verify(itemNamed("eqMultiband") === null)
        showAdvanced()
        const panel = itemNamed("eqDrawer")
        const scroll = itemNamed("eqScroll")
        const advance = itemNamed("eqAdvance")
        verify(!itemNamed("eqTrackSave").enabled)
        const compressor = itemNamed("eqMultiband")
        tryVerify(() => {
            const y = compressor.mapToItem(scroll, 0, 0).y
            return y >= 0 && y + compressor.height <= scroll.height
        })
        capture("eq-advanced")
        keyClick(Qt.Key_Tab)
        compare(win.activeFocusItem, itemNamed("eqMultiband"))
        keyClick(Qt.Key_Tab)
        compare(win.activeFocusItem, itemNamed("eqLowFrequency"))
        advance.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(panel.item, "advancedOpen", false)
        verify(itemNamed("eqMultiband") === null)
        verify(advance.activeFocus)
        compare(eqState, before)
    }

    function test_collection_and_escape() {
        win.store.eqOpen = false
        const route = itemNamed("rail-artists")
        route.forceActiveFocus(Qt.TabFocusReason)
        const section = win.store.section
        keyClick(Qt.Key_E)
        const modal = itemNamed("eqDrawer")
        tryCompare(modal, "activeFocus", true)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        compare(win.activeFocusItem, itemNamed("eqAdvance"))
        keyClick(Qt.Key_Tab)
        compare(win.activeFocusItem, itemNamed("eqPower"))
        mouseClick(route)
        tryCompare(win.store, "eqOpen", false)
        compare(win.store.section, section)
        tryCompare(win, "activeFocusItem", route)
        keyClick(Qt.Key_E)
        const search = itemNamed("eqAutoSearch")
        mouseClick(search)
        const editor = itemNamed("eqAutoQuery")
        tryCompare(win, "activeFocusItem", editor)
        keyClick("m")
        keyClick("e")
        compare(editor.text, "me")
        verify(!win.store.autoEqSearching)
        keyClick(Qt.Key_Escape)
        tryCompare(win.store, "eqOpen", false)
        tryCompare(win, "activeFocusItem", route)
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

    function test_flush_before_shutdown_persists_debounced_edit() {
        const app = win.store
        const panel = itemNamed("eqDrawer").item
        verify(!!panel)
        // editEq only arms the 160 ms debounce timer.
        panel.editEq({ bands: { 4: 0.75 }, preset: "Custom", enabled: true })
        verify(panel.draftEq !== null)
        // aboutToQuit flushes through this hook before CoreBridge::shutdown.
        shell.flushPendingEdits()
        compare(panel.draftEq, null)
        tryCompare(live, "preset", "Custom")
        tryVerify(() => live.bands[4] === 0.75)
        verify(live.enabled)
        core.refreshAll()
        tryCompare(live, "preset", "Custom")
        tryVerify(() => live.bands[4] === 0.75)
        verify(live.enabled)
    }

    QtObject {
        id: rejectedSave
        property var settings: win.store.settings
        property bool eqOpen: false
        property int currentId: -1
        property var currentTrack: null
        property var autoEqProfile: null
        property bool autoEqSearching: false
        property bool accepted: false
        property int attempted: 0
        function saveEqualizer(eq) { ++attempted; return accepted }
        function showToast(message) {}
    }

    Component {
        id: rejectedEqualizer
        EqualizerView { store: rejectedSave; width: 640; height: 541; z: -1 }
    }

    function test_rejected_flush_keeps_draft() {
        const view = createTemporaryObject(rejectedEqualizer, win.contentItem)
        verify(!!view)
        view.editEq({ bassGainDb: 3.5 })
        verify(view.draftEq !== null)
        view.flushEq()
        compare(rejectedSave.attempted, 1)
        verify(view.draftEq !== null)
        compare(view.draftEq.bassGainDb, 3.5)
        rejectedSave.accepted = true
        view.flushEq()
        compare(rejectedSave.attempted, 2)
        compare(view.draftEq, null)
    }

    function test_enabled_indicators() {
        const app = win.store
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        app.playTrack(app.tracks[0])
        tryCompare(app, "currentId", app.tracks[0].id)
        tryCompare(app, "playing", true)
        verify(app.setSetting("reducedMotion", false))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win, "active", true)
        tryCompare(Theme, "motion", true)
        try {
            app.eqOpen = false
            tryVerify(() => itemNamed("eqDrawer") === null)
            const dockEq = itemNamed("dockEq")
            verify(!!dockEq)
            tryCompare(dockEq, "active", false)
            const next = clone(fixtureEq)
            next.enabled = true
            verify(app.saveEqualizer(next))
            tryCompare(live, "enabled", true)
            tryCompare(dockEq, "active", true)
            app.meters = { low: 0, mid: 0.5, high: 0, level: 0.5,
                           kick: 0, pan: 0, centroid: 0 }
            compare(dockEq.audioPulse, 1)
            app.openNowPlaying()
            tryCompare(app, "nowPlayingOpen", true)
            tryVerify(() => itemNamed("nowEq") !== null)
            tryCompare(itemNamed("nowEq"), "active", true)
        } finally {
            app.pause()
            app.nowPlayingOpen = false
            app.meters = ({ low: 0, mid: 0, high: 0, level: 0, kick: 0, pan: 0, centroid: 0 })
            app.setSetting("reducedMotion", true)
            app.saveEqualizer(fixtureEq)
            tryVerify(() => itemNamed("eqDrawer") === null)
        }
    }
}
