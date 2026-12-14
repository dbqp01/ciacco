import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 1180
    height: 838

    QtObject {
        id: fixture
        readonly property var first: ({
            id: 1, title: "La casa de arena", artists: ["Dársena"], albumKey: "a", albumTitle: "A solas",
            durationMs: 219000, love: 0
        })
        readonly property var second: ({
            id: 2, title: "Luz de puerto", artists: ["Norte de papel"], albumKey: "b", albumTitle: "Cenit",
            durationMs: 193000, love: 1
        })
        property bool empty: false
        property bool cold: false
        property var currentTrack: null
        readonly property int trackCount: empty ? 0 : 2
        readonly property var tracks: empty ? [] : [first, second]
        readonly property var albums: empty ? [] : [
            { albumKey: "a", title: "A solas", artists: first.artists },
            { albumKey: "b", title: "Cenit", artists: second.artists }
        ]
        readonly property var artists: empty ? [] : [{ name: "Dársena", trackCount: 2 }]
        readonly property var homeAlbums: albums
        readonly property var homeArtists: artists
        readonly property var recentTracks: cold || empty ? [] : [first, second]
        readonly property var recentlyAdded: empty ? [] : [second, first]
        readonly property var recentAlbums: albums
        readonly property var recentAddedAlbums: albums
        readonly property var favoriteTracks: empty ? [] : [second]
        readonly property var settings: ({ liteMode: true })
        readonly property var meters: ({ low: 0, mid: 0, high: 0 })
        readonly property string greeting: "Buenas noches"
        readonly property string todayLabel: "SÁBADO, 12 DE DICIEMBRE"
        readonly property real totalHours: 0.1
        readonly property bool scanning: false
        readonly property bool canRetryScan: false
        readonly property string folderFeedback: ""
        readonly property bool playing: !!currentTrack
        readonly property int durationMs: currentTrack?.durationMs || 0
        readonly property int positionMs: 5000
        readonly property real progressFraction: durationMs ? positionMs / durationMs : 0
        readonly property string playbackInteractionKey: "1"
        readonly property var lyricLines: []
        readonly property int activeLyricIndex: -1
        readonly property bool lyricsLoading: false
        property string selectedArtist: "Dársena"
        property string action: ""
        property var played: []
        function formatTime(ms) { return String(ms); }
        function requestMusicFolder() { action = "folders"; }
        function setLibraryTab(tab) { action = "tab:" + tab; }
        function openSettings() { action = "settings"; }
        function openSearch() { action = "search"; }
        function go(section) { action = section; }
        function openArtist(name) { action = "artist:" + name; }
        function openAlbum(key) { action = "album:" + key; }
        function togglePlay() { action = "toggle"; }
        function playTracksList(list, index) { played = list; action = "play:" + list[index].id; }
        function shuffleAll() { action = "shuffle"; }
        function toggleLove(track) { action = "love:" + track.id; }
        function openNowPlaying() { action = "player"; }
        function seekFraction(value) { action = "seek"; }
    }

    HomeView {
        id: view
        store: fixture
        width: 1180
        height: 804
    }

    TestCase {
        name: "Home"
        when: windowShown

        function init() {
            view.width = 1180;
            view.height = 804;
            fixture.empty = false;
            fixture.cold = false;
            fixture.currentTrack = fixture.first;
            fixture.action = "";
            fixture.played = [];
            findChild(view, "homeScroll").contentY = 0;
            wait(40);
        }

        function target(name) {
            const item = findChild(view, "home" + name);
            verify(item && item.visible && item.enabled, name + " is actionable");
            return item;
        }

        function expect(name, action, key) {
            fixture.action = "";
            const item = target(name);
            if (key) {
                item.forceActiveFocus();
                keyClick(key);
            } else {
                mouseClick(item);
            }
            compare(fixture.action, action, name);
        }

        function test_collection_destinations() {
            expect("Songs", "tab:songs");
            expect("Albums", "tab:albums", Qt.Key_Return);
            expect("Artists", "artists", Qt.Key_Space);
            compare(fixture.selectedArtist, "");
        }

        function test_lead_routes_do_not_open_player_accidentally() {
            verify(target("BareSleeve").visible);
            expect("Sleeve", "player");
            expect("LeadArtist0", "artist:Dársena");
            expect("LeadAlbum", "album:a", Qt.Key_Return);
            expect("LeadSeek", "seek");
            expect("Shuffle", "shuffle");
            expect("Love", "love:1");
            expect("PlayFavorites", "play:2");
            compare(fixture.played.length, 1);
            expect("Play", "toggle");
            expect("Lead", "player", Qt.Key_Space);
        }

        function test_recent_track_then_recently_added_not_first_album() {
            fixture.currentTrack = null;
            wait(40);
            compare(target("LeadTitle").text, fixture.first.title);
            expect("Play", "play:1");
            fixture.cold = true;
            wait(40);
            compare(target("LeadTitle").text, fixture.second.title);
            expect("Sleeve", "play:2");
            compare(fixture.played[1].id, 1);
            expect("Love", "love:2");
        }

        function test_compact_and_long_title_keep_controls_reachable() {
            view.width = 740;
            view.height = 498;
            wait(40);
            expect("Search", "search");
            expect("Settings", "settings");
            expect("Play", "toggle", Qt.Key_Return);
            fixture.currentTrack = Object.assign({}, fixture.first, { title: "Una historia sin final ".repeat(16) });
            wait(80);
            const lead = target("Lead");
            const title = target("LeadTitle");
            const sleeve = target("Sleeve");
            const play = target("Play");
            verify(title.lineCount > 0 && title.lineCount <= 3);
            verify(title.mapToItem(lead, title.width, 0).x <= sleeve.x);
            verify(play.mapToItem(lead, 0, play.height).y <= lead.height);
            const scroll = target("Scroll");
            scroll.contentY = Math.max(0, play.mapToItem(scroll.contentItem, 0, 0).y - 140);
            wait(40);
            expect("Play", "toggle");
        }

        function test_empty_offers_native_picker_instead_of_dead_lead() {
            fixture.currentTrack = null;
            fixture.empty = true;
            wait(40);
            verify(!findChild(view, "homeLead").visible);
            expect("AddFolder", "folders");
        }
    }
}
