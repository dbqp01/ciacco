pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "ArtistBrowser"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("downloadArtistInformation", false))
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win.store, "onboardingOpen", false)
    }

    // Use the real Store against an offline bridge. Even a regression must not
    // send the synthetic artist names to a live integration.
    Component {
        id: offline
        Store {
            property QtObject core: QtObject {
                property var player: ({ trackId: -1 })
                property var queue: []
                property var progress: ({})
                property var settings: ({ autoCheckUpdates: false, downloadArtistInformation: false,
                                          reducedMotion: true, theme: "dark", onboardingVersion: 1 })
                property var library: ({})
                property var jobs: []
                property var syncInfo: ({})
                property var plugins: []
                property var marketplacePlugins: []
                property string bootError: ""
                property bool ready: true
                property string appVersion: "offline"
                property string coreVersion: "offline"
                property bool systemDark: true
                property var requests: []
                property var plays: []
                property var commands: []
                function playTracks(ids, index) { plays = plays.concat([{ids, index}]) }
                function command(action) { commands = commands.concat([action]) }
                function requestArtistInfo(name, days) {
                    requests = requests.concat([{name, days}])
                    return requests.length
                }

                signal lyricsResponse(var requestId, var trackId, var kind, var lyrics, var error)
                signal lyricsSaved(var trackId, var savedPath)
                signal artistInfoReady(var artist, var info)
                signal artistInfoFailed(var artist, var error)
                signal autoEqSearchReady(var models)
                signal autoEqSearchFailed(var error)
                signal autoEqProfileReady(var profile)
                signal autoEqProfileFailed(var error)
                signal coverPaletteReady(var artworkPath, var palette)
                signal moodInstallFinished(var analysisJobId, var error)
                signal updateReady(var info)
                signal updateFailed(var error)
                signal marketplaceFailed(var error)
                signal pluginInstalled(var info)
                signal pluginInstallFailed(var error)
                signal pluginSearchReady(var pluginId, var result)
                signal pluginSearchFailed(var pluginId, var error)
                signal pluginDownloadFinished(var result)
                signal pluginDownloadFailed(var error)
                signal pluginImportFinished(var kind, var summary)
                signal pluginImportFailed(var kind, var error)
                signal errorOccurred(var message)
            }
        }
    }

    function test_artist_info_respects_download_permission() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        compare(app.appVersion, "offline")
        const api = app.core
        app.openArtist("Dársena")
        app.loadArtistInfo("Dársena", false)
        compare(app.selectedArtist, "Dársena")
        compare(api.requests.length, 0)
        compare(app.artistInfoLoading, "")

        // Explicit refresh is still available. An older response belongs to
        // its own artist and cannot replace the new selection or its progress.
        app.loadArtistInfo("Dársena", true)
        compare(api.requests[0].days, 0)
        app.openArtist("Sol")
        compare(api.requests.length, 1)
        app.loadArtistInfo("Sol", true)
        compare(api.requests.length, 2)
        api.artistInfoReady("Dársena", {name: "Dársena", biography: "Uno"})
        compare(app.artistInfoFor(app.selectedArtist), null)
        compare(app.artistInfoLoading, "Sol")
        api.artistInfoReady("Sol", {name: "Sol", biography: "Dos"})
        compare(app.artistInfoLoading, "")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Dos")
        app.openArtist("DÁRSENA")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Uno")
        compare(api.requests.length, 2)

        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.openArtist("Sol")
        compare(api.requests.length, 2)
        app.openArtist("Niebla")
        compare(api.requests.length, 3)
        compare(api.requests[2].name, "Niebla")
        compare(api.requests[2].days, -1)
    }

    Component {
        id: browser
        ArtistsView {
            store: offline.createObject(this)
            property int windowWidth: 1400
            x: windowWidth <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            z: 90
            width: windowWidth - x
            height: 620 - Theme.footerHeight - y
        }
    }

    function pageWith(names, width = 1400) {
        const page = createTemporaryObject(browser, win.contentItem, {windowWidth: width})
        const app = page.store
        verify(app)
        compare(app.appVersion, "offline")
        app.core.library = {
            artists: names.map(name => ({name, albumCount: 1, trackCount: 1, artworkId: 1})),
            albums: [{albumKey: "a", title: "Mar", artists: ["Sol", "Luna"], albumArtists: ["Sol"]}],
            tracks: [
                {id: 7, albumKey: "a", albumTitle: "Mar", title: "Noche", trackNumber: 2, durationMs: 3400,
                 artists: ["Luna"], albumArtists: ["Sol"]},
                {id: 6, albumKey: "a", albumTitle: "Mar", title: "Día", trackNumber: 1, durationMs: 3200,
                 artists: ["Sol"], albumArtists: ["Sol"]}
            ]
        }
        verify(page && waitForRendering(page))
        return page
    }

    function part(page, name) {
        const item = visibleItem(i => i.objectName === name, page)
        verify(item !== null, name)
        return item
    }

    function test_index_keyboard_and_credits() {
        const page = pageWith(["Sol", "Luna", "8 bits", "Árbol", "Dársena", "Cielo", "Bruma"])
        const directory = part(page, "artistIndex")
        const list = part(page, "artistList")
        compare(directory.width, 300)
        compare(directory.directory.jumps.map(j => j.letter).join(""), "#BCDLS")
        compare(directory.directory.rows[2].entry.name, "8 bits")
        compare(directory.directory.rows[3].entry.name, "Árbol")
        compare(list.itemAtIndex(0).height, 56)
        compare(list.itemAtIndex(1).height, 38)
        const all = part(page, "artistAll")
        all.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        const first = part(page, "artistRow-2")
        tryCompare(first, "activeFocus", true)
        keyClick(Qt.Key_Return)
        compare(page.artist, "8 bits")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Space)
        compare(page.artist, "Árbol")
        compare(page.store.core.plays.length, 0)
        keyClick(Qt.Key_Up)
        keyClick(Qt.Key_Up)
        tryCompare(all, "activeFocus", true)
        keyClick(Qt.Key_Return)
        compare(page.artist, "")

        mouseClick(part(page, "artistJump-S"))
        tryVerify(() => list.atYEnd)
        const sol = part(page, "artistRow-" + (list.count - 1))
        compare(sol.text, "Sol")
        mouseDoubleClickSequence(sol)
        compare(page.artist, "Sol")
        compare(page.store.core.plays.length, 1)
        compare(page.store.core.plays[0].ids.join(","), "7,6")
        compare(page.store.core.requests.length, 0)
    }

    function test_grid_data() {
        return [
            {tag: "wide", w: 1400, columns: 6, edge: 200},
            {tag: "compact", w: 960, columns: 4, edge: 150},
            {tag: "narrow-pane", w: 1001, columns: 3, edge: 112}
        ]
    }

    function test_grid(data) {
        const page = pageWith(["Sol", "Luna"], data.w)
        const details = part(page, "artistDetails")
        compare(details.columns, data.columns)
        compare(details.count, 1)
        verify(!findChild(page, "artistJumps").visible)
        const portrait = part(page, "artistHeroPortrait")
        compare(portrait.width, data.edge)
        compare(portrait.artist, "")
        mouseClick(part(page, "artistTile-0"))
        compare(page.artist, "Sol")
        compare(portrait.initial, "S")
        compare(portrait.photo, "")
        compare(page.store.core.plays.length, 0)
        const play = part(page, "artistPlay")
        const shuffle = part(page, "artistShuffle")
        verify(shuffle.mapToItem(page, shuffle.width, 0).x <= page.width)
        compare(play.height, 44)
        waitForPolish(win)
        verify(details.atYBeginning)
        const pos = play.mapToItem(page, 0, 0)
        verify(pos.y >= 0 && pos.y + play.height < page.height)
        mouseClick(play)
        compare(page.store.core.plays.length, 1)
        shuffle.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.store.core.plays.length, 2)
        compare(page.store.core.commands[0].kind, "set_shuffle")
        mouseClick(part(page, "artistAll"))
        compare(page.artist, "")
        tryVerify(() => !!visibleItem(i => i.objectName === "artistTile-1", page))
        const moon = part(page, "artistTile-1")
        moon.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.artist, "Luna")
        compare(page.store.core.requests.length, 0)
    }

    function test_rapid_navigation() {
        const page = pageWith(["Sol", "Luna", "Mar", "Un nombre de artista que ocupa varias líneas"])
        const details = part(page, "artistDetails")
        const title = part(page, "artistHeroName")
        const previousMotion = Theme.motion
        try {
            Theme.motion = true
            for (const name of ["Sol", "Luna", "Mar", "Sol"]) {
                page.store.openArtist(name)
                waitForPolish(win)
                compare(title.text, name)
                verify(details.atYBeginning)
            }
            tryCompare(title, "opacity", 1)
            page.windowWidth = 1001
            page.store.openArtist("Un nombre de artista que ocupa varias líneas")
            Theme.motion = false
            waitForPolish(win)
            compare(title.opacity, 1)
            verify(details.atYBeginning)
            page.store.openArtist("Sol")
            waitForPolish(win)
            verify(details.atYBeginning)
            compare(page.store.core.requests.length, 0)
        } finally {
            Theme.motion = previousMotion
        }
    }

    function test_switch_while_loading() {
        const page = pageWith(["Sol", "Luna"])
        const api = page.store.core
        page.store.openArtist("SOL")
        compare(page.artist, "Sol")
        const details = part(page, "artistDetails")
        waitForPolish(win)
        details.contentY = details.originY + details.contentHeight - details.height + details.bottomMargin
        tryVerify(() => details.atYEnd)
        const reload = part(page, "artistRefresh")
        mouseClick(reload)
        compare(api.requests[0].name, "Sol")
        compare(api.requests[0].days, 0)
        verify(!reload.enabled)
        page.store.openArtist("Luna")
        waitForPolish(win)
        tryVerify(() => details.atYBeginning)
        api.artistInfoReady("Sol", {name: "Sol", biography: "Ficha anterior"})
        compare(page.info, null)
        compare(page.loading, false)
        const portrait = part(page, "artistHeroPortrait")
        compare(portrait.initial, "L")
        api.artistInfoReady("Luna", {name: "Luna", biography: "Ficha nueva",
                                    imageUrl: "https://example.invalid/never-fetch",
                                    similarArtists: [{name: "Sol"}]})
        compare(page.info.biography, "Ficha nueva")
        compare(portrait.photo, "")
        compare(api.requests.length, 1)
        waitForPolish(win)
        details.contentY = details.originY + details.contentHeight - details.height + details.bottomMargin
        tryVerify(() => details.atYEnd)
        const related = visibleItem(i => i.text === "Sol" && typeof i.triggerAction === "function", details)
        verify(related && related.enabled)
        mouseClick(related)
        compare(page.artist, "Sol")
        compare(page.info.biography, "Ficha anterior")
        compare(api.requests.length, 1)
    }


    Component {
        id: swatch
        Rectangle {
            x: 450; y: 110; z: 100
            width: 160; height: 80; color: "#ea3044"
            Rectangle { x: 40; width: 80; height: 80; color: "#00ec18" }
        }
    }

    function test_cached_portrait() {
        const page = pageWith(["Sol", "Luna"])
        const portrait = part(page, "artistHeroPortrait")
        // Synthetic landscape image in the runner's temporary profile.
        const folder = String(musicFolder)
        verify(folder.startsWith("file:///"))
        const url = folder.slice(0, folder.lastIndexOf("/") + 1)
        const path = decodeURIComponent(url.slice(7)).replace(/^\/(?=[a-z]:\/)/i, "") + "Retrato #1 100%.png"
        const sample = createTemporaryObject(swatch, win.contentItem)
        verify(waitForRendering(sample))
        let saved = false
        verify(sample.grabToImage(image => saved = image.saveToFile(path)))
        tryVerify(() => saved)
        sample.visible = false

        page.store.openArtist("Sol")
        page.store.core.artistInfoReady("Sol", {name: "Sol", imagePath: path})
        tryCompare(portrait, "hasPhoto", true)
        tryVerify(() => {
            const image = grabImage(win.contentItem)
            const ratio = win.screen.devicePixelRatio
            const pos = portrait.mapToItem(win.contentItem, 0, 0)
            const x = Math.floor((pos.x + portrait.width * 0.14) * ratio)
            const y = Math.floor((pos.y + portrait.height / 2) * ratio)
            // A center crop is solid green; stretching would preserve red sidebars.
            return image.green(x, y) > 220 && image.red(x, y) < 10
                    && image.green(Math.ceil(pos.x * ratio) + 2, Math.ceil(pos.y * ratio) + 2) < 210
        })
        page.store.openArtist("Luna")
        tryCompare(portrait, "hasPhoto", false)
        compare(portrait.photo, "")
        compare(portrait.initial, "L")
        compare(page.store.core.requests.length, 0)
    }

    function test_indexed_artist() {
        const store = win.store
        compare(store.settings.downloadArtistInformation, false)
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        compare(store.artists.length, 1)
        compare(store.artists[0].name, "Darsena")
        const key = store.albums[0].albumKey
        const tracks = store.albumTracks(key)
        mouseClick(itemNamed("rail-artists"))
        tryVerify(() => itemNamed("artistTile-0") !== null)
        capture("artists-grid")
        mouseClick(itemNamed("artistTile-0"))
        tryCompare(store, "selectedArtist", "Darsena")
        compare(itemNamed("artistHeroPortrait").photo, "")
        compare(store.artistInfoLoading, "")
        const play = itemNamed("artistPlay")
        verify(play && play.enabled)
        waitForPolish(win)
        verify(itemNamed("artistDetails").atYBeginning)
        mouseClick(play)
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        capture("artist-detail")

        const match = i => i.openOnClick === true && i.album?.albumKey === key
        tryVerify(() => visibleItem(match) !== null)
        mouseClick(visibleItem(match), 25, 25)
        tryCompare(store, "libraryTab", "albums")
        compare(store.selectedAlbumKey, key)
        compare(store.currentId, tracks[0].id)
    }
}
