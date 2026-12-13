import QtQuick

QtObject {
    id: store
    objectName: "store"

    property Theme theme: Theme { dark: store.dark }
    property Data data: Data {}
    property var benchTracks: []

    property bool dark: typeof benchMockTheme !== "undefined" ? benchMockTheme !== "light" : true
    property bool effects: typeof benchMockEffects !== "undefined" ? benchMockEffects : true
    property bool playing: typeof benchMockPlaying !== "undefined" ? benchMockPlaying : true
    property bool benchMode: typeof benchMockMode !== "undefined" ? benchMockMode : false
    property string section: typeof benchMockView !== "undefined" ? benchMockView : "home"
    property string query: typeof benchMockQuery !== "undefined" ? benchMockQuery : ""
    property int startPosition: typeof benchMockPosition !== "undefined" ? benchMockPosition : 0

    property string lastSection: "home"
    property int currentIndex: 0
    property int positionMs: startPosition
    property double phase: 0
    property double lastTick: 0

    property var queue: data.allTracks.map(function (t) { return t.index })
    property int queuePos: 0
    property bool shuffle: false
    property int loopMode: 1

    property int selectedAlbum: 0
    property string trackSort: "title"
    property bool trackSortAsc: true
    property var lovedIndices: [0]
    property real volume: 0.72
    property bool muted: false

    property bool squareCovers: false
    property bool lite: false
    property bool synesthesia: true
    property bool crossfade: true
    property bool gapless: true
    property string lyricsEngine: "Lite"
    property bool queueOpen: false
    property bool floatingOpen: false

    property string toast: ""
    property Timer toastTimer: Timer {
        interval: 1800
        repeat: false
        onTriggered: store.toast = ""
    }

    property var currentTrack: data.allTracks[currentIndex]
    property var currentLyrics: data.lyricsFor(currentTrack)
    property real progress: currentTrack ? Math.min(1, positionMs / currentTrack.duration) : 0

    property real kick: 0.5 + 0.5 * Math.sin(phase * 7.1)
    property real low: 0.5 + 0.5 * Math.sin(phase * 1.7 + 1.0)
    property real mid: 0.5 + 0.5 * Math.sin(phase * 3.3 + 2.0)
    property real high: 0.5 + 0.5 * Math.sin(phase * 11.0 + 3.0)

    property int currentLyricIndex: {
        var lines = currentLyrics
        var found = 0
        for (var i = 0; i < lines.length; i++) {
            if (positionMs >= lines[i].t)
                found = i
        }
        return found
    }

    property real lyricProgress: {
        var lines = currentLyrics
        if (!lines.length)
            return 0
        var i = currentLyricIndex
        var start = lines[i].t
        var end = i + 1 < lines.length ? lines[i + 1].t : start + 8000
        return Math.max(0, Math.min(1, (positionMs - start) / (end - start)))
    }

    property var searchAlbums: {
        var s = query.toLowerCase()
        var out = []
        for (var i = 0; i < data.albums.length; i++) {
            var a = data.albums[i]
            if (a.title.toLowerCase().indexOf(s) >= 0 || a.artist.toLowerCase().indexOf(s) >= 0)
                out.push({ album: a, albumIndex: i })
        }
        return out
    }

    property var searchTracks: {
        var s = query.toLowerCase()
        var out = []
        for (var i = 0; i < data.allTracks.length; i++) {
            var t = data.allTracks[i]
            if (t.title.toLowerCase().indexOf(s) >= 0
                    || t.artist.toLowerCase().indexOf(s) >= 0
                    || t.album.toLowerCase().indexOf(s) >= 0)
                out.push(t)
        }
        return out
    }

    function formatTime(ms) {
        var total = Math.max(0, Math.floor(ms / 1000))
        var minutes = Math.floor(total / 60)
        var seconds = total % 60
        return minutes + ":" + (seconds < 10 ? "0" : "") + seconds
    }

    function tick() {
        if (!playing || !currentTrack)
            return
        var now = Date.now()
        var dt = lastTick > 0 ? Math.min(120, now - lastTick) : 16
        lastTick = now
        positionMs += dt
        phase += dt / 1000
        if (positionMs >= currentTrack.duration) {
            if (loopMode === 2)
                positionMs = 0
            else
                next()
        }
    }

    function togglePlay() {
        playing = !playing
        lastTick = 0
    }

    function playTrack(index) {
        if (index < 0 || index >= data.allTracks.length)
            return
        var q = queue.slice()
        var pos = q.indexOf(index)
        if (pos < 0) {
            q.splice(queuePos + 1, 0, index)
            pos = queuePos + 1
        }
        queue = q
        queuePos = pos
        currentIndex = index
        positionMs = 0
        lastTick = 0
        playing = true
    }

    function trackIndexFor(albumIndex, trackIndex) {
        var album = data.albums[albumIndex]
        if (!album || !album.tracks[trackIndex])
            return -1
        var title = album.tracks[trackIndex].title
        for (var i = 0; i < data.allTracks.length; i++) {
            if (data.allTracks[i].albumKey === album.key && data.allTracks[i].title === title)
                return i
        }
        return -1
    }

    function playAlbum(albumIndex) {
        var album = data.albums[albumIndex]
        if (!album)
            return
        var q = []
        for (var i = 0; i < data.allTracks.length; i++) {
            if (data.allTracks[i].albumKey === album.key)
                q.push(i)
        }
        if (!q.length)
            return
        queue = q
        queuePos = 0
        currentIndex = q[0]
        positionMs = 0
        lastTick = 0
        playing = true
        selectedAlbum = albumIndex
        showToast("Reproduciendo " + album.title)
    }

    function next() {
        if (!queue.length)
            return
        if (loopMode === 2) {
            positionMs = 0
            return
        }
        if (queuePos + 1 >= queue.length) {
            if (loopMode === 0) {
                positionMs = currentTrack.duration
                playing = false
                return
            }
            queuePos = 0
        } else {
            queuePos++
        }
        currentIndex = queue[queuePos]
        positionMs = 0
        lastTick = 0
    }

    function prev() {
        if (positionMs > 3000) {
            positionMs = 0
            return
        }
        if (!queue.length)
            return
        queuePos = (queuePos - 1 + queue.length) % queue.length
        currentIndex = queue[queuePos]
        positionMs = 0
        lastTick = 0
    }

    function seekTo(ms) {
        if (!currentTrack)
            return
        positionMs = Math.max(0, Math.min(currentTrack.duration, ms))
        lastTick = 0
    }

    function seekFraction(fraction) {
        if (currentTrack)
            seekTo(fraction * currentTrack.duration)
    }

    function toggleLove(index) {
        var loved = lovedIndices.slice()
        var at = loved.indexOf(index)
        if (at >= 0)
            loved.splice(at, 1)
        else
            loved.push(index)
        lovedIndices = loved
    }

    function toggleShuffle() {
        shuffle = !shuffle
        if (shuffle) {
            var rest = queue.filter(function (i) { return i !== currentIndex })
            for (var i = rest.length - 1; i > 0; i--) {
                var j = Math.floor(Math.random() * (i + 1))
                var tmp = rest[i]
                rest[i] = rest[j]
                rest[j] = tmp
            }
            queue = [currentIndex].concat(rest)
            queuePos = 0
        } else {
            queue = data.allTracks.map(function (t) { return t.index })
            queuePos = currentIndex
        }
        showToast(shuffle ? "Aleatorio activado" : "Aleatorio desactivado")
    }

    function cycleLoop() {
        loopMode = (loopMode + 1) % 3
        showToast(loopMode === 0 ? "Repetir: no" : loopMode === 1 ? "Repetir: todo" : "Repetir: una")
    }

    function removeFromQueue(pos) {
        if (pos < 0 || pos >= queue.length)
            return
        var q = queue.slice()
        q.splice(pos, 1)
        if (!q.length) {
            queue = [currentIndex]
            queuePos = 0
            return
        }
        if (pos < queuePos)
            queuePos--
        else if (pos === queuePos) {
            if (queuePos >= q.length)
                queuePos = q.length - 1
            currentIndex = q[queuePos]
            positionMs = 0
        }
        queue = q
    }

    function clearQueue() {
        queue = [currentIndex]
        queuePos = 0
        showToast("Cola vaciada")
    }

    function sortedTracks() {
        var arr = (benchTracks.length ? benchTracks : data.allTracks).slice()
        var key = trackSort
        arr.sort(function (a, b) {
            if (key === "duration")
                return a.duration - b.duration
            return String(a[key]).localeCompare(String(b[key]), "es")
        })
        if (!trackSortAsc)
            arr.reverse()
        return arr
    }

    function toggleTheme() {
        dark = !dark
    }

    function toggleEffects() {
        effects = !effects
        lite = !effects
        showToast(effects ? "Efectos activados" : "Modo Lite: efectos desactivados")
    }

    function toggleLite() {
        lite = !lite
        effects = !lite
        showToast(lite ? "Modo Lite activado" : "Efectos activados")
    }

    function toggleCovers() {
        squareCovers = !squareCovers
    }

    function setAccent(color) {
        theme.accentChoice = color
        theme.accentSet = true
    }

    function openNowPlaying() {
        if (section !== "nowplaying") {
            lastSection = section === "search" ? "home" : section
            section = "nowplaying"
        }
        query = ""
    }

    function closeNowPlaying() {
        section = lastSection
        query = ""
    }

    function searchFor(text) {
        query = text
        if (text.length > 0) {
            if (section !== "search")
                lastSection = section === "nowplaying" ? "home" : section
            section = "search"
        } else if (section === "search") {
            section = lastSection
        }
    }

    function go(target) {
        if (target === "nowplaying") {
            openNowPlaying()
            return
        }
        section = target
        query = ""
        lastSection = target
    }

    function openAlbum(albumIndex) {
        selectedAlbum = albumIndex
        section = "albums"
        query = ""
        lastSection = "albums"
    }

    function playRandomAlbum() {
        playAlbum(Math.floor(Math.random() * data.albums.length))
    }

    function showToast(message) {
        toast = message
        toastTimer.restart()
    }
}
