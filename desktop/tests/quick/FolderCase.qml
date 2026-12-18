import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

TestCase {
    property alias win: player
    Main { id: player }
    when: windowShown && win.visible

    function capture(label) {
        if (captureDir.length > 0) {
            wait(60)
            verify(shell.captureWindow(win, captureDir + "/" + label + ".png"))
        }
    }

    // Repeater and ListView delegates need not be QObject children of their
    // visual parents. Walk the visible item tree, as the user would see it.
    function visibleItem(predicate, item = win.contentItem) {
        if (!item || !item.visible) return null
        if (predicate(item)) return item
        for (const child of item.children) {
            const found = visibleItem(predicate, child)
            if (found) return found
        }
        return null
    }

    function itemNamed(name) {
        return visibleItem(item => item.objectName === name)
    }

    function button(label) {
        return visibleItem(item => item.text === label && typeof item.triggerAction === "function")
    }

    function withText(label) {
        return visibleItem(item => item.text === label)
    }

    function cancelPicker(picker) {
        const cancel = withText("Cancelar")
        verify(cancel !== null)
        mouseClick(cancel)
        tryCompare(picker, "visible", false)
    }

    function openPicker(action) {
        const picker = findChild(win, "musicFolderDialog")
        verify(picker !== null)
        verify(action && action.visible && action.enabled, "Missing folder button")
        picker.popupType = Popup.Item
        const url = String(musicFolder)
        picker.currentFolder = url.slice(0, url.lastIndexOf("/") + 1)
        mouseClick(action)
        tryCompare(picker, "visible", true)
        compare(picker.parentWindow, win)
        return picker
    }

    function choose(action, folder) {
        const picker = openPicker(action)
        // Click the real delegate and the chooser's own acceptance control.
        // No --import, direct Store.addFolder, or selectedFolder assignment.
        const name = folder === musicFolder ? "Música #1 100% +" : "Vacía"
        tryVerify(() => withText(name) !== null, 3000, "Missing: " + name)
        const entry = withText(name)
        let list = entry.parent
        while (list && typeof list.positionViewAtEnd !== "function") list = list.parent
        if (list) {
            list.positionViewAtEnd()
            waitForPolish(list)
        }
        mouseClick(entry)
        tryCompare(picker, "selectedFolder", folder, 1000)
        capture("picker")
        const accept = withText("Añadir")
        verify(accept !== null)
        mouseClick(accept)
        tryCompare(picker, "visible", false)
        tryVerify(() => win.store.scanJob !== null && !win.store.scanning, 10000)
        compare(win.store.scanJob.state, "done")
    }
}
