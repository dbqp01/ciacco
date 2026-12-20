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
            path: "D:/fixture/Luz de puerto.flac",
            durationMs: 193000, love: 1
        })
        property bool empty: false
        property bool cold: false
        property var currentTrack: null
        readonly property int trackCount: empty ? 0 : 2
        readonly property var tracks: empty ? [] : [first, second]
        property var suggestedAlbums: []
        property var localRecommendationExclusions: ({})
        readonly property var albums: empty ? [] : [
            { albumKey: "a", title: "A solas", artists: first.artists },
            { albumKey: "b", title: "Cenit", artists: second.artists }
        ].concat(suggestedAlbums)
        readonly property var artists: empty ? [] : [{ name: "Dársena", trackCount: 2 }]
        readonly property var homeAlbums: albums
        property bool noHomeArtists: false
        readonly property var homeArtists: noHomeArtists ? [] : artists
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
        property int firstPlays: 0
        readonly property var mostPlayedTracks: cold || empty ? [] : [
            second, Object.assign({}, first, { playCount: firstPlays })
        ]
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
            fixture.suggestedAlbums = [];
            fixture.firstPlays = 0;
            fixture.queueOpen = false;
            fixture.currentQueueIndex = 0;
            fixture.noHomeArtists = false;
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

        function test_listening_choices_do_not_duplicate_dock_state() {
            for (const state of [false, true]) {
                fixture.playing = state;
                compare(findChild(view, "homeLead"), null);
                compare(findChild(view, "homePlay"), null);
                compare(target("RecentTitle0").text, fixture.first.title);
                expect("Recent1", "play:2");
            }
        }

        function test_masthead_leaves_library_navigation_in_the_rail() {
            for (const name of ["homeSongs", "homeAlbums", "homeArtists", "homeSearch"])
                compare(findChild(view, name), null, name);
            expect("Shuffle", "shuffle");
            reveal("AllArtists");
            expect("AllArtists", "artists");
            compare(fixture.selectedArtist, "");
        }

        function test_track_destinations_keep_selected_track_context() {
            const row = target("Recent1");
            for (const [label, expected] of [["Ir al artista", "artist:Norte de papel"],
                                              ["Ir al álbum", "album:b"]]) {
                mouseClick(row, 20, 20, Qt.RightButton);
                const menu = findChild(view, "homeTrackMenu");
                tryCompare(menu, "opened", true);
                const action = Array.from({length: menu.count}, (_, i) => menu.itemAt(i))
                                    .find(item => item?.text === label);
                verify(action?.enabled);
                mouseClick(action);
                tryCompare(menu, "opened", false);
                compare(fixture.action, expected);
            }
            compare(findChild(view, "homeLeadSeek"), null);
            compare(findChild(view, "homeLove"), null);
        }

        function test_recent_track_then_recently_added_not_first_album() {
            fixture.currentTrack = null;
            compare(target("RecentHeading").title, "Sigue escuchando");
            expect("Recent0", "play:1");
            fixture.cold = true;
            waitForPolish(view);
            compare(target("RecentHeading").title, "Recién añadido");
            expect("Recent0", "play:2");
            compare(fixture.played[1].id, 1);
        }

        function test_compact_and_long_title_keep_controls_reachable() {
            view.width = 740;
            view.height = 498;
            fixture.history = [Object.assign({}, fixture.first, { title: "Una historia sin final ".repeat(16) }), fixture.second];
            waitForPolish(view);
            verify(waitForRendering(view));
            const shuffle = target("Shuffle");
            const settings = target("Settings");
            tryVerify(() => shuffle.mapToItem(settings, shuffle.width, 0).x <= 1,
                      1500, "Shuffle may not cover Settings");
            expect("Settings", "settings");
            const row = target("Recent0");
            const title = target("RecentTitle0");
            verify(title.truncated);
            verify(title.mapToItem(row, 0, 0).x >= 0);
            verify(title.mapToItem(row, title.width, 0).x <= row.width);
            verify(row.mapToItem(view, 0, row.height).y <= view.height);
            expect("Recent0", "play:1");
            expect("Recent1", "play:2", Qt.Key_Return);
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
            verify(target("Masthead").visible && !findChild(view, "homeSongs"));
            verify(!findChild(view, "homeAlbums") && !findChild(view, "homeArtists"));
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
            verify(target("Recent0").visible);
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

            const open = reveal("PluginsNudgeOpen");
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
            const dismiss = reveal("PluginsNudgeDismiss");
            mouseClick(dismiss);
            verify(!nudge.visible);
            compare(fixture.action, "setting:pluginNudgeLastShownMs");
        }

        function settlePositioners(item) {
            // A changed Repeater model can add real items before its Grid and
            // ancestor Columns have redone geometry. Settle before hit-testing.
            const scroller = target("Scroll");
            for (let parent = item.parent; parent && parent !== scroller; parent = parent.parent)
                if (typeof parent.forceLayout === "function") parent.forceLayout();
        }

        function reveal(name) {
            const item = target(name);
            const scroller = target("Scroll");
            settlePositioners(item);
            tryVerify(() => {
                scroller.contentY = Math.max(0, Math.min(scroller.contentHeight - scroller.height,
                                         item.mapToItem(scroller.contentItem, 0, 0).y - 80));
                const center = item.mapToItem(scroller, item.width / 2, item.height / 2);
                return item.width > 0 && item.height > 0 && scroller.contains(center);
            }, 1000, name + " center must be inside the real scroll viewport");
            waitForPolish(view);
            const center = item.mapToItem(scroller, item.width / 2, item.height / 2);
            verify(scroller.contains(center), name + " remains visible after polish");
            return item;
        }

        function test_recent_groups_only_the_preview_and_keeps_exact_queue_and_menu_tracks() {
            const sameAlbum = Object.assign({}, fixture.second, { id: 3 });
            const a = Object.assign({}, fixture.first, { id: 4, albumKey: "", title: "Norte" });
            const b = Object.assign({}, a, { id: 5, title: "Sur" });
            fixture.history = [fixture.first, fixture.second, sameAlbum, fixture.second, a, b];
            waitForPolish(view);
            compare(target("Collections").shelf.map(t => t.id), [1, 2, 3, 4, 5]);
            compare(target("Collections").recentPreview, [0, 1, 3]);
            const second = reveal("Recent1");
            const third = target("Recent2");
            verify(third.x >= second.x + second.width || third.y >= second.y + second.height);
            expect("Recent1", "play:2");
            expect("Recent2", "play:4", Qt.Key_Return);
            compare(fixture.played.map(t => t.id), [1, 2, 3, 4, 5]);

            mouseClick(target("Recent2"), 20, 20, Qt.RightButton);
            const menu = findChild(view, "homeTrackMenu");
            tryCompare(menu, "opened", true);
            mouseClick(findChild(menu, "homeEnqueue"));
            tryCompare(menu, "opened", false);
            compare(fixture.action, "enqueue:4");

            mouseClick(target("RecentMore"));
            tryVerify(() => !!findChild(view, "homeRecent4"));
            expect("Recent2", "play:3", Qt.Key_Return);
            expect("Recent4", "play:5", Qt.Key_Return);
            compare(fixture.played.map(t => t.id), [1, 2, 3, 4, 5]);
            fixture.history = [fixture.first];
            waitForPolish(view);
            verify(target("Recent0").visible);
            verify(!findChild(view, "homeRecent1"));
        }

        function test_recommendations_use_local_signals_and_open_exact_albums() {
            const hiddenHistory = Object.assign({}, fixture.first,
                { id: 9, albumKey: "recent-by-favorite" });
            fixture.history = [fixture.first, fixture.second,
                Object.assign({}, fixture.first, { id: 8, albumKey: "third" }), hiddenHistory];
            compare(target("Collections").recentPreview, [0, 1, 2]);
            verify(!findChild(view, "homeRecommendations").visible);
            fixture.suggestedAlbums = [
                { albumKey: "recent-by-favorite", title: "Ya escuchado", albumArtists: fixture.second.artists, dateAdded: 20 },
                { albumKey: "earlier-favorite", title: "Ayer", albumArtists: fixture.second.artists, dateAdded: 2 },
                { albumKey: "new-favorite", title: "Marea", albumArtists: fixture.second.artists, dateAdded: 4 },
                { albumKey: "new-most-played", title: "Atracadero", albumArtists: fixture.first.artists, dateAdded: 5 },
                { albumKey: "not-primary", title: "Invitados", albumArtists: ["Otro"], artists: fixture.second.artists, dateAdded: 40 },
                { albumKey: "no-credit", title: "Compilación", artists: fixture.second.artists.concat(["Otro"]), dateAdded: 60 }
            ];
            fixture.firstPlays = 1;
            tryVerify(() => !!findChild(view, "homeRecommendation0"));
            compare(findChild(view, "homeRecommendation1"), null);
            fixture.firstPlays = 4;
            tryVerify(() => !!findChild(view, "homeRecommendation1"));
            compare(findChild(view, "homeRecommendation2"), null);
            compare(target("RecommendationReason0").text, "Por tus Me gusta");
            compare(target("RecommendationReason1").text, "Por tus escuchas");
            compare(target("Recommendation0").modelData.credit, fixture.second.artists[0]);
            compare(target("Recommendation1").modelData.credit, fixture.first.artists[0]);
            reveal("Recommendation0");
            expect("Recommendation0", "album:new-favorite");
            reveal("Recommendation1");
            expect("Recommendation1", "album:new-most-played");

            fixture.localRecommendationExclusions = { artists: [fixture.second.artists[0].toLowerCase()] };
            tryVerify(() => !findChild(view, "homeRecommendation1"));
            compare(target("Recommendation0").modelData.credit, fixture.first.artists[0]);
            fixture.localRecommendationExclusions = { tracks: [fixture.second.path] };
            tryVerify(() => !findChild(view, "homeRecommendation1"));
            compare(target("Recommendation0").modelData.credit, fixture.first.artists[0]);
            fixture.localRecommendationExclusions = {};
            tryVerify(() => !!findChild(view, "homeRecommendation1"));
            compare(target("Recommendation0").modelData.credit, fixture.second.artists[0]);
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

        function test_home_omits_lyrics_and_reflows_artists_and_queue() {
            fixture.lyricsTrackId = fixture.first.id;
            fixture.lyricsData = {
                isSynced: true,
                lines: [{ timeMs: 250, text: "Letra disponible en En reproducción" }]
            };
            fixture.lyricsCache = ({ 2: { text: "Letra plana guardada", isSynced: false } });

            const context = target("Context");
            const artistHeading = target("AllArtists").parent;
            const queueHeading = target("AllQueue").parent;
            compare(findChild(view, "homeLyrics"), null);
            compare(findChild(view, "homeVerse0"), null);
            tryVerify(() => {
                const artist = artistHeading.mapToItem(context, 0, 0);
                const queue = queueHeading.mapToItem(context, 0, 0);
                return queue.y === artist.y && queue.x >= artist.x + artistHeading.width
                    && Math.abs(queue.x + queueHeading.width - context.width) < 1;
            });

            reveal("Queued0");
            expect("Queued0", "queue:1");
            mouseClick(reveal("AllQueue"));
            verify(fixture.queueOpen);
            reveal("Artist0");
            expect("Artist0", "artist:Dársena");
            expect("AllArtists", "artists");

            fixture.currentTrack = fixture.second;
            fixture.currentQueueIndex = fixture.queue.length - 1;
            tryCompare(artistHeading, "width", context.width);
            verify(!queueHeading.visible);
            compare(findChild(view, "homeLyrics"), null);

            fixture.currentQueueIndex = 0;
            fixture.noHomeArtists = true;
            tryCompare(queueHeading, "width", context.width);
            verify(!artistHeading.visible);

            fixture.currentQueueIndex = fixture.queue.length - 1;
            tryCompare(context, "visible", false);
        }

        function test_history_expands_and_collapses_without_losing_playback_order() {
            fixture.history = Array.from({length: 8}, (_, i) => Object.assign({}, fixture.second,
                    { id: i + 10, title: "Río (Remastered)", albumKey: "album" + i }));
            waitForPolish(view);
            compare(view.compactTitle(fixture.history[0]), "Río");
            compare(view.artistLabel({ artists: ["Luz", "Río", "Arena"] }, true), "Luz · +2 más");
            verify(target("Recent2").visible);
            compare(findChild(view, "homeRecent3"), null);
            const more = target("RecentMore");
            compare(more.text, "Ver historial");
            mouseClick(more);
            tryVerify(() => !!findChild(view, "homeRecent7"));
            expect("Recent7", "play:17", Qt.Key_Return);
            compare(fixture.played.length, 8);
            more.forceActiveFocus();
            keyClick(Qt.Key_Space);
            tryCompare(findChild(view, "homeRecentHeading"), "visible", true);
            tryVerify(() => !findChild(view, "homeRecent7"));
            fixture.history = [fixture.first, fixture.second];
            waitForPolish(view);
            verify(!more.visible);
        }
    }
}
