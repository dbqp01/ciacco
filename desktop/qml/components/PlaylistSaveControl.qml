pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    required property var store
    required property string pluginId
    required property var media
    property bool compact: true
    property var picker: null
    readonly property string identity: JSON.stringify([pluginId, media?.remoteId ?? ""])
    implicitWidth: buttonItem.implicitWidth
    implicitHeight: buttonItem.implicitHeight
    width: implicitWidth
    height: implicitHeight
    onIdentityChanged: if (picker?.opened) picker.close()

    function showPicker() {
        if (!media?.remoteId || !store.canSaveRemotePlaylistTrack(pluginId)) return;
        if (!picker) picker = popupComponent.createObject(root);
        if (!picker) return;
        picker.source = pluginId;
        picker.song = media;
        picker.open();
    }

    Loader {
        id: buttonItem
        anchors.fill: parent
        sourceComponent: root.compact ? compactAction : labeledAction
    }
    Component {
        id: compactAction
        IconButton {
            objectName: root.objectName + "-open"
            icon: "list"
            tooltip: qsTr("Guardar en lista")
            buttonSize: 30
            iconSize: 16
            onClicked: root.showPicker()
        }
    }
    Component {
        id: labeledAction
        ActionButton {
            objectName: root.objectName + "-open"
            icon: "list"
            text: qsTr("Guardar en lista")
            onClicked: root.showPicker()
        }
    }

    Component {
        id: popupComponent
        Popup {
            id: dialog
            objectName: "saveRemotePlaylistPopup"
            property string source: ""
            property var song: null
            parent: root.Overlay.overlay
            anchors.centerIn: parent
            width: Math.min(parent?.width || 350, 350)
            padding: 16
            modal: true
            focus: true
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
            onOpened: listName.forceActiveFocus(Qt.PopupFocusReason)
            onClosed: {
                listName.clear();
                if (root.visible) buttonItem.item?.forceActiveFocus(Qt.PopupFocusReason);
            }
            background: Rectangle {
                radius: Theme.radiusMd
                border.color: Theme.borderStrong
                color: Theme.elevated
            }
            function save(path, name) {
                const app = root.store, provider = source, track = song;
                // The library update may recycle the originating result.
                dialog.close();
                app.saveRemoteTrackInPlaylist(path, name, provider, track);
            }
            contentItem: Column {
                spacing: 12
                Text {
                    width: parent.width
                    text: qsTr("Guardar en lista")
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: 17
                    font.bold: true
                }
                Text {
                    width: parent.width
                    text: qsTr("Se guarda en Ciacco, sin descargar ni vincular una cuenta.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                }
                ListView {
                    id: lists
                    width: parent.width
                    height: Math.min(contentHeight, 166)
                    visible: count > 0
                    clip: true
                    model: root.store.customPlaylists
                    ScrollBar.vertical: ScrollBar {}
                    delegate: ItemDelegate {
                        required property var modelData
                        objectName: "saveRemotePlaylistExisting"
                        width: lists.width
                        height: 34
                        text: modelData.name
                        onClicked: dialog.save(modelData.id, "")
                    }
                }
                Row {
                    spacing: 8
                    width: parent.width
                    TextField {
                        id: listName
                        objectName: "saveRemotePlaylistName"
                        width: Math.max(100, parent.width - create.width - parent.spacing)
                        height: create.height
                        placeholderText: qsTr("Nueva lista")
                        Accessible.name: qsTr("Nombre de la nueva lista")
                        onAccepted: if (text.trim()) dialog.save("", text.trim())
                    }
                    ActionButton {
                        id: create
                        objectName: "saveRemotePlaylistCreate"
                        text: qsTr("Crear y guardar")
                        primary: true
                        enabled: !!listName.text.trim()
                        onClicked: dialog.save("", listName.text.trim())
                    }
                }
            }
        }
    }
}
