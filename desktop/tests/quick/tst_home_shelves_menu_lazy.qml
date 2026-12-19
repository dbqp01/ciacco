import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    id: stage
    width: 960
    height: 700

    QtObject {
        id: dataStore
        readonly property var mostPlayedTracks: [
            { id: 11, title: "First", artists: ["A"] },
            { id: 22, title: "Second", artists: ["B"] }
        ]
        readonly property var currentTrack: null
        readonly property var recentTracks: []
        readonly property var favoriteTracks: []
        readonly property var queue: []
        property var customPlaylists: []
        property string lastAction: ""
        function enqueueTrack(track) { lastAction = "enqueue:" + track.id }
        function playTracksList(tracks, at) { lastAction = "play:" + tracks[at].id }
    }
    Component {
        id: shelvesFactory
        HomeShelves {
            width: stage.width
            store: dataStore
            recent: []
            leadAlbumKey: ""
            compactTitle: track => track.title
            artistLabel: track => track?.artists?.join(", ") || ""
        }
    }
    TestCase {
        name: "HomeShelvesMenuLazy"
        when: windowShown
        property var shelves: null

        function init() {
            dataStore.lastAction = ""
            dataStore.customPlaylists = [{ id: "one", name: "One" }]
            shelves = createTemporaryObject(shelvesFactory, stage)
            verify(shelves)
            waitForPolish(shelves)
        }

        function test_playing_without_a_menu_request_creates_no_menu_tree() {
            const row = findChild(shelves, "homeRanked0")
            verify(row)
            mouseClick(row, 80, 16)
            compare(dataStore.lastAction, "play:11")
            for (const name of ["homeTrackMenu", "homePlaylists", "homeRatings", "homeEnqueue"])
                compare(findChild(shelves, name), null, name)
        }

        function test_first_request_and_reopen_data() {
            return [{ tag: "right-click", mouse: true }, { tag: "Shift-F10", key: Qt.Key_F10 },
                    { tag: "menu-key", key: Qt.Key_Menu }]
        }

        function test_first_request_and_reopen(data) {
            const row = findChild(shelves, "homeRanked0")
            verify(row)
            row.forceActiveFocus(Qt.TabFocusReason)
            if (data.mouse)
                mouseClick(row, 80, 16, Qt.RightButton)
            else
                keyClick(data.key, data.key === Qt.Key_F10 ? Qt.ShiftModifier : Qt.NoModifier)

            const menu = findChild(shelves, "homeTrackMenu")
            verify(menu, "The first gesture must create AND open the menu")
            tryCompare(menu, "opened", true)
            compare(menu.owner, row)
            compare(menu.parent, row)
            compare(menu.x, data.mouse ? 80 : 12)
            compare(menu.y, data.mouse ? 16 : 12)
            compare(menu.track.id, 11)
            compare(findChild(menu, "homePlaylists").count, 1)
            compare(findChild(menu, "homeRatings").count, 6)
            keyClick(Qt.Key_Escape)
            tryCompare(menu, "opened", false)
            tryCompare(row, "activeFocus", true)
            compare(dataStore.lastAction, "")

            dataStore.customPlaylists = [{ id: "two", name: "Two" }]
            const second = findChild(shelves, "homeRanked1")
            verify(second)
            mouseClick(second, 90, 18, Qt.RightButton)
            tryCompare(menu, "opened", true)
            compare(findChild(shelves, "homeTrackMenu"), menu)
            compare(menu.owner, second)
            compare(menu.track.id, 22)
            compare(findChild(menu, "homePlaylists").itemAt(0).text, "Two")
            mouseClick(findChild(menu, "homeEnqueue"))
            tryCompare(menu, "opened", false)
            compare(dataStore.lastAction, "enqueue:22")
        }
    }
}
