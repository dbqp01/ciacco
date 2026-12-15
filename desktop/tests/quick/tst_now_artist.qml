pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

TestCase {
    id: qa
    name: "NowArtist"
    when: windowShown && frame.active
    readonly property string collaborator: "Ensamble Atlántico de Vientos del Norte y la Costa de los Puertos"
    readonly property string longBio: (
        "Vera Norte compone entre el piano preparado y las grabaciones de campo. "
        + "Sus arreglos reúnen ciclos de voz con pequeños golpes de madera y dejan "
        + "que el ruido de la sala defina el espacio. ").repeat(10) + "Grabado en el muelle."

    Window {
        id: frame
        width: 412; height: 390; visible: true
        NowArtistPanel {
            id: profile
            anchors.fill: parent
            store: backend
            track: ({artists: ["Vera Norte", qa.collaborator, "Vera Norte", "", "Dúo Luz"]})
            temporarySource: false
        }
    }

    QtObject {
        id: backend
        property var cache: ({
            "Vera Norte": {
                biography: qa.longBio,
                similarArtists: [
                    {name: "Los Bandoneones del Valle con el Cuarteto de Cuerdas de la Casa Azul"},
                    {name: "Aro de Niebla"},
                    {name: "Celia Mar"}
                ]
            },
            "Dúo Luz": {biography: "Dos voces, una sala de ensayo."}
        })
        property string artistInfoLoading: ""
        property var loads: []
        property string visited: ""
        function artistInfoFor(name) { return cache[name] || null }
        function loadArtistInfo(name, force) { loads = loads.concat([[name, force]]) }
        function openArtist(name) { visited = name }
    }

    function item(name) {
        function find(p) {
            if (p.objectName === name) return p
            for (const child of p.children) {
                const match = find(child)
                if (match) return match
            }
            return null
        }
        return find(profile)
    }

    function initTestCase() {
        frame.requestActivate()
        tryCompare(frame, "active", true)
    }
    function init() {
        profile.track = {artists: ["Vera Norte", collaborator, "Vera Norte", "", "Dúo Luz"]}
        profile.temporarySource = false
        profile.selectedCredit = ""
        profile.expanded = false
        profile.contentY = 0
        backend.loads = []
        backend.visited = ""
        backend.artistInfoLoading = ""
        frame.width = 412
        frame.height = 390
        frame.requestActivate()
        profile.forceActiveFocus()
    }

    function pressOn(action) {
        frame.requestActivate()
        tryCompare(frame, "active", true)
        action.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(action, "activeFocus", true)
        keyClick(Qt.Key_Return)
    }

    function test_real_credits_use_cache_and_explicit_refresh() {
        compare(profile.credits, ["Vera Norte", collaborator, "Dúo Luz"])
        compare(profile.artistName, "Vera Norte")
        compare(backend.loads, [])
        const second = item("nowArtistCredit-1")
        verify(second && second.width <= profile.width && second.text === collaborator)
        pressOn(second)
        compare(profile.artistName, collaborator)
        compare(backend.loads, [[collaborator, false]])
        compare(item("nowArtistName").text, collaborator)
        verify(item("nowArtistBiography").text.includes("No hay una biografía"))
        const refresh = item("nowArtistRefresh")
        pressOn(refresh)
        compare(backend.loads, [[collaborator, false], [collaborator, true]])
        backend.artistInfoLoading = collaborator
        keyClick(Qt.Key_Return)
        compare(backend.loads.length, 2)
        verify(refresh.activeFocus)
        profile.track = {artists: ["Dúo Luz"]}
        compare(profile.artistName, "Dúo Luz")
        compare(item("nowArtistBiography").text, "Dos voces, una sala de ensayo.")
        compare(backend.loads.length, 2)
    }

    function test_full_bio_and_similar_keyboard_reveal() {
        const more = item("nowArtistReadMore")
        tryCompare(more, "visible", true)
        const bio = item("nowArtistBiography")
        tryCompare(bio, "lineCount", 6)
        verify(waitForPolish(frame))
        const folded = bio.height
        pressOn(more)
        tryCompare(profile, "expanded", true)
        tryVerify(() => bio.height > folded)
        verify(more.activeFocus)
        pressOn(more)
        tryCompare(profile, "expanded", false)
        tryVerify(() => bio.height === folded)
        const related = item("nowArtistRelated-0")
        verify(related)
        related.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(related, "activeFocus", true)
        tryVerify(() => related.mapToItem(profile, 0, 0).y + related.height <= profile.height)
        verify(related.width <= profile.width)
        pressOn(related)
        compare(backend.visited, related.text)
    }

    function test_temporary_and_missing_have_no_provider_actions() {
        profile.temporarySource = true
        profile.enter()
        compare(profile.artistInfo, null)
        verify(item("nowArtistBiography").text.includes("no consulta"))
        const refresh = item("nowArtistRefresh")
        compare(refresh.visible, false)
        refresh.triggerAction()
        compare(backend.loads.length, 0)
        compare(profile.related.length, 0)
        profile.temporarySource = false
        profile.track = {artists: []}
        profile.enter()
        compare(item("nowArtistName").text, "Artista sin identificar")
        compare(refresh.visible, false)
        compare(backend.loads.length, 0)
    }
}
