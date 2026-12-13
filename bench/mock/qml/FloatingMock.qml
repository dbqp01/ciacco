import QtQuick
import QtQuick.Window

Window {
    id: win

    property Store store

    width: 360
    height: 440
    color: "transparent"
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.NoDropShadowWindowHint
    title: "Ciacco flotante"

    onVisibleChanged: if (visible) cardIntro.start()

    Rectangle {
        id: card
        anchors.fill: parent
        radius: 18
        color: store ? store.theme.elevated : "#141414"
        border.width: 1
        border.color: store ? store.theme.borderStrong : "#333333"

        ParallelAnimation {
            id: cardIntro
            NumberAnimation {
                target: card; property: "scale"; from: 0.96; to: 1
                duration: 220; easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: card; property: "opacity"; from: 0; to: 1
                duration: 180
            }
        }

        Rectangle {
            id: bar
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 42
            color: "transparent"

            MouseArea {
                anchors.fill: parent
                onPressed: win.startSystemMove()
            }

            Image {
                x: 16
                anchors.verticalCenter: parent.verticalCenter
                width: 16
                height: 16
                source: "../assets/ciacco-mark.png"
                fillMode: Image.PreserveAspectFit
            }

            Text {
                x: 40
                anchors.verticalCenter: parent.verticalCenter
                text: "Ciacco"
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 12
                font.weight: 700
            }

            Rectangle {
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                width: 24
                height: 24
                radius: 12
                color: closeHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "×"
                    color: store ? store.theme.textSecondary : "#b8b8b8"
                    font.pixelSize: 15
                }

                HoverHandler { id: closeHover }

                MouseArea {
                    anchors.fill: parent
                    onClicked: store.floatingOpen = false
                }
            }
        }

        Rectangle {
            id: cover
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: bar.bottom
            width: 148
            height: 148
            radius: 10
            color: store ? store.theme.coverBg : "#121212"
            clip: true
            transformOrigin: Item.Center
            scale: 1 + 0.02 * (store && store.playing ? store.low : 0)

            Image {
                anchors.fill: parent
                source: store && store.currentTrack ? store.currentTrack.cover : ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        Text {
            id: title
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 22
            anchors.rightMargin: 22
            anchors.top: cover.bottom
            anchors.topMargin: 12
            horizontalAlignment: Text.AlignHCenter
            text: store && store.currentTrack ? store.currentTrack.title : ""
            color: store ? store.theme.text : "#f3f3f4"
            font.family: store ? store.theme.serif : "Palatino Linotype"
            font.pixelSize: 18
            font.weight: 700
            elide: Text.ElideRight
        }

        Text {
            id: artist
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 22
            anchors.rightMargin: 22
            anchors.top: title.bottom
            anchors.topMargin: 1
            horizontalAlignment: Text.AlignHCenter
            text: store && store.currentTrack ? store.currentTrack.artist : ""
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 12
            elide: Text.ElideRight
        }

        Text {
            id: lyric
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 22
            anchors.rightMargin: 22
            anchors.top: artist.bottom
            anchors.topMargin: 9
            height: 30
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: store && store.currentLyrics.length
                  ? store.currentLyrics[Math.min(store.currentLyricIndex, store.currentLyrics.length - 1)].text
                  : ""
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 12
            elide: Text.ElideRight
            maximumLineCount: 1
        }

        Item {
            id: seek
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 22
            anchors.rightMargin: 22
            anchors.top: lyric.bottom
            anchors.topMargin: 4
            height: 16

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                height: 2
                radius: 1
                color: store ? store.theme.active : "#333333"
            }

            Rectangle {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width * (store ? store.progress : 0)
                height: 2
                radius: 1
                color: store ? store.theme.text : "#f3f3f4"
            }

            MouseArea {
                anchors.fill: parent
                onClicked: function (mouse) { store.seekFraction(mouse.x / width) }
            }
        }

        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: seek.bottom
            anchors.topMargin: 8
            spacing: 16

            IconButton {
                store: win.store
                glyph: "⏮"
                size: 34
                onClicked: store.prev()
            }

            Item {
                width: 46
                height: 46
                scale: press.pressed ? 0.9 : hover.hovered ? 1.06 : 1
                Behavior on scale {
                    NumberAnimation { duration: 110; easing.type: Easing.OutCubic }
                }

                HoverHandler { id: hover }

                Rectangle {
                    anchors.fill: parent
                    radius: 23
                    color: store ? store.theme.accent : "#ededed"
                }

                Text {
                    anchors.centerIn: parent
                    text: store && store.playing ? "❚❚" : "▶"
                    color: store ? store.theme.accentText : "#111114"
                    font.family: "Segoe UI Symbol"
                    font.pixelSize: store && store.playing ? 13 : 16
                }

                MouseArea {
                    id: press
                    anchors.fill: parent
                    onClicked: store.togglePlay()
                }
            }

            IconButton {
                store: win.store
                glyph: "⏭"
                size: 34
                onClicked: store.next()
            }
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10
            text: store && store.currentTrack
                  ? store.formatTime(store.positionMs) + " / " + store.formatTime(store.currentTrack.duration)
                  : ""
            color: store ? store.theme.muted : "#888888"
            font.family: store ? store.theme.mono : "Cascadia Mono"
            font.pixelSize: 10
        }
    }
}
