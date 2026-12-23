pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "ArtistBrowser"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("downloadArtistInformation", false))
        verify(win.store.setSetting("downloadLyricsOnline", false))
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 1400
        win.height = 926
        win.requestActivate()
        tryCompare(win.store, "onboardingOpen", false)
    }

    // Use the real Store against an offline bridge. Even a regression must not
    // send the synthetic artist names to a live integration.
    Component {
        id: offline
        Store {
            property QtObject core: QtObject {
                property var player: ({ trackId: -1 })
                property var queue: []
                property var progress: ({})
                property var settings: ({ autoCheckUpdates: false, downloadArtistInformation: false,
                                          reducedMotion: true, theme: "dark", onboardingVersion: 1 })
                property var library: ({})
                property var jobs: []
                property var syncInfo: ({})
                property var plugins: []
                property var marketplacePlugins: []
                property string bootError: ""
                property bool ready: true
                property string appVersion: "offline"
                property string coreVersion: "offline"
                property bool systemDark: true
                property var requests: []
                property var sourceRequests: []
                signal artistSourceCatalogReady(string artist, string providerId, int generation, int requestId, var payload)
                function setArtistSourceGeneration(generation) {}
                function requestArtistSourceCatalog(artist, providerId, generation) {
                    // Replies are emitted explicitly by the test, never on timers or a real service.
                    const id = sourceRequests.length + 1
                    sourceRequests = sourceRequests.concat([{artist, providerId, generation, id}])
                    return id
                }
                property var plays: []
                property var commands: []
                property var preferenceWrites: []
                readonly property var recommendationExclusions: new Map()
                function recommendationExcluded(kind, provider, target) {
                    return recommendationExclusions.get(JSON.stringify([kind, provider, target])) === true
                }
                function setRecommendationExclusion(kind, provider, target, credit, excluded) {
                    const key = JSON.stringify([kind, provider, target])
                    recommendationExclusions.set(key, excluded)
                    preferenceWrites = preferenceWrites.concat([{kind, provider, target, credit, excluded}])
                    return true
                }
                function toggleSavedArtist(name, providerId, remoteId) {
                    const rows = Array.from(settings.savedArtists || [])
                    const index = rows.findIndex(row => row.providerId === providerId
                        && (providerId ? row.remoteId === remoteId : row.name === name))
                    if (index < 0) rows.push({name, providerId, remoteId})
                    else rows.splice(index, 1)
                    settings = Object.assign({}, settings, {savedArtists: rows})
                    return true
                }
                function requestLyrics(trackId, force) { return trackId }
                function playTracks(ids, index) { plays = plays.concat([{ids, index}]) }
                function command(action) { commands = commands.concat([action]) }
                function requestArtistInfo(name, days) {
                    requests = requests.concat([{name, days}])
                    return requests.length
                }

                signal lyricsResponse(var requestId, var trackId, var kind, var lyrics, var error)
                signal lyricsSaved(var trackId, var savedPath)
                signal localAlignPrepareFinished(var error)
                signal localAlignRemoveFinished(var error)
                signal pluginHomeReady(var pluginId, var result)
                signal pluginHomeFailed(var pluginId, var error)
                signal pluginDetailReady(var pluginId, var kind, var remoteId, var result)
                signal pluginDetailFailed(var pluginId, var kind, var remoteId, var error)
                signal playbackWarning(var message)
                signal artistInfoReady(var artist, var info)
                signal artistInfoFailed(var artist, var error)
                signal autoEqSearchReady(var models)
                signal autoEqSearchFailed(var error)
                signal autoEqProfileReady(var profile)
                signal autoEqProfileFailed(var error)
                signal coverPaletteReady(var artworkPath, var palette)
                signal moodInstallFinished(var analysisJobId, var error)
                signal updateReady(var info)
                signal updateFailed(var error)
                signal marketplaceFailed(var error)
                signal pluginInstalled(var info)
                signal pluginInstallFailed(var error)
                signal pluginSearchReady(var pluginId, var result)
                signal pluginSearchFailed(var pluginId, var error)
                signal pluginDownloadFinished(var result)
                signal pluginDownloadFailed(var error)
                signal pluginImportFinished(var kind, var summary)
                signal pluginImportFailed(var kind, var error)
                signal errorOccurred(var message)
            }
        }
    }

    function test_artist_info_respects_download_permission() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        compare(app.appVersion, "offline")
        const api = app.core
        app.openArtist("Dársena")
        app.loadArtistInfo("Dársena", false)
        compare(app.selectedArtist, "Dársena")
        compare(api.requests.length, 0)
        compare(app.artistInfoLoading, "")

        // Explicit refresh is still available. An older response belongs to
        // its own artist and cannot replace the new selection or its progress.
        app.loadArtistInfo("Dársena", true)
        compare(api.requests[0].days, 0)
        app.openArtist("Sol")
        compare(api.requests.length, 1)
        app.loadArtistInfo("Sol", true)
        compare(api.requests.length, 2)
        api.artistInfoReady("Dársena", {name: "Dársena", biography: "Uno"})
        compare(app.artistInfoFor(app.selectedArtist), null)
        compare(app.artistInfoLoading, "Sol")
        api.artistInfoReady("Sol", {name: "Sol", biography: "Dos"})
        compare(app.artistInfoLoading, "")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Dos")
        app.openArtist("DÁRSENA")
        compare(app.artistInfoFor(app.selectedArtist).biography, "Uno")
        compare(api.requests.length, 2)

        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.openArtist("Sol")
        compare(api.requests.length, 2)
        app.openArtist("Niebla")
        compare(api.requests.length, 2)
        app.loadArtistInfo("Niebla", true)
        compare(api.requests.length, 3)
        compare(api.requests[2].name, "Niebla")
        compare(api.requests[2].days, 0)
    }

    function test_artist_photo_prefetch() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        const api = app.core
        app.prefetchArtistPhotos(["Sol", "Luna"])
        compare(api.requests.length, 0)

        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.prefetchArtistPhotos(["Sol", "Luna", "sol", "Mar"])
        compare(api.requests.length, 2)
        compare(api.requests.map(r => r.name).join(","), "Sol,Luna")
        compare(api.requests[0].days, -1)

        // A new visible window replaces queued work but keeps active lookups.
        app.prefetchArtistPhotos(["Cielo", "Bruma"])
        compare(api.requests.length, 2)
        api.artistInfoReady("Sol", {name: "Sol", imagePath: "C:/sol.jpg"})
        compare(api.requests.length, 3)
        compare(api.requests[2].name, "Cielo")
        api.artistInfoReady("Luna", {name: "Luna", imagePath: "C:/luna.jpg"})
        compare(api.requests.length, 4)
        compare(api.requests[3].name, "Bruma")

        // Cached and failed artists are not looked up again in the same pass.
        app.prefetchArtistPhotos(["Sol", "Luna"])
        api.artistInfoFailed("Bruma", "sin red")
        compare(api.requests.length, 4)
        app.prefetchArtistPhotos(["Bruma"])
        compare(api.requests.length, 4)
        app.clearArtistPrefetchFailures()
        app.prefetchArtistPhotos(["Bruma"])
        compare(api.requests.length, 5)
        api.artistInfoReady("Cielo", {name: "Cielo", imagePath: "C:/cielo.jpg"})
        api.artistInfoReady("Bruma", {name: "Bruma"})
        compare(app.artistInfoFor("Bruma"), null)
        compare(app.artistPrefetchActive, 0)
        app.prefetchArtistPhotos(["Bruma"])
        compare(api.requests.length, 5)
        app.artistPrefetchFailed = {bruma: Date.now() - 1}
        app.prefetchArtistPhotos(["Bruma"])
        compare(api.requests.length, 6)
        api.artistInfoReady("Bruma", {name: "Bruma", imagePath: "C:/bruma.jpg"})
        compare(app.artistInfoFor("Bruma").imagePath, "C:/bruma.jpg")
    }

    Component {
        id: browser
        ArtistsView {
            store: offline.createObject(this)
            property int windowWidth: 1400
            x: windowWidth <= 1000 ? 64 : 216
            y: Theme.titlebarHeight
            z: 90
            width: windowWidth - x
            height: 620 - Theme.footerHeight - y
        }
    }

    function pageWith(names, width = 1400) {
        const page = createTemporaryObject(browser, win.contentItem, {windowWidth: width})
        const app = page.store
        verify(app)
        compare(app.appVersion, "offline")
        app.core.library = {
            artists: names.map(name => ({name, albumCount: 1, trackCount: 1, artworkId: 1})),
            albums: [{albumKey: "a", title: "Mar", artists: ["Sol", "Luna"], albumArtists: ["Sol"]}],
            tracks: [
                {id: 7, albumKey: "a", albumTitle: "Mar", title: "Noche", trackNumber: 2, durationMs: 3400,
                 artists: ["Luna"], albumArtists: ["Sol"]},
                {id: 6, albumKey: "a", albumTitle: "Mar", title: "Día", trackNumber: 1, durationMs: 3200,
                 artists: ["Sol"], albumArtists: ["Sol"]}
            ]
        }
        verify(page && waitForRendering(page))
        return page
    }

    Component {
        id: pageCounter
        ArtistTrackPages { providers: [] }
    }

    function test_catalogue_cap_does_not_advertise_partial_as_complete() {
        const pager = createTemporaryObject(pageCounter, win.contentItem)
        const row = {providerId: "test", media: {remoteId: "A"}}
        const nearlyFull = {tracks: Array.from({length:3999}, (_, i) => ({remoteId:"t"+i}))}
        const last = {coverage:"published", tracks:[{remoteId:"last"}], nextPage:null}
        pager.acceptPage(row, nearlyFull, 1, last)
        compare(pager.record(row).tracks.length, 4000)
        verify(!pager.record(row).incomplete, "The final page fits exactly")
        pager.acceptPage(row, nearlyFull, 1, Object.assign({}, last, {nextPage:2}))
        verify(pager.record(row).incomplete, "An unrequested next page still exists")
        pager.acceptPage(row, nearlyFull, 1, Object.assign({}, last, {tracks:[{remoteId:"last"},{remoteId:"extra"}]}))
        verify(pager.record(row).incomplete, "An entry in this page did not fit")
    }

    function test_editorial_reader_requires_matching_article_and_source() {
        const page = pageWith(["Sol", "Luna"])
        const app = page.store
        app.openArtist("Sol")
        const id = "a4452210-ef49-42ad-adeb-ace32d164400"
        const data = {name:"Sol", biography:"Primero.\r\n\r\nDespués.", musicbrainzId:id,
            url:"https://musicbrainz.org/artist/" + id,
            biographySource:"https://es.wikipedia.org/wiki/Prueba"}
        app.core.artistInfoReady("Sol", Object.assign({}, data, {biographySource:""}))
        verify(!visibleItem(i => i.objectName === "artistHeroBio", page),
               "An unverified record isn't editorial copy")
        app.core.artistInfoReady("Sol", data)
        tryVerify(() => !!visibleItem(i => i.objectName === "artistHeroBio", page))
        compare(part(page, "artistHeroBio").text, "Primero.\n\nDespués.")
        compare(part(page, "artistBioTitle").text, "Biografía")
        verify(part(page, "artistBioCredit").text.includes("Wikipedia"))
        verify(!visibleItem(i => i.objectName === "artistBioToggle", page),
               "A short, complete entry does not need a disclosure")
        compare(app.core.requests.length, 0)
    }

    function test_biography_expands_in_place_without_changing_source_or_request() {
        const page = pageWith(["Sol", "Luna"], 960)
        const app = page.store
        const api = app.core
        api.settings = Object.assign({}, api.settings, {internetEnabled:true})
        api.plugins = [{enabled:true, manifest:{id:"nube", name:"Nube", capabilities:["search","stream"]}}]
        app.go("artists")
        app.openArtist("Sol")
        tryVerify(() => api.sourceRequests.some(r => r.artist === "Sol"))
        const request = api.sourceRequests.find(r => r.artist === "Sol")
        const description = "Primera etapa. ".repeat(17).trim() + "\n\n"
                          + "Segunda etapa: <Mar> & Sol. ".repeat(13).trim()
        api.artistSourceCatalogReady("Sol", "nube", request.generation, request.id, {
            providerId:"nube", remoteArtistId:"sol-A", status:"fresh", evidence:"releases",
            detail:{artist:{name:"Sol", remoteId:"sol-A"}, description, albums:[],
                    tracks:[], playlists:[], similarArtists:[]},
            coverage:"popular", incomplete:true, nextPage:null, localTrackIds:{}
        })
        const body = part(page, "artistHeroBio")
        compare(body.text, description, "Keep both source paragraphs and literal punctuation")
        compare(part(page, "artistBioTitle").text, "Descripción de la fuente")
        compare(part(page, "artistBioCredit").text, "Nube")
        const toggle = part(page, "artistBioToggle")
        const scroll = part(page, "artistDetails")
        function clickToggle() {
            const y = toggle.mapToItem(scroll.contentItem, 0, 0).y
            scroll.contentY = Math.max(scroll.originY, Math.min(
                scroll.originY + scroll.contentHeight - scroll.height, y - scroll.height / 2))
            waitForPolish(win)
            const center = toggle.mapToItem(scroll, toggle.width / 2, toggle.height / 2)
            verify(center.y >= 0 && center.y < scroll.height, "Disclosure remains reachable")
            const priorY = toggle.mapToItem(scroll, 0, 0).y
            mouseClick(toggle)
            waitForPolish(win)
            fuzzyCompare(toggle.mapToItem(scroll, 0, 0).y, priorY, 2,
                         "Expanding prose must not send the reader down the page")
        }
        compare(toggle.text, "Leer más")
        const compactHeight = body.height
        const before = [app.artistSourceGeneration, api.sourceRequests.length, api.requests.length]
        clickToggle()
        tryCompare(toggle, "text", "Leer menos")
        tryVerify(() => body.height > compactHeight && !body.truncated)
        compare(body.textFormat, Text.PlainText)
        compare(body.text, description)
        verify(!visibleItem(i => typeof i.text === "string" && i.text.includes("Sin biografía verificada"), page),
               "The catalogue supplied this artist's biography")
        clickToggle()
        tryCompare(toggle, "text", "Leer más")
        tryCompare(body, "height", compactHeight)
        compare([app.artistSourceGeneration, api.sourceRequests.length, api.requests.length], before)
        compare(page.onlineSources[0].media.remoteId, "sol-A")
        compare(app.selectedArtist, "Sol")
        verify(!app.searchOpen)
        clickToggle()
        tryCompare(toggle, "text", "Leer menos")
        app.openArtist("Luna")
        verify(!visibleItem(i => i.text === description, page), "Don't retain the previous artist's prose")
        app.openArtist("Sol")
        compare(page.bioExpanded, false, "A new visit starts collapsed")
    }

    function test_provider_credit_with_local_namesake_does_not_open_or_decorate_it() {
        const page = pageWith(["Sol", "Luna"])
        const app = page.store
        app.core.plugins = [{enabled:true, manifest:{id:"fixture", name:"Fixture", capabilities:["search"]}}]
        app.openArtist("Luna")
        // A clicked provider credit is exact about its *remote* identity only.
        const cover = String(musicFolder) + "/unverified-portrait.png"
        verify(!app.openUnifiedArtist("Sol", "fixture", "Sol-another-artist", cover, true))
        compare(app.selectedArtist, "Luna")
        compare(app.pluginArtistPhotoFor("Sol"), "")
    }

    function test_progressive_catalog_rejects_late_A_after_A_B_A_and_after_going_offline() {
        const page = pageWith(["Sol", "Luna"])
        const app = page.store
        const api = app.core
        api.settings = Object.assign({}, api.settings, {internetEnabled: true})
        api.plugins = ["fast", "held"].map(id => ({enabled: true,
            manifest: {id, name: id, capabilities: ["search", "stream"]}}))
        app.go("artists")
        const requests = (name, gen) => api.sourceRequests.filter(r => r.artist === name && r.generation === gen)
        function reply(r, key, status = "fresh") {
            const resolved = status === "fresh"
            api.artistSourceCatalogReady(r.artist, r.providerId, r.generation, r.id, {
                providerId: r.providerId, remoteArtistId: resolved ? key : "", status,
                evidence: resolved ? "releases" : "",
                detail: resolved ? {artist: {name: r.artist, remoteId: key},
                    tracks: [{title: key, remoteId: "song-" + key, artists:[r.artist]}],
                    albums: [], playlists: [], similarArtists: []} : null,
                coverage: "popular", incomplete: true, nextPage: null, localTrackIds: {}
            })
        }
        // Both providers are held. Opening the artist must already paint the local record.
        app.openArtist("Sol")
        compare(page.songs.main[0].id, 6)
        const first = app.artistSourceGeneration
        tryVerify(() => requests("Sol", first).length === 2)
        app.openArtist("Luna")
        const middle = app.artistSourceGeneration
        tryVerify(() => requests("Luna", middle).length === 2)
        app.openArtist("Sol")
        const last = app.artistSourceGeneration
        verify(last !== first && last !== middle)
        tryVerify(() => requests("Sol", last).length === 2)
        const current = requests("Sol", last)
        const fast = current.find(r => r.providerId === "fast")
        const held = current.find(r => r.providerId === "held")
        verify(!!fast && !!held)
        // Deliver out of order; a provider from Sol's first visit must never bind to its third.
        for (const r of requests("Sol", first).concat(requests("Luna", middle))) reply(r, "wrong")
        compare(page.onlineSources.length, 0)
        reply(fast, "current")
        tryVerify(() => page.onlineSongs.some(row => row.media.remoteId === "song-current"))
        compare(page.onlineSources.length, 1, "The slower provider must not delay the faster result")
        verify(!page.onlineSongs.some(row => row.media.remoteId === "song-wrong"))
        reply(held, "", "unavailable")
        compare(page.onlineSources.length, 1, "One failed provider must not remove the healthy one")
        compare(page.songs.main[0].id, 6)
        api.settings = Object.assign({}, api.settings, {internetEnabled: false})
        tryVerify(() => !app.internetEnabled)
        reply(held, "after-disconnect")
        verify(!page.onlineSongs.some(row => row.media.remoteId === "song-after-disconnect"))
        compare(page.verifiedArtistArtwork, "")
        compare(api.plays.length, 0)
        compare(api.preferenceWrites.length, 0)
    }

    Component {
        id: remoteProfile
        PluginBrowser {
            store: offline.createObject(this)
            source: ({id: store.pluginSearchPluginId})
            capabilities: ["search"]
            busy: false
            z: 90
            x: 216; y: Theme.titlebarHeight
            width: 1184; height: 560
        }
    }

    Component {
        id: cancellableArtistPages
        ArtistTrackPages {
            id: pages
            autoFirstPage: false
            providers: []
            property QtObject core: QtObject {
                property var requests: []
                property var cancelled: []
                signal pluginArtistTracksReady(string request, string provider, string artist, int page,
                                               var result, string error)
                function requestPluginArtistTracks(provider, artist, page, generation) {
                    const token = requests.length + 1
                    requests = requests.concat([{token, provider, artist, page, generation}])
                    return String(token)
                }
                function cancelArtistBrowse(token) { cancelled = cancelled.concat([token]) }
            }
        }
    }

    function test_artist_pages_release_only_their_own_requests_on_A_B_A() {
        const view = createTemporaryObject(cancellableArtistPages, win.contentItem)
        verify(!!view)
        const make = id => ({providerId: "fixture", media: {remoteId:id},
                             source: {capabilities:["artist_tracks"]}})
        const a = make("A"), b = make("B")
        view.generation = 10
        view.providers = [a]
        view.more(a)
        view.providers = [b]
        view.more(b)
        view.generation = 11
        view.providers = [a]
        view.more(a)
        const api = view.core
        compare(api.requests.map(r => r.generation), [10, 10, 11])
        compare(api.cancelled, [1, 2])
        const reply = title => ({tracks:[{remoteId:title}], coverage:"published", incomplete:false})
        api.pluginArtistTracksReady("1", "fixture", "A", 0, reply("obsolete"), "")
        verify(view.record(a).loading)
        api.pluginArtistTracksReady("3", "fixture", "A", 0, reply("current"), "")
        compare(view.record(a).tracks.map(t => t.remoteId), ["current"])
        view.providers = []
        compare(api.cancelled, [1, 2], "do not cancel completed work")
    }

    function test_local_artist_dislike_is_independent_of_save_and_play() {
        const page = pageWith(["Sol", "Luna"])
        const app = page.store
        const tile = visibleItem(i => i.objectName.startsWith("artistTile-") && i.text === "Sol", page)
        verify(tile)
        mouseClick(tile)
        tryCompare(page, "artist", "Sol")
        const dislike = part(page, "artistDislike")
        const save = part(page, "artistSave")
        const play = part(page, "artistPlay")
        compare(dislike.text, "No me gusta")
        compare(dislike.activeFocusOnTab, false)
        compare(dislike.focusPolicy, Qt.NoFocus)
        compare(dislike.disliked, false)
        verify(waitForRendering(save))
        mouseClick(save)
        tryCompare(save, "filledIcon", true)
        mouseClick(dislike)
        tryCompare(dislike, "disliked", true)
        compare(app.core.preferenceWrites[0],
                {kind: "artist", provider: "", target: "Sol", credit: "Sol", excluded: true})
        verify(save.filledIcon && play.enabled)
        verify(!app.isArtistDisliked("Luna", "", "") && !app.isArtistDisliked("Sol", "one", "Ab2"))
        mouseClick(dislike)
        tryCompare(dislike, "disliked", false)
        verify(save.filledIcon)
        compare(app.core.preferenceWrites.length, 2)
        compare(app.core.preferenceWrites[1].excluded, false)
    }

    function test_remote_artist_dislike_preserves_provider_and_case() {
        const page = createTemporaryObject(remoteProfile, win.contentItem)
        verify(page)
        const app = page.store
        const show = (provider, remoteId, kind = "artist") => {
            app.pluginSearchPluginId = provider
            app.pluginDetail = {kind, requestKind: kind, remoteId, title: "Sol", tracks: [], albums: []}
        }
        show("one", "Ab2")
        app.pluginDetailLoading = true
        verify(!visibleItem(i => i.objectName === "pluginArtistDislike", page))
        app.pluginDetailLoading = false
        tryVerify(() => !!visibleItem(i => i.objectName === "pluginArtistDislike", page))
        const dislike = part(page, "pluginArtistDislike")
        const save = part(page, "pluginArtistSave")
        compare(dislike.activeFocusOnTab, false)
        compare(dislike.focusPolicy, Qt.NoFocus)
        verify(waitForRendering(save))
        mouseClick(save)
        tryCompare(save, "saved", true)
        mouseClick(dislike)
        tryCompare(dislike, "disliked", true)
        compare(app.core.preferenceWrites[0],
                {kind: "artist", provider: "one", target: "Ab2", credit: "Sol", excluded: true})
        verify(save.saved && !app.isArtistDisliked("Sol", "", ""))

        show("two", "Ab2")
        tryCompare(dislike, "disliked", false)
        show("one", "ab2")
        tryCompare(dislike, "disliked", false)
        mousePress(dislike)
        show("two", "Ab2")
        mouseRelease(dislike)
        compare(app.core.preferenceWrites.length, 1)

        show("one", "Ab2")
        tryCompare(dislike, "disliked", true)
        mouseClick(dislike)
        tryCompare(dislike, "disliked", false)
        verify(save.saved)
        compare(app.core.preferenceWrites.length, 2)
        compare(app.core.preferenceWrites[1].excluded, false)
        show("one", "Ab2", "album")
        verify(!dislike.visible)
    }

    function test_index_distinguishes_local_credits_and_unproven_source_bookmarks() {
        const page = pageWith(["Sol", "Sól", "Absa G.", "Absa G", "el cuarteto de nos", "El Cuarteto de Nos", "Merida"])
        const app = page.store
        compare(app.findLocalArtistMatch("Mérida"), "Merida")
        compare(app.findLocalArtistMatch("Absa G"), "Absa G")
        compare(app.findLocalArtistMatch("Absa G.."), "Absa G.")
        app.core.settings = Object.assign({}, app.core.settings, {
            savedArtists: [{ name: "Mérida", providerId: "ytm-bridge", remoteId: "UC-merida" }]
        })
        const entries = Array.from({length:page.artistCount}, (_, index) => page.entryAt(index))
        const local = entries.filter(row => row.local === true)
        for (const name of ["Sol", "Sól", "Absa G.", "Absa G", "Merida"])
            verify(local.some(row => row.name === name), "A search alias must not remove the local credit: " + name)
        verify(local.some(row => row.name.toLowerCase() === "el cuarteto de nos"))
        const remote = entries.filter(row => row.local === false)
        compare(remote.length, 1)
        compare(remote[0].name, "Mérida")
        compare(remote[0].source.id, "ytm-bridge")
        compare(remote[0].remoteId, "UC-merida")
        compare(page.savedCount, 1)
    }

    function test_native_artist_projection_updates_same_count_and_keeps_source_ids_exact() {
        const page = pageWith(["Sol", "Mar"])
        const api = page.store.core
        api.settings = Object.assign({}, api.settings, {
            internetEnabled:false, hiddenArtists:["  mAR  "],
            savedArtists:[{name:"Sol",providerId:"one",remoteId:"Ab"},
                          {name:"Sol",providerId:"one",remoteId:"ab"},
                          {name:"Sol",providerId:"Two",remoteId:"Ab"},
                          {name:"Missing",providerId:"",remoteId:""}]
        })
        compare(page.artistCount, 4)
        compare(page.entryAt(0).name, "Sol")
        compare(page.entryAt(1).remoteId, "Ab")
        compare(page.entryAt(2).remoteId, "ab")
        compare(page.entryAt(3).source.id, "Two")
        page.providerFilter = page.savedFilter
        compare(page.artistCount, 4)
        compare(page.entryAt(3).local, true)
        compare(page.entryAt(3).trackCount, 0)
        page.providerFilter = page.hiddenFilter
        compare(page.artistCount, 1)
        compare(page.entryAt(0).hidden, true)
        compare(page.entryAt(0).name, "Mar")
        page.providerFilter = ""
        api.library = Object.assign({}, api.library, {artists:[{name:"Luz"},{name:"Mar"}]})
        compare(page.artistCount, 4)
        tryCompare(part(page, "artistTile-0"), "text", "Luz")
        compare(api.sourceRequests.length, 0)
    }

    function test_artist_track_cover_fallback_priority_and_cache_invalidation() {
        const page = pageWith(["Owner", "Lead", "Guest"])
        const api = page.store.core
        const album = {albumKey:"a", title:"A", albumArtists:["Owner"], artworkId:"qrc:/album.png"}
        const guest = {id:1, albumKey:"a", artists:["Owner","Lead","Guest"], artworkId:"qrc:/guest.png"}
        const lead = {id:2, albumKey:"a", artists:["Lead"], artworkId:"qrc:/lead.png"}
        api.library = Object.assign({}, api.library, {albums:[album], tracks:[guest, lead]})
        compare(page.localCover("Owner"), "qrc:/album.png", "Album owner wins over all track covers")
        compare(page.localCover("Lead"), "qrc:/lead.png", "A later lead beats the earlier guest credit")
        compare(page.localCover("Guest"), "qrc:/guest.png")
        api.library = Object.assign({}, api.library, {tracks:[Object.assign({}, guest, {artworkId:""})]})
        compare(page.localCover("Lead"), "qrc:/album.png", "A new generation cannot reuse stale track art")
        compare(page.localCover("Guest"), "qrc:/album.png", "Track without art may borrow its exact album sleeve")
    }

    function test_native_artist_whitespace_matches_store_without_normalizing_credits() {
        const names = ["\ufeffSol", "\u0085Mar", "Lu\ufeffz", "Ola"]
        const page = pageWith(names)
        const app = page.store
        app.core.settings = Object.assign({}, app.core.settings, {hiddenArtists:["Sol", "Mar", "\ufeffOla"]})
        page.providerFilter = page.hiddenFilter
        const expected = names.filter(name => app.isArtistHidden(name))
        verify(expected.includes("\ufeffSol") && expected.includes("Ola"))
        compare(Array.from({length:page.artistCount}, (_, i) => page.entryAt(i).name), expected)
        app.selectedArtist = "\ufeffOla\ufeff"
        compare(page.artist, "Ola")
        app.selectedArtist = "Luz"
        compare(page.artist, "", "An embedded BOM is part of the indexed credit")
        app.selectedArtist = "Sol"
        compare(page.artist, "", "Do not trim the indexed side of an exact local lookup")
    }

    function test_artist_library_uses_indexed_identity_not_the_search_key() {
        const page = pageWith(["Sol", "Sól", "山海"])
        const app = page.store
        compare(app.normalizeSearchText("Sol"), app.normalizeSearchText("Sól"))
        compare(app.normalizeSearchText("山海"), "")
        for (const filter of ["", "local"]) {
            const rows = app.unifiedLibraryCollections("artist", filter)
            compare(rows.length, app.artistCount)
            compare(rows.map(row => row.name).join("|"), "Sol|Sól|山海")
            verify(rows.every(row => row.local))
        }
        compare(page.artistCount, app.artistCount)
        app.openArtist("Sol")
        tryCompare(page, "artist", "Sol")
        verify(!visibleItem(i => i.objectName === "artistIndex", page))
    }

    function test_paused_portrait_permission_drops_waiting_requests() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        const api = app.core
        for (const key of ["internetEnabled", "downloadArtistInformation"]) {
            api.settings = Object.assign({}, api.settings, {internetEnabled: true, downloadArtistInformation: true})
            const before = api.requests.length
            const a = "a" + key, b = "b" + key, c = "c" + key
            app.prefetchArtistPhotos([a, b, c])
            compare(api.requests.length, before + 2)
            api.settings = Object.assign({}, api.settings, {[key]: false})
            api.artistInfoReady(a, {name: a, biography: "test"})
            api.artistInfoReady(b, {name: b, biography: "test"})
            compare(api.requests.length, before + 2)
            compare(app.artistPrefetchQueue.length, 0)
            compare(Object.keys(app.artistPrefetchPending).length, 0)
        }
    }

    function test_selected_local_artist_loads_only_its_verified_portrait() {
        const page = pageWith(["Sol", "Luna", "Mar"])
        const app = page.store, api = app.core
        const path = shell.localFolderPath(emptyFolder) + "/Retrato seleccionado.png"
        saveSyntheticCover(path)
        verify(!app.selectedArtist)
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.openArtist("Luna")
        tryCompare(page, "artist", "Luna")
        tryVerify(() => api.requests.length === 1)
        compare(api.requests[0].name, "Luna")
        compare(api.requests[0].days, -1)

        // A late lookup for a different credit must never fill this portrait.
        api.artistInfoReady("Sol", {name: "Sol", imagePath: path})
        const face = part(page, "artistHeroPortrait")
        compare(face.photo, "")
        api.artistInfoReady("Luna", {name: " Luna ", imagePath: path})
        tryCompare(face, "hasPhoto", true)
        compare(api.requests.length, 1)

        app.openArtist("Sol")
        tryCompare(part(page, "artistHeroPortrait"), "hasPhoto", true)
        app.openArtist("Luna")
        tryCompare(part(page, "artistHeroPortrait"), "hasPhoto", true)
        wait(240) // The selected-artist debounce must not refetch a cached photo.
        compare(api.requests.length, 1)

        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: false})
        app.openArtist("Mar")
        wait(240)
        compare(api.requests.length, 1)
        compare(part(page, "artistHeroPortrait").photo, "")
    }

    function test_portrait_miss_does_not_turn_a_biography_into_a_permanent_hit() {
        const app = createTemporaryObject(offline, null)
        verify(app)
        const api = app.core
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        app.prefetchArtistPhotos(["Luna"])
        compare(api.requests.length, 1)
        api.artistInfoReady("Luna", {name: "Luna", biography: "Ficha sin retrato"})
        compare(app.artistInfoFor("Luna").biography, "Ficha sin retrato")

        app.prefetchArtistPhotos(["Luna"])
        compare(api.requests.length, 1)
        app.artistPrefetchFailed = {luna: Date.now() - 1}
        app.prefetchArtistPhotos(["Luna", " LUNA "])
        compare(api.requests.length, 2)
        api.artistInfoReady("Luna", {name: "Luna", imagePath: "C:/retratos/luna.png"})
        app.prefetchArtistPhotos(["Luna"])
        compare(api.requests.length, 2)
    }

    function test_visible_artist_grid_submits_a_bounded_window() {
        const names = Array.from({length: 100}, (_, i) => "Artist " + i.toString().padStart(2, "0"))
        const page = pageWith(names)
        const app = page.store, api = app.core
        app.section = "artists"
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true, internetEnabled: true})
        tryVerify(() => api.requests.length === 2)
        const pending = Object.keys(app.artistPrefetchPending)
        verify(pending.length >= 2 && pending.length <= 20)
        verify(pending.indexOf("artist 99") === -1, "An off-screen artist must not be queued")
        const details = part(page, "artistDetails")
        details.positionViewAtEnd()
        tryVerify(() => Object.keys(app.artistPrefetchPending).indexOf("artist 99") !== -1)
        compare(api.requests.length, 2, "Scrolling must not exceed store concurrency")
    }

    function test_guest_credit_and_immediate_portrait_do_not_fetch() {
        const page = pageWith(["Sol", "Invitada", "Otra persona"], 960)
        const art = shell.localFolderPath(musicFolder) + "/Crédito #1 100%.png"
        const ownArt = String(musicFolder) + "/Disco%20Sol.png"
        saveSyntheticCover(art)
        saveSyntheticCover(shell.localFolderPath(musicFolder) + "/Disco Sol.png")
        const app = page.store
        const api = app.core
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: false})
        api.library = {
            artists: [{name: "Sol", albumCount: 1, trackCount: 2},
                      {name: "Invitada", albumCount: 1, trackCount: 1},
                      {name: "Otra persona", albumCount: 0, trackCount: 0}],
            albums: [{albumKey: "a", title: "Disco de Sol", artworkId: ownArt,
                      artists: ["Sol", "Invitada"], albumArtists: ["Sol"]}],
            tracks: [{id: 1, albumKey: "a", title: "Pulso de prueba", artworkId: art,
                      artists: ["Sol", "Invitada"], albumArtists: ["Sol"]},
                     {id: 2, albumKey: "a", title: "Otra canción",
                      artists: ["Sol"], albumArtists: ["Sol"]}]
        }
        const tile = visibleItem(i => i.objectName.startsWith("artistTile-") && i.text === "Invitada", page)
        verify(tile)
        const tilePhoto = part(tile, "artistTilePortrait")
        tryCompare(tilePhoto, "hasSleeve", true)
        verify(tilePhoto.Accessible.description.includes("no un retrato"))
        const another = visibleItem(i => i.objectName.startsWith("artistTile-") && i.text === "Otra persona", page)
        verify(another)
        compare(part(another, "artistTilePortrait").libraryArtwork, "")
        app.openArtist("Invitada")
        compare(page.artist, "Invitada")
        verify(!visibleItem(i => i.objectName === "artistIndex", page))
        compare(page.albumGroups.main.length, 0)
        compare(page.summary, "1 participación")
        compare(page.songs.guest.map(row => row.title).join(","), "Pulso de prueba")
        compare(page.songs.main.length, 0)
        const face = part(page, "artistHeroPortrait")
        compare(face.photo, "")
        compare(face.libraryArtwork, art)
        tryCompare(face, "hasSleeve", true)
        verify(!visibleItem(i => i.objectName === "artistPortraitInitial", face))
        wait(320) // Past the portrait prefetch timer.
        compare(api.requests.length, 0)
        app.openArtist("Sol")
        compare(part(page, "artistHeroPortrait").libraryArtwork, ownArt)
        compare(page.albumGroups.main.length, 1)
        compare(api.requests.length, 0)
    }

    function test_already_rendered_sleeve_and_portrait_survive_detail_and_return() {
        const page = pageWith(["Sol", "Luna"], 1917)
        const app = page.store
        const art = shell.localFolderPath(emptyFolder) + "/Portada de vuelta.png"
        const photo = shell.localFolderPath(emptyFolder) + "/Retrato de vuelta.png"
        saveSyntheticCover(art)
        saveSyntheticCover(photo)
        const library = app.core.library
        app.core.library = Object.assign({}, library, {albums: [
            {albumKey: "a", title: "Mar", albumArtists: ["Sol"], artworkId: art}
        ]})
        app.core.artistInfoReady("Luna", {name: "Luna", imagePath: photo})
        const sol = part(part(page, "artistTile-0"), "artistTilePortrait")
        const luna = part(part(page, "artistTile-1"), "artistTilePortrait")
        tryCompare(sol, "hasSleeve", true)
        tryCompare(luna, "hasPhoto", true)

        app.openArtist("Sol")
        compare(page.artist, "Sol")
        verify(!sol.visible && !luna.visible)
        compare(sol.hasSleeve, true)
        compare(luna.hasPhoto, true)
        waitForPolish(win)
        const backBtn = part(page, "artistBack")
        mouseClick(backBtn, backBtn.width / 2, backBtn.height / 2)
        compare(page.artist, "")
        compare(part(part(page, "artistTile-0"), "artistTilePortrait"), sol)
        compare(part(part(page, "artistTile-1"), "artistTilePortrait"), luna)
        compare(sol.hasSleeve, true)
        compare(luna.hasPhoto, true)
        verify(!visibleItem(i => i.objectName === "artistPortraitInitial", sol))
        verify(!visibleItem(i => i.objectName === "artistPortraitInitial", luna))
        page.visible = false
        page.visible = true
        compare(sol.hasSleeve, true, "Leaving the section keeps the seen cover warm")
        compare(luna.hasPhoto, true, "Leaving the section keeps the seen portrait warm")

        // React to a changed library, rather than remembering a stale image.
        app.core.library = Object.assign({}, library, {albums: []})
        tryCompare(sol, "hasSleeve", false)
        compare(app.core.requests.length, 0)
    }

    function test_provider_portrait_never_inherits_homonym_artwork() {
        const page = pageWith(["Sol"], 960)
        const app = page.store
        const cover = String(musicFolder) + "/imagen-sintetica.png"
        app.core.settings = Object.assign({}, app.core.settings, {internetEnabled:false})
        app.core.plugins = ["first", "second"].map(id => ({enabled:true,
            manifest:{id, name:id, capabilities:["search"]}}))
        for (const id of ["first", "second"])
            app.setPluginHomeRecord(id, {feed:{shelves:[{items:[{kind:"artist", name:"Sol", remoteId:"same-id",
                artworkUrl: id === "first" ? cover : ""}]}]}})
        const entry = {local:false, name:"Sol", remoteId:"same-id", artworkUrl:cover}
        compare(page.providerPortrait(Object.assign({}, entry, {source:{id:"first"}})), cover)
        compare(page.providerPortrait(Object.assign({}, entry, {source:{id:"second"}})), "")
        compare(page.providerPortrait(Object.assign({}, entry, {source:{id:"first"}, remoteId:"other"})), "")
        compare(page.providerPortrait(Object.assign({}, entry, {source:{id:"first"}, local:true})), "")
        const remote = "https://img.example.invalid/fixture-only"
        app.setPluginHomeRecord("first", {feed:{shelves:[{items:[{kind:"artist",
            remoteId:"same-id", artworkUrl:remote}]}]}})
        compare(page.providerPortrait(Object.assign({}, entry, {source:{id:"first"}, artworkUrl:remote})), "",
                "Retained home artwork cannot start a remote image request offline")
        compare(app.core.requests.length, 0)
    }

    function part(page, name) {
        const item = visibleItem(i => i.objectName === name, page)
        verify(item !== null, name)
        return item
    }

    function test_index_keyboard_and_credits() {
        const page = pageWith(["Sol", "Luna", "8 bits", "Árbol", "Dársena", "Cielo", "Bruma"])
        verify(!visibleItem(i => i.objectName === "artistIndex", page))
        mouseClick(part(page, "artistTile-0"))
        tryCompare(page, "artist", "Sol")
        verify(!visibleItem(i => i.objectName === "artistIndex", page))
        compare(part(page, "artistDetails").width, page.width)
        const back = part(page, "artistBack")
        back.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.artist, "")

        const moon = part(page, "artistTile-1")
        moon.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.artist, "Luna")
        waitForPolish(win)
        const backAgain = part(page, "artistBack")
        backAgain.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(page.artist, "")
        compare(page.store.core.requests.length, 0)
    }

    function test_grid_data() {
        return [
            {tag: "wide", w: 1400, columns: 7, edge: 188},
            {tag: "compact", w: 960, columns: 5, edge: 188},
            {tag: "narrow-pane", w: 1001, columns: 4, edge: 144}
        ]
    }

    function test_grid(data) {
        const page = pageWith(["Sol", "Luna"], data.w)
        const details = part(page, "artistDetails")
        compare(details.columns, data.columns)
        compare(details.count, 1)
        verify(!visibleItem(i => i.objectName === "artistIndex", page))
        compare(part(page, "artistOverviewTitle").text, "Artistas")
        mouseClick(part(page, "artistTile-0"))
        compare(page.artist, "Sol")
        const portrait = part(page, "artistHeroPortrait")
        compare(portrait.width, data.edge)
        compare(portrait.initial, "S")
        compare(portrait.photo, "")
        compare(page.store.core.plays.length, 0)
        const play = part(page, "artistPlay")
        const shuffle = part(page, "artistShuffle")
        verify(shuffle.mapToItem(page, shuffle.width, 0).x <= page.width)
        compare(play.height, 44)
        waitForPolish(win)
        verify(part(page, "artistDetails").atYBeginning)
        const pos = play.mapToItem(page, 0, 0)
        verify(pos.y >= 0 && pos.y + play.height < page.height)
        mouseClick(play)
        compare(page.store.core.plays.length, 1)
        shuffle.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.store.core.plays.length, 2)
        compare(page.store.core.commands[0].kind, "set_shuffle")
        mouseClick(part(page, "artistBack"))
        compare(page.artist, "")
        tryVerify(() => !!visibleItem(i => i.objectName === "artistTile-1", page))
        const moon = part(page, "artistTile-1")
        moon.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.artist, "Luna")
        compare(page.store.core.requests.length, 0)
    }

    function test_rapid_navigation() {
        const page = pageWith(["Sol", "Luna", "Mar", "Un nombre de artista que ocupa varias líneas"])
        page.store.openArtist("Sol")
        const details = part(page, "artistDetails")
        const title = part(page, "artistHeroName")
        const previousMotion = Theme.motion
        try {
            Theme.motion = true
            for (const name of ["Sol", "Luna", "Mar", "Sol"]) {
                page.store.openArtist(name)
                waitForPolish(win)
                compare(title.text, name)
                verify(details.atYBeginning)
            }
            tryCompare(title, "opacity", 1)
            page.windowWidth = 1001
            page.store.openArtist("Un nombre de artista que ocupa varias líneas")
            Theme.motion = false
            waitForPolish(win)
            compare(title.opacity, 1)
            verify(details.atYBeginning)
            page.store.openArtist("Sol")
            waitForPolish(win)
            verify(details.atYBeginning)
            compare(page.store.core.requests.length, 0)
        } finally {
            Theme.motion = previousMotion
        }
    }

    Component {
        id: profilePanel
        Flickable {
            id: pane
            required property var app
            width: 720; height: 400; z: 500
            clip: true
            contentHeight: profile.height
            ArtistProfile {
                id: profile
                objectName: "testProfile"
                width: parent.width
                nowPlaying: true
                store: pane.app; viewport: pane
                artist: "Rupatrupa"
                info: store.artistInfoFor(artist)
                onChoose: name => store.openArtist(name)
            }
        }
    }

    function test_profile_provenance_and_compact_layout() {
        const app = createTemporaryObject(offline, null)
        const api = app.core
        api.library = {
            artists: [{name: "Rupatrupa", albumCount: 1, trackCount: 2}, {name: "Sol"}],
            albums: [{albumKey: "mar", title: "Mar", artists: ["Rupatrupa"]}]
        }
        const pane = createTemporaryObject(profilePanel, win.contentItem, {app})
        verify(pane)
        const page = part(pane, "testProfile")
        const bio = part(pane, "nowArtistBiography")
        const portrait = part(pane, "profilePortrait")
        // This is what the stale, mismatched pre-v5 cache entry looked like.
        api.artistInfoReady("Rupatrupa", {biography: "Artistas del Gremio", url: "file:///never",
            imageUrl: "https://example.invalid/never-fetch"})
        compare(page.biography, "")
        compare(page.profile, "")
        compare(portrait.photo, "")
        verify(!bio.text.includes("Gremio"))
        compare(part(pane, "profileAlbums-0").text, "Mar")
        compare(page.counts, "1 álbum   2 canciones en tu biblioteca")
        const id = "a4452210-ef49-42ad-adeb-ace32d164400"
        const data = {musicbrainzId: id, url: "https://musicbrainz.org/artist/" + id,
            biography: "Ficha sintética.", biographySource: "https://es.wikipedia.org/wiki/Prueba",
            similarArtists: [{name: "Sol"}, {name: "Bruma", url: "https://www.deezer.com/artist/12"},
                {name: "Niebla", url: "https://www.deezer.com.ejemplo.invalid/artist/12"},
                {name: "Orquesta de los músicos de la isla de las flores"}, {name: "Sur"}, {name: "Norte"}],
            collaborators: [{name: "Invitada", url: "https://musicbrainz.org/artist/" + id}]}
        api.artistInfoReady("Rupatrupa", data)
        compare(bio.text, data.biography)
        compare(page.profile, data.url)
        compare(part(pane, "artistWiki").address, data.biographySource)
        verify(part(pane, "profileSimilar-1").enabled)
        verify(!part(pane, "profileSimilar-2").enabled)
        compare(part(pane, "profileCollaborators-0").text, "Invitada")
        waitForPolish(win)
        const first = part(pane, "profileSimilar-0")
        const last = part(pane, "profileSimilar-5")
        compare(first.y, last.y)
        pane.width = 380
        waitForPolish(win)
        verify(first.y < last.y)
        verify(last.mapToItem(pane, last.width, 0).x <= pane.width)
        const guest = part(pane, "profileCollaborators-0")
        guest.forceActiveFocus(Qt.TabFocusReason)
        tryVerify(() => guest.mapToItem(pane, 0, guest.height).y <= pane.height)
        first.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(app.selectedArtist, "Sol")
        compare(api.requests.length, 0)
        pane.destroy()
        wait(0)
    }

    Component {
        id: playbackPane
        NowPlayingView { z: 520; anchors.fill: parent }
    }

    function test_optional_biography_failure_is_not_a_toast_data() {
        return [{tag: "open"}, {tag: "library"}]
    }

    function test_optional_biography_failure_is_not_a_toast(row) {
        const app = createTemporaryObject(offline, null)
        const api = app.core
        api.settings = Object.assign({}, api.settings, {liteMode: true,
            downloadArtistInformation: true, downloadLyricsOnline: false})
        api.library = {artists: [{name: "Sol", albumCount: 0, trackCount: 1}],
            tracks: [{id: 1, artists: ["Sol"], path: "sol.wav", title: "Pista", durationMs: 60000}]}
        api.player = {trackId: 1}
        app.openNowPlaying()
        const now = createTemporaryObject(playbackPane, win.contentItem, {store: app})
        now.openArtistTab()
        const bio = part(now, "nowArtistBiography")
        const toasts = []
        app.toastRequested.connect(message => toasts.push(message))
        compare(app.artistInfoLoading, "Sol")
        verify(bio.text.startsWith("Buscando"))
        compare(api.requests.length, 1)
        if (row.tag === "library") {
            app.go("songs")
            compare(app.nowPlayingOpen, false)
            now.visible = false
        }
        api.artistInfoFailed("Sol", "Inesperado: Aún no se puede verificar el artista.")
        compare(app.artistInfoLoading, "")
        compare(toasts.length, 0)
        if (row.tag === "library") {
            app.openNowPlaying()
            now.visible = true
        }
        compare(bio.text, "Sin biografía verificada")
        app.loadArtistInfo("Sol", true)
        compare(api.requests.length, 2)
        verify(bio.text.startsWith("Buscando"))
        const id = "a4452210-ef49-42ad-adeb-ace32d164400"
        api.artistInfoReady("Sol", {name: "Sol", musicbrainzId: id,
            url: "https://musicbrainz.org/artist/" + id, biography: "Ficha sintética",
            biographySource: "https://es.wikipedia.org/wiki/Prueba"})
        compare(bio.text, "Ficha sintética")
        compare(toasts.length, 0)
        now.destroy()
        wait(0)
    }

    function test_switch_structured_credits_and_return_to_lead() {
        const app = createTemporaryObject(offline, null)
        const api = app.core
        const first = "Mar, Sol y Sur"  // One credited name, even with commas.
        const guests = [first, "Duna", "duna", "Mar"]
        const song = (id, artists) => ({id, artists, path: id + ".wav", title: "Pista " + id,
                                       durationMs: 60000, albumArtists: ["Sello"]})
        api.settings = Object.assign({}, api.settings, {liteMode: true, downloadLyricsOnline: false})
        api.library = {artists: [first, "Duna", "Mar"].map(name => ({name, albumCount: 0, trackCount: 2})),
            tracks: [song(1, guests), song(2, [first, "Duna"]), song(3, [first])]}
        api.player = {trackId: 1}
        app.nowPlayingOpen = true
        const now = createTemporaryObject(playbackPane, win.contentItem, {store: app})
        now.openArtistTab()
        compare(now.artistCredits.join("|"), first + "|Duna|Mar")
        const pane = part(now, "nowArtistPane")
        const profile = part(now, "profileName")
        compare(profile.text, first)
        const guest = part(now, "profileCredit-1")
        waitForPolish(win)
        verify(guest.width > 45)
        mouseClick(guest)
        compare(profile.text, "Duna")
        compare(api.requests.length, 0)
        compare(app.currentId, 1)
        verify(app.nowPlayingOpen)
        api.artistInfoReady(first, {name: first, biography: "Only for the lead"})
        compare(now.artistInfo, null)
        api.player = {trackId: 2}
        compare(profile.text, first)
        compare(now.selectedCredit, "")
        api.settings = Object.assign({}, api.settings, {downloadArtistInformation: true})
        const other = part(now, "profileCredit-1")
        other.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(profile.text, "Duna")
        compare(api.requests.length, 1)
        compare(api.requests[0].name, "Duna")
        compare(api.requests[0].days, -1)
        mouseClick(other)
        compare(api.requests.length, 1)
        api.artistInfoReady("Duna", {name: "Duna"})
        api.player = {trackId: 3}
        compare(profile.text, first)
        compare(pane.contentY, pane.originY)
        verify(!findChild(now, "profileCredits").visible)
        api.player = {trackId: 1}
        compare(profile.text, first)
        api.queue = [{trackId: 0, path: "plugin://source/session", title: "Sesión",
            artist: first + ", Duna", sessionOnly: true}]
        api.player = {trackId: 0, queueIndex: 0}
        now.openArtistTab()
        compare(now.artistCredits.length, 0)
        verify(!findChild(now, "profileCredits").visible)
        verify(!findChild(now, "profileShared").visible)
        compare(now.artistInfo, null)
        compare(api.requests.length, 1)
        now.destroy()
        wait(0)
    }

    function test_missing_bio_shows_all_local_records_not_album_associations() {
        const app = createTemporaryObject(offline, null)
        const api = app.core
        const name = "Rupatrupa"
        const id = "a4452210-ef49-42ad-adeb-ace32d164400"
        const albums = Array.from({length: 8}, (_, i) => ({albumKey: "m" + i, title: "Mar " + i,
            year: 2010 + i, albumArtists: [name], artists: [name, "Sello"]}))
        api.library = {artists: [name, "Luz", "Sello", "Nube"].map(name => ({name, albumCount: 8, trackCount: 12})),
            albums, tracks: [
                {id: 1, artists: [name, "Luz", "luz"], albumArtists: ["Sello"]},
                {id: 2, artists: ["Luz", name]},
                {id: 3, artists: ["Sello"], albumArtists: [name]},
                {id: 4, artists: [name, "Nube"], sessionOnly: true}]}
        api.artistInfoReady(name, {name, musicbrainzId: id, url: "https://musicbrainz.org/artist/" + id,
            artistType: "Group", origin: "Spain", releases: ["Mar 1", " MAR 7 ", "Otro"]})
        const pane = createTemporaryObject(profilePanel, win.contentItem, {app})
        const page = part(pane, "testProfile")
        waitForPolish(win)
        compare(page.origin, "Grupo  ·  España")
        compare(page.otherReleases.join(","), "Otro")
        compare(page.sleeves.length, 8)
        compare(page.shared.length, 1)
        compare(page.shared[0].name, "Luz")
        compare(page.shared[0].count, 2)
        compare(part(pane, "profileShared-0").detail, "2 canciones")
        verify(!findChild(page, "profileSimilar").visible)
        compare(part(pane, "profileAlbums-0").text, "Mar 7")
        const next = part(pane, "profileAlbumsNext")
        next.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(part(pane, "profileAlbums-0").text, "Mar 3")
        compare(part(pane, "profileAlbums-3").text, "Mar 0")
        pane.width = 345
        waitForPolish(win)
        const shelf = part(pane, "profileAlbums")
        compare(shelf.pages, 4)
        compare(shelf.page, 0)
        verify(next.mapToItem(pane, next.width, 0).x <= pane.width)
        compare(api.requests.length, 0)
        const card = part(pane, "profileAlbums-1")
        card.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(app.selectedAlbumKey, "m6")
        pane.destroy()
        wait(0)
    }

    function test_membership_requires_confirmed_host_snapshot() {
        const app = createTemporaryObject(offline, null)
        app.core.library = {artists: [{name: "Rupatrupa", albumCount: 1, trackCount: 2}]}
        app.core.player = {trackId: 11}
        const pane = createTemporaryObject(profilePanel, win.contentItem, {app})
        const page = part(pane, "testProfile")
        const visit = part(page, "profileLink")
        const follow = findChild(page, "profileMembership")
        verify(visit.visible && !follow.visible)
        const requests = []
        page.membershipRequested.connect((provider, id, intent) => requests.push([provider, id, intent]))
        const action = {capability: "artist.subscribe", available: true, artist: "Rupatrupa",
            providerId: "mock", artistId: "123", trackKey: app.playbackInteractionKey,
            subscribed: false, busy: false}
        for (const invalid of [{available: false}, {capability: "home"}, {trackKey: "old"},
                {artist: "Otro"}, {subscribed: null}, {artistId: ""}]) {
            page.sourceAction = Object.assign({}, action, invalid)
            verify(!follow.visible && !follow.enabled)
            follow.triggerAction()
        }
        compare(requests.length, 0)
        page.sourceAction = action
        verify(follow.visible && follow.enabled && visit.visible)
        compare(follow.text, "Suscribirme")
        follow.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(requests.length, 1)
        compare(requests[0].join(":"), "mock:123:subscribe")
        compare(follow.text, "Suscribirme")
        page.sourceAction = Object.assign({}, action, {busy: true})
        verify(!follow.enabled)
        follow.triggerAction()
        compare(requests.length, 1)
        page.sourceAction = Object.assign({}, action, {subscribed: true})
        compare(follow.text, "Suscrito")
        pane.width = 380
        waitForPolish(win)
        verify(follow.mapToItem(pane, follow.width, 0).x <= pane.width)
        mouseClick(follow)
        compare(requests[1].join(":"), "mock:123:manage")
        app.core.player = {trackId: 12}
        verify(!follow.visible && visit.visible)
        compare(app.core.requests.length, 0)
        pane.destroy()
        wait(0)
    }

    function test_switch_while_loading() {
        const page = pageWith(["Sol", "Luna"])
        const api = page.store.core
        page.store.openArtist("SOL")
        compare(page.artist, "Sol")
        const details = part(page, "artistDetails")
        waitForPolish(win)
        details.contentY = details.originY + details.contentHeight - details.height + details.bottomMargin
        tryVerify(() => details.atYEnd)
        const reload = part(page, "artistRefresh")
        mouseClick(reload)
        compare(api.requests[0].name, "Sol")
        compare(api.requests[0].days, 0)
        verify(!reload.enabled)
        page.store.openArtist("Luna")
        waitForPolish(win)
        tryVerify(() => details.atYBeginning)
        api.artistInfoReady("Sol", {name: "Sol", biography: "Ficha anterior"})
        compare(page.info, null)
        compare(page.loading, false)
        const portrait = part(page, "artistHeroPortrait")
        compare(portrait.initial, "L")
        api.artistInfoReady("Luna", {name: "Luna", biography: "Ficha nueva",
                                    imageUrl: "https://example.invalid/never-fetch",
                                    similarArtists: [{name: "Sol"}]})
        compare(page.info.biography, "Ficha nueva")
        compare(portrait.photo, "")
        compare(api.requests.length, 1)
        waitForPolish(win)
        details.contentY = details.originY + details.contentHeight - details.height + details.bottomMargin
        tryVerify(() => details.atYEnd)
        const related = visibleItem(i => i.text === "Sol" && typeof i.triggerAction === "function", details)
        verify(related && related.enabled)
        mouseClick(related)
        compare(page.artist, "Sol")
        compare(page.info.biography, "Ficha anterior")
        compare(api.requests.length, 1)
    }


    Component {
        id: swatch
        Rectangle {
            x: 450; y: 110; z: 100
            width: 160; height: 80; color: "#ea3044"
            Rectangle { x: 40; width: 80; height: 80; color: "#00ec18" }
        }
    }

    function saveSyntheticCover(path) {
        const sample = createTemporaryObject(swatch, win.contentItem)
        verify(waitForRendering(sample))
        let saved = false
        verify(sample.grabToImage(image => saved = image.saveToFile(path)))
        tryVerify(() => saved)
        sample.visible = false
    }

    function test_cached_portrait() {
        const page = pageWith(["Sol", "Luna"])
        // Synthetic landscape image in the runner's temporary profile.
        const folder = String(musicFolder)
        verify(folder.startsWith("file:///"))
        const url = folder.slice(0, folder.lastIndexOf("/") + 1)
        const path = decodeURIComponent(url.slice(7)).replace(/^\/(?=[a-z]:\/)/i, "") + "Retrato #1 100%.png"
        saveSyntheticCover(path)

        page.store.openArtist("Sol")
        const portrait = part(page, "artistHeroPortrait")
        page.store.core.artistInfoReady("Sol", {name: "Sol", imagePath: path})
        tryCompare(portrait, "hasPhoto", true)
        const backdrop = part(page, "artistHeroBackdrop")
        if (portrait.useGpuMask) {
            tryVerify(() => !!portrait.heroTexture && backdrop.item?.source === portrait.heroTexture)
            compare(portrait.heroTexture.status, Image.Ready)
        } else {
            tryVerify(() => backdrop.item?.status === Image.Ready)
            compare(decodeURI(String(backdrop.item.source)), decodeURI(portrait.photo))
        }
        tryVerify(() => {
            const image = grabImage(win.contentItem)
            const ratio = win.screen.devicePixelRatio
            const pos = portrait.mapToItem(win.contentItem, 0, 0)
            const x = Math.floor((pos.x + portrait.width * 0.14) * ratio)
            const y = Math.floor((pos.y + portrait.height / 2) * ratio)
            // A center crop is solid green; stretching would preserve red sidebars.
            return image.green(x, y) > 220 && image.red(x, y) < 10
                    && image.green(Math.ceil(pos.x * ratio) + 2, Math.ceil(pos.y * ratio) + 2) < 210
        })
        page.store.openArtist("Luna")
        tryCompare(portrait, "hasPhoto", false)
        compare(portrait.photo, "")
        compare(portrait.initial, "L")
        compare(page.store.core.requests.length, 0)
        const api = page.store.core
        api.library = Object.assign({}, api.library, {albums: [{albumKey: "l", title: "Lago",
            albumArtists: ["Luna"], artworkId: url + "Retrato%20%231%20100%25.png"}]})
        tryCompare(portrait, "hasSleeve", true)
        compare(portrait.photo, "")
        api.artistInfoReady("Luna", {name: "Sol", imagePath: path})
        compare(portrait.photo, "")
        api.artistInfoReady("Luna", {name: "Luna", imagePath: "https://invalid.example/test"})
        compare(portrait.photo, "")
        compare(api.requests.length, 0)
    }


    function test_roles_and_local_filter() {
        const page = pageWith(["Sol", "Luna", "Mar"], 960)
        const app = page.store
        const api = app.core
        const own = {albumKey: "a", title: "Día 10", albumArtists: ["SOL"], artists: ["Luna"], year: 2022}
        const guest = {albumKey: "b", title: "Dia 2", albumArtists: ["Luna"], artists: ["Sol", "Luna", "Mar"]}
        const fallback = {albumKey: "c", title: "Nube", albumArtists: [], artists: ["Sol"]}
        function track(id, album, artists, n) {
            return {id, albumKey: album.albumKey, albumTitle: album.title, albumArtists: album.albumArtists,
                    artists, title: "Tema " + id, trackNumber: n, durationMs: 65000}
        }
        api.library = {artists: app.artists, albums: [own, guest, fallback], tracks: [
            track(10, own, ["Luna"], 7), track(5, fallback, ["Sol"], 0),
            track(7, guest, ["Luna", "Sol", "Mar"], 5), track(3, guest, ["Luna"], 3),
            track(2, guest, ["Sol", "Mar"], 1)
        ]}
        app.selectedAlbumKey = "c"
        app.openArtist("Sol")
        waitForPolish(win)
        compare(page.albumGroups.main.map(a => a.albumKey).join(","), "a,c")
        compare(page.albumGroups.guest[0].albumKey, "b")
        compare(page.songs.main.map(t => t.id).join(","), "2,10,5")
        compare(page.songs.guest.map(t => t.id).join(","), "7")
        compare(page.summary, "2 álbumes  ·  3 canciones  ·  1 participación")
        compare(part(page, "artistAlbumShelf-0").credit, "2022")
        compare(part(page, "artistGuestShelf-0").credit, "Luna")
        mouseClick(part(page, "artistPlay"))
        compare(api.plays[0].ids.join(","), "2,10,5")
        const details = part(page, "artistDetails")
        details.positionViewAtIndex(5, ListView.Contain)
        tryVerify(() => details.itemAtIndex(5) !== null)
        const collaboration = part(page, "artistTrack-5")
        compare(collaboration.number, 5)
        compare(collaboration.height, 50)
        compare(collaboration.artistLine, "Luna, Sol, Mar")
        // A track without its own number stays blank here, as in album detail.
        compare(part(page, "artistTrack-3").number, 0)
        mouseClick(part(page, "artistPlayFeatures"))
        compare(api.plays[1].ids.join(","), "7")
        compare(api.plays[1].index, 0)

        const record = part(page, "artistGuestShelf-0")
        details.contentY = details.originY + 436
        waitForPolish(win)
        mouseClick(record, 20, 20)
        compare(page.albumKey, "b")
        compare(app.selectedAlbumKey, "c")
        compare(page.primary.map(t => t.id).join(","), "2")
        compare(page.songs.guest.map(t => t.id).join(","), "7")
        compare(api.plays.length, 2)
        waitForPolish(win)
        compare(Math.round(details.contentY - details.originY), 436)
        const play = findChild(record, "albumPlay")
        mouseMove(play)
        tryCompare(play, "opacity", 1)
        mouseClick(play)
        compare(api.plays[2].ids.join(","), "2,3,7")
        compare(page.albumKey, "b")
        const clearFilter = part(page, "artistClearFilter")
        const clearY = clearFilter.mapToItem(details.contentItem, 0, 0).y
        details.contentY = Math.max(details.originY, Math.min(details.originY + details.contentHeight - details.height, clearY - 40))
        waitForPolish(win)
        mouseClick(clearFilter)
        compare(page.albumKey, "")
        compare(page.songs.main.length, 3)
        compare(app.selectedAlbumKey, "c")
        record.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(page.albumKey, "b")
        keyClick(Qt.Key_Return)
        compare(page.albumKey, "")
        keyClick(Qt.Key_Space)
        compare(page.albumKey, "b")
        api.library = Object.assign({}, api.library, {albums: [own, fallback]})
        tryCompare(page, "albumKey", "")

        app.openArtist("Mar")
        waitForPolish(win)
        compare(page.songs.main.length, 0)
        compare(page.songs.guest.length, 2)
        compare(page.primary.map(t => t.id).join(","), "2,7")
        verify(!visibleItem(i => i.objectName === "artistPlayFeatures", page))
        mouseClick(part(page, "artistPlay"))
        compare(api.plays[3].ids.join(","), "2,7")
    }

    function test_large_discography() {
        const page = pageWith(["Sol"])
        const api = page.store.core
        const albums = Array.from({length: 42}, (_, i) => ({
            albumKey: "s" + i, title: "Serie " + i, albumArtists: ["Sol"], artists: ["Sol"]
        }))
        const tracks = Array.from({length: 420}, (_, i) => {
            const album = albums[Math.floor(i / 10)]
            return {id: i + 1, albumKey: album.albumKey, albumTitle: album.title, title: "Tema " + i,
                    trackNumber: i % 10 + 1, artists: ["Sol"], albumArtists: [], durationMs: 81000}
        })
        api.library = {artists: page.store.artists, albums, tracks}
        compare(part(page, "artistDetails").count, 1)
        page.store.openArtist("Sol")
        waitForPolish(win)
        const details = part(page, "artistDetails")
        compare(details.count, 421)
        const notes = part(page, "artistNotes")
        notes.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        const footer = part(page, "artistNotesBody")
        tryVerify(() => footer.mapToItem(details, 0, 0).y < details.height)
        verify(part(footer, "artistRefresh").activeFocus)
        compare(api.requests.length, 0)
        details.positionViewAtBeginning()
        waitForPolish(win)
        compare(part(page, "artistAlbumShelf-39").album.albumKey, "s39")
        verify(!visibleItem(i => i.objectName === "artistAlbumShelf-40", page))
        const more = part(page, "artistAlbumShelf-more")
        verify(more.enabled)
        // Focus must pan the horizontal shelf without stealing vertical wheel
        // input from the shared detail list.
        const first = part(page, "artistAlbumShelf-0")
        more.forceActiveFocus(Qt.TabFocusReason)
        tryVerify(() => more.mapToItem(page, more.width, 0).x <= page.width)
        first.forceActiveFocus(Qt.TabFocusReason)
        tryVerify(() => first.mapToItem(page, 0, 0).x >= 20)
        waitForPolish(win)
        mouseMove(first, 30, 30)
        verify(waitForRendering(first))
        mouseWheel(first, 30, 30, 0, -120)
        tryVerify(() => !details.atYBeginning, 1000)
        details.cancelFlick()
        details.positionViewAtBeginning()
        verify(details.itemAtIndex(245) === null)
        details.positionViewAtIndex(245, ListView.Center)
        tryVerify(() => details.itemAtIndex(245) !== null)
        const song = part(page, "artistTrack-245")
        compare(song.track.id, 245)
        song.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(api.plays[0].ids.length, 420)
        compare(api.plays[0].index, 244)
        const position = details.contentY - details.originY
        api.library = Object.assign({}, api.library, {tracks: tracks.map(t => t.id === 245
            ? Object.assign({}, t, {playCount: 1}) : t)})
        waitForPolish(win)
        compare(Math.round(details.contentY - details.originY), Math.round(position))
        compare(part(page, "artistTrack-245").track.playCount, 1)
        details.positionViewAtBeginning()
        waitForPolish(win)
        const backBtn = part(page, "artistBack")
        mouseClick(backBtn, backBtn.width / 2, backBtn.height / 2)
        waitForPolish(win)
        const overview = part(page, "artistDetails")
        compare(overview.count, 1)
        verify(overview.atYBeginning)
    }

    Component {
        id: regular
        TrackRow { x: 375; y: 120; z: 92; width: 700 }
    }

    function test_default_row_stays_regular() {
        const page = pageWith(["Sol"])
        const row = createTemporaryObject(regular, win.contentItem, {store: page.store,
            track: page.store.tracks[0], index: 6})
        verify(row)
        compare(row.height, 60)
        compare(row.number, 7)
        compare(row.artistDetail, false)
        compare(row.albumDetail, false)
        compare(row.artistLine, "Luna")
    }

    function test_indexed_artist() {
        const store = win.store
        compare(store.settings.downloadArtistInformation, false)
        const folder = fixture.createHighlightsFixture()
        verify(String(folder).length > 0)
        saveSyntheticCover(shell.localFolderPath(folder) + "/cover.png")
        verify(store.addFolder(folder))
        tryCompare(store, "trackCount", 2, 10000)
        tryVerify(() => store.scanJob?.state === "done", 10000)
        compare(store.artists.length, 1)
        compare(store.artists[0].name, "Darsena")
        const key = store.albums[0].albumKey
        const tracks = store.albumTracks(key)
        verify(tracks[0].artworkId, "The native scanner indexed the synthetic cover")
        mouseClick(itemNamed("rail-artists"))
        tryVerify(() => itemNamed("artistTile-0") !== null)
        tryCompare(itemNamed("artistTilePortrait"), "hasSleeve", true)
        capture("artists-grid")
        mouseClick(itemNamed("artistTile-0"))
        tryCompare(store, "selectedArtist", "Darsena")
        compare(itemNamed("artistHeroPortrait").photo, "")
        compare(store.artistInfoLoading, "")
        const play = itemNamed("artistPlay")
        verify(play && play.enabled)
        waitForPolish(win)
        verify(itemNamed("artistDetails").atYBeginning)
        mouseClick(play)
        tryCompare(store, "currentId", tracks[0].id)
        compare(store.queue.map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        capture("artist-detail")

        const match = i => i.openOnClick === true && i.album?.albumKey === key
        tryVerify(() => visibleItem(match) !== null)
        mouseClick(visibleItem(match), 25, 25)
        const page = itemNamed("artistsView")
        tryCompare(page, "albumKey", key)
        compare(store.selectedAlbumKey, "")
        compare(store.section, "artists")
        const details = itemNamed("artistDetails")
        waitForPolish(win)
        details.positionViewAtIndex(2, ListView.Contain)
        tryVerify(() => itemNamed("artistTrack-2") !== null)
        const second = itemNamed("artistTrack-2")
        second.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(store, "currentId", tracks[1].id)
        // Clicking the last row keeps the album prefix and supplies a new
        // occurrence of the other local track. Play Album above stays explicit.
        compare(store.queue.slice(0, 2).map(t => t.trackId).join(","), tracks.map(t => t.id).join(","))
        compare(store.queue[store.currentQueueIndex + 1].trackId, tracks[0].id)
        verify(store.queue[store.currentQueueIndex + 1].entryId !== store.queue[0].entryId)
        mouseClick(second, 55, 20, Qt.RightButton)
        const menu = findChild(second, "artistTrackMenu")
        verify(menu)
        tryCompare(menu, "visible", true)
        keyClick(Qt.Key_Escape)
        tryCompare(menu, "visible", false)
        compare(store.currentId, tracks[1].id)
        capture("artist-filter")
        mouseClick(itemNamed("artistOpenAlbum"))
        tryCompare(store, "section", "library")
        tryCompare(store, "libraryTab", "albums")
        compare(store.selectedAlbumKey, key)
        compare(store.currentId, tracks[1].id)
        mouseClick(itemNamed("rail-artists"))
        tryVerify(() => itemNamed("artistHeroName") !== null)
        compare(itemNamed("artistHeroName").text, "Darsena")
        compare(itemNamed("artistsView").albumKey, "")
        itemNamed("artistDetails").positionViewAtBeginning()
        waitForPolish(win)
        tryVerify(() => itemNamed("artistSave")?.enabled)
        const saveBtn = itemNamed("artistSave")
        mouseClick(saveBtn, saveBtn.width / 2, saveBtn.height / 2)
        tryVerify(() => store.artistIsSaved("Darsena", "", ""))
        tryVerify(() => itemNamed("artistSave").filledIcon)
        compare(store.currentId, tracks[1].id)
        mouseClick(itemNamed("artistBack"))
        tryCompare(store, "selectedArtist", "")
        tryVerify(() => itemNamed("artistProvider-saved")?.visible)
        const savedChip = itemNamed("artistProvider-saved")
        waitForPolish(win)
        mouseClick(savedChip, savedChip.width / 2, savedChip.height / 2)
        tryVerify(() => itemNamed("artistsView")?.savedOnly)
        tryVerify(() => itemNamed("artistTile-0")?.text === "Darsena")
        mouseClick(itemNamed("artistTile-0"), 60, 70)
        tryCompare(store, "selectedArtist", "Darsena")
        tryVerify(() => itemNamed("artistSave")?.filledIcon)
        const removeHeart = itemNamed("artistSave")
        waitForPolish(win)
        mouseClick(removeHeart, removeHeart.width / 2, removeHeart.height / 2)
        tryVerify(() => !store.artistIsSaved("Darsena", "", ""))
        compare(store.currentId, tracks[1].id)
    }
}
