pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

// Real first-run loader and settings, but only synthetic data in the workshop.
FolderCase {
    id: qa
    name: "OnboardingWorkshop"
    readonly property var app: win.store
    property var tour
    property var room
    property var original
    property var before
    property int pluginCount: 0

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        original = app.clone(app.settings)
    }
    function press(name) {
        const b = itemNamed(name)
        verify(!!b && b.enabled, name + " missing or disabled")
        waitForPolish(b.parent)
        wait(35)
        mouseClick(b)
    }
    function openFrom(key) {
        press(key)
        tryVerify(() => itemNamed("onboardingWorkshop") !== null)
        room = itemNamed("onboardingWorkshop")
        tryVerify(() => !!room.panel)
        waitForPolish(room)
    }
    function init() {
        win.width = 960
        win.height = 620
        win.requestActivate()
        app.replayOnboarding()
        tryVerify(() => !!itemNamed("onboardingView"))
        tour = itemNamed("onboardingView")
        before = app.clone(app.settings)
        pluginCount = app.plugins.length
    }
    function cleanup() {
        verify(!app.playing && !app.analyzing && !app.scanning && !app.pluginInstalling)
        compare(app.plugins.length, pluginCount)
        if (app.onboardingOpen) app.finishOnboarding()
        verify(app.saveSettings(original))
        room = null
        tour = null
    }
    function test_connections_are_private_previews() {
        openFrom("onboardingExplore")
        const p = room.panel
        verify(!!itemNamed("workshopDiscord"))
        compare(itemNamed("discordDemoTitle").text, "La luz aprende a cantar")
        press("discordDemo-cover")
        compare(p.cover, false)
        press("discordDemo-buttons")
        compare(p.buttons, true)
        press("workshopOption-1")
        compare(p.choice, 1)
        verify(!!withText("Lía Nácar · En pausa"))
        press("workshopOption-2")
        verify(!!withText("Explorando la biblioteca"))

        press("workshopTopic-windows")
        tryVerify(() => !!itemNamed("workshopWindows"))
        press("windowsDemo-2")
        compare(p.song, 1)
        compare(itemNamed("windowsDemoTitle").text, "Un río en la ventana")
        press("windowsDemo-1")
        compare(p.choice, 1)
        press("windowsDemo-0")
        compare(p.song, 0)

        press("workshopTopic-lan")
        tryVerify(() => !!itemNamed("workshopLan"))
        press("lanDemo-1")
        compare(p.quality, 1)
        press("workshopOption-2")
        tryCompare(p, "progress", 1, 4500)
        press("workshopTopic-artist")
        press("workshopOption-1")
        verify(!!withText("Sin biografía confirmada"))
        press("workshopTopic-updates")
        press("workshopOption-2")
        verify(!!withText("Sin conexión"))

        press("workshopClose")
        tryCompare(tour, "exploring", false)
        compare(tour.step, 0)
        compare(app.settings, before)
    }
    function test_marks_models_and_manual_correction() {
        tour.goStep(5)
        openFrom("onboardingModels")
        const p = room.panel
        compare(p.topic, 2)
        verify(p.writing)
        press("workshopOption-1")
        compare(p.key, "medium")
        compare(p.eligible, room.canAlign && room.canUseStudio)
        press("workshopOption-2")
        compare(p.key, "auto")
        press("workshopTopic-timed")
        verify(p.whole)
        press("workshopOption-1")
        const mark = p.start(1)
        press("workshopOption-2")
        verify(p.estimated)
        verify(mark !== p.start(1))
        press("workshopTopic-edit")
        compare(p.offset, 300)
        press("workshopOption-1")
        compare(p.offset, 0)
        p.offset = -30
        verify(!p.optionMatches)
        press("workshopOption-1")
        compare(p.offset, 0)
        press("workshopTopic-align")
        verify(p.raw)
        press("workshopOption-1")
        verify(!p.raw)
        compare(app.settings, before)
        const expected = app.clone(before)
        if (room.canAlign) {
            if (room.modelKey === "lite") press("workshopTopic-write")
            expected.localSyncPlan = p.key
            press("workshopChooseModel")
            tryCompare(room, "modelKey", expected.localSyncPlan)
        } else verify(!itemNamed("workshopChooseModel").enabled)
        press("workshopClose")
        tryCompare(tour, "exploring", false)
        compare(tour.step, 5)
        compare(app.settings, expected)
        verify(!app.localAlignPreparing)
    }
    function test_returns_to_caller_without_reset_or_motion() {
        tour.strong = true
        tour.goStep(6)
        openFrom("onboardingConnections")
        compare(room.motion, false)
        press("workshopTopic-lan")
        press("workshopOption-2")
        compare(room.panel.progress, 1)
        keyClick(Qt.Key_Tab)
        verify(tour.inside(win.activeFocusItem, room))
        keyClick(Qt.Key_Escape)
        tryCompare(tour, "exploring", false)
        compare(tour.step, 6)
        verify(tour.inside(win.activeFocusItem, tour))
        compare(app.settings, before)
    }
}
