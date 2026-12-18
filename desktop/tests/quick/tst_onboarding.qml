pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "OnboardingTour"
    readonly property var app: win.store
    property var initialSettings

    function initTestCase() {
        verify(app.isReady, app.bootError)
        if (app.onboardingOpen) {
            tryVerify(() => itemNamed("onboardingExplore") !== null)
            verify(!app.playing) // The first-run score is visual, never audio.
        }
        app.finishOnboarding()
        tryCompare(app, "onboardingOpen", false)
        initialSettings = app.clone(app.settings)
        Theme.motion = false
    }

    function init() {
        Theme.motion = false
        win.width = 1280
        win.height = 800
        win.requestActivate()
    }

    function cleanup() {
        if (app.section === "settings") app.toggleSettings()
        if (app.onboardingOpen) app.finishOnboarding()
        verify(app.saveSettings(initialSettings))
        app.go("home")
        tryCompare(app, "onboardingOpen", false)
    }

    function openTour() {
        app.replayOnboarding()
        tryCompare(app, "onboardingOpen", true)
        tryVerify(() => itemNamed("onboardingView") !== null)
        const tour = itemNamed("onboardingView")
        compare(tour.step, 0)
        waitForPolish(tour)
        return tour
    }

    function press(name) {
        const control = itemNamed("onboarding" + name)
        verify(control && control.enabled, name + " not available")
        waitForPolish(control.parent)
        if (name === "Apply") waitForRendering(control)
        mouseClick(control)
    }

    function test_steps_summary_and_finish() {
        const tour = openTour()
        compare(tour.summaryRows.length, 6)

        tour.start(false)
        tryCompare(tour, "step", 1)
        verify(withText("Dale forma al sonido.") !== null)

        // Every step is reachable with the primary action.
        for (let expected = 2; expected <= tour.lastStep; ++expected) {
            mouseClick(itemNamed("onboardingNext"))
            tryCompare(tour, "step", expected)
            if (expected === 6 && tour.hasCatalog) {
                press("Catalog")
                tryCompare(tour, "browsing", true)
                verify(itemNamed("onboardingPlugins") !== null)
                verify(itemNamed("onboardingPluginCard-internet-radio") !== null)
                press("CatalogClose")
                tryCompare(tour, "browsing", false)
            }
        }
        verify(withText("Todo listo para sonar.") !== null)
        compare(itemNamed("onboardingNext").text, "Entrar a Ciacco")

        // The sources row edits the dedicated plugin step, not the lyrics step.
        waitForPolish(tour)
        wait(120)
        mouseClick(itemNamed("onboardingEdit-sources"))
        tryCompare(tour, "step", 6)
        compare(tour.editingFromSummary, true)
        mouseClick(itemNamed("onboardingNext"))
        tryCompare(tour, "step", tour.lastStep)
        compare(tour.editingFromSummary, false)

        // Editing a summary row jumps to that step and returns to the summary.
        waitForPolish(tour)
        wait(120)
        const editAppearance = itemNamed("onboardingEdit-appearance")
        verify(editAppearance !== null)
        mouseClick(editAppearance)
        tryCompare(tour, "step", 1)
        compare(tour.editingFromSummary, true)
        compare(itemNamed("onboardingNext").text, "Volver al resumen")
        mouseClick(itemNamed("onboardingNext"))
        tryCompare(tour, "step", tour.lastStep)
        compare(tour.editingFromSummary, false)

        // Back from the summary walks the tour backwards.
        mouseClick(itemNamed("onboardingBack"))
        tryCompare(tour, "step", tour.lastStep - 1)
        compare(itemNamed("onboardingNext").text, "Continuar")

        // Finishing the tour closes it through the real completion path.
        mouseClick(itemNamed("onboardingNext"))
        tryCompare(tour, "step", tour.lastStep)
        mouseClick(itemNamed("onboardingNext"))
        tryCompare(app, "onboardingOpen", false)
    }

    function test_listen_goes_to_home_without_setup() {
        app.openSettings(3)
        openTour()
        waitForRendering(itemNamed("onboardingListen"), 500)
        press("Listen")
        tryCompare(app, "onboardingOpen", false)
        compare(app.settings.onboardingVersion, 1)
        compare(app.section, "home")
        verify(!app.playing && app.trackCount === 0)
        tryVerify(() => itemNamed("homeDiscoverMusic") !== null)
    }

    function test_agent_rejects_untrusted_fields_without_partial_changes() {
        const tour = openTour()
        tour.reviewJourney()
        press("Agent")
        tryCompare(tour, "step", -1)
        const editor = itemNamed("onboardingPlanInput")
        const before = app.clone(app.settings)
        const rejected = [
            "not json", "[]", "{}", '{"version":1}', '{"version":2,"theme":"light"}',
            '{"version":1,"theme":"light","theme":"dark"}',
            '{"version":1,"theme":"light","downloadLyricsOnline":true}',
            '{"version":1,"autoAnalyzeLibrary":true}', '{"version":1,"theme":["light"]}',
            '{"version":1,"pluginRegistries":["example"]}', '{"version":1,"credentials":{}}',
            '{"version":1,"__proto__":"x"}', '{"version":1,"liteMode":false}',
            '{"version":1,"reducedMotion":false}', '{"version":1,"bloomStyle":"fog"}',
            '{"version":1,"theme":"\\u0064ark"}'
        ]
        for (const json of rejected) {
            editor.text = json
            press("Next")
            verify(tour.warning.length > 0, json)
            compare(tour.review, null)
            compare(app.settings, before)
        }
        editor.text = "x".repeat(1025)
        compare(editor.length, 0)
        verify(tour.warning.indexOf("1024") >= 0)
        press("Example")
        press("Next")
        verify(tour.review !== null)
        press("Back")
        compare(tour.proposal, "")
        compare(tour.step, tour.lastStep)
        compare(app.settings, before)
    }

    function test_agent_requires_current_diff_and_separate_confirmation() {
        verify(app.setSetting("theme", "dark"))
        const tour = openTour()
        tour.reviewJourney()
        press("Agent")
        const editor = itemNamed("onboardingPlanInput")
        editor.text = '{"version":1,"theme":"dark"}'
        press("Next")
        verify(!itemNamed("onboardingApply").enabled)
        editor.text = '{"version":1,"theme":"light","bloomStyle":"lava","reducedMotion":true}'
        compare(tour.review, null)
        press("Next")
        compare(tour.review.rows.length, 3)
        compare(app.settings.theme, "dark")
        verify(!itemNamed("onboardingNext").enabled)
        // A conflicting edit requires a fresh review. An unrelated edit survives.
        verify(app.setSetting("theme", "system"))
        press("Apply")
        compare(tour.review, null)
        compare(app.settings.theme, "system")
        press("Next")
        verify(app.setSetting("downloadLyricsOnline", false))
        const before = app.clone(app.settings)
        press("Apply")
        tryCompare(tour, "step", tour.lastStep)
        compare(app.settings, Object.assign(before, { theme: "light", bloomStyle: "lava", reducedMotion: true }))
        compare(tour.applied, true)
        compare(Theme.motion, false)
        press("Agent")
        press("Back")
        compare(tour.step, tour.lastStep)
    }

    function test_keyboard_and_manual_demo_at_minimum_size() {
        win.width = 960
        win.height = 620
        const tour = openTour()
        tour.strong = true
        const scene = itemNamed("onboardingScene")
        const disc = itemNamed("onboardingPulse")
        disc.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        verify(scene.time > 0)
        verify(!scene.playing && !app.playing)
        for (let i = 0; i < 14; ++i) {
            keyClick(i < 7 ? Qt.Key_Tab : Qt.Key_Backtab, i < 7 ? Qt.NoModifier : Qt.ShiftModifier)
            verify(tour.inside(win.activeFocusItem, tour))
        }
        keyClick(Qt.Key_Right)
        tryVerify(() => !!itemNamed("onboardingWorkshop"))
        keyClick(Qt.Key_Escape)
        tryCompare(tour, "exploring", false)
        tour.start(false)
        tryCompare(tour, "step", 1)
        press("Choice-bloomStyle-lava")
        compare(app.settings.bloomStyle, "lava")
        press("Accent-#a682ff")
        compare(app.settings.followAlbumCoverColor, false)
        compare(String(app.settings.accentColor).toLowerCase(), "#a682ff")
        tour.goStep(3)
        waitForPolish(tour)
        const fade = itemNamed("onboardingCrossfade")
        mouseClick(fade, fade.width * .5, fade.height - 7)
        tryCompare(app.settings, "crossfadeSeconds", 5)
        fade.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Right)
        compare(app.settings.crossfadeSeconds, 6)
        compare(tour.step, 3)
        press("Next")
        const start = scene.time
        press("LyricsPlay")
        verify(scene.time > start && !scene.playing)
        const seek = itemNamed("onboardingSeek")
        mouseClick(seek, seek.width * .25, seek.height / 2)
        verify(Math.abs(scene.time - scene.end * .25) < 110)
        verify(!app.playing)
        keyClick(Qt.Key_Escape)
        tryCompare(tour, "step", 3)
    }

    function test_silent_preview_stops_on_exit_or_reduced_motion() {
        const tour = openTour()
        const scene = itemNamed("onboardingScene")
        tour.strong = false
        Theme.motion = true
        tryCompare(win, "active", true)
        if (!scene.playing) press("Pulse")
        tryVerify(() => scene.playing && scene.time > 0)
        verify(!app.playing)
        tour.start(true)
        compare(scene.playing, false)
        compare(scene.time, 0)
        press("Back")
        press("Pulse")
        tryVerify(() => scene.playing)
        verify(app.setSetting("reducedMotion", true))
        tryCompare(scene, "playing", false)
        verify(!app.playing)
    }

    function test_sources_are_optional() {
        const tour = openTour()
        const before = app.clone(app.settings)
        const count = app.plugins.length
        tour.goStep(6)
        waitForPolish(tour)
        if (tour.hasCatalog) {
            press("Catalog")
            tryCompare(tour, "browsing", true)
            verify(itemNamed("onboardingPluginRepos") === null)
            const advanced = itemNamed("onboardingPluginAdvanced")
            verify(advanced && advanced.visible)
            advanced.clicked()
            tryVerify(() => itemNamed("onboardingPluginRepos") !== null)
            press("CatalogClose")
            tryCompare(tour, "browsing", false)
        } else if (tour.radioBundled && !tour.stations?.enabled) {
            press("Radio")
            compare(tour.reviewingRadio, true)
        }
        press("Next")
        compare(tour.step, tour.lastStep)
        compare(app.settings, before)
        compare(app.plugins.length, count)
        verify(!app.pluginInstalling)
    }

    function test_z_quick_route_selects_a_real_fixture_and_does_not_analyze() {
        win.width = 960
        win.height = 620
        const tour = openTour()
        tour.start(true)
        tryCompare(tour, "step", 2)
        waitForPolish(tour)
        cancelPicker(openPicker(itemNamed("onboardingFolder")))
        compare(tour.step, 2)
        press("Back")
        compare(tour.step, 0)
        tour.start(true)
        waitForPolish(tour)
        for (const key of ["downloadArtistInformation", "downloadLyricsOnline", "saveLyricsToLrc"]) {
            if (app.settings[key]) press("Setting-" + key)
            compare(app.settings[key], false)
        }
        compare(app.settings.autoAnalyzeLibrary, false)
        const count = app.folders.length
        choose(itemNamed("onboardingFolder"), musicFolder)
        tryCompare(app.folders, "length", count + 1)
        tryVerify(() => app.trackCount > 0)
        verify(!app.analyzing && !app.playing)
        const added = app.folders.find(f => f.path.includes("Música #1 100% +"))
        verify(!!added)
        press("Next")
        tryCompare(app, "onboardingOpen", false)
        compare(app.settings.onboardingVersion, 1)
        app.removeFolder(added)
        tryVerify(() => app.folders.length === count)
    }
}
