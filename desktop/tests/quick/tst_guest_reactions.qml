pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    id: qa
    name: "GuestTrackReactions"
    readonly property var app: win.store
    readonly property string source: "fixture-nube"
    readonly property string menuButton: "searchTopReaction-open"

    function search(title) {
        win.focusSearch();
        app.searchQuery = title;
        tryVerify(() => itemNamed("SearchTopResult")?.row?.media?.title === title, 8000, title);
    }

    function clickName(name, keyboard = false) {
        tryVerify(() => !!itemNamed(name)?.enabled, 8000, name);
        const target = itemNamed(name);
        waitForPolish(win);
        if (keyboard) {
            target.forceActiveFocus(Qt.TabFocusReason);
            tryCompare(target, "activeFocus", true);
            keyClick(Qt.Key_Return);
        } else {
            mouseClick(target);
        }
    }

    function menuState(action, selected) {
        const name = "pluginTrackReaction" + action;
        tryVerify(() => !!itemNamed(name), 2000, name);
        if (action === "Clear") compare(itemNamed(name).enabled, selected);
        else compare(itemNamed(name).checked, selected);
    }

    function pathTail() {
        return app.queue.map(row => row.path.split("/").pop());
    }

    function test_guest_reacts_and_only_future_autoplay_changes() {
        const fixturePath = fixture.createUnifiedLibraryFixture(false);
        if (!fixturePath) { skip("Requires isolated loopback provider"); return; }
        verify(app.isReady, app.bootError);
        app.finishOnboarding();
        verify(app.setSetting("internetEnabled", true));
        verify(app.setSetting("downloadArtistInformation", false));
        verify(app.setSetting("downloadLyricsOnline", false));
        verify(app.setSetting("reducedMotion", true));
        win.width = 1536;
        win.height = 940;
        win.requestActivate();
        tryCompare(win, "active", true);
        verify(app.installPluginPath(fixturePath));
        tryCompare(app, "pluginInstalling", false, 10000);
        verify(app.setPluginEnabled(source, true));
        tryVerify(() => app.searchSources.some(plugin => plugin.id === source));
        verify(core.command({kind: "set_loop", mode: "off"}));
        verify(core.command({kind: "set_shuffle", enabled: false}));
        compare(app.trackCount, 0);
        app.queueClear();
        tryCompare(app, "queue", []);

        search("Pista no recomendada");
        clickName(menuButton, true);
        menuState("Clear", false);
        clickName("pluginTrackReactionDislike");
        clickName(menuButton, true);
        menuState("Dislike", true);
        keyClick(Qt.Key_Escape);
        search("Pista preferida");
        clickName(menuButton, true);
        clickName("pluginTrackReactionLike");
        clickName(menuButton, true);
        menuState("Like", true);
        keyClick(Qt.Key_Escape);
        compare(app.queue.length, 0);

        search("Semilla de reacciones");
        clickName("SearchTopAction");
        tryVerify(() => app.playing && app.currentTrack?.path.endsWith("/reaction-seed"), 8000);
        tryVerify(() => app.queue.length === 3, 8000);
        compare(pathTail(), ["reaction-seed", "reaction-like", "reaction-neutral"]);
        // A new vote does not reorder or remove the visible queue.
        const existingEntries = app.queue.map(row => row.entryId);
        search("Pista preferida");
        clickName(menuButton, true);
        clickName("pluginTrackReactionDislike");
        compare(app.queue.map(row => row.entryId), existingEntries);

        search("Pista no recomendada");
        clickName("SearchTopAction");
        tryVerify(() => app.playing && app.currentTrack?.path.endsWith("/reaction-reject"), 8000);
        clickName(menuButton, true);
        menuState("Dislike", true); // A deliberate selection does not change the vote.
        clickName("pluginTrackReactionClear");
        clickName(menuButton, true);
        menuState("Clear", false);
        keyClick(Qt.Key_Escape);
        app.queueClear();
        tryCompare(app, "queue", []);
        search("Semilla de reacciones");
        clickName("SearchTopAction");
        tryVerify(() => app.playing && app.currentTrack?.path.endsWith("/reaction-seed"), 8000);
        tryVerify(() => app.queue.some(row => row.path.endsWith("/reaction-reject")), 8000);
        compare(pathTail(), ["reaction-seed", "reaction-neutral", "reaction-reject"]);

        verify(app.setArtistDisliked("Artista de prueba", source, "ArtistAb", true));
        try {
            verify(app.isArtistDisliked("Artista de prueba", source, "ArtistAb"));
            verify(!app.isArtistDisliked("Artista de prueba", source, "artistab"));
            verify(!app.isArtistDisliked("Artista de prueba", "", ""));
            compare(pathTail(), ["reaction-seed", "reaction-neutral", "reaction-reject"]);
            app.queueClear();
            tryCompare(app, "queue", []);
            search("Semilla de reacciones");
            clickName("SearchTopAction");
            tryVerify(() => app.queue.some(row => row.path.endsWith("/reaction-reject")), 8000);
            compare(pathTail(), ["reaction-seed", "reaction-reject"]);
        } finally {
            verify(app.setArtistDisliked("Artista de prueba", source, "ArtistAb", false));
        }
        const nextPath = app.queue[app.currentQueueIndex + 1].path;
        search("Semilla de reacciones");
        clickName(menuButton, true);
        clickName("pluginTrackReactionDislike");
        tryVerify(() => app.playing && app.currentTrack?.path === nextPath, 8000);
        clickName(menuButton, true);
        clickName("pluginTrackReactionClear");
        compare(app.trackCount, 0);
    }
}
