pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "OnboardingSources"
    readonly property var app: win.store

    function initTestCase() {
        verify(app.isReady, app.bootError)
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        app.replayOnboarding()
        Theme.motion = false
        tryVerify(() => !!itemNamed("onboardingNext"))
    }

    function clickVisible(control) {
        const scroll = itemNamed("onboardingScroll")
        waitForRendering(control, 250)
        scroll.contentY = Math.max(0, scroll.contentHeight - scroll.height)
        tryVerify(() => {
            const y = control.mapToItem(scroll, 0, 0).y
            return control.enabled && control.visible && y >= 0 && y + control.height <= scroll.height
        })
        mouseClick(control)
    }

    function test_optional_session_source() {
        const tour = itemNamed("onboardingView")
        for (let i = 0; i < 4; ++i) mouseClick(itemNamed("onboardingNext"))
        tryCompare(tour, "step", 4)
        const open = () => itemNamed("onboardingAudius")
        const confirm = () => itemNamed("onboardingConfirmAudius")
        verify(!app.pluginById("audius"))
        clickVisible(open())
        tryVerify(() => !!confirm())
        capture("consent-open")
        mouseClick(itemNamed("onboardingNext"))
        tryCompare(tour, "step", 5)
        mouseClick(itemNamed("onboardingBack"))
        tryCompare(tour, "step", 4)
        verify(!confirm())
        verify(!app.pluginById("audius"))
        for (let round = 0; round < 2; ++round) {
            if (round) {
                verify(app.setPluginEnabled("audius", false))
                tryVerify(() => !app.pluginById("audius").enabled)
                tryVerify(() => !!open() && open().enabled)
                compare(open().text, "Activar")
            }
            clickVisible(open())
            tryVerify(() => !!confirm())
            const cancel = button("Cancelar")
            verify(!!cancel)
            clickVisible(cancel)
            tryVerify(() => !confirm())
            verify(!app.pluginById("audius")?.enabled)
            clickVisible(open())
            tryVerify(() => !!confirm())
            clickVisible(confirm())
            tryVerify(() => app.pluginById("audius")?.enabled === true)
            verify(app.pluginById("audius").matchesBundled)
            tryVerify(() => !!open() && !open().enabled)
            compare(open().text, "Listo")
        }
        app.uninstallPlugin("audius")
        tryVerify(() => !app.pluginById("audius"))
        compare(app.marketplaceLoading, false)
        compare(app.marketplacePlugins.length, 0)
    }
}
