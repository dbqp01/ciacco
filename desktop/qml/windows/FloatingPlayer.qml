import QtQuick
import QtQuick.Window
import Ciacco.Desktop

Window {
    id: root

    required property var store

    width: 380
    height: 112
    visible: store.settings.floatingPlayerEnabled === true
    color: "transparent"
    title: qsTr("Ciacco")
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    minimumWidth: 320
    minimumHeight: 104

    readonly property var track: store.currentTrack

    function closeFloating() {
        store.setSetting("floatingPlayerEnabled", false);
        store.floatingOpen = false;
    }

    Component.onCompleted: {
        const bounds = shell.loadBounds("floatingPlayer");
        if (bounds && bounds.width > 0 && bounds.height > 0) {
            x = bounds.x;
            y = bounds.y;
            width = Math.max(320, bounds.width);
            height = Math.max(104, bounds.height);
        }
    }

    Timer {
        id: boundsTimer
        interval: 400
        onTriggered: shell.saveBounds("floatingPlayer", root.x, root.y, root.width, root.height)
    }

    onXChanged: boundsTimer.restart()
    onYChanged: boundsTimer.restart()
    onWidthChanged: boundsTimer.restart()
    onHeightChanged: boundsTimer.restart()

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusLg
        color: Theme.glassPanel
        border.width: 1
        border.color: Theme.glassBorderStrong
        clip: true

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: Theme.radiusLg
            anchors.rightMargin: Theme.radiusLg
            height: 1
            color: Theme.glassHighlight
        }

        Rectangle {
            id: dragBar
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 22
            color: "transparent"

            MouseArea {
                anchors.fill: parent
                onPressed: root.startSystemMove()
                onDoubleClicked: {
                    shell.showWindow();
                    root.closeFloating();
                }
            }

            Text {
                x: 12
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Ciacco")
                color: Theme.faint
                font.family: Theme.font
                font.pixelSize: 11
                font.weight: 600
                font.letterSpacing: 0
            }

            IconButton {
                anchors.right: parent.right
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                icon: "close"
                tooltip: qsTr("Cerrar reproductor flotante")
                buttonSize: 20
                iconSize: 10
                onClicked: root.closeFloating()
            }
        }

        CoverArt {
            id: cover
            scale: root.store.playing ? 1 : 0.93
            Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
            x: 12
            anchors.top: dragBar.bottom
            width: 72
            height: 72
            radius: Theme.radiusSm
            title: root.track ? root.track.title : ""
            source: root.track && root.track.artworkId ? root.store.fileUrl(root.track.artworkId) : ""
        }

        Column {
            anchors.left: cover.right
            anchors.leftMargin: 10
            anchors.right: controls.left
            anchors.rightMargin: 8
            anchors.top: dragBar.bottom
            anchors.topMargin: 4
            spacing: 2

            Text {
                width: parent.width
                text: root.track ? root.track.title : qsTr("Nada en reproducción")
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: 600
                elide: Text.ElideRight
            }

            Text {
                width: parent.width
                text: root.track ? (root.track.artists || []).join(", ") : ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
            }

            SeekBar {
                width: parent.width
                height: 12
                value: root.store.progressFraction
                onSeeked: function (fraction) { root.store.seekFraction(fraction); }
            }

            Text {
                width: parent.width
                text: root.store.formatTime(root.store.positionMs)
                      + qsTr(" / ") + root.store.formatTime(root.store.durationMs)
                color: Theme.faint
                font.family: Theme.mono
                font.pixelSize: 10
            }
        }

        Row {
            id: controls
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.top: dragBar.bottom
            anchors.topMargin: 8
            spacing: 2

            IconButton {
                icon: "prev"
                tooltip: qsTr("Anterior")
                buttonSize: 26
                iconSize: 14
                anchors.verticalCenter: parent.verticalCenter
                onClicked: root.store.previous()
            }

            GestureButton {
                id: play
                width: 34; height: 34
                anchors.verticalCenter: parent.verticalCenter
                textCue: false
                padding: 0
                Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                background: Rectangle {
                    radius: Theme.radiusSm
                    color: Theme.accent
                    border.width: play.visualFocus ? 2 : 0
                    border.color: Theme.focusRing
                }
                contentItem: Item {
                    PlayGlyph {
                        anchors.centerIn: parent
                        size: 14
                        hovered: play.hovered
                        pressed: play.down
                        playing: root.store.playing
                        color: Theme.accentText
                    }
                }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                Keys.onReturnPressed: clicked()
                Keys.onEnterPressed: clicked()
                onClicked: root.store.togglePlay()
            }

            IconButton {
                icon: "next"
                tooltip: qsTr("Siguiente")
                buttonSize: 26
                iconSize: 14
                anchors.verticalCenter: parent.verticalCenter
                onClicked: root.store.next()
            }

            IconButton {
                icon: "expand"
                tooltip: qsTr("Abrir la app")
                buttonSize: 26
                iconSize: 13
                anchors.verticalCenter: parent.verticalCenter
                onClicked: {
                    shell.showWindow();
                }
            }
        }
    }
}
