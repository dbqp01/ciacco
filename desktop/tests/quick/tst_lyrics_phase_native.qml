import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "LyricsPhaseNative"
    readonly property var app: win.store
    property var events: []

    Connections {
        target: core
        ignoreUnknownSignals: true
        function onLyricsAlignmentPhase(requestId, trackId, seq, phase) {
            qa.events = qa.events.concat([{requestId, trackId, seq, phase}]);
        }
    }

    function test_lite_missing_reference_and_already_timed() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("saveLyricsToLrc", false))
        verify(app.setSetting("localSyncPlan", "lite"))
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        tryVerify(() => app.scanJob?.state === "done", 10000)
        const tracks = app.albumTracks(app.albums[0].albumKey)
        app.playTracksList(tracks, 0)
        tryCompare(app, "currentId", tracks[0].id)
        app.pause()
        tryCompare(app, "paused", true)
        app.openNowPlaying()
        tryCompare(app, "lyricsTrackId", tracks[0].id)
        tryCompare(app, "lyricsLoading", false)
        verify(!app.lyricsData.text, "the isolated fixture has no reference")
        const queue = app.queue.map(entry => entry.entryId)

        app.requestAlignment(false, false)
        tryCompare(app, "lyricsAlignmentState", "failed")
        verify(!!app.lyricsAlignmentError)
        tryCompare(qa, "events", [{requestId: app.currentLyricsAlignment.requestId,
                                   trackId: tracks[0].id, seq: 1, phase: "checkingReference"}])
        compare(app.currentLyricsAlignment.phase, "")
        compare(app.queue.map(entry => entry.entryId), queue)

        events = []
        verify(app.saveLyrics("[00:00.10]<00:00.10>Luz <00:00.45>de <00:00.75>prueba", false))
        app.ensureLyrics(false)
        tryVerify(() => app.lyricsData.hasWordTiming === true)
        app.requestAlignment(false, false)
        tryCompare(app, "lyricsAlignmentState", "succeeded")
        compare(events.length, 0)
        compare(app.currentLyricsAlignment.phase, "")
        compare(app.queue.map(entry => entry.entryId), queue)
    }
}
