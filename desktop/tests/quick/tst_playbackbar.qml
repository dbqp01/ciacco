pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "PlaybackDock"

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

    Component {
        id: sample
        PlaybackBar {
            z: 99
            width: win.width
            y: win.height - height
            store: QtObject {
                property var currentTrack: ({id:23,path:"D:/Discos/Umbral.wav",title:"Umbral",albumTitle:"Par de estudio",fileName:"Umbral.wav",durationMs:219000,artists:["Dársena","Eco"],albumArtists:["Brisa"],love:0})
                readonly property int currentId: currentTrack?.id ?? -1
                readonly property string playbackInteractionKey: currentId.toString()
                readonly property var queue: currentTrack ? [currentTrack] : []
                readonly property var nextUpTrack: null
                readonly property int trackCount: queue.length
                readonly property var settings: ({liteMode:false,ambientMode:false})
                readonly property var meters: ({level:0})
                readonly property var sleepMode: ({kind:"off"})
                readonly property string loopMode: "off"
                readonly property bool shuffle: false
                readonly property bool playing: false
                readonly property real durationMs: currentTrack?.durationMs || 0
                readonly property real positionMs: currentTrack ? 64000 : 0
                readonly property real progressFraction: durationMs ? positionMs/durationMs : 0
                property bool eqOpen: false
                property bool queueOpen: false
                property var player: ({volume:.65})
                property var hidden: []
                property string command: ""
                property int count: 0
                function dispatch(value) { command = value; ++count }
                function openNowPlaying() { dispatch("now") }
                function openArtist(name) { dispatch("artist:" + name) }
                function togglePlay() { dispatch("toggle") }
                function setVolume(value) { player = {volume: Math.min(1,Math.max(0,value))}; dispatch("volume") }
                function toggleMute() { dispatch("mute") }
                function toggleLove() { dispatch("love") }
                function hasControl(which) { return !hidden.includes(which) }
                function fileUrl(path) { return Qt.resolvedUrl(path).toString() }
                function formatTime(ms) { return Math.floor(ms/60000)+":"+String(Math.floor(ms/1000)%60).padStart(2,"0") }

            }
        }
    }

    function createDock(width) {
        win.width = width
        const bar = createTemporaryObject(sample, win.contentItem)
        verify(!!bar)
        tryCompare(bar, "width", width)
        waitForPolish(win)
        verify(waitForRendering(bar))
        return bar
    }

    function link(bar, name) {
        const node = visibleItem(item => item.objectName === name, bar)
        verify(node && node.enabled && node.width > 0 && node.height > 0, name)
        compare(node.Accessible.role, Accessible.Button)
        verify(node.activeFocusOnTab)
        return node
    }

    function activate(node, key) {
        node.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(node, "activeFocus", true)
        keyClick(key)
    }

    function test_credits() {
        const bar = createDock(1400)
        const store = bar.store
        const second = link(bar, "dockArtist-1")
        compare(second.Accessible.name, "Eco")
        mouseClick(second)
        compare(store.command, "artist:Eco")
        compare(store.count, 1)
        activate(link(bar, "dockArtist-0"), Qt.Key_Space)
        compare(store.command, "artist:Dársena")
        compare(store.count, 2)
        activate(second, Qt.Key_Return)
        compare(store.command, "artist:Eco")
        compare(store.count, 3)
        mouseClick(link(bar, "dockTitle"))
        compare(store.command, "now")
        compare(store.count, 4)
        activate(link(bar, "dockCover"), Qt.Key_Enter)
        compare(store.command, "now")
        compare(store.count, 5)
        store.currentTrack = Object.assign({}, store.currentTrack, {id:24, title:"", artists:[]})
        waitForPolish(win)
        verify(!visibleItem(i => i.objectName === "dockArtist-1", bar))
        compare(link(bar, "dockTitle").Accessible.name, "Umbral.wav")
        mouseClick(link(bar, "dockArtist-0"))
        compare(store.command, "artist:Brisa")
        compare(store.count, 6)
        store.currentTrack = Object.assign({}, store.currentTrack, {id:25, albumArtists:[]})
        waitForPolish(win)
        verify(!visibleItem(i => i.objectName === "dockArtist-0", bar))
        const unknown = visibleItem(i => i.text === "Artista desconocido", bar)
        verify(!!unknown)
        mouseClick(unknown)
        compare(store.count, 6)
        store.currentTrack = null
        verify(!visibleItem(i => i.objectName === "dockTitle" || i.objectName === "dockCover", bar))
    }

    function test_long_names() {
        const bar = createDock(960)
        const names = ["Dársena del Puerto de las Nieves", "Norte de papel", "Plata lunar"]
        bar.store.currentTrack = Object.assign({}, bar.store.currentTrack, {
            id:24, title:"Cuando todo era más sencillo y la lluvia caía sobre el mar", artists:names
        })
        waitForPolish(win)
        const title = link(bar, "dockTitle")
        const limits = title.mapToItem(bar, 0, 0)
        const first = link(bar, "dockArtist-0")
        // The first long name remains readable instead of being split into initials.
        compare(first.mapToItem(bar, 0, 0).x, limits.x)
        compare(first.width, title.width)
        verify(link(bar, "dockArtist-2").mapToItem(bar, 0, 0).x >= limits.x + title.width)
        title.forceActiveFocus(Qt.TabFocusReason)
        names.forEach((name, index) => {
            const artist = link(bar, "dockArtist-" + index)
            compare(artist.Accessible.name, name)
            keyClick(Qt.Key_Tab)
            tryCompare(artist, "activeFocus", true)
            const pt = artist.mapToItem(bar, 0, 0)
            verify(pt.x >= limits.x - 1)
            verify(pt.x + artist.width <= limits.x + title.width + 1)
            keyClick(Qt.Key_Return)
            compare(bar.store.command, "artist:" + name)
            compare(bar.store.count, index + 1)
        })
        keyClick(Qt.Key_Tab)
        verify(!link(bar, "dockArtist-2").activeFocus)
        compare(first.mapToItem(bar, 0, 0).x, limits.x)
    }

    function test_indexed_dock() {
        win.width = 1400
        const store = win.store
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0 && store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        const tracks = store.albumTracks(store.albums[0].albumKey)
        store.playTracksList(tracks, 0)
        tryCompare(store, "currentId", tracks[0].id)
        store.pause()
        tryCompare(store, "playing", false)
        tryVerify(() => itemNamed("dockArtist-0") !== null)
        waitForPolish(win)
        compare(itemNamed("dockArtist-0").Accessible.name, "Darsena")
        mouseClick(itemNamed("dockArtist-0"))
        tryCompare(store, "section", "artists")
        compare(store.selectedArtist, "Darsena")
        tryVerify(() => itemNamed("artistDetails") !== null)
        capture("dock-artist")
        activate(itemNamed("dockTitle"), Qt.Key_Space)
        tryCompare(store, "nowPlayingOpen", true)
        compare(store.playing, false)
        keyClick(Qt.Key_Escape)
        tryCompare(store, "nowPlayingOpen", false)
        tryVerify(() => itemNamed("dockCover") !== null)
        waitForPolish(win)
        mouseClick(itemNamed("dockCover"))
        tryCompare(store, "nowPlayingOpen", true)
        compare(store.playing, false)
        compare(store.currentId, tracks[0].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        keyClick(Qt.Key_Escape)
        tryCompare(store, "nowPlayingOpen", false)
    }
}
