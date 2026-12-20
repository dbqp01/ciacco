pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "GuestPlaylist"
    readonly property var app: win.store

    SignalSpy { id: toasts; target: qa.app; signalName: "toastRequested" }

    function clickName(name) {
        tryVerify(() => !!itemNamed(name)?.enabled, 8000, name);
        const target = itemNamed(name);
        waitForPolish(win);
        mouseClick(target);
    }

    function openSave(title) {
        win.focusSearch();
        app.searchQuery = title;
        tryVerify(() => itemNamed("SearchTopResult")?.row?.media?.title === title, 9000);
        clickName("searchTopSavePlaylist-open");
        tryVerify(() => !!itemNamed("saveRemotePlaylistName"));
    }

    function test_guest_search_saves_reopens_and_retains_offline_tracks() {
        const source = fixture.createUnifiedLibraryFixture(false);
        if (!source) { skip("Requires isolated native loopback music fixture"); return; }
        verify(app.isReady, app.bootError);
        app.finishOnboarding();
        win.width = 1536;
        win.height = 940;
        win.requestActivate();
        verify(app.setSetting("internetEnabled", true));
        verify(app.setSetting("downloadArtistInformation", false));
        verify(app.setSetting("downloadLyricsOnline", false));
        verify(app.setSetting("reducedMotion", true));
        compare(app.trackCount, 0);
        verify(app.installPluginPath(source));
        tryCompare(app, "pluginInstalling", false, 10000);
        verify(app.setPluginEnabled("fixture-nube", true));
        tryVerify(() => app.searchSources.some(s => s.id === "fixture-nube"));

        openSave("Primer pulso");
        const name = itemNamed("saveRemotePlaylistName");
        name.forceActiveFocus(Qt.PopupFocusReason);
        for (const letter of "Invitada") keyClick(letter);
        clickName("saveRemotePlaylistCreate");
        tryVerify(() => app.customPlaylists.some(list => list.name === "Invitada" && list.trackPaths.length === 1));
        const key = app.customPlaylists.find(list => list.name === "Invitada").id;
        openSave("Tercer pulso");
        clickName("saveRemotePlaylistExisting");
        tryVerify(() => app.customPlaylists.find(list => list.id === key)?.trackPaths.length === 2, 5000,
            "Existing list: " + JSON.stringify(app.customPlaylists) + " / " + JSON.stringify(toasts.signalArguments));

        app.openPlaylist(app.customPlaylists.find(list => list.id === key));
        tryVerify(() => itemNamed("playlistTrack-0")?.track.title === "Primer pulso"
            && itemNamed("playlistTrack-1")?.track.title === "Tercer pulso");
        compare(app.customPlaylists.find(list => list.id === key).trackPaths.join(","),
                 "plugin://fixture-nube/first,plugin://fixture-nube/last");
        verify(app.setSetting("internetEnabled", false));
        tryVerify(() => itemNamed("playlistTrack-0")?.metaLabel.includes("no disponible"));
        compare(itemNamed("playlistTrack-1").track.title, "Tercer pulso");
        verify(app.setSetting("internetEnabled", true));
        tryVerify(() => !itemNamed("playlistTrack-0")?.metaLabel);
        app.go("home");
        app.openPlaylist(app.customPlaylists.find(list => list.id === key));
        tryVerify(() => itemNamed("playlistTrack-0")?.track.title === "Primer pulso");
        clickName("playlistPlay");
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://fixture-nube/first", 10000);
        compare(app.trackCount, 0);
    }
}
