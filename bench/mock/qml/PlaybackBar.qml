import QtQuick

Rectangle {
    id: root

    property Store store
    height: 88

    color: store ? store.theme.footerBg : "#000000"
    border.width: 0

    Rectangle {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: 1
        color: store ? store.theme.border : "#1a1a1a"
    }

    Item {
        id: left
        anchors.left: parent.left
        anchors.leftMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        width: 330
        height: 64

        Rectangle {
            id: cover
            width: 60
            height: 60
            radius: 5
            color: store ? store.theme.coverBg : "#121212"
            clip: true
            transformOrigin: Item.Center
            scale: 1 + 0.025 * (store && store.playing ? store.kick : 0)
            transform: Scale {
                origin.x: cover.width / 2
                origin.y: cover.height / 2
                xScale: coverHover.hovered ? 1.08 : 1
                yScale: xScale
                Behavior on xScale {
                    NumberAnimation { duration: store ? store.theme.durMed : 190; easing.type: Easing.OutCubic }
                }
            }

            HoverHandler { id: coverHover }

            Image {
                anchors.fill: parent
                source: store && store.currentTrack ? store.currentTrack.cover : ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }

            MouseArea {
                anchors.fill: parent
                onClicked: store.openNowPlaying()
            }
        }

        Text {
            id: title
            anchors.left: cover.right
            anchors.leftMargin: 12
            anchors.top: cover.top
            anchors.topMargin: 8
            anchors.right: heart.left
            anchors.rightMargin: 8
            text: store && store.currentTrack ? store.currentTrack.title : ""
            color: store ? store.theme.text : "#f3f3f4"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 15
            font.weight: 600
            elide: Text.ElideRight

            MouseArea {
                anchors.fill: parent
                onClicked: store.openNowPlaying()
            }
        }

        Text {
            id: artist
            anchors.left: title.left
            anchors.right: title.right
            anchors.top: title.bottom
            anchors.topMargin: 2
            text: store && store.currentTrack ? store.currentTrack.artist : ""
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 14
            elide: Text.ElideRight
        }

        Item {
            anchors.left: title.left
            anchors.top: artist.bottom
            anchors.topMargin: 4
            width: 20
            height: 14

            Rectangle {
                x: 0
                y: parent.height - height
                width: 2.5
                height: 4 + 9 * (store ? store.kick : 0.3)
                radius: 1
                color: store ? store.theme.accent : "#ededed"
                opacity: 0.55
            }
            Rectangle {
                x: 5
                y: parent.height - height
                width: 2.5
                height: 4 + 9 * (store ? store.low : 0.4)
                radius: 1
                color: store ? store.theme.accent : "#ededed"
                opacity: 0.55
            }
            Rectangle {
                x: 10
                y: parent.height - height
                width: 2.5
                height: 4 + 9 * (store ? store.mid : 0.3)
                radius: 1
                color: store ? store.theme.accent : "#ededed"
                opacity: 0.55
            }
            Rectangle {
                x: 15
                y: parent.height - height
                width: 2.5
                height: 4 + 9 * (store ? store.high : 0.2)
                radius: 1
                color: store ? store.theme.accent : "#ededed"
                opacity: 0.55
            }
        }

        Item {
            id: heart
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 28

            Text {
                anchors.centerIn: parent
                text: store && store.lovedIndices.indexOf(store.currentIndex) >= 0 ? "♥" : "♡"
                color: store && store.lovedIndices.indexOf(store.currentIndex) >= 0
                       ? store.theme.love
                       : store.theme.textSecondary
                font.family: "Segoe UI Symbol"
                font.pixelSize: 18
            }

            MouseArea {
                anchors.fill: parent
                onClicked: store.toggleLove(store.currentIndex)
            }
        }
    }

    Item {
        id: center
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: 8
        width: 560
        height: 72

        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            height: 40
            spacing: 8

            IconButton {
                store: root.store
                glyph: "⇄"
                active: store && store.shuffle
                size: 40
                onClicked: store.toggleShuffle()
            }

            IconButton {
                store: root.store
                glyph: "⏮"
                size: 40
                onClicked: store.prev()
            }

            Item {
                id: playBtn
                width: 40
                height: 40
                scale: pressArea.pressed ? 0.9 : playHover.hovered ? 1.08 : 1
                Behavior on scale {
                    NumberAnimation { duration: store ? store.theme.durFast : 110; easing.type: Easing.OutCubic }
                }

                HoverHandler { id: playHover }

                // Play ring pulse, straight from the real app; only while playing.
                Rectangle {
                    anchors.centerIn: parent
                    width: parent.width + 8
                    height: width
                    radius: width / 2
                    color: "transparent"
                    border.width: 1
                    border.color: store ? store.theme.accent : "#ededed"
                    visible: store && store.playing
                    opacity: 0

                    SequentialAnimation on opacity {
                        running: store && store.playing
                        loops: Animation.Infinite
                        NumberAnimation { from: 0.45; to: 0; duration: 2800; easing.type: Easing.OutCubic }
                    }
                    SequentialAnimation on scale {
                        running: store && store.playing
                        loops: Animation.Infinite
                        NumberAnimation { from: 0.92; to: 1.3; duration: 2800; easing.type: Easing.OutCubic }
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 20
                    color: store ? store.theme.accent : "#ededed"
                }

                Text {
                    anchors.centerIn: parent
                    text: store && store.playing ? "❚❚" : "▶"
                    color: store ? store.theme.accentText : "#111114"
                    font.family: "Segoe UI Symbol"
                    font.pixelSize: store && store.playing ? 13 : 15
                }

                MouseArea {
                    id: pressArea
                    anchors.fill: parent
                    onClicked: store.togglePlay()
                }
            }

            IconButton {
                store: root.store
                glyph: "⏭"
                size: 40
                onClicked: store.next()
            }

            IconButton {
                store: root.store
                glyph: "↻"
                active: store && store.loopMode > 0
                size: 40
                onClicked: store.cycleLoop()
            }
        }

        Row {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 20
            spacing: 10

            Text {
                width: 40
                height: 20
                text: store && store.currentTrack ? store.formatTime(store.positionMs) : "0:00"
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.mono : "Cascadia Mono"
                font.pixelSize: 11
                horizontalAlignment: Text.AlignRight
                verticalAlignment: Text.AlignVCenter
            }

            SeekBar {
                width: parent.width - 100
                height: 20
                value: store ? store.progress : 0
                trackColor: store ? store.theme.active : "#333333"
                fillColor: store ? store.theme.text : "#f3f3f4"
                onSeeked: function (fraction) { store.seekFraction(fraction) }
            }

            Text {
                width: 40
                height: 20
                text: store && store.currentTrack ? store.formatTime(store.currentTrack.duration) : "0:00"
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.mono : "Cascadia Mono"
                font.pixelSize: 11
                verticalAlignment: Text.AlignVCenter
            }
        }
    }

    Row {
        anchors.right: parent.right
        anchors.rightMargin: 18
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2

        IconButton {
            store: root.store
            glyph: "◔"
            onClicked: store.showToast("Temporizador: 30 min (mock)")
        }

        IconButton {
            store: root.store
            glyph: "≋"
            onClicked: store.showToast("Ecualizador: 10 bandas (mock)")
        }

        IconButton {
            store: root.store
            glyph: "☰"
            active: store && store.queueOpen
            onClicked: store.queueOpen = !store.queueOpen
        }

        IconButton {
            store: root.store
            glyph: store && store.dark ? "☀" : "☾"
            onClicked: store.toggleTheme()
        }

        IconButton {
            store: root.store
            glyph: "◖"
            onClicked: store.muted = !store.muted
        }

        Item {
            width: 96
            height: 36

            SeekBar {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                value: store ? (store.muted ? 0 : store.volume) : 0
                trackColor: store ? store.theme.active : "#333333"
                fillColor: store ? store.theme.textSecondary : "#b8b8b8"
                onSeeked: function (fraction) {
                    store.volume = fraction
                    store.muted = false
                }
            }
        }
    }
}
