pragma ComponentBehavior: Bound
import QtQuick
import QtTest

FolderCase {
    name: "HomeListening"
    readonly property var app: win.store

    function insideScroll(item) {
        const scroll = itemNamed("homeScroll")
        const p = item.mapToItem(scroll, 0, 0)
        return p.x >= -1 && p.y >= -1 && p.x + item.width <= scroll.width + 1
               && p.y + item.height <= scroll.height + 1
    }

    function shot(label) {
        if (!captureDir) return
        tryVerify(() => !itemNamed("appToast"), 8000)
        waitForPolish(win)
        capture(label)
    }

    function test_empty_plugin_then_two_real_recent_tracks() {
        const path = fixture.createUnifiedLibraryFixture(false)
        if (!path) skip("Requires the local loopback provider fixture")
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        for (const key of ["autoCheckUpdates", "pluginCatalogueOnline", "downloadLyricsOnline",
                           "downloadArtistInformation", "enableDiscordRichPresence"])
            verify(app.setSetting(key, false))
        verify(app.setSetting("reducedMotion", true))
        verify(app.setSetting("theme", "dark"))
        verify(app.setSetting("internetEnabled", true))
        win.width = 1917
        win.height = 1023
        win.requestActivate()
        tryCompare(win, "width", 1917)
        tryCompare(win, "height", 1023)
        tryCompare(app, "trackCount", 0)
        tryVerify(() => !!itemNamed("homeEmpty"))
        const discover = itemNamed("homeDiscoverMusic")
        verify(discover.enabled && insideScroll(discover))
        shot("inicio-vacio")
        mouseClick(discover)
        tryCompare(app, "section", "sources")
        app.go("home")

        verify(app.installPluginPath(path))
        tryCompare(app, "pluginInstalling", false, 10000)
        verify(app.setPluginEnabled("fixture-nube", true))
        tryVerify(() => !!itemNamed("pluginHomeItem0-4")?.enabled, 8000)
        compare(app.trackCount, 0)
        const online = itemNamed("pluginHomeItem0-4")
        verify(insideScroll(online), "A playable provider track should fit above the fold")
        shot("inicio-solo-plugin")
        mouseClick(online)
        tryVerify(() => app.playing && app.currentTrack?.path === "plugin://fixture-nube/first", 8000)
        app.pause()

        const folder = fixture.createHighlightsFixture()
        verify(folder && app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        tryVerify(() => !app.scanning)
        const songs = app.albumTracks(app.albums[0].albumKey)
        compare(songs.length, 2)
        verify(core.command({kind:"set_loop", mode:"all"}))
        verify(core.command({kind:"set_shuffle", enabled:false}))
        app.playTracksList(songs, 0)
        for (let index = 0; index < songs.length; ++index) {
            tryVerify(() => app.currentId === songs[index].id && app.durationMs > 0)
            verify(app.seekTo(app.durationMs * 0.55))
            verify(app.next())
        }
        app.pause()
        tryCompare(app, "paused", true)
        tryVerify(() => app.recentTracks.length === 2, 5000)
        shot("inicio-dos-recientes")
        verify(!itemNamed("homeLead"), "The paused dock must not acquire a second transport on Home")
        verify(!itemNamed("homePlay") && !itemNamed("homeLeadSeek"))
        for (const name of ["homeSongs", "homeAlbums", "homeArtists"])
            verify(!itemNamed(name), "Masthead duplicates the sidebar: " + name)
        const row = itemNamed("homeRecent0")
        const other = itemNamed("homeRecent1")
        verify(row?.enabled && other?.enabled && insideScroll(row) && insideScroll(other),
               "Both same-album history entries are fully actionable without scrolling")
        compare(itemNamed("homeScroll").contentY, 0)
        const expected = app.recentTracks[0].id
        compare(row.track.id, expected)
        mouseClick(row)
        tryCompare(app, "currentId", expected)
        tryCompare(app, "playing", true)
        app.pause()
    }
}
