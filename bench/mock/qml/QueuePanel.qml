import QtQuick

Rectangle {
    id: root

    property Store store

    width: 360
    color: store ? store.theme.elevated : "#141414"

    Rectangle {
        anchors.left: parent.left
        width: 1
        height: parent.height
        color: store ? store.theme.borderStrong : "#333333"
    }

    Item {
        id: bar
        x: 18
        width: parent.width - 36
        height: 54

        Text {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: "COLA DE REPRODUCCIÓN"
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.2
        }

        Text {
            anchors.right: close.left
            anchors.rightMargin: 14
            anchors.verticalCenter: parent.verticalCenter
            text: "Vaciar"
            color: store ? store.theme.muted : "#888888"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 11

            MouseArea {
                anchors.fill: parent
                anchors.margins: -6
                onClicked: store.clearQueue()
            }
        }

        Rectangle {
            id: close
            width: 28
            height: 28
            radius: 14
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            color: closeHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"

            Text {
                anchors.centerIn: parent
                text: "×"
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.pixelSize: 17
            }

            HoverHandler { id: closeHover }

            MouseArea {
                anchors.fill: parent
                onClicked: store.queueOpen = false
            }
        }
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 18
        anchors.rightMargin: 18
        anchors.top: bar.bottom
        height: 1
        color: store ? store.theme.border : "#1a1a1a"
    }

    Text {
        id: nowLabel
        x: 18
        y: bar.y + bar.height + 14
        text: "AHORA SUENA"
        color: store ? store.theme.muted : "#888888"
        font.family: store ? store.theme.font : "Segoe UI Variable"
        font.pixelSize: 9
        font.weight: 600
        font.letterSpacing: 1.1
    }

    Item {
        id: nowRow
        x: 18
        y: nowLabel.y + 20
        width: parent.width - 36
        height: 58

        Rectangle {
            id: nowCover
            width: 44
            height: 44
            radius: 5
            anchors.verticalCenter: parent.verticalCenter
            color: store ? store.theme.coverBg : "#121212"
            clip: true

            Image {
                anchors.fill: parent
                source: store && store.currentTrack ? store.currentTrack.cover : ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        Text {
            x: 56
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: -8
            width: parent.width - 56 - 28
            text: store && store.currentTrack ? store.currentTrack.title : ""
            color: store ? store.theme.text : "#f3f3f4"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 13
            font.weight: 600
            elide: Text.ElideRight
        }

        Text {
            x: 56
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: 9
            text: store && store.currentTrack ? store.currentTrack.artist : ""
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 11
        }

        Item {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: 18
            height: 16

            Rectangle {
                x: 0
                y: parent.height - height
                width: 3
                height: 3 + 10 * (store ? store.kick : 0.3)
                radius: 1.5
                color: store ? store.theme.accent : "#ededed"
            }
            Rectangle {
                x: 6
                y: parent.height - height
                width: 3
                height: 3 + 10 * (store ? store.low : 0.5)
                radius: 1.5
                color: store ? store.theme.accent : "#ededed"
            }
            Rectangle {
                x: 12
                y: parent.height - height
                width: 3
                height: 3 + 10 * (store ? store.mid : 0.2)
                radius: 1.5
                color: store ? store.theme.accent : "#ededed"
            }
        }
    }

    Text {
        id: nextLabel
        x: 18
        y: nowRow.y + nowRow.height + 16
        text: "A CONTINUACIÓN · " + (store ? Math.max(0, store.queue.length - store.queuePos - 1) : 0)
        color: store ? store.theme.muted : "#888888"
        font.family: store ? store.theme.font : "Segoe UI Variable"
        font.pixelSize: 9
        font.weight: 600
        font.letterSpacing: 1.1
    }

    ListView {
        id: nextList
        x: 18
        y: nextLabel.y + 18
        width: parent.width - 36
        height: parent.height - y - 14
        clip: true
        model: store ? store.queue.slice(store.queuePos + 1) : []
        boundsBehavior: Flickable.StopAtBounds

        delegate: Rectangle {
            width: nextList.width
            height: 48
            radius: 6
            color: rowHover.hovered ? (store ? store.theme.hover : "#0c0c0c") : "transparent"
            Behavior on color {
                ColorAnimation { duration: store ? store.theme.durFast : 110 }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: store.playTrack(modelData)
            }

            Rectangle {
                id: rowCover
                width: 32
                height: 32
                radius: 4
                anchors.verticalCenter: parent.verticalCenter
                color: store ? store.theme.coverBg : "#121212"
                clip: true

                Image {
                    anchors.fill: parent
                    source: store ? store.data.allTracks[modelData].cover : ""
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
            }

            Text {
                x: 44
                width: parent.width - 44 - 66
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: -7
                text: store ? store.data.allTracks[modelData].title : ""
                color: store ? store.theme.text : "#f3f3f4"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 12
                elide: Text.ElideRight
            }

            Text {
                x: 44
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: 9
                text: store ? store.data.allTracks[modelData].artist : ""
                color: store ? store.theme.textSecondary : "#b8b8b8"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 11
            }

            Text {
                anchors.right: parent.right
                anchors.rightMargin: 24
                anchors.verticalCenter: parent.verticalCenter
                text: "×"
                color: store ? store.theme.muted : "#888888"
                font.pixelSize: 14

                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -6
                    onClicked: store.removeFromQueue(store.queuePos + 1 + index)
                }
            }

            HoverHandler { id: rowHover }
        }
    }
}
