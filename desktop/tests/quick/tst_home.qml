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
        readonly property var recentTracks: cold || empty ? [] : history
        readonly property var recentlyAdded: empty ? [] : [second, first]
        readonly property var recentAlbums: albums
        readonly property var recentAddedAlbums: albums
        readonly property var favoriteTracks: empty ? [] : [second]
        property var settings: ({ liteMode: true, pluginNudgeLastShownMs: Date.now() })
        property var plugins: []
        property bool onboardingOpen: false
        readonly property var meters: ({ low: 0, mid: 0, high: 0 })
        readonly property string greeting: "Buenas noches"
        readonly property string todayLabel: "SÁBADO, 12 DE DICIEMBRE"
        readonly property real totalHours: 0.1
        property bool internetEnabled: true
        property bool canFindStreamableMusic: false
        property bool scanning: false
        property bool canRetryScan: false
        property string folderFeedback: ""
        property bool playing: true
        readonly property int durationMs: currentTrack?.durationMs || 0
        property int positionMs: 5000
        readonly property real progressFraction: durationMs ? positionMs / durationMs : 0
        readonly property string playbackInteractionKey: "1"
        property var history: [first, second]
        readonly property var mostPlayedTracks: cold || empty ? [] : [second, first]
        readonly property var customPlaylists: [{ id: "collection", name: "Lista local" }]
        readonly property var queue: [{ title: "Primero", artist: "Dársena" },
                                     { title: "Segundo", artist: "Norte de papel" },
                                     { title: "Tercero", artist: "Norte de papel" }]
        property int currentQueueIndex: 0
        property bool queueOpen: false
        property int lyricsTrackId: -1
        property var lyricsCache: ({})
        property var lyricsData: ({})
        function playQueueIndex(index) { action = "queue:" + index; }
        function artistInfoFor(name) { return null; }
        function enqueueTrack(track) { action = "enqueue:" + track.id; }
        function addToPlaylist(list, track) { action = "list:" + list + ":" + track.id; }
        function setTrackRating(track, value) { action = "rate:" + track.id + ":" + value; }
        property string selectedArtist: "Dársena"
        property string action: ""
        property var played: []
        function formatTime(ms) { return String(ms); }
        function scanLibrary(force) { action = force ? "force" : "retry"; }
        function requestMusicFolder() { action = "folders"; }
        function setLibraryTab(tab) { action = "tab:" + tab; }
        function openSettings() { action = "settings"; }
        function openSearch() { action = "search"; }
        function go(section) { action = section; }
        function setSetting(key, value) {
            action = "setting:" + key;
            const next = Object.assign({}, settings);
            next[key] = value;
            settings = next;
            return true;
        }
        function openArtist(name) { action = "artist:" + name; }
        function openAlbum(key) { action = "album:" + key; }
        function togglePlay() { action = "toggle"; }
        function playTracksList(list, index) { played = list; action = "play:" + list[index].id; }
        function shuffleAll() { action = "shuffle"; }
        function toggleLove(track) { action = "love:" + track.id; }
        function openNowPlaying() { action = "player"; }
        function openNowPlayingLyrics() { action = "lyrics-player"; }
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
            view.windowWidth = Qt.binding(() => view.width + Theme.sidebarWidth);
            view.width = 1180;
            view.height = 804;
            fixture.history = [fixture.first, fixture.second];
            fixture.queueOpen = false;
            fixture.positionMs = 5000;
            fixture.lyricsTrackId = -1;
            fixture.lyricsCache = ({});
            fixture.lyricsData = ({});
            fixture.internetEnabled = true;
            fixture.canFindStreamableMusic = false;
            fixture.scanning = false;
            fixture.canRetryScan = false;
            fixture.folderFeedback = "";
            fixture.empty = false;
            fixture.cold = false;
            fixture.currentTrack = fixture.first;
            fixture.playing = true;
            fixture.action = "";
            fixture.played = [];
            fixture.onboardingOpen = false;
            fixture.plugins = [];
            fixture.settings = ({ liteMode: true, pluginNudgeLastShownMs: Date.now() });
            view.pluginNudgeVisible = false;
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

        function test_paused_track_is_not_reported_as_playing() {
            fixture.playing = false;
            compare(fixture.currentTrack.id, fixture.first.id);
            tryCompare(target("LeadState"), "text", "En pausa");
            expect("Play", "toggle");
            fixture.playing = true;
            tryCompare(target("LeadState"), "text", "En reproducción");
        }

        function test_collection_destinations() {
            expect("Songs", "tab:songs");
            expect("Albums", "tab:albums", Qt.Key_Return);
            expect("Artists", "artists", Qt.Key_Space);
            compare(fixture.selectedArtist, "");
        }

        function test_continuation_routes_and_single_transport() {
            verify(target("BareSleeve").visible);
            expect("Sleeve", "player");
            expect("LeadArtist0", "artist:Dársena");
            expect("LeadAlbum", "album:a", Qt.Key_Return);
            expect("Shuffle", "shuffle");
            expect("Play", "lyrics-player");
            compare(findChild(view, "homeLeadSeek"), null);
            compare(findChild(view, "homeLove"), null);
            compare(findChild(view, "homePlayFavorites"), null);
            verify(target("Lead").height < 160);
            fixture.playing = false;
            expect("Play", "toggle", Qt.Key_Return);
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
        }

        function test_compact_and_long_title_keep_controls_reachable() {
            view.width = 740;
            view.height = 498;
            wait(40);
            compare(findChild(view, "homeSearch"), null);
            expect("Settings", "settings");
            fixture.playing = false;
            expect("Play", "toggle", Qt.Key_Return);
            fixture.currentTrack = Object.assign({}, fixture.first, { title: "Una historia sin final ".repeat(16) });
            wait(80);
            const lead = target("Lead");
            const title = target("LeadTitle");
            const sleeve = target("Sleeve");
            const play = target("Play");
            verify(title.lineCount > 0 && title.lineCount <= 3);
            verify(title.mapToItem(lead, 0, 0).x >= sleeve.x + sleeve.width);
            verify(title.mapToItem(lead, title.width, 0).x <= lead.width);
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
            compare(findChild(view, "homeLead"), null);
            compare(findChild(view, "homeCollections"), null);
            expect("AddFolder", "folders");
        }

        function test_empty_discovers_connected_music_without_an_import() {
            fixture.currentTrack = null;
            fixture.empty = true;
            waitForPolish(view);
            waitForRendering(view, 500);
            compare(target("DiscoverMusic").text, "Ver plugins");
            expect("DiscoverMusic", "sources");

            fixture.canFindStreamableMusic = true;
            verify(!findChild(view, "homeDiscoverMusic").visible);
            verify(!findChild(view, "homeSearch"));
            verify(findChild(view, "homeEmptyHint").text.includes("Usa Buscar"));
            verify(!target("AddFolder").primary);

            fixture.internetEnabled = false;
            verify(!findChild(view, "homeDiscoverMusic").visible);
            verify(!findChild(view, "homeEmptyPlugins"));
            verify(target("AddFolder").primary);
            waitForRendering(view, 500);
            expect("AddFolder", "folders");
        }

        function test_empty_layout_data() {
            return [
                { tag: "wide", page: 1184, window: 1400, h: 804 },
                { tag: "short", page: 785, window: 1001, h: 498 },
                { tag: "compact", page: 896, window: 960, h: 498 }
            ];
        }

        function test_empty_layout(data) {
            fixture.currentTrack = null;
            fixture.empty = true;
            view.width = data.page;
            view.height = data.h;
            view.windowWidth = data.window;
            waitForPolish(view);
            const discover = target("DiscoverMusic");
            const local = target("LocalMusic");
            const add = target("AddFolder");
            verify(target("Masthead").visible && !findChild(view, "homeSongs").visible);
            verify(!findChild(view, "homeAlbums").visible && !findChild(view, "homeArtists").visible);
            verify(!findChild(view, "homeSearch"));
            compare(findChild(view, "homeSettings").visible, data.window <= 1000);
            compare(add.text, "Agregar carpeta de música");
            verify(discover.primary && !add.primary);
            verify(discover.height > add.height);
            verify(discover.mapToItem(view, 0, discover.height).y < local.mapToItem(view, 0, 0).y);
            verify(add.mapToItem(view, add.width, add.height).x < view.width);
            verify(add.mapToItem(view, 0, add.height).y <= view.height);
            expect("AddFolder", "folders", Qt.Key_Return);
        }

        function test_empty_scan_and_retry() {
            fixture.currentTrack = null;
            fixture.empty = true;
            fixture.scanning = true;
            fixture.folderFeedback = "Buscando música en tus carpetas…";
            waitForPolish(view);
            const add = findChild(view, "homeAddFolder");
            verify(!add.enabled && !findChild(view, "homeRetry").visible);
            compare(add.text, "Escaneando…");
            compare(target("FolderFeedback").text, fixture.folderFeedback);
            fixture.scanning = false;
            fixture.folderFeedback = "No encontramos audio en estas carpetas. Añade otra o vuelve a escanear.";
            fixture.canRetryScan = true;
            const retry = target("Retry");
            tryVerify(() => retry.y >= add.y + add.height || retry.x >= add.x + add.width);
            waitForRendering(retry, 500);
            expect("Retry", "retry");
            expect("AddFolder", "folders");
            fixture.empty = false;
            tryVerify(() => findChild(view, "homeEmpty") === null);
            verify(target("Lead").visible);
        }

        function test_plugin_nudge_is_weekly_and_opens_plugins() {
            fixture.settings = ({
                liteMode: true,
                pluginNudgeLastShownMs: Date.now() - 8 * 24 * 60 * 60 * 1000
            });
            fixture.plugins = [];
            fixture.action = "";
            view.refreshPluginNudge();
            waitForPolish(view);
            const nudge = findChild(view, "homePluginsNudge");
            verify(nudge && nudge.visible);
            compare(fixture.action, "setting:pluginNudgeLastShownMs");
            verify(Number(fixture.settings.pluginNudgeLastShownMs) > Date.now() - 60000);

            const open = findChild(view, "homePluginsNudgeOpen");
            verify(waitForRendering(open));
            mouseClick(open);
            compare(fixture.action, "sources");
            verify(!nudge.visible);

            // Within the week it stays hidden.
            view.pluginNudgeVisible = false;
            view.refreshPluginNudge();
            verify(!nudge.visible);

            // Active plugins already bring their own music to Inicio.
            fixture.settings = ({ liteMode: true, pluginNudgeLastShownMs: 0 });
            fixture.plugins = [{ enabled: true }];
            view.refreshPluginNudge();
            verify(!nudge.visible);
        }

        function test_plugin_nudge_can_be_dismissed() {
            fixture.settings = ({ liteMode: true, pluginNudgeLastShownMs: 0 });
            fixture.plugins = [];
            view.refreshPluginNudge();
            waitForPolish(view);
            const nudge = findChild(view, "homePluginsNudge");
            verify(nudge && nudge.visible);
            fixture.action = "";
            const dismiss = findChild(view, "homePluginsNudgeDismiss");
            verify(waitForRendering(dismiss));
            mouseClick(dismiss);
            verify(!nudge.visible);
            compare(fixture.action, "setting:pluginNudgeLastShownMs");
        }

        function reveal(name) {
            const item = target(name);
            const scroller = target("Scroll");
            scroller.contentY = Math.max(0, Math.min(scroller.contentHeight - scroller.height,
                                     item.mapToItem(scroller.contentItem, 0, 0).y - 80));
            wait(40);
            return item;
        }

        function test_recent_skips_lead_and_dedupes_albums() {
            const duplicate = Object.assign({}, fixture.second, { id: 3 });
            const a = Object.assign({}, fixture.first, { id: 4, albumKey: "", title: "Norte" });
            const b = Object.assign({}, a, { id: 5, title: "Sur" });
            fixture.history = [fixture.first, fixture.second, duplicate, a, b];
            wait(60);
            compare(target("Collections").shelf.map(t => t.id), [2, 4, 5]);
            compare(target("Recent0").width, 272);
            compare(target("Recent1").width, 168);
            reveal("Recent0");
            expect("Recent0", "play:2");
            expect("Recent1", "play:4", Qt.Key_Return);
            compare(fixture.played.map(t => t.id), [2, 4, 5]);
            fixture.history = [fixture.first];
            wait(40);
            verify(!findChild(view, "homeRecentRail").visible);
        }

        function test_ranked_loved_and_menu_use_their_own_context() {
            reveal("Ranked0");
            expect("Ranked0", "play:2");
            compare(fixture.played[1].id, 1);
            const row = target("Ranked1");
            mouseClick(row, 20, 20, Qt.RightButton);
            const menu = findChild(view, "homeTrackMenu");
            tryCompare(menu, "opened", true);
            const lists = findChild(menu, "homePlaylists");
            const ratings = findChild(menu, "homeRatings");
            compare(lists.count, 1);
            compare(lists.itemAt(0).text, "Lista local");
            compare(ratings.count, 6);
            const add = findChild(menu, "homeEnqueue");
            verify(!!add);
            compare(menu.itemAt(0).text, "Reproducir y reemplazar cola");
            compare(add.text, "Añadir al final");
            mouseClick(add);
            tryCompare(menu, "opened", false);
            compare(fixture.action, "enqueue:1");
            reveal("Loved0");
            expect("PlayAll", "play:2");
            compare(fixture.played.length, 1);
            expect("Loved0", "play:2");
            expect("RemoveLove0", "love:2");
        }

        function test_preview_follows_half_seconds_and_rejects_stale_lyrics() {
            fixture.lyricsTrackId = fixture.first.id;
            fixture.lyricsData = {
                isSynced: true,
                lines: Array.from({length: 10}, (_, i) => ({ timeMs: 250 + i * 1000, text: "Verso " + i }))
            };
            fixture.positionMs = 4300;
            wait(60);
            const context = target("Context");
            compare(context.active, 3);
            compare(context.preview.length, 5);
            compare(context.preview[0], "Verso 2");
            fixture.positionMs = 4500;
            compare(context.active, 4);
            compare(context.preview[0], "Verso 3");
            expect("Lyrics", "lyrics-player");
            fixture.currentTrack = fixture.second;
            wait(40);
            verify(!findChild(view, "homeLyrics").visible);
            expect("Queued0", "queue:1");
            mouseClick(target("AllQueue"));
            verify(fixture.queueOpen);
            fixture.lyricsCache = ({ 2: { text: "Primera\n\nSegunda", isSynced: false } });
            wait(50);
            compare(context.preview, ["Primera", "Segunda"]);
            verify(findChild(view, "homeQueued0").visible);
            expect("Artist0", "artist:Dársena");
            expect("AllArtists", "artists");
        }

        function test_rail_paging_keyboard_and_compact_labels() {
            fixture.history = Array.from({length: 8}, (_, i) => Object.assign({}, fixture.second,
                    { id: i + 10, title: "Río (Remastered)", albumKey: "album" + i }));
            wait(60);
            reveal("Recent0");
            compare(view.compactTitle(fixture.history[0]), "Río");
            compare(view.artistLabel({ artists: ["Luz", "Río", "Arena"] }, true), "Luz · +2 más");
            const rail = target("RecentRail");
            verify(rail.contentWidth > rail.width);
            mouseClick(target("RecentNext"));
            tryVerify(() => rail.contentX > 200);
            target("RecentBack").forceActiveFocus();
            keyClick(Qt.Key_Space);
            tryVerify(() => rail.contentX < 1);
            expect("Recent7", "play:17", Qt.Key_Return);
            verify(rail.contentX > 0);
            fixture.history = [fixture.first, fixture.second];
            wait(60);
            tryVerify(() => rail.contentX < 1);
        }
    }
}
