pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "PluginAccountCollection"
    when: windowShown

    Component {
        id: fixtureStore
        QtObject {
            property var requests: []
            property var plays: []
            property var favoriteTracks: [{id: 5, title: "Favorita local"}]
            property var access: ({alpha: "ready", beta: "ready"})
            property string destination: ""
            signal pluginAccountCollectionReceived(string requestId, string pluginId, string kind, int page, var result, string error)

            property var sources: [{id: "alpha", name: "Fuente A de prueba"}, {id: "beta", name: "Fuente B de prueba"}]
            function pluginAccountSources(kind) { return sources }
            function pluginAccountAccess(id, kind) { return access[id] || "unavailable" }
            function requestPluginAccountCollection(id, collection, page) {
                const requestId = "fixture:" + (requests.length + 1)
                requests = requests.concat([{requestId, id, collection, page}])
                return requestId
            }
            function respond(index, result, error) {
                const call = requests[index]
                pluginAccountCollectionReceived(call.requestId, call.id, call.collection, call.page, result, error || "")
            }
            function canPlayPluginAccountTrack(id, item) {
                return id === "alpha" && typeof item?.remoteId === "string" && !!item.remoteId
            }
            function playPluginTracks(id, tracks, index) { plays = plays.concat([{id, tracks, index}]) }
            function go(section) { destination = section }
            function openInternetSettings() { destination = "internet" }
        }
    }

    Window {
        id: frame
        width: 960
        height: 620
        color: Theme.bg
        visible: true
    }

    Component {
        id: ui
        PluginAccountCollection {
            anchors.fill: parent
            backLabel: collection === "likes" ? "Favoritas locales" : "Listas locales"
            property bool closed: false
            onCloseRequested: closed = true
        }
    }

    function visit(kind, width, fixtureCopy) {
        frame.width = width || 960
        frame.height = 620
        frame.requestActivate()
        tryCompare(frame, "active", true)
        const copy = fixtureCopy || createTemporaryObject(fixtureStore, null)
        verify(!!copy)
        const page = createTemporaryObject(ui, frame.contentItem, {store: copy, collection: kind})
        verify(!!page)
        return page
    }

    function button(page, name) {
        let item = null
        tryVerify(() => { item = findChild(page, name); return item && item.visible }, 1500, name + " should be visible")
        verify(waitForRendering(item, 750), name + " should have a painted click target")
        return item
    }

    function selectSource(page, id, byKey) {
        const chip = button(page, "accountSource-" + id)
        if (byKey) {
            chip.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(chip, "activeFocus", true)
            keyClick(Qt.Key_Return)
        } else {
            mouseClick(chip)
        }
        tryCompare(page, "sourceId", id)
    }

    function capture(page, label) {
        if (captureDir.length === 0) return
        waitForRendering(page, 500)
        verify(shell.captureWindow(frame, captureDir + "/simulacion-" + label + ".png"))
    }

    function test_requires_an_explicit_source_and_verified_access() {
        const store = createTemporaryObject(fixtureStore, null)
        store.access = {alpha: "signed-out", beta: "denied"}
        const page = visit("likes", 960, store)
        compare(store.requests.length, 0)
        selectSource(page, "alpha", true)
        compare(store.requests.length, 0)
        const callout = button(page, "accountCollectionSources")
        mouseClick(callout)
        compare(store.destination, "sources")
        store.access = {alpha: "ready", beta: "denied"}
        compare(store.requests.length, 0, "A login transition must not read an account implicitly")
        mouseClick(button(page, "accountCollectionLoad"))
        tryVerify(() => store.requests.length === 1)
        compare(store.requests[0].page, 0)
        store.respond(0, {tracks: [], nextPage: null})
        tryCompare(page, "loaded", true)
        verify(button(page, "accountCollectionStatus").text.includes("Todavía no hay Me gusta"))
        compare(store.favoriteTracks[0].id, 5)
        selectSource(page, "beta")
        compare(store.requests.length, 1)
        verify(button(page, "accountCollectionStatus").text.includes("Esta sesión no da acceso"))
    }

    function test_single_provider_shows_its_status_without_reading_account() {
        const store = createTemporaryObject(fixtureStore, null)
        store.sources = [store.sources[0]]
        store.access = {alpha: "signed-out"}
        const page = visit("playlists", 1536, store)
        compare(page.sourceId, "alpha")
        tryVerify(() => findChild(page, "accountCollectionStatus")?.visible
                       && findChild(page, "accountCollectionStatus").text.includes("Conecta tu cuenta en Plugins"))
        const settings = findChild(page, "accountCollectionSources")
        verify(settings.visible)
        compare(settings.text, "Ir a Plugins")
        compare(store.requests.length, 0)

        store.access = {alpha: "ready"}
        const load = button(page, "accountCollectionLoad")
        compare(store.requests.length, 0)
        load.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryVerify(() => store.requests.length === 1)
        compare(store.requests[0].id, "alpha")
        compare(store.requests[0].collection, "playlists")
    }

    function test_source_page_and_disconnect_ignore_old_responses() {
        const page = visit("likes")
        const store = page.store
        selectSource(page, "alpha")
        selectSource(page, "beta", true)
        compare(store.requests.length, 2)
        store.respond(0, {tracks: [{remoteId: "private", title: "De la cuenta anterior"}], nextPage: null})
        store.pluginAccountCollectionReceived("fixture:2", "beta", "playlists", 0, {tracks: []}, "")
        store.pluginAccountCollectionReceived("fixture:2", "beta", "likes", 1, {tracks: []}, "")
        store.pluginAccountCollectionReceived("fixture:99", "beta", "likes", 0, {tracks: []}, "")
        compare(page.rows.length, 0)
        verify(page.loading)
        store.respond(1, {tracks: [{remoteId: "one", title: "Solo en la fuente B"}], nextPage: 1})
        tryVerify(() => page.rows.length === 1)
        compare(page.rows[0].remoteId, "one")
        const blocked = findChild(page, "accountCollectionPlay-0")
        verify(!blocked || !blocked.visible)

        const more = button(page, "accountCollectionMore")
        more.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(store.requests[2].page, 1)
        store.respond(2, {}, "Fallo de prueba")
        tryVerify(() => page.failedPage === 1)
        compare(page.rows.length, 1)
        mouseClick(button(page, "accountCollectionRetryPage"))
        compare(store.requests[3].page, 1)
        store.respond(2, {tracks: [{remoteId: "old", title: "Respuesta vieja"}], nextPage: 2})
        compare(page.rows.length, 1)
        store.respond(3, {tracks: [{remoteId: "one", title: "Duplicado"},
                                  {remoteId: "two", title: "Segunda página"}], nextPage: 2})
        tryVerify(() => page.rows.length === 2)
        compare(page.rows[1].remoteId, "two")

        mouseClick(button(page, "accountCollectionMore"))
        compare(store.requests[4].page, 2)
        store.access = {alpha: "ready", beta: "disconnected"}
        tryVerify(() => page.rows.length === 0 && !page.loading)
        store.respond(4, {tracks: [{remoteId: "late", title: "Debe quedar oculto"}], nextPage: null})
        compare(page.rows.length, 0)
        verify(button(page, "accountCollectionStatus").text.includes("se desconectó"))
        store.access = {alpha: "ready", beta: "ready"}
        compare(store.requests.length, 5)
        verify(button(page, "accountCollectionLoad").visible)
    }

    function test_likes_use_only_playable_rows_with_origin_and_leave_local_favorites() {
        const page = visit("likes", 360)
        const store = page.store
        selectSource(page, "alpha", true)
        store.respond(0, {tracks: [
            {remoteId: "first", title: "Una pista sin descargar", artists: ["Artista de prueba"]},
            {remoteId: "", title: "El proveedor no dio un ID"},
            {remoteId: "last", title: "Una pista más larga que debe seguir siendo legible en ancho compacto", artists: ["Artista A", "Artista B"]}
        ], nextPage: null})
        tryVerify(() => page.rows.length === 3)
        const last = button(page, "accountCollectionPlay-2")
        const invalid = findChild(page, "accountCollectionPlay-1")
        verify(!invalid || !invalid.visible)
        const row = findChild(page, "accountCollectionRow-2")
        const title = findChild(row, "accountCollectionItemTitle")
        tryVerify(() => title.lineCount > 1 && !title.truncated)
        compare(findChild(row, "accountCollectionOrigin").text, "Fuente A de prueba")
        last.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryVerify(() => store.plays.length === 1)
        compare(store.plays[0].id, "alpha")
        compare(store.plays[0].tracks.map(track => track.remoteId).join(","), "first,last")
        compare(store.plays[0].index, 1)
        compare(store.favoriteTracks.map(track => track.id).join(","), "5")
        capture(page, "me-gusta-remoto-compacto")
    }

    function test_large_collection_respects_the_existing_queue_limit() {
        const page = visit("likes")
        selectSource(page, "alpha", true)
        page.store.respond(0, {tracks: Array.from({length: 4001}, (_, i) =>
            ({remoteId: "track-" + i, title: "Pista de prueba " + i}))})
        tryVerify(() => page.rows.length === 4001)
        page.play(page.rows[4000])
        compare(page.store.plays.length, 1)
        const selection = page.store.plays[0]
        compare(selection.tracks.length, 4000)
        compare(selection.tracks[selection.index].remoteId, "track-4000")
    }

    function test_private_lists_reveal_the_detail_limit_and_return_with_escape() {
        const page = visit("playlists")
        selectSource(page, "alpha")
        page.store.respond(0, {playlists: [{remoteId: "private", title: "Lista privada de ejemplo", trackCount: 4}], nextPage: null})
        tryCompare(page, "loaded", true)
        compare(button(page, "accountCollectionTitle").text, "Mis listas de Fuente A de prueba")
        verify(button(page, "accountCollectionNoPlaylistDetail").text.includes("no puede abrir"))
        const play = findChild(page, "accountCollectionPlay-0")
        verify(!play || !play.visible)
        compare(page.store.plays.length, 0)
        capture(page, "listas-remotas-lectura")
        button(page, "accountCollectionBack").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Escape)
        tryCompare(page, "closed", true)
    }

    function test_single_ready_provider_autoloads_once_and_refreshes() {
        const store = createTemporaryObject(fixtureStore, null)
        store.sources = [{id: "alpha", name: "Fuente A de prueba", sessionOnly: false}]
        store.access = {alpha: "ready"}
        const page = visit("playlists", 960, store)
        tryVerify(() => store.requests.length === 1, 1500, "Single ready non-sessionOnly provider should auto-load page 0")
        compare(store.requests[0].id, "alpha")
        compare(store.requests[0].collection, "playlists")
        compare(store.requests[0].page, 0)
        store.respond(0, {playlists: [{remoteId: "p1", title: "Mi lista", trackCount: 3}], nextPage: null})
        tryCompare(page, "loaded", true)
        compare(page.rows.length, 1)

        const refresh = button(page, "accountCollectionRefresh")
        mouseClick(refresh)
        tryVerify(() => store.requests.length === 2, 1500)
        compare(store.requests[1].page, 0)
        store.respond(1, {playlists: [{remoteId: "p1", title: "Mi lista", trackCount: 4}], nextPage: null})
        tryVerify(() => page.rows[0].trackCount === 4, 1500)

        const sessionStore = createTemporaryObject(fixtureStore, null)
        sessionStore.sources = [{id: "session", name: "Solo sesión", sessionOnly: true}]
        sessionStore.access = {session: "ready"}
        const sessionPage = visit("playlists", 960, sessionStore)
        waitForPolish(frame)
        compare(sessionStore.requests.length, 0, "sessionOnly provider must never auto-load")
        verify(button(sessionPage, "accountCollectionLoad").visible)
    }
}
