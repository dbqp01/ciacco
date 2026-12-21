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
        property bool empty: true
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
        readonly property var recentTracks: empty ? [] : [first]
        readonly property var recentlyAdded: empty ? [] : [second, first]
        readonly property var favoriteTracks: empty ? [] : [second]
        readonly property var mostPlayedTracks: empty ? [] : [second, first]
        readonly property var customPlaylists: []
        readonly property var settings: ({})
        readonly property var meters: ({ low: 0, mid: 0, high: 0 })
        readonly property string greeting: "Buenas noches"
        readonly property string todayLabel: "MARTES, 15 DE DICIEMBRE"
        readonly property real totalHours: 0.1
        property bool scanning: false
        property bool canRetryScan: false
        property string folderFeedback: ""
        readonly property bool playing: false
        readonly property int durationMs: 0
        property int positionMs: 0
        readonly property real progressFraction: 0
        readonly property string playbackInteractionKey: "1"
        property int currentQueueIndex: 0
        property var queue: []
        property int lyricsTrackId: -1
        property var lyricsCache: ({})
        property var lyricsData: ({})
        function artistInfoFor(name) { return null; }
        property string action: ""
        property int refreshCalls: 0
        property string pluginHomeSourceId: "demo-music"
        property var pluginHomeFeed: ({
            pluginId: "demo-music",
            shelves: [
                {
                    id: "quick",
                    title: "Selección rápida",
                    subtitle: "Para empezar a escuchar",
                    items: [
                        {
                            kind: "track", remoteId: "t-1", title: "Luz de neón",
                            artists: ["Luna Carmesí"], album: "Ciudad dormida",
                            durationMs: 214000, artworkUrl: ""
                        },
                        {
                            kind: "playlist", remoteId: "pl-1", title: "Nocturnos para caminar",
                            trackCount: 4, artworkUrl: ""
                        },
                        {
                            kind: "album", remoteId: "al-1", title: "Ciudad dormida",
                            artists: ["Luna Carmesí"], year: 2024, artworkUrl: ""
                        },
                        {
                            kind: "artist", remoteId: "ar-1", name: "Luna Carmesí",
                            subscriberCount: 128000, artworkUrl: ""
                        }
                    ]
                }
            ]
        })
        property bool pluginHomeLoading: false
        property string pluginHomeError: ""
        property var capabilities: ["home", "stream", "search"]
        property var extraHomeSources: []
        readonly property bool canBrowseStreamableMusic: capabilities.includes("home") && capabilities.includes("stream")
        readonly property var homeSources: [{ id: "demo-music", name: "Demo Music", capabilities: capabilities }].concat(extraHomeSources)

        function playPluginTrack(pluginId, item) {
            action = "plugin-play:" + pluginId + ":" + item.remoteId;
            return true;
        }
        function openPluginHomeDetail(pluginId, item) {
            action = "plugin-detail:" + pluginId + ":" + item.kind + ":" + item.remoteId;
        }
        function refreshPluginHome(force) {
            refreshCalls += 1;
        }
        function formatTime(ms) { return String(ms); }
        function scanLibrary(force) { action = "scan"; }
        function requestMusicFolder() { action = "folders"; }
        function setLibraryTab(tab) { action = "tab:" + tab; }
        function openSettings() { action = "settings"; }
        function openSearch() { action = "search"; }
        function go(section) { action = section; }
        function openArtist(name) { action = "artist:" + name; }
        function openAlbum(key) { action = "album:" + key; }
        function togglePlay() { action = "toggle"; }
        function playTracksList(list, index) { action = "play:" + list[index].id; }
        function shuffleAll() { action = "shuffle"; }
        function toggleLove(track) { action = "love:" + track.id; }
        function openNowPlaying() { action = "player"; }
        function seekFraction(value) { action = "seek"; }
        function fileUrl(id) { return "file:///" + id; }
        function enqueueTrack(track) { action = "enqueue"; }
        function addToPlaylist(list, track) { action = "list"; }
        function setTrackRating(track, value) { action = "rate"; }
        function revealPath(path) { action = "reveal"; }
    }

    HomeView {
        id: view
        store: fixture
        width: 1180
        height: 804
    }

    TestCase {
        name: "PluginHome"
        when: windowShown

        function init() {
            fixture.empty = true;
            fixture.currentTrack = null;
            fixture.action = "";
            fixture.refreshCalls = 0;
            fixture.extraHomeSources = [];
            fixture.pluginHomeSourceId = "demo-music";
            fixture.capabilities = ["home", "stream", "search"];
            fixture.pluginHomeLoading = false;
            fixture.pluginHomeError = "";
            fixture.pluginHomeFeed = ({
                pluginId: "demo-music",
                shelves: [{
                    id: "quick",
                    title: "Selección rápida",
                    subtitle: "Para empezar a escuchar",
                    items: [
                        { kind: "track", remoteId: "t-1", title: "Luz de neón",
                          artists: ["Luna Carmesí"], album: "Ciudad dormida",
                          durationMs: 214000, artworkUrl: "" },
                        { kind: "playlist", remoteId: "pl-1", title: "Nocturnos para caminar",
                          trackCount: 4, artworkUrl: "" },
                        { kind: "album", remoteId: "al-1", title: "Ciudad dormida",
                          artists: ["Luna Carmesí"], year: 2024, artworkUrl: "" },
                        { kind: "artist", remoteId: "ar-1", name: "Luna Carmesí",
                          subscriberCount: 128000, artworkUrl: "" }
                    ]
                }]
            });
            view.libraryFilter = "";
            view.width = 1180;
            view.height = 804;
            findChild(view, "homeScroll").contentY = 0;
            wait(40);
        }

        function test_plugin_shelves_replace_empty_home_and_play_natively() {
            compare(findChild(view, "homeEmpty"), null);
            verify(findChild(view, "homePluginFeed").visible);
            verify(!findChild(view, "homeLibraryProviders").visible);
            verify(!findChild(view, "homeRecommendations").visible);
            compare(findChild(view, "homeLead"), null);
            compare(findChild(view, "homeCollections"), null);
            verify(findChild(view, "pluginHomeShelf0").visible);

            const track = findChild(view, "pluginHomeItem0-0");
            verify(track && track.visible);
            mouseClick(track);
            compare(fixture.action, "plugin-play:demo-music:t-1");

            const playlist = findChild(view, "pluginHomeItem0-1");
            verify(playlist && playlist.visible);
            mouseClick(playlist);
            compare(fixture.action, "plugin-detail:demo-music:playlist:pl-1");

            const artist = findChild(view, "pluginHomeItem0-3");
            verify(artist && artist.visible);
            mouseClick(artist);
            compare(fixture.action, "plugin-detail:demo-music:artist:ar-1");
        }

        function test_local_history_and_provider_shelf_coexist_without_duplicate_transport() {
            fixture.empty = false;
            fixture.currentTrack = fixture.first;
            wait(60);
            verify(findChild(view, "homePluginFeed").visible);
            compare(findChild(view, "homeLead"), null);
            const recent = findChild(view, "homeRecent0");
            verify(recent && recent.enabled && recent.visible);
            mouseClick(recent);
            compare(fixture.action, "play:" + fixture.first.id);
            verify(findChild(view, "homeCollections").visible);
            verify(!findChild(view, "homeLibraryProviders").visible);
            compare(findChild(view, "homeEmpty"), null);
            fixture.extraHomeSources = [{ id: "peer-music", name: "Peer Music", capabilities: ["home", "stream"] }];
            tryCompare(findChild(view, "homeLibraryProviders"), "visible", true);
            waitForPolish(view);
            const localChip = findChild(view, "homeLibraryProvider-local");
            verify(localChip && localChip.visible && localChip.width > 0 && localChip.height > 0);
            tryVerify(() => localChip.enabled);
            if (typeof localChip.clicked === "function") localChip.clicked();
            else mouseClick(localChip, localChip.width / 2, localChip.height / 2);
            tryCompare(findChild(view, "homePluginFeed"), "visible", false);
            verify(findChild(view, "homeRecent0").visible);
        }

        function test_home_only_provider_keeps_catalogue_without_extra_search() {
            fixture.capabilities = ["home", "stream"];
            fixture.empty = false;
            fixture.currentTrack = fixture.first;
            const feed = findChild(view, "homePluginFeed");
            tryCompare(feed, "visible", true);
            compare(findChild(view, "homeSearchSources"), null);
            compare(findChild(view, "homeBrowseSources"), null);
            verify(findChild(view, "pluginHomeItem0-0").enabled);
        }

        function test_respects_permissions_and_forgets_inactive_source() {
            fixture.capabilities = ["home"];
            const track = findChild(view, "pluginHomeItem0-0");
            const album = findChild(view, "pluginHomeItem0-2");
            tryCompare(track, "enabled", false);
            tryCompare(album, "enabled", false);
            track.activate();
            album.activate();
            compare(fixture.action, "");
            fixture.capabilities = ["home", "search"];
            tryCompare(album, "enabled", true);
            compare(track.enabled, false);
            fixture.pluginHomeSourceId = "new-source";
            tryVerify(() => !findChild(view, "pluginHomeItem0-0"));
            fixture.pluginHomeSourceId = "";
            tryVerify(() => findChild(view, "homeEmpty")?.visible === true);
            verify(!findChild(view, "homePluginFeed")?.visible);
        }

        function test_loading_error_and_retry_states() {
            fixture.pluginHomeFeed = ({ pluginId: "demo-music", shelves: [] });
            fixture.pluginHomeLoading = true;
            wait(40);
            verify(findChild(view, "pluginHomeLoading").visible);
            verify(!findChild(view, "pluginHomeError").visible);

            fixture.pluginHomeLoading = false;
            fixture.pluginHomeError = "Sin conexión con el bridge";
            wait(40);
            verify(findChild(view, "pluginHomeError").visible);
            const retry = findChild(view, "pluginHomeRetry");
            verify(retry && retry.visible);
            mouseClick(retry);
            compare(fixture.refreshCalls, 1);
        }
    }
}
