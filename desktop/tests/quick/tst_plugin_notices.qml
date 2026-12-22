import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "PluginNotices"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("reducedMotion", true))
    }

    Component {
        id: catalog
        SearchView {
            z: 100
            width: 720
            height: 520
            store: QtObject {
                property bool commandQuery: false
                property string searchQuery: "Nube"
                readonly property string trimmedQuery: searchQuery
                property int trackCount: 0
                function canSaveRemotePlaylistTrack(pluginId) { return false }
                property bool scanning: false
                property string folderFeedback: ""
                property var commandList: []
                property var recentTracks: []
                property var searchTrackResults: []
                property var searchArtistResults: []
                property var searchAlbumResults: []
                property var searchCommandResults: []
                property var searchSources: []
                property var activeSource: null
                readonly property string pluginSearchPluginId: activeSource?.id || ""
                property var pluginSearchResults: []
                property string pluginSearchError: ""
                property bool pluginSearching: false
                property string pluginSearchKind: "track"
                property var pluginDetail: null
                property bool pluginDetailLoading: false
                property string pluginDetailError: ""
            }
        }
    }

    function test_notices_scoped_to_source() {
        const view = createTemporaryObject(catalog, win.contentItem)
        verify(view !== null)
        const row = findChild(view, "audius-notices")
        verify(row !== null && !row.visible)
        const radio = { id: "radio", name: "Radio", capabilities: ["search", "stream"] }
        const audius = { id: "audius", name: "Audius", allowedDomains: ["api.audius.co"],
                         capabilities: ["search", "stream"] }
        view.store.searchSources = [radio, {id: "audius", allowedDomains: ["other.invalid"]}]
        verify(!row.visible)
        view.store.searchSources = [radio, audius]
        tryCompare(row, "visible", true) // Available before submitting a query.
        view.store.activeSource = radio
        verify(!row.visible)
        view.store.activeSource = audius
        view.store.pluginSearchResults = [
            {kind: "track", remoteId: "Ab2", title: "Nube", artists: ["Ámbar"], album: "Audius"}
        ]
        tryCompare(row, "visible", true)
        for (const width of [720, 360]) {
            view.width = width
            waitForPolish(view)
            for (const label of ["Términos de la API", "Privacidad", "Licencia OML"]) {
                const link = visibleItem(item => item.text === label
                    && typeof item.triggerAction === "function", row)
                verify(link !== null, label)
                verify(link.activeFocusOnTab && link.enabled)
                verify(link.x >= 0 && link.x + link.width <= row.width + 1, label)
                verify(link.y + link.height <= row.height + 1, label)
            }
        }
        view.store.activeSource = null
        view.store.searchSources = []
        verify(!row.visible)
    }
}
