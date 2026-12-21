pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "Highlights"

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
        id: sandbox
        HighlightsView {
            width: windowWidth - (windowWidth <= 1000 ? 64 : 216)
            height: windowHeight - Theme.titlebarHeight - Theme.footerHeight
            windowWidth: 1400
            windowHeight: 926
            y: Theme.titlebarHeight
            z: 90
            store: QtObject {
                property var albums: []
                property var tracks: []
                property var currentTrack: null
                property bool scanning: false
                property var played: []
                function playAlbum(album) { played = played.concat([album.albumKey]) }
                function fileUrl(path) { return "" }
            }
        }
    }

    function makePage(populated = true) {
        const page = createTemporaryObject(sandbox, win.contentItem)
        verify(page)
        if (populated) {
            // Two distinct album keys share the same title; one count is from
            // a later track, beyond the first dozen rows of the collection.
            page.store.albums = Array.from({ length: 14 }, (_, i) => ({
                albumKey: "a" + i,
                title: i <= 1 ? "Mar" : "Disco " + i,
                artists: ["Grupo " + i],
                albumArtists: i === 1 ? ["Sol", "Luna"] : [],
                dateAdded: 100 + i
            }))
            page.store.tracks = page.store.albums.map((a, i) => ({
                albumKey: a.albumKey, playCount: 14 - i
            })).concat([{albumKey: "a1", playCount: 1}, {albumKey: "", playCount: 2000}])
        }
        waitForPolish(win)
        return page
    }

    function button(page, rank) {
        const item = findChild(page, "highlight-" + rank)
        verify(item && item.visible && item.enabled, "Missing rank " + rank)
        return item
    }

    function test_full_collection_not_favorites_or_first_eight() {
        const page = makePage()
        compare(page.entries.length, 12)
        compare(page.totalPlays, 103) // 14 + 14 + 12 ... + 3; not ranks 13 and 14.
        compare(button(page, 1).plays, 14)
        compare(button(page, 1).album.albumKey, "a1")
        compare(button(page, 1).by, "Sol, Luna")
        compare(button(page, 2).album.albumKey, "a0")
        compare(button(page, 2).by, "Grupo 0")
        compare(button(page, 12).album.albumKey, "a11")
        verify(findChild(page, "highlight-13") === null)
        page.store.currentTrack = page.store.tracks[4]
        verify(button(page, 5).current && !button(page, 1).current)

        // A new library snapshot replaces visible counts, order and highlight.
        page.store.tracks = page.store.tracks.concat([{albumKey: "a4", playCount: 50}])
        tryCompare(page, "totalPlays", 153)
        compare(button(page, 1).album.albumKey, "a4")
        verify(button(page, 1).current && !button(page, 5).current)
    }

    function test_empty_zero_missing_and_tied_dates() {
        const page = makePage(false)
        const empty = findChild(page, "highlightsEmpty")
        const total = findChild(page, "highlightsTotal")
        verify(empty.visible && !total.visible)
        page.store.scanning = true
        verify(!empty.visible)
        page.store.scanning = false
        page.store.albums = [
            { albumKey: "one", title: "Uno" },
            { albumKey: "two", title: "Dos", dateAdded: 17 },
            { albumKey: "three", title: "Tres", dateAdded: 17 },
            { albumKey: "four", title: "Cuatro", dateAdded: 9 }
        ]
        page.store.tracks = [{albumKey: "two"}, {albumKey: "one", playCount: 0}, {playCount: 50}]
        tryVerify(() => total.visible && !empty.visible)
        compare(page.totalPlays, 0)
        compare(page.entries.map(e => e.album.albumKey).join(","), "two,three,four,one")
        compare(button(page, 1).by, "Artista desconocido")
        compare(button(page, 4).rankText, "04")
        compare(findChild(page, "highlightsSummary").text, "Tus doce álbumes, listos para su primera reproducción.")
        page.store.albums = []
        tryVerify(() => empty.visible && !total.visible && page.entries.length === 0)
    }

    function test_sizes_and_activation_data() {
        return [
            {tag: "wide", w: 1400, h: 926, side: 346.7, top: 186.9},
            {tag: "short", w: 1001, h: 620, side: 221.6, top: 169.1},
            {tag: "compact", w: 960, h: 620, side: 260.3, top: 167.5}
        ]
    }

    function test_sizes_and_activation(data) {
        const page = makePage()
        page.windowWidth = data.w
        page.windowHeight = data.h
        const first = button(page, 1)
        const last = button(page, 12)
        tryVerify(() => Math.abs(first.mapToItem(win.contentItem, 0, 0).y - data.top) < 1)
        fuzzyCompare(first.width, data.side, 1)
        verify(button(page, 3).mapToItem(page, first.width, 0).x <= page.width)
        verify(findChild(page, "highlightsSummary").height > 0)
        compare(first.opacity, 1)
        mouseClick(first)
        compare(page.store.played.join(","), "a1")
        button(page, 3).forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.store.played.join(","), "a1,a2")
        for (let n = 4; n <= 12; ++n) {
            keyClick(Qt.Key_Tab)
            const row = button(page, n)
            tryCompare(row, "activeFocus", true)
            const top = row.mapToItem(page, 0, 0).y
            verify(top >= -0.5 && top + row.height <= page.height + 0.5, "outside viewport: " + n)
        }
        keyClick(Qt.Key_Space)
        compare(page.store.played.join(","), "a1,a2,a11")
        mouseClick(last)
        compare(page.store.played.join(","), "a1,a2,a11,a11")
    }

    function test_entrance_finishes_and_reduced_motion_is_immediate() {
        verify(win.store.setSetting("reducedMotion", false))
        try {
            const page = makePage()
            const first = button(page, 1)
            const last = button(page, 12)
            verify(last.opacity < 1, "the index should follow the featured albums")
            tryCompare(first, "opacity", 1, 2500)
            tryCompare(last, "opacity", 1, 2500)
            const second = makePage()
            const index = button(second, 12)
            verify(win.store.setSetting("reducedMotion", true))
            compare(index.opacity, 1)
            fuzzyCompare(index.mapToItem(second, 0, 0).y, last.mapToItem(page, 0, 0).y, 0.5)
        } finally {
            if (Theme.motion) win.store.setSetting("reducedMotion", true)
        }
    }

    function test_enter_from_the_rail_and_play_indexed_album() {
        const store = win.store
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        const order = store.tracks.map(t => t.id).join(",")
        compare(store.albums.length, 1)
        const album = store.albums[0]
        verify(album.albumKey.length > 0)
        compare(album.title, "Par de estudio")
        const tracks = store.albumTracks(album.albumKey)
        compare(tracks.length, 2)
        compare(tracks[0].title, "Umbral")
        compare(tracks[1].title, "Amanecer")
        compare(tracks[0].trackNumber, 1)
        compare(tracks[1].trackNumber, 2)

        // Destacados is reached via route navigation (not pinned in the unified sidebar).
        store.go("highlights")
        tryCompare(store, "section", "highlights")
        tryVerify(() => itemNamed("highlightsView") !== null)
        const page = itemNamed("highlightsView")
        verify(page)
        compare(page.entries.length, 1)
        compare(page.totalPlays, 0)
        const first = button(page, 1)
        waitForRendering(first, 500)
        mouseClick(first)
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.length, 2)
        compare(store.queue[0].trackId, tracks[0].id)
        compare(store.queue[1].trackId, tracks[1].id)
        tryCompare(first, "current", true)
        capture("highlights-indexed")

        // A counted play must reach both pages through the bridge itself,
        // before a reload, new scan or extra click can repair a stale snapshot.
        compare(page.totalPlays, 0)
        compare(store.recentTracks.length, 0)
        compare(store.mostPlayedTracks.length, 0)
        store.seekTo(3200)
        store.next()
        tryCompare(store, "currentId", tracks[1].id)
        tryCompare(page, "totalPlays", 1, 3000)
        compare(first.plays, 1)
        compare(store.recentTracks[0].id, tracks[0].id)
        compare(store.mostPlayedTracks[0].id, tracks[0].id)
        compare(store.tracks.map(t => t.id).join(","), order)
        compare(store.albumTracks(album.albumKey)[1].playCount, 0)

        capture("highlights-counted")

        // A skip updates only that track. It must not count as an album play.
        store.next()
        tryVerify(() => store.albumTracks(album.albumKey)[1].skipCount === 1, 3000)
        compare(store.albumTracks(album.albumKey)[1].playCount, 0)
        compare(store.recentTracks.length, 1)
        compare(store.recentTracks[0].id, tracks[0].id)
        compare(store.mostPlayedTracks.length, 1)
        compare(store.mostPlayedTracks[0].id, tracks[0].id)
        compare(page.totalPlays, 1)
        compare(store.tracks.map(t => t.id).join(","), order)

        // The separately reloaded DB must agree without incrementing twice.
        core.refreshAll()
        compare(store.albumTracks(album.albumKey)[0].playCount, 1)
        compare(store.albumTracks(album.albumKey)[1].skipCount, 1)
        compare(page.totalPlays, 1)
    }
}
