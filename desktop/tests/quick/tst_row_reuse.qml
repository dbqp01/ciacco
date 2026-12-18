pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: test
    name: "RowReuse"
    width: 960; height: 620
    visible: true
    when: windowShown

    function song(id, path) {
        return {id: id, title: "Pista " + path, artists: ["Alba"], albumTitle: "Luz", albumKey: "a",
                path: path, rating: 0, love: 0, durationMs: 12300}
    }

    Component {
        id: sample
        TrackRow {
            x: 40; y: 200; width: 808
            track: test.song(1, "/1.ogg")
            songColumns: ({numberWidth: 20, durationMargin: 114, albumGap: 12,
                           albumWidth: 140, showYear: false, accentInk: Theme.text})
            store: QtObject {
                property var player: ({trackId: -1})
                property bool playing: false
                property var customPlaylists: [{id: "later", name: "Luego"}]
                property string action: ""
                function formatTime(ms) { return "0:12" }
                function playTrack(track) { action = "play:" + track.id }
                function toggleLove(track) { action = "love:" + track.id }
                function setTrackRating(track, stars) { action = "rate:" + track.id + ":" + stars }
            }
        }
    }

    function test_reassigned_data() {
        return [
            {tag: "row", target: "", action: "play:2"},
            {tag: "heart", target: "songLove", action: "love:2"},
            {tag: "add", target: "songAdd", popup: "trackPlaylistPicker"},
            {tag: "more", target: "songMore", popup: "songTrackMenu"}
        ]
    }

    function test_reassigned(data) {
        const row = createTemporaryObject(sample, test)
        verify(row && waitForRendering(row))
        mouseMove(row, 80, 18)
        const control = data.target ? findChild(row, data.target) : row
        verify(control)
        if (data.target) tryCompare(control, "opacity", 1)
        mousePress(control)
        row.track = song(2, "/2.ogg")
        row.track = song(1, "/1.ogg")
        row.track = song(2, "/2.ogg")
        mouseRelease(control)
        compare(row.store.action, "")
        verify(!data.popup || !findChild(row, data.popup)?.visible)
        mouseClick(control)
        if (data.popup) {
            tryCompare(findChild(row, data.popup), "opened", true)
        } else {
            compare(row.store.action, data.action)
            if (data.target === "songLove") {
                row.store.action = ""
                control.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Space)
                compare(row.store.action, "love:2")
            }
        }
    }

    function test_remote_identity_and_metadata() {
        const row = createTemporaryObject(sample, test, {track: song(0, "plugin://a/1")})
        verify(row && waitForRendering(row))
        mousePress(row)
        row.track = song(0, "plugin://a/2")
        mouseRelease(row)
        compare(row.store.action, "")
        mousePress(row)
        row.track = Object.assign(song(0, "plugin://a/2"), {playCount: 4})
        mouseRelease(row)
        compare(row.store.action, "play:0")
    }

    function stars(root, result) {
        for (const item of root.children) {
            if (item instanceof AppIcon && item.name === "star") result.push(item.parent)
            stars(item, result)
        }
        return result
    }

    function test_rating_and_keyboard() {
        const row = createTemporaryObject(sample, test, {songColumns: null, albumDetail: true})
        verify(row && waitForRendering(row))
        mouseMove(row, 80, 18)
        const star = stars(row, [])[2]
        verify(star)
        mousePress(star)
        row.track = song(2, "/2.ogg")
        mouseRelease(star)
        compare(row.store.action, "")
        mouseClick(star)
        compare(row.store.action, "rate:2:3")
        row.store.action = ""
        row.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(row.store.action, "play:2")
    }
}
