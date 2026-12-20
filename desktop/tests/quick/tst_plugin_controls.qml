import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "PluginControls"

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(win.store.setSetting("reducedMotion", true))
    }

    Component {
        id: catalog
        SearchView {
            id: search
            pluginBridge: QtObject {
                property bool pluginPlayPending: false
                property bool committed: false
                property int attempts: 0
                function cancelPluginPlay() {
                    ++attempts
                    if (committed) return false
                    pluginPlayPending = false
                    return true
                }
            }
            z: 100
            width: 720
            height: 520
            store: QtObject {
                property bool commandQuery: false
                property string searchQuery: "Nube"
                readonly property string trimmedQuery: searchQuery
                property int trackCount: 0
                property bool scanning: false
                property string folderFeedback: ""
                property var commandList: []
                property var recentTracks: []
                property var searchTrackResults: []
                property var searchArtistResults: []
                property var searchAlbumResults: []
                property var searchCommandResults: []
                property var searchSources: [{id: "test", name: "Test", capabilities: ["search", "stream"]}]
                property var activeSource: searchSources[0]
                readonly property string pluginSearchPluginId: activeSource?.id || ""
                function clearSourceResults() { activeSource = null }
                property var pluginSearchResults: [{ kind: "track", remoteId: "x", title: "Nube" }]
                function canSaveRemotePlaylistTrack(id) { return false }
                property int plays: 0
                function playPluginTrack(id, item) {
                    ++plays
                    search.pluginBridge.pluginPlayPending = true
                    return true
                }
                property string pluginSearchError: ""
                property bool pluginSearching: false
            }
        }
    }

    function test_cancel_return_focus_and_context() {
        const view = createTemporaryObject(catalog, win.contentItem)
        verify(view !== null)
        const play = () => visibleItem(item => item.tooltip === "Reproducir ahora: Nube", view)
        tryVerify(() => play() !== null)
        const original = play()
        const cancel = findChild(view, "cancel-plugin-play")
        verify(cancel !== null && !cancel.visible)
        waitForPolish(win)
        original.forceActiveFocus()
        tryCompare(original, "activeFocus", true)
        keyClick(Qt.Key_Return)
        tryVerify(() => cancel.visible && cancel.activeFocus)
        verify(!original.enabled)
        original.triggerAction()
        compare(view.store.plays, 1)
        keyClick(Qt.Key_Space)
        tryCompare(view.pluginBridge, "attempts", 1)
        verify(!cancel.visible && !view.preparing)
        tryVerify(() => original.enabled && original.activeFocus)
        keyClick(Qt.Key_Return)
        tryVerify(() => cancel.visible && cancel.activeFocus)
        view.pluginBridge.pluginPlayPending = false // success or provider error
        tryVerify(() => original.enabled && original.activeFocus)
        mouseClick(original)
        tryVerify(() => cancel.visible && cancel.activeFocus)
        mouseClick(findChild(view, "pluginLocalLibrary"))
        tryCompare(view.pluginBridge, "attempts", 2)
        verify(!cancel.visible && !view.preparing)
        view.store.activeSource = view.store.searchSources[0]
        tryVerify(() => play() !== null)
        mouseClick(play())
        tryVerify(() => cancel.visible && cancel.activeFocus)
        view.visible = false
        tryCompare(view.pluginBridge, "attempts", 3)
        verify(!view.preparing)
    }

    function test_commit_wins_wait_for_completion() {
        const view = createTemporaryObject(catalog, win.contentItem)
        const play = () => visibleItem(item => item.tooltip === "Reproducir ahora: Nube", view)
        tryVerify(() => play() !== null)
        const cancel = findChild(view, "cancel-plugin-play")
        mouseClick(play())
        tryVerify(() => cancel.visible && cancel.activeFocus)
        view.pluginBridge.committed = true
        keyClick(Qt.Key_Return)
        tryCompare(view.pluginBridge, "attempts", 1)
        verify(view.preparing && view.finishing && cancel.visible && !cancel.enabled)
        view.pluginBridge.pluginPlayPending = false
        tryVerify(() => !cancel.visible && !view.preparing && !view.finishing && play().enabled)
    }
}
