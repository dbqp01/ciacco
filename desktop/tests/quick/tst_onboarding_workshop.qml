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
        verify(!!b && b.visible && b.enabled, name + " missing or disabled")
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
    function jump(id) {
        press("onboardingStop-" + id)
        tryVerify(() => !!room.panel && room.score[room.marker].id === id)
        waitForPolish(room)
    }
    function next(id, back) {
        press(back ? "workshopBack" : "workshopNext")
        tryVerify(() => !!room.panel && room.score[room.marker].id === id)
        waitForPolish(room)
    }
    function test_default_score_is_visible_silent_pausable_and_skippable() {
        const map = itemNamed("onboardingMap")
        const disc = itemNamed("onboardingScene")
        verify(map && map.visible)
        compare(itemNamed("onboardingName").text, "iacco")
        verify(!!itemNamed("onboardingC").sceneInk)
        compare(map.score.length, 21)
        for (const point of map.score) {
            const button = itemNamed("onboardingStop-" + point.id)
            verify(button && button.visible && button.enabled, point.id)
            const top = button.mapToItem(tour, 0, 0)
            verify(top.x >= 0 && top.x + button.width <= tour.width + .1, point.id)
            verify(top.y >= 0 && top.y + button.height < tour.height, point.id)
            verify(!button.contentItem.truncated, "Truncated: " + point.id)
        }
        if (disc.canMove) {
            tryVerify(() => disc.playing && disc.time > 0)
            verify(!app.playing)
            press("onboardingPulse")
            const frozen = disc.time
            wait(65)
            compare(disc.time, frozen)
            verify(!itemNamed("onboardingDemoField"))
            press("onboardingPulse")
            tryVerify(() => disc.time > frozen)
            tour.strong = true
            tryVerify(() => !disc.playing)
        }
        openFrom("onboardingStop-discord")
        verify(!!itemNamed("workshopDiscord"))
        verify(!disc.playing)
        press("onboardingSkip")
        tryCompare(app, "onboardingOpen", false)
    }
    function test_whole_song_to_review_keeps_choices_and_services_untouched() {
        openFrom("onboardingExplore")
        compare(room.chapter, "library")
        verify(!!itemNamed("workshopFolder"))
        press("workshopOption-1")
        verify(room.panel.indexed)
        next("route")
        press("workshopOption-1")
        next("equalizer")
        press("workshopOption-2")
        const mid = itemNamed("workshopMid")
        compare(mid.value, 2.5)
        mid.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Left)
        compare(room.marker, 3)
        compare(room.panel.mid, 2)
        next("route", true)
        compare(room.panel.choice, 1)
        next("library", true)
        verify(room.panel.indexed)
        next("route")
        next("equalizer")
        compare(room.panel.choice, 2)
        compare(room.panel.mid, 2)
        next("gain")
        press("workshopOption-2")
        compare(room.panel.proposal, "album")
        next("join")
        press("workshopOption-2")
        itemNamed("workshopFade").commit(7)
        next("detail")
        press("workshopOption-1")
        next("join", true)
        compare(room.panel.seconds, 7)
        next("detail")
        next("themes")
        press("workshopOption-1")
        verify(room.panel.light)
        next("style")
        press("workshopOption-2")
        compare(room.panel.proposal, "rorschach")
        next("strength")
        next("timed")
        next("align")
        next("write")
        next("edit")
        itemNamed("workshopWordMark").commit(40)
        next("radio")
        verify(!!itemNamed("workshopRadio"))
        press("workshopOption-2")
        next("discord")
        verify(!!itemNamed("workshopDiscord"))
        next("windows")
        next("lan")
        next("artist")
        next("updates")
        press("workshopNext")
        tryCompare(tour, "exploring", false)
        compare(tour.step, tour.lastStep)
        verify(app.onboardingOpen)
        compare(app.settings, before)
        press("onboardingEdit-library")
        tryCompare(tour, "step", 2)
        press("onboardingBack")
        tryCompare(tour, "step", tour.lastStep)
        openFrom("onboardingBack")
        compare(room.marker, 19)
        jump("radio")
        compare(room.panel.choice, 2)
        next("edit", true)
        compare(room.panel.offset, 40)
        jump("style")
        compare(room.panel.proposal, "rorschach")
        jump("themes")
        compare(room.panel.proposal, "light")
        compare(app.settings, before)
        press("onboardingStop-review")
        compare(tour.step, tour.lastStep)
        press("onboardingNext")
        tryCompare(app, "onboardingOpen", false)
    }
    function test_only_explicit_buttons_save_and_reduced_motion_keeps_manual_controls() {
        tour.strong = true
        openFrom("onboardingExplore")
        const expected = app.clone(before)
        verify(!tour.pickPreference("autoCheckUpdates", true))
        verify(!tour.pickPreference("crossfadeSeconds", -1))
        verify(!tour.pickPreference("theme", "custom"))
        jump("gain")
        const album = before.replayGainMode !== "album"
        press("workshopOption-" + (album ? 2 : 1))
        compare(app.settings, expected)
        press("workshopChooseSound")
        expected.replayGainMode = album ? "album" : "track"
        tryCompare(app, "settings", expected)
        jump("join")
        press("workshopOption-2")
        const seconds = before.crossfadeSeconds === 5 ? 2 : 5
        itemNamed("workshopFade").commit(seconds)
        compare(app.settings, expected)
        press("workshopChooseSound")
        expected.crossfadeSeconds = seconds
        tryCompare(app, "settings", expected)
        jump("themes")
        press("workshopOption-" + (before.theme === "light" ? 0 : 1))
        compare(app.settings, expected)
        press("workshopChooseLook")
        expected.theme = before.theme === "light" ? "dark" : "light"
        tryCompare(app, "settings", expected)
        next("style")
        press("workshopOption-" + (before.bloomStyle === "lava" ? 2 : 1))
        const sample = room.panel.part
        press("workshopLightPlay")
        verify(room.panel.part !== sample && !room.panel.playing)
        verify(!itemNamed("onboardingDemoField"))
        compare(app.settings, expected)
        press("workshopChooseLook")
        expected.bloomStyle = before.bloomStyle === "lava" ? "rorschach" : "lava"
        tryCompare(app, "settings", expected)
        jump("join")
        compare(room.panel.seconds, seconds)
        jump("style")
        verify(room.panel.inUse)
        compare(app.settings, expected)
    }
    function test_synesthesia_restarts_one_sample_and_releases_the_field() {
        tour.goStep(1)
        openFrom("onboardingLooks")
        press("workshopTopic-style")
        if (room.motion) {
            tryVerify(() => !!itemNamed("onboardingDemoField"))
            const instance = itemNamed("onboardingDemoField")
            press("workshopOption-1")
            tryCompare(room.panel, "renderedStyle", "lava")
            press("workshopOption-2")
            tryCompare(room.panel, "renderedStyle", "rorschach")
            compare(itemNamed("onboardingDemoField"), instance)
            press("workshopTopic-strength")
            press("workshopOption-2")
            tryVerify(() => !itemNamed("onboardingDemoField"))
        }
        keyClick(Qt.Key_Escape)
        tryCompare(tour, "exploring", false)
        compare(tour.step, 1)
        compare(app.settings, before)
    }
    function test_connections_are_private_previews() {
        tour.goStep(6)
        openFrom("onboardingConnections")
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
        compare(tour.step, 6)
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
