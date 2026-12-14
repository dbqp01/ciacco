pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

TestCase {
    id: test
    name: "RowReuse"
    width: 960; height: 620
    visible: true
    when: windowShown

    function song(id) {
        return {id: id, title:"Pista " + id, artists:["Alba"], albumTitle:"Luz", albumKey:"a",
                path:"/samples/" + id + ".ogg", rating:0, love:0, durationMs:12300}
    }

    Component {
        id: sample
        TrackRow {
            x: 60; y: 328; width: 808
            index: 43
            track: test.song(1)
            songColumns: ({numberWidth:20, durationMargin:114, albumGap:12, albumWidth:140,
                            showYear:false, accentInk:Theme.text})
            store: QtObject {
                property var player: ({trackId: -1})
                property var customPlaylists: [{id:"late", name:"Para luego"}]
                property string action: ""
                property int count: 0
                function formatTime(ms) { return "0:12" }
                function playTrack(track) { action = "play:" + track.id; ++count }
                function toggleLove(track) { action = "love:" + track.id; ++count }
                function setTrackRating(track, stars) { action = "rate:" + track.id + ":" + stars; ++count }
                function addToPlaylist(id, track) { action = "list:" + track.id; ++count }
                function createPlaylistWithTracks(name, tracks) { action = "create:" + name + ":" + tracks[0].id; ++count }
            }
        }
    }

    function create(flags = {}) {
        const row = createTemporaryObject(sample, test, flags)
        verify(row && waitForRendering(row))
        mouseMove(row, 80, 18)
        return row
    }

    function stars(root, result) {
        for (const item of root.children) {
            if (item instanceof AppIcon && item.name === "star") result.push(item.parent)
            stars(item, result)
        }
        return result
    }

    function test_reassigned_data() {
        return [
            {tag:"row", target:"", action:"play:2"},
            {tag:"heart", target:"songLove", action:"love:2"},
            {tag:"add", target:"songAdd", popup:"trackPlaylistPicker"},
            {tag:"more", target:"songMore", popup:"songTrackMenu"},
            {tag:"rating", target:"rating", action:"rate:2:3"}
        ]
    }

    function test_reassigned(data) {
        const row = create(data.target === "rating" ? {songColumns:null, albumDetail:true} : {})
        const control = data.target === "rating" ? stars(row, [])[2]
            : data.target ? findChild(row, data.target) : row
        verify(control)
        if (data.target && data.target !== "rating") tryCompare(control, "opacity", 1)
        mousePress(control)
        row.track = song(2)
        mouseRelease(control)
        compare(row.store.action, "", "Releasing the old press must not act on song 2")
        const stalePopup = data.popup ? findChild(row, data.popup) : null
        verify(!stalePopup?.visible, "An old press must not open song 2's actions")
        mouseClick(control)
        if (data.popup) {
            const popup = findChild(row, data.popup)
            verify(popup)
            tryCompare(popup, "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(popup, "visible", false)
            compare(row.store.count, 0)
        } else {
            compare(row.store.action, data.action)
            compare(row.store.count, 1)
        }
    }

    function test_old_gesture_does_not_revive() {
        const row = create()
        const heart = findChild(row, "songLove")
        tryCompare(heart, "opacity", 1)
        mousePress(heart)
        row.track = song(2)
        row.track = song(1)
        mouseRelease(heart)
        compare(row.store.count, 0)
        heart.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(row.store.action, "love:1")
        compare(row.store.count, 1)
    }

    function test_distinct_streams_sharing_id_zero() {
        const row = create({track: Object.assign(song(1), {id:0})})
        mousePress(row)
        row.track = Object.assign(song(2), {id:0})
        mouseRelease(row)
        compare(row.store.count, 0)
        mouseClick(row)
        compare(row.store.count, 1)
    }

    function test_same_identity_new_metadata() {
        const row = create()
        const heart = findChild(row, "songLove")
        tryCompare(heart, "opacity", 1)
        mousePress(heart)
        row.track = Object.assign(song(1), {playCount:4})
        mouseRelease(heart)
        compare(row.store.action, "love:1")
        compare(row.store.count, 1)
    }

    function test_third_star() {
        const row = create({ songColumns:null, albumDetail:true })
        const buttons = stars(row, [])
        compare(buttons.length, 5)
        mouseClick(buttons[2])
        compare(row.store.action, "rate:1:3")
        compare(row.store.count, 1)
    }

    function test_first_playlist_from_menu() {
        const row = create()
        row.store.customPlaylists = []
        row.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_F10, Qt.ShiftModifier)
        const menu = findChild(row,"songTrackMenu")
        tryCompare(menu,"opened",true)
        mouseClick(menu.itemAt(8))
        const picker = findChild(row,"trackPlaylistPicker")
        tryCompare(menu,"visible",false)
        tryCompare(picker,"opened",true)
        const editor = findChild(picker,"trackPlaylistName")
        verify(editor && editor.visible)
        tryCompare(editor, "activeFocus", true)
        keyClick(Qt.Key_A)
        keyClick(Qt.Key_Tab)
        const submit = findChild(picker,"trackPlaylistCreate")
        tryCompare(submit, "activeFocus", true)
        keyClick(Qt.Key_Return)
        tryCompare(picker,"visible",false)
        compare(row.store.action,"create:a:1")
        compare(row.store.count,1)
    }
}
