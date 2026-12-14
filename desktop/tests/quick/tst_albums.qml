pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "AlbumBrowser"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win.store, "onboardingOpen", false)
    }

    Component {
        id: sample
        AlbumCard {
            x: 370; y: 120; z: 100
            cardWidth: 160
            property int opens: 0
            onActivated: opens++
            album: ({ albumKey: "aire", title: "Aire", artists: ["El cuarto azul"] })
            store: QtObject {
                property int plays: 0
                function playAlbum(album) { if (album.albumKey === "aire") plays++ }
            }
        }
    }

    function test_card_activation_data() {
        return [true, false].map(browse => ({ tag: browse ? "browse" : "play", browse }))
    }

    function test_card_activation(data) {
        const card = createTemporaryObject(sample, win.contentItem, { openOnClick: data.browse })
        verify(card && waitForRendering(card))
        mouseClick(card, 36, 36)
        compare(card.opens, data.browse ? 1 : 0)
        compare(card.store.plays, data.browse ? 0 : 1)

        card.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Space)
        compare(card.opens, data.browse ? 3 : 0)
        compare(card.store.plays, data.browse ? 0 : 3)

        // First click selects when browsing; the double click plays exactly once.
        const before = card.store.plays
        mouseDoubleClickSequence(card, 60, 60)
        compare(card.store.plays, before + 1)
        compare(card.opens, data.browse ? 4 : 0)

        const play = findChild(card, "albumPlay")
        verify(play && play.visible && play.enabled)
        const opens = card.opens
        mouseMove(play)
        tryCompare(play, "opacity", 1)
        mouseClick(play)
        compare(card.store.plays, before + 2)
        card.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Tab)
        tryCompare(play, "activeFocus", true)
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Space)
        compare(card.store.plays, before + 4)
        compare(card.opens, opens)
    }

    function test_first_frame_target_is_not_scaled() {
        verify(win.store.setSetting("reducedMotion", false))
        try {
            const card = createTemporaryObject(sample, win.contentItem, { openOnClick: true })
            verify(card && waitForRendering(card))
            const play = findChild(card, "albumPlay")
            verify(play)
            mouseMove(card, 16, 16)
            // Two pixels inside the control; an animated hit area would miss.
            mouseClick(card, play.x + 2, play.y + play.height / 2)
            compare(card.store.plays, 1)
            compare(card.opens, 0)
        } finally {
            verify(win.store.setSetting("reducedMotion", true))
        }
    }

    function test_play_button_does_not_open_the_album() {
        const store = win.store
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        compare(store.albums.length, 1)
        const album = store.albums[0]
        const tracks = store.albumTracks(album.albumKey)
        compare(tracks.length, 2)
        compare(tracks[0].title, "Umbral")
        compare(tracks[1].title, "Amanecer")

        mouseClick(itemNamed("rail-albums"))
        tryCompare(store, "libraryTab", "albums")
        const match = item => item.openOnClick === true && item.album?.albumKey === album.albumKey
        tryVerify(() => visibleItem(match) !== null)
        const card = visibleItem(match)
        verify(waitForRendering(card))
        compare(store.selectedAlbumKey, "")

        // Hit the visible control through the window, not an invoked signal.
        const play = findChild(card, "albumPlay")
        verify(play && play.enabled)
        mouseMove(play)
        tryCompare(play, "opacity", 1)
        mouseClick(play)
        compare(store.selectedAlbumKey, "")
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        store.next()
        tryCompare(store, "currentId", tracks[1].id)

        mouseClick(card, 25, 25)
        tryCompare(store, "selectedAlbumKey", album.albumKey)
        compare(store.currentId, tracks[1].id)
        const selected = visibleItem(match)
        verify(selected)
        selected.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(store.currentId, tracks[1].id)
        mouseDoubleClickSequence(selected, 25, 25)
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.length, 2)
    }
}
