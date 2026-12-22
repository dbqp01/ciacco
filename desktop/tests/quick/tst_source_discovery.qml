pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

// Exercise the shipping Main / sidebar / view loader, not a second browser.
// The native test harness installs only its local, account-free JS fixture.
FolderCase {
    id: qa
    name: "SourceDiscovery"
    readonly property var app: win.store
    readonly property string sourceId: "fixture-home"

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        verify(app.installPluginPath(fixture.createHomePluginFixture(false)))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.pluginById(sourceId) && !app.pluginById(sourceId).enabled)
    }

    function init() {
        win.width = 1130
        win.height = 760
        win.requestActivate()
        tryCompare(win, "active", true)
        Theme.motion = false
        app.go("home")
    }

    function cleanup() {
        if (app.onboardingOpen) app.finishOnboarding()
        app.go("home")
        app.searchQuery = ""
        if (app.pluginById(sourceId).enabled) verify(app.setPluginEnabled(sourceId, false))
        tryCompare(app, "pluginHomeSourceId", "")
        tryVerify(() => !app.pluginHomeFeed.shelves.length)
    }

    function enableSource() {
        verify(app.setPluginEnabled(sourceId, true))
        tryVerify(() => app.pluginHomeFeed.shelves.length === 1 && !app.pluginHomeLoading, 10000)
    }

    function entry(id) {
        return visibleItem(it => it.media?.remoteId === id && it.action !== undefined)
    }

    function openBrowse() {
        app.go("sources")
        tryVerify(() => !!itemNamed("pluginExplore-" + sourceId))
        const open = itemNamed("pluginExplore-" + sourceId)
        verify(open && open.enabled)
        waitForPolish(win)
        mouseClick(open)
        tryVerify(() => !!itemNamed("pluginBrowser") && !!entry("record"))
        compare(app.pluginSearchQuery, "")
        verify(!app.pluginSearching)
    }

    function test_catalog_only_leaves_after_explicit_finish() {
        app.replayOnboarding()
        tryVerify(() => !!itemNamed("onboardingView"))
        const tour = itemNamed("onboardingView")
        tour.goStep(6)
        tour.openCatalog()
        const name = "onboardingPluginExplore-" + sourceId
        tryVerify(() => !!itemNamed("onboardingPluginToggle-" + sourceId))
        verify(!itemNamed(name))
        enableSource()
        verify(app.onboardingOpen && tour.browsing)
        verify(!app.searchOpen)
        tryVerify(() => !!itemNamed(name))
        itemNamed(name).triggerAction()
        tryCompare(app, "onboardingOpen", false)
        tryVerify(() => app.searchOpen && !!entry("record"))
        compare(app.pluginSearchPluginId, sourceId)
        compare(app.trackCount, 0)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.searchOpen && app.section === "home")
    }

    function test_sources_uses_explicit_explore_and_returns_data() {
        return [{tag: "compact", w: 960, h: 620}, {tag: "wide", w: 1400, h: 850}]
    }

    function test_sources_uses_explicit_explore_and_returns(data) {
        win.width = data.w
        win.height = data.h
        enableSource()
        app.go("sources")
        const name = "pluginExplore-" + sourceId
        tryVerify(() => !!itemNamed(name))
        const action = itemNamed(name)
        verify(action.enabled && action.actionStyle, "Browsing a ready source is a secondary management action")
        waitForRendering(action, 500)
        verify(!itemNamed("sourcesScroll"))
        action.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => !!entry("record"))
        verify(!app.pluginSearching && app.pluginSearchQuery === "")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.searchOpen && app.section === "sources")
        tryVerify(() => itemNamed(name)?.activeFocus)
    }

    function test_installed_provider_precedes_catalogue_and_restores_focus() {
        win.width = 960
        win.height = 620
        enableSource()
        const saved = app.bundledPlugins
        app.bundledPlugins = Array.from({length: 10}, (_, i) => ({
            id: "inspect-test-" + i, name: "Catálogo de prueba " + i
        })).concat([app.pluginById(sourceId).manifest])
        try {
            app.go("sources")
            tryVerify(() => !!itemNamed("pluginInventoryNext"))
            verify(!!itemNamed("pluginExplore-" + sourceId), "Installed services precede available plugins")
            itemNamed("pluginInventoryNext").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryCompare(itemNamed("sourcesView"), "page", 1)
            verify(!itemNamed("pluginExplore-" + sourceId))
            itemNamed("pluginInventoryPrevious").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            const explore = "pluginExplore-" + sourceId
            tryVerify(() => !!itemNamed(explore))
            itemNamed(explore).forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => !!entry("record"))
            keyClick(Qt.Key_Escape)
            tryVerify(() => !app.searchOpen && !!itemNamed(explore)?.activeFocus)
            compare(itemNamed("sourcesView").page, 0)
            itemNamed("sourceDetails-" + sourceId).forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => !!itemNamed("sourceDetailBack") && !!itemNamed("pluginReviewUpdate-" + sourceId))
            verify(!itemNamed(explore), "The detail has update state, not a second Explore action")
            keyClick(Qt.Key_Escape)
            tryVerify(() => itemNamed("sourceDetails-" + sourceId)?.activeFocus)
            compare(itemNamed("sourcesView").page, 0)
        } finally {
            app.bundledPlugins = saved
            win.pluginInventoryPage = 0
        }
    }

    function test_discover_nested_back_and_capabilities() {
        enableSource()
        openBrowse()
        const artist = entry("who")
        verify(artist && artist.action.enabled)
        verify(entry("solo") && !entry("solo").action.visible)
        artist.action.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => app.pluginDetail?.kind === "artist" && !app.pluginDetailLoading)
        tryVerify(() => !!itemNamed("pluginArtistAlbums"))
        const albums = itemNamed("pluginArtistAlbums")
        // The visible Flow delegate may not have completed layout when detail loading ends.
        waitForPolish(albums.parent)
        waitForPolish(win)
        waitForRendering(albums, 500)
        verify(albums.visible && albums.enabled && albums.width > 0 && albums.height > 0)
        mouseClick(albums)
        tryVerify(() => !!entry("record"))
        mouseClick(entry("record"))
        tryVerify(() => app.pluginDetail?.kind === "album" && !app.pluginDetailLoading)
        compare(app.pluginDetail.tracks.length, 1)
        verify(!itemNamed("pluginPlayCollection"))
        verify(!itemNamed("pluginDetailLyrics"))
        verify(!itemNamed("pluginImportPlaylist"))
        verify(!itemNamed("pluginEntry-0-0-download"))
        compare(app.pluginDetailBack.length, 1)
        keyClick(Qt.Key_Escape)
        tryVerify(() => app.pluginDetail?.kind === "artist")
        mouseClick(itemNamed("pluginDetailBack"))
        tryVerify(() => app.searchOpen && !app.pluginDetail && !!entry("who"))
        tryVerify(() => entry("who").action.activeFocus)
        compare(app.trackCount, 0)
        compare(app.queue.length, 0)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.searchOpen && app.section === "sources")
    }

    function test_playlist_catalogue_does_not_leak_into_local_lists() {
        win.width = 960
        win.height = 620
        app.setLibraryTab("playlists")
        tryVerify(() => !!itemNamed("playlistBrowser"))
        compare(itemNamed("localPlaylistsTitle").text, "Listas locales")
        verify(!itemNamed("catalogueFrom-playlists"))

        enableSource()
        const cached = {shelves: [
            {id: "saved", title: "Guardadas", library: true,
             items: [{kind: "playlist", remoteId: "mine", title: "Privada", trackCount: 2}]},
            {id: "catalogue", title: "Descubrir", library: false,
             items: [{kind: "playlist", remoteId: "public", title: "Del catálogo", trackCount: 1}]}
        ]}
        app.setPluginHomeRecord(sourceId, {feed: cached})
        compare(app.unifiedLibraryCollections("playlist", sourceId).length, 1, "The old mixed feed contained a saved list")
        const route = itemNamed("catalogueFrom-playlists")
        verify(!!route)
        compare(route.text, "Listas del catálogo")
        verify(!itemNamed("playlistEntry-0"))
        verify(!itemNamed("playlistQuickPlay-0"))
        route.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryCompare(app, "searchOpen", true)
        compare(app.catalogBrowseKind, "playlist")
        compare(app.customPlaylists.length, 0)
        compare(app.favoriteTracks.length, 0)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.searchOpen && app.section === "library")
        verify(!itemNamed("playlistEntry-0"))
    }

    function test_public_source_does_not_offer_private_account_collections() {
        win.width = 960
        win.height = 620
        enableSource()
        app.setLibraryTab("playlists")
        tryVerify(() => !!itemNamed("catalogueFrom-playlists"))
        verify(!itemNamed("pluginPersonalPlaylists"))
        app.setLibraryTab("favorites")
        tryVerify(() => itemNamed("libraryShelf")?.visible)
        verify(!itemNamed("pluginPersonalLikes"))
        compare(app.favoriteTracks.length, 0)
    }

    function test_search_requires_submission_and_local_switch() {
        enableSource()
        openBrowse()
        win.focusSearch()
        const field = itemNamed("railSearchField")
        tryVerify(() => field.activeFocus)
        keyClick(Qt.Key_A)
        tryCompare(app, "trimmedQuery", "a")
        verify(!app.pluginSearching && !app.pluginSearchQuery)
        verify(itemNamed("pluginSelect-" + sourceId).selected)
        keyClick(Qt.Key_Return)
        tryCompare(app, "pluginSearchQuery", "a")
        tryCompare(app, "pluginSearching", false, 8000)
        mouseClick(itemNamed("pluginLocalLibrary"))
        tryVerify(() => !itemNamed("pluginBrowser"))
        compare(app.trimmedQuery, "a")
        compare(app.pluginSearchPluginId, "")
        verify(!app.pluginSearching)
        app.searchQuery = ""
        verify(!itemNamed("pluginBrowser"))
    }

    function test_global_search_includes_all_sources_but_filters_stay_local() {
        enableSource()
        win.focusSearch()
        // Empty global search stays calm (no duplicate plugin home shelves inside Search).
        verify(!itemNamed("pluginHomeItem0-1"))
        const field = itemNamed("railSearchField")
        tryVerify(() => field.activeFocus)
        keyClick(Qt.Key_B)
        tryCompare(app, "trimmedQuery", "b")
        verify(itemNamed("catalogAllSources").selected)
        tryVerify(() => app.catalogQuery === "b", 3000)
        verify(!app.pluginSearching && !app.pluginSearchQuery)
        for (const local of ["artist:Test", "ALBUM:Test", "genre:Test", ">Test"]) {
            app.searchQuery = local
            verify(!itemNamed("pluginBrowser"))
            verify(!itemNamed("pluginSelect-" + sourceId))
            verify(!app.pluginSearching && !app.pluginSearchQuery)
        }
        app.searchQuery = ""
        verify(!itemNamed("pluginHomeItem0-1"))
    }

    function test_retained_feed_and_retry_then_disable() {
        enableSource()
        openBrowse()
        app.setPluginHomeRecord(sourceId, { error: "Sin red" })
        tryVerify(() => !!itemNamed("pluginStale") && !!itemNamed("pluginDiscoveryRetry"))
        const retry = itemNamed("pluginDiscoveryRetry")
        verify(waitForRendering(retry))
        const position = retry.mapToItem(win.contentItem, 0, 0)
        verify(position.x >= 0 && position.x + retry.width <= win.width
               && position.y >= 0 && position.y + retry.height <= win.height,
               "Retry must be inside the visible window, " + JSON.stringify(position))
        mouseClick(retry)
        tryVerify(() => !app.pluginHomeError && !app.pluginHomeLoading, 8000)
        tryVerify(() => !!entry("record"))
        verify(app.setPluginEnabled(sourceId, false))
        tryVerify(() => !itemNamed("pluginBrowser"))
        verify(!entry("record"))
        verify(!app.pluginDetail && !app.pluginHomeSourceId)
        verify(!!itemNamed("sourcesHint"))
    }

    function test_resize_restores_the_same_record() {
        enableSource()
        win.width = 1520
        openBrowse()
        const many = Array.from({ length: 8 }, (_, i) =>
            ({ kind: "album", remoteId: "album-" + i, title: "Disco " + i }))
        app.setPluginHomeRecord(sourceId, { feed: app.normalizePluginHome({ shelves: [
            { id: "more", title: "Más", items: many }
        ] }, sourceId) })
        tryVerify(() => !!entry("album-3") && itemNamed("pluginBrowser").columns === 4)
        entry("album-3").action.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => app.pluginDetail?.remoteId === "album-3" && !app.pluginDetailLoading)
        win.width = 960
        tryVerify(() => itemNamed("pluginBrowser").columns < 4)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !!entry("album-3")?.action.activeFocus)
    }

    function test_home_return_recovers_shelf_and_focus() {
        enableSource()
        win.width = 960
        win.height = 620
        const original = app.pluginHomeFeed.shelves[0]
        const many = Array.from({ length: 16 }, (_, i) => Object.assign({}, original.items[1],
            { remoteId: "album-" + i, title: "Disco " + i }))
        app.setPluginHomeRecord(sourceId, { feed: app.normalizePluginHome({ shelves: [
            original, { id: "more", title: "Más", items: many }, original
        ] }, sourceId) })
        tryVerify(() => !!itemNamed("pluginHomeRail1"))
        const scroll = itemNamed("homeScroll")
        const rail = itemNamed("pluginHomeRail1")
        waitForPolish(win)
        scroll.contentY = 370
        rail.positionViewAtIndex(8, ListView.Beginning)
        tryVerify(() => !!itemNamed("pluginHomeItem1-8"))
        const chosen = itemNamed("pluginHomeItem1-8")
        chosen.forceActiveFocus(Qt.TabFocusReason)
        waitForPolish(win)
        verify(waitForRendering(chosen))
        const y = scroll.contentY
        const x = rail.contentX
        verify(x > 0 && y > 0)
        keyClick(Qt.Key_Return)
        tryVerify(() => app.pluginDetail?.kind === "album" && !app.pluginDetailLoading)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !app.searchOpen && !!itemNamed("pluginHomeRail1"))
        tryVerify(() => !!itemNamed("pluginHomeItem1-8") && itemNamed("pluginHomeItem1-8").activeFocus)
        fuzzyCompare(itemNamed("homeScroll").contentY, y, 1)
        fuzzyCompare(itemNamed("pluginHomeRail1").contentX, x, 1)
        verify(!app.pluginHomeBookmark)
    }
}
