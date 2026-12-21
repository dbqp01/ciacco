pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    id: qa
    name: "ArtistHybrid"
    readonly property var app: win.store
    property string mainSourcePath: ""

    function installFresh(path, id) {
        if (app.pluginById(id) && typeof app.uninstallPlugin === "function") {
            app.uninstallPlugin(id);
            tryVerify(() => !app.pluginById(id), 8000);
        }
        if (!path) return false;
        if (!app.installPluginPath(path)) return false;
        tryCompare(app, "pluginInstalling", false, 10000);
        if (!app.setPluginEnabled(id, true)) return false;
        tryVerify(() => app.searchSources.some(row => row.id === id), 8000);
        return true;
    }

    function installIfNeeded(path, id) {
        if (app.searchSources.some(row => row.id === id)) return true;
        return installFresh(path, id);
    }

    function test_1_two_credited_releases_link_without_a_download_mapping() {
        const local = fixture.createCuartetoSearchFixture();
        const source = fixture.createUnifiedLibraryFixture(false, false, true);
        if (!local || !source) {
            skip("Requires an isolated exact-release and homonym fixture.");
            return;
        }
        const artistName = "El Cuarteto de Nos";
        verify(app.isReady, app.bootError);
        app.finishOnboarding();
        verify(app.setSetting("internetEnabled", true));
        verify(app.setSetting("downloadArtistInformation", false));
        verify(app.setSetting("downloadLyricsOnline", false));
        verify(app.setSetting("reducedMotion", true));
        verify(app.addFolder(local));
        tryVerify(() => app.artists.some(row => row.name === artistName), 12000);
        verify(installIfNeeded(source, "fixture-nube"));
        verify(!app.localArtistHasMappedSource("fixture-nube", artistName));
        app.go("artists");
        win.width = 1536;
        win.height = 940;
        win.requestActivate();
        app.openArtist(artistName);
        tryCompare(app, "selectedArtist", artistName);
        const page = itemNamed("artistsView");
        tryVerify(() => page?.onlineSources?.length === 1, 12000,
                  "Two distinct releases must corroborate the accent-variant artist; its homonym remains separate.");
        compare(page.onlineSources[0].media.remoteId, "cuarteto-nube");
        tryVerify(() => page.onlineAlbums.some(row => row.media.remoteId === "artist-proof-a")
                        && page.onlineAlbums.some(row => row.media.remoteId === "artist-proof-b"));
        verify(page.onlineSongs.some(row => row.media.remoteId === "cuarteto-nube-detail-only"));
        verify(!page.onlineSongs.some(row => row.media.remoteId === "different-artist"));
        tryVerify(() => itemNamed("artistHeroPortrait")?.hasPhoto === true);
        verify(!app.localArtistHasMappedSource("fixture-nube", artistName), "No download or mapping was created.");
        verify(!app.searchOpen);
    }

    function test_2_ytm_bridge_stub_artist_falls_back_to_all_search_and_probes_tracks_page() {
        const local = fixture.createSingleArtistFixture("Collab Song", "Ajay Prasanna", "Other Album");
        if (!local) {
            skip("Requires isolated loopback catalogue fixture.");
            return;
        }
        if (!mainSourcePath) mainSourcePath = fixture.createUnifiedLibraryFixture(false);
        verify(app.isReady, app.bootError);
        app.finishOnboarding();
        verify(app.setSetting("internetEnabled", true));
        verify(app.setSetting("downloadArtistInformation", false));
        verify(app.setSetting("downloadLyricsOnline", false));
        verify(app.setSetting("reducedMotion", true));
        verify(app.addFolder(local));
        tryVerify(() => app.artists.some(row => row.name === "Ajay Prasanna"), 12000);
        verify(installIfNeeded(mainSourcePath, "fixture-nube"));
        app.go("artists");
        win.width = 1400;
        win.height = 900;
        win.requestActivate();
        app.openArtist("Ajay Prasanna");
        tryCompare(app, "selectedArtist", "Ajay Prasanna");
        const page = itemNamed("artistsView");
        tryVerify(() => page.onlineSources.length === 1, 12000,
                  "Fallback kind=all search + canonicalized remoteId + artist_tracks page 0 should resolve.");
        compare(page.onlineSources[0].media.remoteId, "UC-ajay-canon");
        tryVerify(() => page.onlineAlbums.some(row => row.media.remoteId === "alb-ajay-live"), 5000);
        tryVerify(() => page.onlineSongs.some(row => row.media.remoteId === "ajay-yaman"), 5000);
        verify(page.verifiedArtistArtwork.includes("/art.svg?v=2"));
        compare(app.pluginArtistPhotoFor("Ajay Prasanna"), page.verifiedArtistArtwork);
    }

    function test_3_local_artist_detail_links_only_a_verified_source_and_keeps_local_music_offline() {
        const local = fixture.createCuartetoSearchFixture();
        if (!mainSourcePath) mainSourcePath = fixture.createUnifiedLibraryFixture(false);
        const peer = fixture.createUnifiedLibraryFixture(true);
        if (!local || !peer) {
            skip("Requires isolated loopback catalogue fixture.");
            return;
        }
        const artistName = "El Cuarteto de Nos";
        verify(app.isReady, app.bootError);
        app.finishOnboarding();
        verify(app.setSetting("internetEnabled", true));
        verify(app.setSetting("downloadArtistInformation", false));
        verify(app.setSetting("downloadLyricsOnline", false));
        verify(app.setSetting("reducedMotion", true));
        verify(app.addFolder(local));
        tryVerify(() => app.artists.some(row => row.name === artistName), 12000);
        verify(installFresh(mainSourcePath, "fixture-nube"));
        verify(installIfNeeded(peer, "fixture-rio"));
        tryVerify(() => app.searchSources.length >= 2, 8000);
        app.selectedArtist = "";
        app.go("artists");
        win.width = 1536;
        win.height = 940;
        win.requestActivate();
        const tile = () => visibleItem(item => item.objectName.startsWith("artistTile-")
                                       && item.text === artistName);
        tryVerify(() => !!tile());
        mouseClick(tile());
        tryCompare(app, "selectedArtist", artistName);
        verify(!app.searchOpen);
        verify(!itemNamed("artistOnlineSongs"), "Display names are not corroboration.");
        verify(!!itemNamed("artistFindOnline"), "Unverified sources can still be browsed deliberately.");

        // The exact mapping must come from a real provider download in this
        // isolated profile, not an injected matching title.
        app.downloadPluginTrack("fixture-nube", {
            remoteId: "cuarteto-nube-track", title: "Nubes de tinta",
            artists: [artistName], album: "Edición en directo", durationMs: 8000
        });
        tryVerify(() => !!app.downloadedPluginTrack("fixture-nube", "cuarteto-nube-track"), 20000);
        tryVerify(() => !!itemNamed("artistOnlineTrack-fixture-nube-cuarteto-nube-detail-only"), 10000);
        verify(!itemNamed("artistOnlineTrack-fixture-nube-cuarteto-nube-track"), "Known local copy already shown");
        verify(!itemNamed("artistOnlineTrack-fixture-rio-cuarteto-rio-track"), "Unlinked homonym remains separate");
        tryVerify(() => !!itemNamed("artistOnlineAlbum-fixture-nube-record"));
        tryVerify(() => !!itemNamed("artistOnlineRecentAlbums"));
        const portrait = itemNamed("artistHeroPortrait");
        tryVerify(() => portrait?.verifiedProviderPhoto.startsWith("http://127.0.0.1:"));
        tryCompare(portrait, "hasPhoto", true);
        verify(!!itemNamed("artistOnlinePartial"), "Paging support still exposes the source coverage");
        tryVerify(() => !!itemNamed("artistTabLibrary") && !!itemNamed("artistTabCatalog"));
        tryVerify(() => !!itemNamed("artistOnlineSongs") && !!itemNamed("artistOnlineAlbums"));
        mouseClick(itemNamed("artistTabCatalog"));
        tryVerify(() => !!itemNamed("artistOnlineSongs") && !!itemNamed("artistOnlineAlbums"));
        mouseClick(itemNamed("artistTabLibrary"));
        tryCompare(app, "selectedArtist", artistName);
        verify(!app.searchOpen, "Showing the linked catalogue must not leave the artist page");

        verify(app.setSetting("internetEnabled", false));
        tryVerify(() => !itemNamed("artistOnlineSongs") && !itemNamed("artistOnlineAlbums"));
        compare(app.selectedArtist, artistName);
        compare(portrait.verifiedProviderPhoto, "");
        verify(!!itemNamed("artistPlay"), "Local playback remains available");
        verify(!!app.downloadedPluginTrack("fixture-nube", "cuarteto-nube-track"));
    }
}
