import QtQuick
import Ciacco.Desktop

FolderCase {
    name: "LyricsGenerationCatalog"

    function test_windows_catalog_opens_from_now_playing_without_downloading() {
        if (Qt.platform.os !== "windows") skip("The real model catalogue is only available on Windows")
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        verify(store.setSetting("downloadLyricsOnline", false))
        verify(store.setSetting("reducedMotion", true))
        verify(store.setSetting("localSyncPlan", "basic"))
        verify(store.setSetting("whisperModelId", "ggml-large-v3-turbo-q8_0.bin"))
        verify(store.addFolder(musicFolder))
        tryCompare(store, "trackCount", 1, 10000)
        store.playTrack(store.tracks[0])
        tryCompare(store, "currentId", store.tracks[0].id)
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        store.openNowPlaying()
        tryCompare(store, "lyricsLoading", false)
        tryVerify(() => itemNamed("nowGenerationModel")?.text.includes("Whisper Large v3 Turbo · q8_0"))
        tryVerify(() => itemNamed("nowGenerationHint")?.text.replace(",", ".").includes("874.2 MB"))
        verify(!store.localAlignPreparing && !store.localAlignReady)
        compare(store.lyricsAlignmentState, "idle")
        capture("catalogo-real-modelo-sin-instalar")

        const models = itemNamed("nowGenerationModels")
        verify(!!models && models.visible)
        // Wait for the newly opened player to lay out the real link before clicking it.
        waitForPolish(models.parent)
        waitForPolish(win)
        waitForRendering(models, 500)
        verify(models.enabled && models.width > 0 && models.height > 0)
        mouseClick(models)
        tryCompare(store, "section", "lyrics")
        const selected = () => itemNamed("lyricsHubSelectedModel")
        tryVerify(() => selected()?.text.includes("Large v3 Turbo · q8_0"))
        const model = itemNamed("lyricsModel-ggml-large-v3-turbo-q8_0.bin")
        verify(!!model)
        const status = findChild(model, "lyricsModelStatus")
        compare(status.text, "Recomendado para Turbo · Sin descargar")
        verify(!store.localAlignPreparing && !store.localAlignReady)
        compare(store.lyricsAlignmentState, "idle")
    }
}
