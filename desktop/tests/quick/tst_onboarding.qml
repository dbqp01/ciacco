pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "OnboardingTour"
    readonly property var app: win.store

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        tryCompare(app, "onboardingOpen", false)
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
        app.go("home")
        tryCompare(app, "onboardingOpen", false)
    }

    function test_steps_summary_and_finish() {
        app.replayOnboarding()
        tryCompare(app, "onboardingOpen", true)
        tryVerify(() => itemNamed("onboardingView") !== null)
        const tour = itemNamed("onboardingView")
        compare(tour.step, 0)
        compare(tour.summaryRows.length, 5)

        mouseClick(itemNamed("onboardingNext"))
        tryCompare(tour, "step", 1)
        verify(withText("Hazla tuya.") !== null)

        // Every step is reachable with the primary action.
        for (let expected = 2; expected <= tour.lastStep; ++expected) {
            mouseClick(itemNamed("onboardingNext"))
            tryCompare(tour, "step", expected)
        }
        verify(withText("Todo listo para sonar.") !== null)
        compare(itemNamed("onboardingNext").text, "Entrar a Ciacco")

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

    function test_skip_closes_tour() {
        app.replayOnboarding()
        tryCompare(app, "onboardingOpen", true)
        tryVerify(() => itemNamed("onboardingSkip") !== null)
        mouseClick(itemNamed("onboardingSkip"))
        tryCompare(app, "onboardingOpen", false)
    }
}
