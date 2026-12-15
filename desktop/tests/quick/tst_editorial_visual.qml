import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "EditorialPanes"
    readonly property var app: win.store
    property var pair: []

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        tryVerify(() => app.scanJob?.state === "done", 10000)
        pair = app.albumTracks(app.albums[0].albumKey)
        wait(3100) // Let the fixture scan toast clear before recording the stage.
    }

    Component {
        id: emptyInline
        QueuePanel { inlineMode: true; store: qa.app }
    }

    function test_empty_inline() {
        win.requestActivate()
        tryCompare(win, "active", true)
        compare(app.queue.length, 0)
        const panel = createTemporaryObject(emptyInline, win.contentItem, {x: 16, y: 20, width: 344, height: 260, z: 100})
        verify(panel)
        tryCompare(findChild(panel, "queueTracks"), "count", 0)
        verify(findChild(panel, "queueEmpty").visible)
        compare(findChild(panel, "queueSaveToggle").visible, false)
        compare(app.queueOpen, false)
        const library = findChild(panel, "queueLibrary")
        verify(library && library.enabled)
        library.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(library, "activeFocus", true)
        keyClick(Qt.Key_Return)
        tryCompare(app, "section", "library")
        compare(app.queue.length, 0)
    }

    function test_panes_data() {
        return [{tag: "amplio-claro", w:1400, h:926, theme:"light"},
                {tag: "compacto-oscuro", w:960, h:620, theme:"dark"}]
    }

    function test_panes(data) {
        win.width = data.w
        win.height = data.h
        win.requestActivate()
        verify(app.setSetting("theme", data.theme))
        app.playTracksList(Array.from({length: 9}, (_, i) => pair[i % 2]), 1)
        tryCompare(app, "currentQueueIndex", 1)
        app.pause()
        tryCompare(app, "paused", true)
        app.openNowPlaying()
        const scene = itemNamed("nowScene")
        verify(scene)
        const order = app.queue.map(entry => entry.entryId)
        const name = app.currentTrack.artists[0]
        verify(name.length > 0)

        const demoBio = "El proyecto recorre acústicas de salas pequeñas y patios abiertos. "
                        + "La percusión registra el ritmo del lugar y la voz sostiene el motivo. "
                        + "En el primer disco, una misma canción reaparece con distintos arreglos.\n\n"
        app.artistInfoCache = {[name.toLowerCase()]: {
            biography: demoBio.repeat(5),
            similarArtists: [{name:"Río de Tinta"},
                             {name:"Colectivo de Cámara de los Valles y Puertos del Atlántico"},
                             {name:"Niebla Lunar"}, {name:"Vera Norte"}]
        }}

        scene.selectPane(2)
        tryVerify(() => !!itemNamed("nowArtistBiography"))
        capture(data.tag + "-artista")
        const panel = itemNamed("nowArtistPanel")
        if (panel) {
            compare(panel.artistName, name)
            const related = itemNamed("nowArtistRelated-0")
            verify(related)
            related.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => related.mapToItem(panel, 0, 0).y + related.height <= panel.height)
            capture(data.tag + "-similares")
            panel.contentY = 0
        }
        app.artistInfoCache = ({})
        capture(data.tag + "-sin-biografia")
        scene.selectPane(1)
        const list = itemNamed("queueTracks")
        tryCompare(list, "count", 9)
        list.positionViewAtIndex(app.currentQueueIndex, ListView.Beginning)
        list.forceLayout()
        compare(app.queue.map(entry => entry.entryId), order)
        compare(app.currentQueueIndex, 1)
        compare(app.queueOpen, false)
        capture(data.tag + "-cola")
        if (itemNamed("queueGroup-1")) {
            compare(itemNamed("queueGroup-1").text, "AHORA")
            compare(itemNamed("queueGroup-2").text, "SIGUIENTE")
            compare(itemNamed("queueGroup-3").text, "DESPUÉS")
            verify(Math.abs(itemNamed("queueDuration-2").mapToItem(list, itemNamed("queueDuration-2").width, 0).x
                          - itemNamed("queueDuration-3").mapToItem(list, itemNamed("queueDuration-3").width, 0).x) < 1)
        }
        mouseClick(itemNamed("queueInlineEdit"))
        tryCompare(itemNamed("nowInlineQueue"), "editingQueue", true)
        capture(data.tag + "-cola-edicion")
        compare(app.queue.map(entry => entry.entryId), order)
        compare(app.currentQueueIndex, 1)
        keyClick(Qt.Key_Escape)
        tryCompare(itemNamed("nowInlineQueue"), "editingQueue", false)
        app.nowPlayingOpen = false
    }
}
