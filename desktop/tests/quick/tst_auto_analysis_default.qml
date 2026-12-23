import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "AutoAnalysisDefault"
    readonly property var app: win.store

    function test_new_profile_indexes_without_starting_analysis() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        compare(app.settings.autoAnalyzeLibrary, false)
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        tryVerify(() => app.scanJob?.state === "done", 10000)
        // Observe several bridge polls after scan completion, not only the
        // UI frame before a hypothetical follow-up job is queued.
        const afterScan = Date.now() + 550
        do {
            compare(app.analysisJob, null)
            wait(40)
        } while (Date.now() < afterScan)
        compare(app.trackCount, 2)

        win.requestActivate()
        tryCompare(win, "active", true)
        app.openSettings(0)
        tryVerify(() => !!itemNamed("settingsAutoAnalyzeLibrary"))
        const toggle = itemNamed("settingsAutoAnalyzeLibrary")
        let viewport = toggle.parent
        let panels = null
        while (viewport && !(viewport instanceof Flickable)) {
            if (viewport instanceof Column) panels = viewport
            viewport = viewport.parent
        }
        verify(viewport && panels)
        // Opening this destination queues revealDestination() and animates
        // the panel. A click sampled during that layout can hit another row.
        tryCompare(viewport.parent.parent, "opacity", 1)
        tryCompare(panels, "opacity", 1)
        verify(waitForPolish(viewport))

        for (const size of [[1280, 800], [960, 620]]) {
            win.width = size[0]
            win.height = size[1]
            tryCompare(win, "width", size[0])
            tryCompare(win, "height", size[1])
            verify(waitForPolish(viewport))

            // Window size changes before the async panel and Flickable finish layout.
            tryVerify(() => {
                const corner = viewport.mapToItem(win.contentItem, viewport.width, viewport.height)
                const top = toggle.mapToItem(viewport.contentItem, 0, 0).y
                return viewport.width > 0 && viewport.height > 0
                        && corner.x <= size[0] && corner.y <= size[1]
                        && top + toggle.height <= viewport.contentHeight
            })
            // Scroll like a user: raw contentY assignment can be overridden by
            // a queued initial reveal and does not exercise the actual wheel path.
            for (let step = 0; step < 12; ++step) {
                const top = toggle.mapToItem(viewport, 0, 0).y
                if (top >= 0 && top + toggle.height <= viewport.height) break
                const previous = viewport.contentY
                mouseWheel(viewport, 5, viewport.height / 2, 0, top < 0 ? 120 : -120)
                tryVerify(() => viewport.contentY !== previous)
            }
            verify(waitForPolish(viewport))
            mouseMove(toggle)
            tryVerify(() => {
                const p = toggle.mapToItem(viewport, 0, 0)
                return toggle.enabled && toggle.visible && p.x >= 0 && p.y >= 0
                        && p.x + toggle.width <= viewport.width
                        && p.y + toggle.height <= viewport.height
            })
            compare(toggle.checked, false)
            const hit = toggle.mapToItem(win.contentItem, toggle.width / 2, toggle.height / 2)
            verify(hit.y > 56 && hit.y < win.height - 56)
            mousePress(toggle)
            mouseRelease(toggle)
            tryCompare(toggle, "checked", true)
            core.refreshAll()
            compare(app.settings.autoAnalyzeLibrary, true)
            compare(app.analysisJob, null)
            mouseClick(toggle)
            tryCompare(toggle, "checked", false)
            core.refreshAll()
            compare(app.settings.autoAnalyzeLibrary, false)
            compare(app.analysisJob, null)
        }
        compare(app.trackCount, 2)
    }
}
