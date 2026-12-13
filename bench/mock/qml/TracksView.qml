import QtQuick

Item {
    id: root

    property Store store

    ViewHeader {
        id: viewHeader
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        store: root.store
        title: "Canciones"
        detail: "416 canciones · 23.8 horas"
    }

    Item {
        id: tableHead
        x: 24
        anchors.top: viewHeader.bottom
        anchors.topMargin: 8
        width: parent.width - 48
        height: 32

        function sortBy(key) {
            if (store.trackSort === key)
                store.trackSortAsc = !store.trackSortAsc
            else {
                store.trackSort = key
                store.trackSortAsc = true
            }
        }

        Text {
            x: 6
            anchors.verticalCenter: parent.verticalCenter
            text: "#"
            color: store ? store.theme.muted : "#888888"
            font.family: store ? store.theme.mono : "Cascadia Mono"
            font.pixelSize: 10
        }

        Text {
            x: 42
            anchors.verticalCenter: parent.verticalCenter
            text: "TÍTULO" + (store && store.trackSort === "title" ? (store.trackSortAsc ? "  ↑" : "  ↓") : "")
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.0

            MouseArea {
                anchors.fill: parent
                anchors.margins: -6
                onClicked: tableHead.sortBy("title")
            }
        }

        Text {
            x: parent.width - 520
            anchors.verticalCenter: parent.verticalCenter
            text: "ARTISTA" + (store && store.trackSort === "artist" ? (store.trackSortAsc ? "  ↑" : "  ↓") : "")
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.0

            MouseArea {
                anchors.fill: parent
                anchors.margins: -6
                onClicked: tableHead.sortBy("artist")
            }
        }

        Text {
            x: parent.width - 300
            anchors.verticalCenter: parent.verticalCenter
            text: "ÁLBUM" + (store && store.trackSort === "album" ? (store.trackSortAsc ? "  ↑" : "  ↓") : "")
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.0

            MouseArea {
                anchors.fill: parent
                anchors.margins: -6
                onClicked: tableHead.sortBy("album")
            }
        }

        Text {
            anchors.right: parent.right
            anchors.rightMargin: 42
            anchors.verticalCenter: parent.verticalCenter
            text: "DURACIÓN" + (store && store.trackSort === "duration" ? (store.trackSortAsc ? "  ↑" : "  ↓") : "")
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.0

            MouseArea {
                anchors.fill: parent
                anchors.margins: -6
                onClicked: tableHead.sortBy("duration")
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: store ? store.theme.border : "#1a1a1a"
        }
    }

    ListView {
        id: list
        objectName: "tracksList"
        x: 24
        anchors.top: tableHead.bottom
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 10
        width: parent.width - 48
        clip: true
        model: store ? store.sortedTracks() : []
        boundsBehavior: Flickable.StopAtBounds
        cacheBuffer: 400

        delegate: Rectangle {
            width: list.width
            height: 50
            radius: 6
            color: store.currentIndex === modelData.index
                   ? (store ? store.theme.accentSoft : "#101820")
                   : (rowHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent")
            Behavior on color {
                ColorAnimation { duration: store ? store.theme.durFast : 110 }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: store.playTrack(modelData.index)
            }

            Rectangle {
                width: 2.5
                height: 20
                radius: 1.25
                x: 0
                anchors.verticalCenter: parent.verticalCenter
                color: store ? store.theme.accent : "#ededed"
                opacity: store.currentIndex === modelData.index ? 1 : 0
                visible: opacity > 0
                Behavior on opacity {
                    NumberAnimation { duration: store ? store.theme.durMed : 190 }
                }
            }

            // Live equalizer on the playing row, like the real app's eq bars.
            Item {
                x: 8
                width: 26
                height: 18
                anchors.verticalCenter: parent.verticalCenter
                visible: store.currentIndex === modelData.index

                Rectangle {
                    x: 0
                    y: parent.height - height
                    width: 2.5
                    height: 4 + 10 * store.kick
                    radius: 1
                    color: store.theme.accent
                }
                Rectangle {
                    x: 5
                    y: parent.height - height
                    width: 2.5
                    height: 4 + 10 * store.low
                    radius: 1
                    color: store.theme.accent
                }
                Rectangle {
                    x: 10
                    y: parent.height - height
                    width: 2.5
                    height: 4 + 10 * store.mid
                    radius: 1
                    color: store.theme.accent
                }
            }

            Text {
                x: 8
                anchors.verticalCenter: parent.verticalCenter
                width: 26
                visible: store.currentIndex !== modelData.index
                text: index + 1
                color: store ? store.theme.muted : "#888888"
                font.family: store ? store.theme.mono : "Cascadia Mono"
                font.pixelSize: 11
            }

            Rectangle {
                id: rowCover
                x: 42
                width: 34
                height: 34
                radius: 4
                anchors.verticalCenter: parent.verticalCenter
                color: store ? store.theme.coverBg : "#121212"
                clip: true

                Image {
                    anchors.fill: parent
                    source: modelData.cover
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
            }

            Text {
                x: 86
                width: parent.width - 86 - 540
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.title
                color: store ? store.theme.text : "#f3f3f4"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 13
                font.weight: store.currentIndex === modelData.index ? 600 : 500
                elide: Text.ElideRight
            }

            Text {
                x: parent.width - 520
                width: 200
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.artist
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 12
                elide: Text.ElideRight
            }

            Text {
                x: parent.width - 300
                width: 220
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.album
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 12
                elide: Text.ElideRight
            }

            Text {
                anchors.right: parent.right
                anchors.rightMargin: 46
                anchors.verticalCenter: parent.verticalCenter
                text: store.formatTime(modelData.duration)
                color: store ? store.theme.muted : "#888888"
                font.family: store ? store.theme.mono : "Cascadia Mono"
                font.pixelSize: 11
            }

            Text {
                anchors.right: parent.right
                anchors.rightMargin: 14
                anchors.verticalCenter: parent.verticalCenter
                text: store.lovedIndices.indexOf(modelData.index) >= 0 ? "♥" : "♡"
                color: store.lovedIndices.indexOf(modelData.index) >= 0
                       ? store.theme.love
                       : store.theme.muted
                font.family: "Segoe UI Symbol"
                font.pixelSize: 15

                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -6
                    onClicked: store.toggleLove(modelData.index)
                }
            }

            HoverHandler { id: rowHover }
        }
    }
}
