pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 1040
    height: 760

    Store { id: app }
    Timer {
        id: uiHeartbeat
        running: false
        interval: 30
        repeat: true
        property int ticks: 0
        onTriggered: ticks += 1
    }

    TestCase {
        name: "PluginNativeFlow"
        when: windowShown && app.isReady

        function queueIds() {
            return Array.from(app.queue).map(item => item.entryId).join("|");
        }

        function test_native_catalog_playback_failure_retry_and_lyrics() {
            const path = fixture.createNativeHttpPluginFixture();
            if (!path) {
                skip("Requires the explicit loopback fixture: tests/fixtures/native_music_source.py");
                return;
            }
            verify(app.installPluginPath(path));
            tryCompare(app, "pluginInstalling", false, 10000);
            compare(app.pluginById("native-qa").enabled, false);
            compare(app.pluginHomeSourceId, "");
            verify(app.setPluginEnabled("native-qa", true));
            tryCompare(app, "pluginHomeSourceId", "native-qa");
            verify(app.selectPluginHomeSource("native-qa"));
            tryCompare(app, "pluginHomeStatus", "ready", 10000);
            tryVerify(() => ["ok", "degraded"].includes(app.pluginHomeHealth), 10000);
            compare(app.pluginHomeFeed.shelves[0].title, "Fixture shelf");
            compare(app.trackCount, 0);
            app.completeOnboarding();
            compare(app.section, "home");

            verify(app.addFolder(musicFolder));
            tryCompare(app, "trackCount", 1, 10000);
            const track = app.tracks[0];
            verify(core.playPath(track.path));
            tryVerify(() => app.playing && app.currentTrack.path === track.path);
            const priorQueue = queueIds();

            app.openPluginHomeDetail("native-qa", app.pluginHomeFeed.shelves[0].items[0]);
            tryCompare(app, "pluginDetailLoading", false, 10000);
            compare(app.pluginDetail.tracks.length, 3);
            compare(app.currentTrack.path, track.path);
            compare(queueIds(), priorQueue);
            verify(app.refreshPluginHome(true));
            tryCompare(app, "pluginHomeStatus", "unavailable", 10000);
            compare(app.pluginHomeFeed.shelves[0].title, "Fixture shelf");
            verify(app.refreshPluginHome(true));
            tryCompare(app, "pluginHomeStatus", "ready", 10000);

            const items = app.pluginDetail.tracks;
            // A failed direct selection preserves the current queue. Its
            // explicit Retry action is distinct from Next's automatic retry.
            const manual = Object.assign({}, items[1], {remoteId: "manual-gap"});
            verify(app.playPluginTracks("native-qa", [manual], 0));
            tryVerify(() => !!app.pluginPlaybackRetry, 10000);
            compare(app.pluginPlaybackRetry.remoteId, "manual-gap");
            compare(app.currentTrack.path, track.path);
            compare(queueIds(), priorQueue);
            verify(app.playing);
            verify(app.retryPluginPlayback());
            tryVerify(() => app.playing && app.currentTrack?.path === "plugin://native-qa/manual-gap", 10000);
            verify(!app.pluginPlaybackRetry);

            verify(app.playPluginTracks("native-qa", items, 0));
            tryVerify(() => app.playing && app.currentTrack.path === "plugin://native-qa/first", 10000);
            tryCompare(app.queue, "length", 5, 10000);
            compare(Array.from(app.queue).map(item => item.path), [
                "plugin://native-qa/first", "plugin://native-qa/gap", "plugin://native-qa/last",
                "plugin://native-qa/radio-a", "plugin://native-qa/radio-b"
            ]);
            compare(app.trackCount, 1);
            tryVerify(() => app.coverUrlForTrack(app.currentTrack).endsWith("/art.svg"));
            const sourceQueue = queueIds();

            app.openNowPlaying();
            app.ensureLyrics(false);
            tryVerify(() => app.hasSyncedLyrics && app.lyricsData.hasWordTiming, 10000);
            compare(app.lyricLines[0].timeMs, 200);
            compare(app.lyricLines[0].words.length, 0);
            compare(app.lyricLines[1].words[1].timeMs, 2400);
            const originalLyric = app.lyricsData.text;
            const version = {lrc: "[00:00.50]Alternativa", lyrics: {
                source: "lrclib", text: "Alternativa", isSynced: true,
                lines: [{timeMs: 500, text: "Alternativa", words: []}]
            }};
            // Matched provider result fixture; no online query or media upload.
            verify(app.canCompareRemoteLyrics);
            app.lyricComparisonTrackId = 0;
            app.lyricComparisonPath = app.currentTrack.path;
            app.lyricComparisonVersions = [version];
            app.lyricComparisonOpen = true;
            verify(app.stageLyricVersion(version));
            compare(app.stagedLyricVersion.path, app.currentTrack.path);
            compare(app.studioOpen, true);
            app.studioOpen = false;
            app.lyricComparisonOpen = true;
            verify(app.useLyricVersion(version, 0));
            compare(app.lyricsData.text, "Alternativa");
            compare(app.studioOpen, false);
            app.restoreRemoteLyrics();
            compare(app.lyricsData.text, originalLyric);
            verify(app.next());
            // The fixture refuses ordinary resolution of gap. Next recovers
            // on one fresh URL without requiring a second user action.
            tryVerify(() => app.playing && app.currentTrack?.path === "plugin://native-qa/gap", 10000);
            verify(!app.pluginPlaybackRetry);
            compare(queueIds(), sourceQueue);
            tryCompare(app, "lyricsLoading", false, 10000);
            tryVerify(() => app.lyricsData.text === "Una estrofa sin tiempos", 10000);
            verify(!app.hasSyncedLyrics);

            // The opt-in harness serves "last" with a deliberate 550 ms
            // delay. Ticks and navigation must run before it can complete.
            uiHeartbeat.start();
            verify(app.next());
            compare(app.pluginNextSourceId, "native-qa");
            const ticks = uiHeartbeat.ticks;
            tryVerify(() => uiHeartbeat.ticks >= ticks + 2 && app.pluginNextPending, 320);
            compare(app.currentTrack.path, "plugin://native-qa/gap");
            verify(app.openPluginSource("native-qa"));
            verify(app.pluginNextPending);
            verify(app.next()); // second click cancels instead of skipping twice
            tryCompare(app, "pluginNextPending", false);
            wait(700);
            verify(app.playing);
            compare(app.currentTrack.path, "plugin://native-qa/gap");
            compare(queueIds(), sourceQueue);

            verify(app.next());
            verify(app.pluginNextPending);
            verify(core.command({kind:"stop"}));
            tryCompare(app, "pluginNextPending", false);
            wait(700);
            verify(!app.playing);
            compare(app.currentTrack.path, "plugin://native-qa/gap");
            compare(queueIds(), sourceQueue);

            verify(app.next());
            verify(app.pluginNextPending);
            verify(core.playPath(track.path));
            wait(700);
            verify(app.playing);
            compare(app.currentTrack.path, track.path);
            verify(!app.pluginNextPending);

            verify(app.playPluginTracks("native-qa", items, 1));
            tryVerify(() => app.playing && app.currentTrack.path === "plugin://native-qa/gap", 10000);
            app.openNowPlaying();
            verify(app.next());
            tryVerify(() => app.currentTrack.path === "plugin://native-qa/last", 10000);
            uiHeartbeat.stop();
            tryVerify(() => app.lyricsError.length > 0, 10000);
            verify(!app.lyricsData.text);
            verify(app.setPluginEnabled("native-qa", false));
            tryCompare(app, "pluginHomeStatus", "idle");
            tryCompare(app, "pluginLyricsSupported", false);
            compare(app.coverUrlForTrack(app.currentTrack), "");
            tryCompare(app, "preferredPluginHomeSourceId", "");
            verify(app.setPluginEnabled("native-qa", true));
            tryCompare(app, "pluginHomeStatus", "ready", 10000);
            verify(app.openPluginSource("native-qa"));
            verify(app.searchPlugin("native-qa", "", "track", 0));
            verify(!app.pluginSearching);
            tryCompare(app, "pluginHomeHealth", "ok", 10000);
            verify(app.searchPlugin("native-qa", "Primer", "track", 0));
            tryCompare(app, "pluginSearching", false, 10000);
            compare(app.pluginSearchResults.length, 1);
            compare(app.pluginSearchResults[0].remoteId, "first");
        }
    }
}
