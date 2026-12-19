import QtQuick
import Ciacco.Desktop

ActionButton {
    id: root

    property var store: null
    property bool allowed: true
    readonly property bool canSearch: store?.canFindStreamableMusic === true
    readonly property bool available: canSearch || store?.canBrowseStreamableMusic === true

    objectName: "collectionDiscoverMusic"
    visible: allowed && available
    primary: true
    icon: canSearch ? "search" : "home"
    text: canSearch ? qsTr("Buscar música") : qsTr("Explorar música")
    onClicked: {
        if (!canSearch) {
            store.go("home");
            return;
        }
        // Use the shell's search entry so closing it restores the collection.
        const window = root.Window.window;
        if (typeof window?.focusSearch === "function") window.focusSearch();
        else store.openSearch();
    }
}
