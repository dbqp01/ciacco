pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store
    required property string pluginId
    required property string remoteId
    property var media: null
    readonly property bool available: !!remoteId && typeof store.canReactToPluginTrack === "function"
                                      && store.canReactToPluginTrack(pluginId)
    readonly property string key: JSON.stringify([pluginId, remoteId])
    property var popup: null
    signal receivedFocus()

    width: button.width
    height: button.height
    onKeyChanged: popup?.close()

    IconButton {
        id: button
        objectName: root.objectName + "-open"
        icon: "more"
        tooltip: qsTr("Reacciones para esta pista")
        buttonSize: 30
        iconSize: 16
        enabled: root.available
        onActiveFocusChanged: if (activeFocus) root.receivedFocus()
        onClicked: {
            const reaction = root.store.pluginTrackReaction(root.pluginId, root.remoteId);
            if (!reaction) {
                root.store.showToast(qsTr("No se pudo leer la reacción."));
                return;
            }
            if (!root.popup) root.popup = menuComponent.createObject(root, {parent: button});
            root.popup.reaction = reaction;
            root.popup.trackKey = root.key;
            root.popup.popup(button, button.width - root.popup.width, button.height + 3);
        }
    }

    Component {
        id: menuComponent

        Menu {
            id: menu
            objectName: "pluginTrackReactionMenu"
            popupType: Popup.Item
            width: 240
            property string reaction: "none"
            property string trackKey

            function choose(value) {
                if (root.available && trackKey === root.key)
                    root.store.setPluginTrackReaction(root.pluginId, root.remoteId, value, root.media);
            }

            GestureMenuItem {
                enabled: false
                text: qsTr("Solo en este dispositivo")
            }
            GestureMenuItem {
                objectName: "pluginTrackReactionLike"
                text: qsTr("Me gusta")
                checkable: true
                checked: menu.reaction === "like"
                onTriggered: menu.choose("like")
            }
            GestureMenuItem {
                objectName: "pluginTrackReactionDislike"
                text: qsTr("No me gusta")
                checkable: true
                checked: menu.reaction === "dislike"
                onTriggered: menu.choose("dislike")
            }
            GestureMenuItem {
                objectName: "pluginTrackReactionClear"
                text: qsTr("Quitar reacción")
                enabled: menu.reaction !== "none"
                onTriggered: menu.choose("none")
            }
            onClosed: if (root.visible) button.forceActiveFocus(Qt.PopupFocusReason)
        }
    }
}
