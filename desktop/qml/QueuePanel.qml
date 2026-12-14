import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "queueDrawer"

    required property var store
    property Item backdropSource: null

    property bool savingPlaylist: false

    function saveQueue() {
        if (!saveForm.visible || playlistName.inputMethodComposing) return;
        if (!store.saveQueueAsPlaylist(playlistName.text)) {
            playlistName.forceActiveFocus();
            return;
        }
        playlistName.clear();
        savingPlaylist = false;
        saveToggle.forceActiveFocus();
    }

    width: 372

    GlassSurface {
        anchors.fill: parent
        backdropSource: root.backdropSource
        backdropX: root.x
        backdropY: root.y
        tint: Theme.glassDrawer
        borderColor: Theme.glassBorderStrong
        leftBorder: true
        leftHighlight: true
        topHighlight: true
    }

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 64

        Text {
            x: 17
            y: 11
            text: qsTr("Cola de reproducción")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 20
            font.weight: 600
        }

        Text {
            x: 17
            y: 40
            text: qsTr("%n pista(s)", "", root.store.queue.length)
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 11
        }

        Row {
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2

            IconButton {
                id: saveToggle
                objectName: "queueSaveToggle"
                visible: root.store.queue.length > 0
                icon: "list"
                buttonSize: 28
                iconSize: 14
                tooltip: qsTr("Guardar como lista")
                onClicked: {
                    root.savingPlaylist = !root.savingPlaylist;
                    if (root.savingPlaylist) playlistName.forceActiveFocus();
                }
            }

            IconButton {
                objectName: "queueClearRest"
                icon: "trash"
                tooltip: qsTr("Vaciar lo que sigue")
                buttonSize: 28
                iconSize: 14
                visible: root.store.queue.length > 1
                onClicked: root.store.queueClearExceptCurrent()
            }

            IconButton {
                objectName: "queueClose"
                icon: "close"
                tooltip: qsTr("Cerrar la cola")
                buttonSize: 28
                iconSize: 13
                onClicked: root.store.queueOpen = false
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.border
        }
    }

    Item {
        id: saveForm
        anchors.top: header.bottom
        anchors.left: parent.left
        anchors.leftMargin: 13
        anchors.right: parent.right
        anchors.rightMargin: 12
        visible: root.savingPlaylist && root.store.queue.length > 0
        height: visible ? 40 : 0

        TextField {
            id: playlistName
            objectName: "queueSaveName"
            anchors.left: parent.left
            anchors.right: submit.left
            anchors.rightMargin: 6
            height: 30
            leftPadding: 9; rightPadding: 9
            font.family: Theme.font; font.pixelSize: 12
            color: Theme.text
            placeholderText: qsTr("Nombre de la lista (opcional)…")
            placeholderTextColor: Theme.muted
            Accessible.name: qsTr("Nombre de la lista")
            background: Rectangle {
                radius: 4; color: Theme.bg
                border.color: playlistName.activeFocus ? Theme.accent : Theme.border
            }
            onAccepted: root.saveQueue()
        }

        Button {
            id: submit
            objectName: "queueSaveSubmit"
            anchors.right: parent.right
            width: Math.min(parent.width / 2, Math.max(66, label.implicitWidth + 22))
            height: 30
            text: qsTr("Guardar")
            focusPolicy: Qt.StrongFocus
            Keys.onReturnPressed: root.saveQueue()
            Keys.onEnterPressed: root.saveQueue()
            onClicked: root.saveQueue()
            contentItem: Text {
                id: label
                text: submit.text
                color: Theme.accentText
                font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }
            background: Rectangle {
                radius: 4; color: Theme.accent
                opacity: submit.down ? 0.8 : 1
                border.color: submit.visualFocus ? Theme.focusRing : "transparent"
                border.width: 2
            }
        }
    }

    ListView {
        id: queueList
        objectName: "queueTracks"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: saveForm.bottom
        anchors.bottom: parent.bottom
        clip: true
        model: root.store.queue
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: queueList.contentHeight > queueList.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

        delegate: Rectangle {
            id: queueRow
            objectName: "queueTrack-" + index
            required property var modelData
            required property int index
            readonly property bool current: root.store.currentQueueIndex === index
            width: ListView.view.width
            height: 58
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Reproducir %1").arg(modelData.title || "")
            Accessible.description: modelData.artist || ""
            Accessible.onPressAction: root.store.playQueueIndex(index)
            Keys.onPressed: function (event) {
                if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    root.store.playQueueIndex(index);
                    event.accepted = true;
                }
            }
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
            color: current ? Theme.accentSoft : ((queuePointer.containsMouse || activeFocus) ? Theme.hover : "transparent")
            border.width: activeFocus ? 2 : 0
            border.color: Theme.focusRing

            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: 3
                scale: queueRow.current ? 1 : 0
                Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
                color: Theme.accent
            }

            MouseArea {
                id: queuePointer
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    queueRow.forceActiveFocus();
                    root.store.playQueueIndex(queueRow.index);
                }
            }

            Item {
                x: 10
                width: 18
                height: 18
                anchors.verticalCenter: parent.verticalCenter

                Text {
                    anchors.centerIn: parent
                    visible: !queuePointer.containsMouse && !queueRow.current
                    text: queueRow.index + 1
                    color: Theme.muted
                    font.family: Theme.mono
                    font.pixelSize: 10
                }

                AppIcon {
                    anchors.centerIn: parent
                    visible: queuePointer.containsMouse && !queueRow.current
                    width: 11
                    height: 11
                    name: "play"
                    filled: true
                    color: Theme.text
                }

                Row {
                    anchors.centerIn: parent
                    spacing: 2
                    visible: queueRow.current

                    Repeater {
                        model: 3
                        Rectangle {
                            width: 2
                            height: 3 + 9 * (root.store.playing
                                             ? (index === 0 ? root.store.meters.low
                                                : index === 1 ? root.store.meters.mid : root.store.meters.high)
                                             : 0.08)
                            anchors.bottom: parent.bottom
                            color: Theme.accent
                        }
                    }
                }
            }

            CoverArt {
                x: 34
                width: 34
                height: 34
                radius: 4
                anchors.verticalCenter: parent.verticalCenter
                title: queueRow.modelData.album
                source: queueRow.modelData.artworkId ? root.store.fileUrl(queueRow.modelData.artworkId) : ""
            }

            Column {
                x: 78
                width: parent.width - (queueRow.width > 340 ? 168 : 104)
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1

                Text {
                    width: parent.width
                    text: queueRow.modelData.title
                    color: queueRow.current ? Theme.accent : Theme.text
                    font.family: Theme.font
                    font.pixelSize: 13
                    font.weight: 600
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width
                    text: queueRow.modelData.artist
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }
            }

            Text {
                anchors.right: queueActions.left
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                text: root.store.formatTime(queueRow.modelData.durationMs)
                color: Theme.muted
                font.family: Theme.mono
                font.pixelSize: 10
            }

            Row {
                id: queueActions
                anchors.right: parent.right
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                spacing: 0
                opacity: queuePointer.containsMouse || queueRow.activeFocus || activeFocus ? 1 : 0.72

                IconButton {
                    objectName: "queueUp-" + queueRow.index
                    icon: "chevron-down"
                    tooltip: qsTr("Subir en la cola")
                    buttonSize: 22
                    iconSize: 10
                    rotation: 180
                    enabled: queueRow.index > 0
                    onClicked: root.store.queueMove(queueRow.index, queueRow.index - 1)
                }

                IconButton {
                    objectName: "queueDown-" + queueRow.index
                    icon: "chevron-down"
                    tooltip: qsTr("Bajar en la cola")
                    buttonSize: 22
                    iconSize: 10
                    enabled: queueRow.index < root.store.queue.length - 1
                    onClicked: root.store.queueMove(queueRow.index, queueRow.index + 1)
                }

                IconButton {
                    objectName: "queueRemove-" + queueRow.index
                    icon: "close"
                    tooltip: qsTr("Quitar de la cola")
                    buttonSize: 22
                    iconSize: 9
                    onClicked: root.store.queueRemove(queueRow.index)
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: Theme.border
            }
        }

        footer: Item { width: 1; height: 18 }
    }

    EmptyState {
        visible: root.store.queue.length === 0
        width: parent.width - 40
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.verticalCenter: parent.verticalCenter
        icon: "queue"
        title: qsTr("La cola está vacía")
        body: qsTr("Añade canciones desde el menú de cualquier pista.")
        actionText: qsTr("Ver biblioteca")
        onAction: {
            root.store.queueOpen = false;
            root.store.go("library");
        }
    }

    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Escape) {
            root.store.queueOpen = false;
            event.accepted = true;
        }
    }
}
