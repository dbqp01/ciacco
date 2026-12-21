import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: testCase
    name: "AutoEqImport"

    property var files
    property var baseEq
    property var panel
    readonly property var live: win.store.settings.equalizer
    readonly property string eqState: JSON.stringify(live)
    SignalSpy { id: writes; target: testCase; signalName: "eqStateChanged" }
    SignalSpy { id: externalOpens; target: fixture; signalName: "openedFolderChanged" }
    SignalSpy { id: notices; target: win.store; signalName: "toastRequested" }

    function clone(value) { return JSON.parse(JSON.stringify(value)) }

    function initTestCase() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        verify(win.store.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        files = fixture.createAutoEqFixtures()
        verify(!!files.valid && !!files.folder)
        baseEq = clone(live)
        baseEq.preset = "Custom"
        baseEq.bands = [2.5, 0, -1, 0, 0, 0, 0, 0, 0, 0]
        baseEq.balance = -0.125
        baseEq.loudness = false
        baseEq.enabled = false
        baseEq.autoEqEnabled = false
        baseEq.autoEq = {name: "Anterior", preampDb: -4.5,
                         filters: [{kind: "peak", frequency: 900, gainDb: 1, q: 1}]}
    }

    function init() {
        verify(win.store.saveEqualizer(baseEq))
        core.refreshAll()
        compare(live.autoEq.name, "Anterior")
        win.store.eqOpen = true
        tryVerify(() => itemNamed("eqPreset") !== null)
        panel = itemNamed("eqDrawer").item
        waitForPolish(win)
        writes.clear()
        notices.clear()
        externalOpens.clear()
    }

    function cleanup() {
        const picker = findChild(panel, "eqAutoPicker")
        if (picker && picker.visible) picker.reject()
        win.store.eqOpen = false
        tryVerify(() => itemNamed("eqDrawer") === null)
    }

    function assertUnchanged(snapshot) {
        compare(eqState, snapshot)
        compare(writes.count, 0)
        compare(notices.count, 0)
        compare(externalOpens.count, 0)
    }

    function readLocalFile() {
        verify(panel.previewFile(files.valid))
        waitForPolish(win)
        const name = itemNamed("eqFileName")
        compare(name.textFormat, Text.PlainText)
        compare(name.text, "Café #7 100% +")
        verify(itemNamed("eqFileDetails").text.includes("2 filtros"))
        const info = panel.filePreview.profile
        compare(info.preampDb, -6.25)
        compare(info.filters.length, 2)
        compare(info.filters[0].kind, "lowShelf")
        compare(info.filters[0].frequency, 105)
        compare(info.filters[0].q, 0.75)
        compare(info.filters[1].kind, "peak")
        compare(info.filters[1].gainDb, 5.25)
        return panel.filePreview
    }

    function test_reject_data() {
        return [
            {tag: "No file", key: "missing", error: ".txt local"},
            {tag: "Directory", key: "directory", error: ".txt local"},
            {tag: "Not txt", key: "wrong", error: ".txt local"},
            {tag: "Empty", key: "empty", error: "UTF-8"},
            {tag: "Invalid UTF-8 after valid profile", key: "badUtf8", error: "UTF-8"},
            {tag: "Not a profile", key: "bad", error: "perfil AutoEQ válido"},
            {tag: "64 KiB plus one", key: "over", error: "64 KiB"},
            {tag: "Remote", url: "https://example.invalid/file.txt", error: ".txt local"},
            {tag: "UNC host", url: "file://equipo.invalid/recurso/perfil.txt", error: ".txt local"},
            {tag: "UNC path", url: "file:////equipo.invalid/recurso/perfil.txt", error: ".txt local"},
            {tag: "Relative", url: "file:perfil.txt", error: ".txt local"}
        ]
    }

    function test_reject(data) {
        const before = eqState
        const stale = readLocalFile()
        const source = data.url || files[data.key]
        verify(!!source)
        verify(!panel.previewFile(source))
        compare(panel.filePreview, null)
        compare(itemNamed("eqFileApply"), null)
        const problem = itemNamed("eqFileError")
        compare(problem.textFormat, Text.PlainText)
        verify(problem.text.includes(data.error), problem.text)
        verify(!problem.text.includes("AutoEQPreview"))
        verify(!panel.applyFilePreview(stale))
        assertUnchanged(before)
        if (data.key === "over") capture("autoeq-error")
    }

    function test_limit_graphic_and_cancel() {
        const before = eqState
        verify(panel.previewFile(files.nested))
        compare(panel.filePreview.profile.name, "Límite")
        verify(panel.previewFile(files.limit))
        compare(panel.filePreview.profile.name, "Límite")
        compare(panel.filePreview.profile.filters.length, 2)
        const stale = panel.filePreview
        verify(panel.previewFile(files.graphic))
        verify(!panel.applyFilePreview(stale))
        const current = panel.filePreview
        compare(current.profile.name, "Curva")
        verify(current.profile.preampDb < 0)
        verify(current.profile.filters.length > 0)
        compare(current.profile.filters[0].frequency, 20)
        waitForPolish(win)
        mouseClick(itemNamed("eqFileCancel"))
        compare(panel.filePreview, null)
        verify(!panel.applyFilePreview(current))
        assertUnchanged(before)
    }

    function test_profile_changed_or_dialog_closed() {
        const old = readLocalFile()
        const replacement = clone(live)
        replacement.autoEq.name = "Otra salida"
        verify(win.store.saveEqualizer(replacement))
        tryCompare(panel, "filePreview", null)
        verify(panel.fileError.includes("cambió"))
        verify(!panel.applyFilePreview(old))
        compare(live.autoEq.name, "Otra salida")
        const before = eqState
        writes.clear()
        const next = readLocalFile()
        win.store.eqOpen = false
        tryVerify(() => itemNamed("eqDrawer") === null)
        win.store.eqOpen = true
        tryVerify(() => itemNamed("eqPreset") !== null)
        panel = itemNamed("eqDrawer").item
        compare(itemNamed("eqFilePreview"), null)
        verify(!panel.applyFilePreview(next))
        assertUnchanged(before)
    }

    // Only the save result is simulated: the same reader and component are
    // used, but the backing state is deliberately never acknowledged.
    QtObject {
        id: failedStore
        property var settings: win.store.settings
        property int currentId: -1
        property var currentTrack: null
        property var autoEqProfile: null
        property bool autoEqSearching: false
        property bool accepted: false
        property int attempted: 0
        property int successes: 0
        function previewAutoEqFile(url) { return win.store.previewAutoEqFile(url) }
        function saveEqualizer(eq) { ++attempted; return accepted }
        function showToast(message) { ++successes }
    }
    Component {
        id: noCommit
        EqualizerView { store: failedStore; width: 640; height: 541; z: -1 }
    }

    function test_save_first_profile_preserves_changes() {
        const empty = clone(live)
        empty.autoEq = null
        verify(win.store.saveEqualizer(empty))
        writes.clear()
        const before = eqState
        const pending = readLocalFile()
        assertUnchanged(before)
        const updated = clone(live)
        updated.enabled = true
        updated.balance = 0.25
        verify(win.store.saveEqualizer(updated))
        compare(panel.filePreview, pending)
        verify(panel.applyFilePreview(pending))
        compare(live.enabled, true)
        compare(live.balance, 0.25)
        compare(live.autoEq.name, "Café #7 100% +")
        compare(notices.count, 1)
    }

    function test_save_not_confirmed() {
        const before = eqState
        const failed = createTemporaryObject(noCommit, win.contentItem)
        verify(!!failed)
        verify(failed.previewFile(files.valid))
        verify(!failed.applyFilePreview(failed.filePreview))
        compare(failedStore.attempted, 1)
        compare(failedStore.successes, 0)
        verify(failed.fileError.includes("aplicar"))
        verify(!!failed.filePreview)
        failedStore.accepted = true
        verify(!failed.applyFilePreview(failed.filePreview))
        compare(failedStore.attempted, 2)
        compare(failedStore.successes, 0)
        verify(failed.fileError.includes("confirmar"))
        assertUnchanged(before)
    }

    function test_save_confirm_data() {
        return [{tag: "off", power: false}, {tag: "on", power: true}]
    }

    function test_save_confirm(data) {
        const start = clone(live)
        start.enabled = data.power
        verify(win.store.saveEqualizer(start))
        writes.clear()
        const before = eqState
        if (data.power) {
            readLocalFile()
        } else {
            chooseFile(openFileDialog())
            tryVerify(() => !!panel.filePreview)
            tryCompare(itemNamed("eqFileApply"), "activeFocus", true)
        }
        const selection = panel.filePreview
        assertUnchanged(before)
        const expected = clone(live)
        expected.autoEq = clone(selection.profile)
        expected.autoEqEnabled = true
        if (!data.power) capture("autoeq-preview")
        if (data.power) mouseClick(itemNamed("eqFileApply"))
        else keyClick(Qt.Key_Return)
        tryCompare(panel, "filePreview", null)
        compare(panel.fileError, "")
        compare(live.enabled, data.power)
        compare(live.autoEqEnabled, true)
        compare(clone(live), expected)
        compare(writes.count, 1)
        compare(notices.count, 1)
        const message = notices.signalArguments[0][0]
        verify(message.includes(data.power ? "aplicado" : "sigue desactivado"), message)
        verify(!panel.applyFilePreview(selection))
        core.refreshAll()
        compare(clone(live), expected)
        compare(itemNamed("eqProfileName").text, "Café #7 100% +")
        if (!data.power) capture("autoeq-applied")
    }

    function openFileDialog() {
        const picker = findChild(panel, "eqAutoPicker")
        verify(picker !== null)
        picker.popupType = Popup.Item
        picker.currentFolder = files.folder
        mouseClick(itemNamed("eqAutoImport"))
        tryCompare(picker, "visible", true)
        compare(picker.parentWindow, win)
        return picker
    }

    function test_picker_cancel_and_choose() {
        const before = eqState
        const picker = openFileDialog()
        cancelPicker(picker)
        compare(win.store.eqOpen, true)
        compare(panel.filePreview, null)
        assertUnchanged(before)
        openFileDialog()
        chooseFile(picker)
        tryVerify(() => !!panel.filePreview)
        compare(panel.filePreview.profile.name, "Café #7 100% +")
        tryCompare(itemNamed("eqFileApply"), "activeFocus", true)
        assertUnchanged(before)
    }

    function test_picker_escape_and_search() {
        const before = eqState
        const old = readLocalFile()
        mouseClick(itemNamed("eqAutoSearch"))
        tryCompare(panel, "searchOpen", true)
        verify(!panel.applyFilePreview(old))
        const picker = openFileDialog()
        tryVerify(() => !!withText("Cancelar"))
        keyClick(Qt.Key_Escape)
        tryCompare(picker, "visible", false)
        compare(win.store.eqOpen, true)
        compare(panel.filePreview, null)
        assertUnchanged(before)
    }

    function test_picker_profile_switch() {
        const picker = openFileDialog()
        const next = clone(live)
        next.preset = "Flat"
        verify(win.store.saveEqualizer(next))
        const before = eqState
        writes.clear()
        chooseFile(picker)
        compare(panel.filePreview, null)
        verify(panel.fileError.includes("cambió"))
        assertUnchanged(before)
    }

    function chooseFile(picker) {
        const file = "Café #7 100% + ParametricEQ.txt"
        tryVerify(() => withText(file) !== null, 3000)
        waitForPolish(win)
        mouseClick(withText(file))
        tryCompare(picker, "selectedFile", files.valid)
        verify(String(picker.selectedFile).includes("%23"))
        verify(String(picker.selectedFile).includes("%25"))
        const open = withText("Abrir")
        verify(!!open)
        mouseClick(open)
        tryCompare(picker, "visible", false)
    }
}
