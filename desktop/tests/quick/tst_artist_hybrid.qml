pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    id: qa
    name: "ArtistHybrid"
    readonly property var app: win.store
    property string mainSourcePath: ""

    function initTestCase() {
        verify(app.isReady, app.bootError);
        for (const key of ["autoCheckUpdates", "pluginCatalogueOnline", "downloadLyricsOnline",
                           "downloadArtistInformation", "enableDiscordRichPresence"])
            verify(app.setSetting(key, false));
        verify(app.setSetting("reducedMotion", true));
        app.finishOnboarding();
    }

    SignalSpy {
        id: catalogs
        target: core
        signalName: "artistSourceCatalogReady"
    }

    function replyFor(name, source) {
        return catalogs.signalArguments.find(args => args[0] === name && args[1] === source
            && args[2] === app.artistSourceGeneration);
    }

    function fixtureRequests(origin) {
        verify(/^http:\/\/127\.0\.0\.1:\d+$/.test(origin), "Synthetic loopback fixture only");
        const observer = new XMLHttpRequest();
        observer.open("GET", origin + "/test/artist-requests");
        observer.send();
        tryCompare(observer, "readyState", XMLHttpRequest.DONE, 3000);
        compare(observer.status, 200);
        return JSON.parse(observer.responseText);
    }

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
        verify(app.setSetting("internetEnabled", true));
        verify(app.addFolder(local));
        tryVerify(() => app.artists.some(row => row.name === artistName), 12000);
        verify(installIfNeeded(source, "fixture-nube-proof"));
        verify(!app.localArtistHasMappedSource("fixture-nube-proof", artistName));
        const localCount = app.trackCount;
        app.go("artists");
        // Keep the same physical envelope without drawing underneath the taskbar.
        const scale = win.screen.devicePixelRatio || 1;
        win.width = Math.min(win.workArea.width, Math.round(1917 / scale));
        win.height = Math.min(win.workArea.height, Math.round(1023 / scale));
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
        verify(!app.localArtistHasMappedSource("fixture-nube-proof", artistName), "No download or mapping was created.");
        compare(app.trackCount, localCount, "Browsing a verified source must not register virtual or downloaded tracks");
        verify(!app.artistIsSaved(artistName, "fixture-nube-proof", "cuarteto-nube"));
        if (captureDir) {
            console.info("Artist smoke: " + win.width + "x" + win.height
                + " logical, DPR " + scale + "; work area "
                + win.workArea.width + "x" + win.workArea.height);
            capture("artist-hybrid");
            const toggle = itemNamed("artistBioToggle");
            verify(!!toggle?.enabled);
            const pane = itemNamed("artistDetails");
            const top = toggle.mapToItem(pane.contentItem, 0, 0).y;
            pane.contentY = Math.max(pane.originY, Math.min(
                pane.originY + pane.contentHeight - pane.height, top - 36));
            waitForPolish(win);
            capture("artist-biography-preview");
            mouseClick(toggle);
            tryCompare(page, "bioExpanded", true);
            capture("artist-biography-expanded");
        }
        verify(!app.searchOpen);

        // SQLite omits localhost artwork. A warm online revisit must still display
        // the *verified* artist, without rerunning search/album corroboration.
        catalogs.clear();
        page.retryHybridSources();
        tryVerify(() => replyFor(artistName, "fixture-nube-proof")?.[4]?.fromCache === true, 8000);
        tryVerify(() => itemNamed("artistHeroPortrait")?.verifiedProviderPhoto.startsWith("http://127.0.0.1:"),
                  6000, "A verified cached artist must rehydrate its online proxy portrait");
        tryVerify(() => itemNamed("artistHeroPortrait")?.hasPhoto === true);
        const pagedButton = "artistOnlineNextPage-fixture-nube-proof";
        const scroll = itemNamed("artistDetails");
        function showPageButton() {
            tryVerify(() => !!itemNamed(pagedButton)?.enabled, 5000);
            const more = itemNamed(pagedButton);
            tryVerify(() => {
                // Catalogue/reader height changes settle during polish. A button
                // inside the viewport *before* polish can still miss the click.
                waitForPolish(win);
                const y = more.mapToItem(scroll.contentItem, 0, 0).y;
                scroll.contentY = Math.max(scroll.originY, Math.min(
                    scroll.originY + scroll.contentHeight - scroll.height, y - scroll.height / 2));
                waitForPolish(win);
                const pos = more.mapToItem(scroll, 0, 0);
                return pos.x >= 0 && pos.x + more.width <= scroll.width
                    && pos.y >= 0 && pos.y + more.height <= scroll.height;
            });
            return more;
        }
        verify(!!itemNamed("artistOnlinePartial"), "The initial preview is not a complete discography");
        verify(!page.onlineSongs.some(row => row.media.remoteId === "cuarteto-nube-pagina-0"));
        mouseClick(showPageButton());
        tryVerify(() => page.onlineSongs.some(row => row.media.remoteId === "cuarteto-nube-pagina-0"), 8000);
        verify(!!itemNamed("artistOnlinePartial"), "One successfully loaded page still has a continuation");
        mouseClick(showPageButton());
        tryVerify(() => page.onlineSongs.some(row => row.media.remoteId === "cuarteto-nube-pagina-1"), 8000);
        compare(page.onlineSongs.filter(row => row.media.remoteId === "cuarteto-nube-track").length, 1);
        tryVerify(() => !itemNamed(pagedButton));

        // Mark a request boundary *after* the first offline transition settles so
        // a previously started online thumbnail is not mistaken for an offline fetch.
        const origin = page.verifiedArtistArtwork.match(/^http:\/\/127\.0\.0\.1:\d+/)?.[0];
        verify(!!origin);
        verify(app.setSetting("internetEnabled", false));
        tryVerify(() => replyFor(artistName, "fixture-nube-proof")?.[4]?.status === "offline", 8000);
        const before = fixtureRequests(origin);
        verify(before.catalog > 0, "The audit must observe the actual online provider");
        compare(before.resolve, 0, "Browsing must never request a stream or download");
        catalogs.clear();
        app.openArtist("");
        app.openArtist(artistName);
        tryVerify(() => replyFor(artistName, "fixture-nube-proof")?.[4]?.status === "offline", 8000);
        compare(page.songs.main.length, 4);
        compare(page.verifiedArtistArtwork, "");
        wait(350); // Also cross the deferred first-page timer, even with a warm catalogue.
        compare(fixtureRequests(origin), before, "No catalogue, image or stream request while offline");
        compare(app.trackCount, localCount);
        verify(app.setPluginEnabled("fixture-nube-proof", false));
    }

    function test_2_single_local_release_and_a_provider_name_are_not_identity() {
        const local = fixture.createSingleArtistFixture("Collab Song", "Ajay Prasanna", "Other Album");
        if (!local) {
            skip("Requires isolated loopback catalogue fixture.");
            return;
        }
        if (!mainSourcePath) mainSourcePath = fixture.createUnifiedLibraryFixture(false);
        verify(app.setSetting("internetEnabled", true));
        verify(app.addFolder(local));
        tryVerify(() => app.artists.some(row => row.name === "Ajay Prasanna"), 12000);
        verify(installFresh(mainSourcePath, "fixture-nube"));
        app.go("artists");
        win.width = 1400;
        win.height = 900;
        win.requestActivate();
        catalogs.clear();
        app.openArtist("Ajay Prasanna");
        tryCompare(app, "selectedArtist", "Ajay Prasanna");
        const page = itemNamed("artistsView");
        tryVerify(() => !!replyFor("Ajay Prasanna", "fixture-nube"), 12000,
                  "Wait for the real provider resolution; an empty initial screen is not proof of refusal.");
        const result = replyFor("Ajay Prasanna", "fixture-nube")[4];
        compare(result.status, "unverified");
        compare(page.onlineSources.length, 0);
        compare(page.onlineAlbums.length, 0);
        compare(page.onlineSongs.length, 0);
        compare(page.verifiedArtistArtwork, "");
        verify(!app.localArtistHasMappedSource("fixture-nube", "Ajay Prasanna"));
        verify(!app.openUnifiedArtist("Ajay Prasanna", "fixture-nube", "UC-ajay-canon", "", true),
               "Even an explicit provider credit is not a licence to open its local namesake.");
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
        verify(app.setSetting("internetEnabled", true));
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
        tryVerify(() => replyFor(artistName, "fixture-nube")?.[4]?.status === "offline", 8000);
        const cached = itemNamed("artistOnlineTrack-fixture-nube-cuarteto-nube-detail-only");
        verify(cached && !cached.enabled, "Verified offline metadata is a read-only reference, not a playable copy");
        verify(!itemNamed("artistOnlineNextPage-fixture-nube"));
        compare(app.selectedArtist, artistName);
        compare(portrait.verifiedProviderPhoto, "");
        verify(!!itemNamed("artistPlay"), "Local playback remains available");
        verify(!!app.downloadedPluginTrack("fixture-nube", "cuarteto-nube-track"));
    }
}
