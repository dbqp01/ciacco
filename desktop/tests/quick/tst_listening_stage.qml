import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "ListeningStageContinuity"

    function test_lyrics_queue_lyrics_keeps_position_and_occurrence() {
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        verify(store.setSetting("downloadArtistInformation", false))
        verify(store.setSetting("downloadLyricsOnline", false))
        verify(store.setSetting("saveLyricsToLrc", false))
        verify(store.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
        keyClick(Qt.Key_L)
        tryVerify(() => itemNamed("appToast")?.message === "Reproduce una pista para verla en reproducción.")
        verify(!store.nowPlayingOpen)
        const folder = fixture.createHighlightsFixture()
        verify(folder && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        const tracks = store.albumTracks(store.albums[0].albumKey)
        store.playTracksList([tracks[0], tracks[1], tracks[0]], 2)
        tryCompare(store, "currentQueueIndex", 2)
        store.pause()
        tryCompare(store, "paused", true)
        tryVerify(() => !!itemNamed("dockTitle"))
        mouseClick(itemNamed("dockTitle"))
        tryCompare(store, "nowPlayingOpen", true)
        tryCompare(store, "lyricsLoading", false)
        tryVerify(() => !!itemNamed("retryLyrics"))
        compare(itemNamed("retryLyrics").text, "Actualizar letra local")
        capture("letras-local-sin-letra")
        mouseClick(itemNamed("retryLyrics"))
        tryCompare(store, "lyricsLoading", false)
        verify(!store.lyricComparisonOpen)
        compare(store.currentQueueIndex, 2)
        verify(store.saveLyrics("[00:00.20]Uno\n[00:01.05]Dos\n[00:02.14]Tres", false))
        store.ensureLyrics(false)
        tryVerify(() => store.lyricLines.length === 3)
        store.seekTo(2260)
        tryCompare(store, "positionMs", 2260)
        tryVerify(() => itemNamed("nowLyrics") !== null)
        const lyrics = itemNamed("nowLyrics")
        tryCompare(lyrics, "activeLineIndex", 2)
        const viewport = itemNamed("syncedViewport")
        verify(viewport)
        const entries = store.queue.map(row => row.entryId).join(",")
        const selected = store.queue[store.currentQueueIndex].entryId
        mouseClick(itemNamed("nowTab1"))
        tryVerify(() => itemNamed("nowTab1").Accessible.selected)
        compare(store.queue[store.currentQueueIndex].entryId, selected)
        mouseClick(itemNamed("nowTab0"))
        tryVerify(() => itemNamed("nowTab0").Accessible.selected)
        tryCompare(itemNamed("nowLyrics"), "activeLineIndex", 2)
        compare(itemNamed("syncedViewport"), viewport)
        compare(store.queue.map(row => row.entryId).join(","), entries)
        compare(store.positionMs, 2260)
    }
}
