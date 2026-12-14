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

    function test_transport_targets_data() {
        return [
            { tag: "compact-play", width:960, button:"dockPlayToggle", art:"dock-play-plate", low:0.91, command:"toggle" },
            { tag: "wide-play", width:1400, button:"dockPlayToggle", art:"dock-play-plate", low:0.91, command:"toggle" },
            { tag: "compact-cover", width:960, button:"dockCover", art:"dock-cover-art", low:0.95, command:"now" },
            { tag: "wide-cover", width:1400, button:"dockCover", art:"dock-cover-art", low:0.95, command:"now" }
        ]
    }

    function test_transport_targets(data) {
        const old = win.store.settings.reducedMotion
        try {
            // The real Store owns Theme.motion and may reapply it after resize.
            verify(win.store.setSetting("reducedMotion", false))
            tryCompare(Theme, "motion", true)
            const bar = createDock(data.width)
            const node = link(bar, data.button)
            const art = findChild(bar, data.art)
            verify(art)
            const edge = node.mapToItem(bar, 0, 0)
            const y = edge.y + node.height / 2
            // Keep the cursor stationary in dock coordinates. Scaling the
            // target, instead of the plate, would lose the click near its rim.
            mouseMove(bar, edge.x + 1, y)
            mousePress(bar, edge.x + 1, y)
            tryCompare(art, "scale", Theme.controlMotion ? data.low : 1)
            compare(node.mapToItem(bar, 0, 0), edge)
            compare(bar.store.count, 0)
            mouseRelease(bar, edge.x + 1, y)
            compare(bar.store.count, 1)
            compare(bar.store.command, data.command)
            mouseMove(bar, 1, 1)
            activate(node, Qt.Key_Space)
            keyClick(Qt.Key_Enter)
            keyClick(Qt.Key_Return)
            compare(bar.store.count, 4)
            verify(node.activeFocus)
            verify(win.store.setSetting("reducedMotion", true))
            tryCompare(Theme, "motion", false)
            compare(art.scale, 1)
            mouseClick(node)
            compare(art.scale, 1)
            compare(bar.store.count, 5)
        } finally {
            if (win.store.settings.reducedMotion !== old) verify(win.store.setSetting("reducedMotion", old))
        }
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

    function test_geometry_data() {
        return [
            {tag:"960", width:960, center:226, wave:320, volume:72},
            {tag:"1080", width:1080, center:346, wave:320, volume:72},
            {tag:"1081", width:1081, center:256.5, wave:460, volume:96},
            {tag:"1400", width:1400, center:416, wave:460, volume:96}
        ]
    }

    function test_geometry(data) {
        const bar = createDock(data.width)
        const store = bar.store
        const part = name => visibleItem(item => item.objectName === "dock-" + name, bar)
        const left = part("left")
        const center = part("center")
        const right = part("right")
        const x = item => item.mapToItem(bar, 0, 0).x
        const noOverlap = () => {
            verify(left.width >= 202)
            verify(x(left) + left.width <= x(center) - 14)
            verify(x(center) + center.width <= x(right))
            compare(x(right) + right.width, bar.width - 18)
            let edge = x(right)
            for (const button of right.children) {
                if (!button.visible) continue
                verify(x(button) >= edge && button.width >= 24)
                edge = x(button) + button.width
            }
        }
        compare(bar.height, 88)
        compare(x(link(bar, "dockCover")), 10)
        compare(link(bar, "dockCover").width, 60)
        compare(x(link(bar, "dockTitle")), 82)
        compare(part("love").width, 36)
        compare(x(center), data.center)
        compare(x(part("play")), data.center + center.width / 2 - 20)
        compare(x(part("seek")), data.center + 50)
        compare(part("seek").width, data.wave)
        compare(part("volume").width, data.volume)
        compare(x(part("volume")) + data.volume, bar.width - 18)
        noOverlap()
        verify(!!part("empty-cover"))
        mouseClick(visibleItem(i => i.icon === "eq", bar))
        verify(store.eqOpen && !store.queueOpen)
        mouseClick(visibleItem(i => i.icon === "queue", bar))
        verify(store.queueOpen && !store.eqOpen)
        mouseClick(part("mute"))
        compare(store.command, "mute")
        compare(store.count, 1)
        store.currentTrack = null
        waitForPolish(win)
        compare(part("idle").width, 52)
        const idle = visibleItem(i => i.text === "Nada en reproducción", bar)
        verify(idle && !idle.truncated)
        verify(!!visibleItem(i => i.text === "Elige una canción", bar))
        verify(!part("seek").enabled)
        noOverlap()
        store.hidden = ["sleep", "queue", "eq", "shuffle", "volume"]
        tryVerify(() => !part("volume"))
        waitForPolish(win)
        compare(right.width, 36)
        noOverlap()
        store.hidden = []
        tryVerify(() => !!part("volume"))
        waitForPolish(win)
        compare(x(center), data.center)
        noOverlap()
    }

    function test_volume_wheel() {
        const bar = createDock(960)
        const store = bar.store
        const control = visibleItem(i => i.objectName === "dock-volume", bar)
        verify(!!control)
        compare(control.Accessible.name, "Volumen")
        function wheel(x, y, modifiers = Qt.NoModifier) {
            mouseWheel(control, control.width/2, control.height/2, x, y, Qt.NoButton, modifiers)
        }
        wheel(0, 120, Qt.ControlModifier)
        wheel(0, -120, Qt.MetaModifier)
        wheel(120, 0)
        compare(store.count, 0)
        compare(bar.volumeBadgeVisible, false)
        wheel(0, 120)
        fuzzyCompare(store.player.volume, 0.70, 0.0001)
        compare(bar.volumeBadgeVisible, true)
        wheel(0, -120)
        fuzzyCompare(store.player.volume, 0.65, 0.0001)
        wheel(120, 0, Qt.ShiftModifier)
        fuzzyCompare(store.player.volume, 0.66, 0.0001)
        wheel(0, -120, Qt.ShiftModifier)
        fuzzyCompare(store.player.volume, 0.65, 0.0001)
        compare(store.count, 4)
        wheel(0, -40)
        wheel(0, 30)
        compare(store.count, 4)
        wheel(0, 30)
        fuzzyCompare(store.player.volume, 0.675, 0.0001)
        compare(store.count, 5)
        wheel(0, 240)
        fuzzyCompare(store.player.volume, 0.775, 0.0001)
        mouseClick(control, control.width / 2, control.height / 2)
        fuzzyCompare(store.player.volume, 0.5, 0.0001)
        activate(control, Qt.Key_Right)
        fuzzyCompare(store.player.volume, 0.51, 0.0001)
        activate(control, Qt.Key_Home)
        wheel(0, -120)
        compare(store.player.volume, 0)
        activate(control, Qt.Key_End)
        wheel(0, 120)
        compare(store.player.volume, 1)
    }

    function checkMute(button, values) {
        const store = win.store
        verify(button && button.visible && button.enabled)
        const ambient = store.settings.ambientMode
        const original = store.player.volume
        for (const level of values) {
            store.setVolume(level)
            const previous = store.player.volume
            fuzzyCompare(previous, level, 0.000001)
            compare(button.icon, level < 0.5 ? "volume-low" : "volume")
            verify(button.tooltip.startsWith("Volumen "))
            if (previous < 0.005) verify(button.tooltip.includes("<1"))
            mouseClick(button)
            compare(store.player.volume, 0)
            compare(button.icon, "volume-mute")
            verify(button.tooltip.startsWith("Activar sonido"))
            mouseClick(button)
            compare(store.player.volume, previous)
            compare(store.settings.ambientMode, ambient)
        }
        store.setVolume(original)
    }

    function test_mute() {
        const store = win.store
        const button = itemNamed("dock-mute")
        checkMute(button, [0.03, 0.005, 0.001, 0.35, 1])
        const original = store.player.volume
        store.setVolume(0.003)
        const quiet = store.player.volume
        store.setVolume(0)
        mouseClick(button)
        compare(store.player.volume, quiet)
        store.setVolume(0)
        store.lastNonZeroVolume = 0
        mouseClick(button)
        compare(store.player.volume, 0.75)
        store.setVolume(original)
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
        tryVerify(() => itemNamed("nowMute") !== null)
        waitForPolish(win)
        checkMute(itemNamed("nowMute"), [0.001, 0.67])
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
