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
        while (viewport && !(viewport instanceof Flickable)) viewport = viewport.parent
        verify(viewport)
        viewport.contentY = Math.max(0, Math.min(viewport.contentHeight - viewport.height,
                            toggle.mapToItem(viewport.contentItem, 0, 0).y - 20))
        verify(waitForPolish(viewport))
        const position = toggle.mapToItem(viewport, 0, 0)
        verify(position.y >= 0 && position.y + toggle.height <= viewport.height)
        compare(toggle.checked, false)
        mouseClick(toggle)
        tryVerify(() => app.settings.autoAnalyzeLibrary === true)
        compare(app.analysisJob, null)
        mouseClick(toggle)
        tryVerify(() => app.settings.autoAnalyzeLibrary === false)
        compare(app.trackCount, 2)
    }
}
