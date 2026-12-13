import QtQuick

Item {
    id: root

    property Store store
    property real bottomInset: 0

    Item {
        id: topBar
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 52

        MobileIconButton {
            x: 6
            anchors.verticalCenter: parent.verticalCenter
            store: root.store
            kind: "down"
            onClicked: root.store.closeNowPlaying()
        }

        Text {
            anchors.centerIn: parent
            text: "REPRODUCIENDO AHORA"
            color: root.store ? root.store.theme.textSecondary : "#b8b8b8"
            font.family: root.store ? root.store.theme.font : "Roboto"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.4
        }

        MobileIconButton {
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            store: root.store
            glyph: root.store && root.store.lovedIndices.indexOf(root.store.currentIndex) >= 0 ? "♥" : "♡"
            active: root.store && root.store.lovedIndices.indexOf(root.store.currentIndex) >= 0
            onClicked: root.store.toggleLove(root.store.currentIndex)
        }
    }

    Rectangle {
        id: cover
        anchors.horizontalCenter: parent.horizontalCenter
        y: topBar.height + 14
        width: Math.max(120, Math.min(parent.width - 64, parent.height * 0.33))
        height: width
        radius: 14
        color: root.store ? root.store.theme.coverBg : "#121212"
        clip: true
        scale: root.store && root.store.playing ? 1 + 0.012 * root.store.low : 1

        Image {
            anchors.fill: parent
            source: root.store && root.store.currentTrack ? root.store.currentTrack.cover : ""
            fillMode: Image.PreserveAspectCrop
            asynchronous: false
        }
    }

    Text {
        id: title
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: cover.bottom
        anchors.topMargin: 18
        width: parent.width - 48
        horizontalAlignment: Text.AlignHCenter
        text: root.store && root.store.currentTrack ? root.store.currentTrack.title : ""
        color: root.store ? root.store.theme.text : "#f3f3f4"
        font.family: root.store ? root.store.theme.serif : "Noto Serif"
        font.pixelSize: 23
        font.weight: 700
        elide: Text.ElideRight
    }

    Text {
        id: artist
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: title.bottom
        anchors.topMargin: 2
        width: parent.width - 48
        horizontalAlignment: Text.AlignHCenter
        text: root.store && root.store.currentTrack
              ? root.store.currentTrack.artist + "  ·  " + root.store.currentTrack.album
              : ""
        color: root.store ? root.store.theme.textSecondary : "#b8b8b8"
        font.family: root.store ? root.store.theme.font : "Roboto"
        font.pixelSize: 12
        elide: Text.ElideRight
    }

    Item {
        id: seek
        x: 26
        width: parent.width - 52
        anchors.top: artist.bottom
        anchors.topMargin: 18
        height: 26

        Rectangle {
            id: track
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            height: 3
            radius: 1.5
            color: root.store ? root.store.theme.active : "#333333"
        }

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: track.width * (root.store ? root.store.progress : 0)
            height: track.height
            radius: track.radius
            color: root.store ? root.store.theme.text : "#f3f3f4"
        }

        MouseArea {
            anchors.fill: parent
            onPressed: function (mouse) { root.store.seekFraction(mouse.x / width) }
            onPositionChanged: function (mouse) {
                if (pressed)
                    root.store.seekFraction(mouse.x / width)
            }
        }
    }

    Text {
        x: seek.x
        anchors.top: seek.bottom
        text: root.store ? root.store.formatTime(root.store.positionMs) : "0:00"
        color: root.store ? root.store.theme.textSecondary : "#b8b8b8"
        font.family: root.store ? root.store.theme.mono : "monospace"
        font.pixelSize: 10
    }

    Text {
        anchors.right: seek.right
        anchors.top: seek.bottom
        text: root.store && root.store.currentTrack ? root.store.formatTime(root.store.currentTrack.duration) : "0:00"
        color: root.store ? root.store.theme.textSecondary : "#b8b8b8"
        font.family: root.store ? root.store.theme.mono : "monospace"
        font.pixelSize: 10
    }

    Row {
        id: controls
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: seek.bottom
        anchors.topMargin: 14
        spacing: 6

        MobileIconButton {
            store: root.store
            glyph: "⇄"
            active: root.store && root.store.shuffle
            onClicked: root.store.toggleShuffle()
        }

        MobileIconButton {
            store: root.store
            kind: "prev"
            onClicked: root.store.prev()
        }

        Item {
            width: 64
            height: 64

            Rectangle {
                anchors.fill: parent
                radius: 32
                color: root.store ? root.store.theme.accent : "#ededed"
                scale: press.pressed ? 0.94 : 1
            }

            TransportIcon {
                anchors.centerIn: parent
                width: 26
                height: 26
                kind: root.store && root.store.playing ? "pause" : "play"
                color: root.store ? root.store.theme.accentText : "#111114"
            }

            MouseArea {
                id: press
                anchors.fill: parent
                onClicked: root.store.togglePlay()
            }
        }

        MobileIconButton {
            store: root.store
            kind: "next"
            onClicked: root.store.next()
        }

        MobileIconButton {
            store: root.store
            kind: "loop"
            active: root.store && root.store.loopMode > 0
            onClicked: root.store.cycleLoop()
        }
    }

    ListView {
        id: lyrics
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: controls.bottom
        anchors.topMargin: 12
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.bottomInset + 10
        clip: true
        spacing: 4
        model: root.store ? root.store.currentLyrics : []
        boundsBehavior: Flickable.StopAtBounds

        Component.onCompleted: positionViewAtIndex(Math.max(0, root.store.currentLyricIndex - 1),
                                                  ListView.Beginning)

        delegate: Item {
            width: lyrics.width
            height: dim.implicitHeight + 12

            property bool active: index === root.store.currentLyricIndex

            Text {
                id: dim
                x: 26
                width: parent.width - 52
                text: modelData.text
                color: root.store ? root.store.theme.text : "#f3f3f4"
                opacity: active ? 0.42 : 0.2
                font.family: root.store ? root.store.theme.font : "Roboto"
                font.pixelSize: active ? 17 : 16
                font.weight: active ? 600 : 400
                wrapMode: Text.WordWrap
            }

            Item {
                x: dim.x
                y: dim.y
                width: dim.width * (active ? root.store.lyricProgress : 0)
                height: parent.height
                clip: true

                Text {
                    width: dim.width
                    text: modelData.text
                    color: root.store ? root.store.theme.text : "#ffffff"
                    font.family: root.store ? root.store.theme.font : "Roboto"
                    font.pixelSize: active ? 17 : 16
                    font.weight: active ? 600 : 400
                    wrapMode: Text.WordWrap
                }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: root.store.seekTo(modelData.t)
            }
        }
    }

    Connections {
        target: root.store

        function onCurrentLyricIndexChanged() {
            lyrics.positionViewAtIndex(root.store.currentLyricIndex, ListView.Center)
        }
    }
}
