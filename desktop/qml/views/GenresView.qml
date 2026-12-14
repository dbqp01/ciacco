import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    function seedHue(text) {
        let hash = 0;
        const value = String(text || "ciacco");
        for (let i = 0; i < value.length; ++i) {
            hash = (hash * 31 + value.charCodeAt(i)) % 997;
        }
        return hash / 997;
    }

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 88

        Text {
            x: Theme.pagePadding - 1
            y: 15
            text: root.store.selectedGenre.length > 0 ? qsTr("Género") : qsTr("Géneros")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 30
            font.weight: 700
            font.letterSpacing: -0.7
        }

        Text {
            anchors.left: parent.left
            anchors.leftMargin: Theme.pagePadding
            anchors.top: parent.top
            anchors.topMargin: 56
            text: root.store.selectedGenre.length > 0
                  ? root.store.selectedGenre
                  : root.store.genreCount + (root.store.genreCount === 1 ? qsTr(" género") : qsTr(" géneros"))
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: 12
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.border
        }
    }

    // ----- Genre grid -----
    Item {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        visible: root.store.selectedGenre.length === 0

        Item {
            anchors.fill: parent
            anchors.leftMargin: Theme.pagePadding
            anchors.rightMargin: Theme.pagePadding

            GridView {
                id: catalogGrid
                anchors.fill: parent
                anchors.topMargin: 12
                readonly property int columns: Math.max(1, Math.min(6, Math.floor(width / 180)))
                cellWidth: Math.max(1, Math.floor(width / columns))
                cellHeight: 134
                cacheBuffer: cellHeight
                clip: true
                model: root.store.genres
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                delegate: Item {
                    id: cell
                    required property var modelData
                    width: catalogGrid.cellWidth
                    height: catalogGrid.cellHeight

                    Rectangle {
                        id: genreCard
                        x: 8
                        y: 8
                        readonly property var modelData: cell.modelData
                        readonly property real hue: root.seedHue(modelData.name)
                        width: Math.max(1, Math.min(240, cell.width - 16))
                        height: 116
                        radius: Theme.radiusLg
                        color: Qt.hsla(hue, Theme.dark ? 0.3 : 0.32, Theme.dark ? 0.11 : 0.84, 1)
                        border.width: 1
                        border.color: genrePointer.containsMouse ? Theme.borderStrong : Theme.border
                        scale: Theme.motion && genrePointer.containsMouse ? 1.008 : 1
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.name
                        Accessible.onPressAction: root.store.openGenre(modelData.name)

                        Behavior on scale {
                            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
                        }

                        Column {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.leftMargin: 16
                            anchors.rightMargin: 16
                            anchors.bottomMargin: 14
                            spacing: 2

                            Text {
                                width: parent.width
                                text: genreCard.modelData.name
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 21
                                font.weight: 700
                                elide: Text.ElideRight
                            }

                            Text {
                                text: genreCard.modelData.trackCount
                                      + (genreCard.modelData.trackCount === 1 ? qsTr(" canción  /  ") : qsTr(" canciones  /  "))
                                      + genreCard.modelData.albumCount
                                      + (genreCard.modelData.albumCount === 1 ? qsTr(" álbum") : qsTr(" álbumes"))
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 11
                            }
                        }

                        Rectangle {
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 12
                            width: 26
                            height: 26
                            radius: Theme.radiusSm
                            color: Theme.accent
                            opacity: genrePointer.containsMouse ? 1 : 0
                            visible: opacity > 0

                            AppIcon {
                                anchors.centerIn: parent
                                width: 12
                                height: 12
                                name: "chevron-right"
                                color: Theme.accentText
                            }
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: Theme.radiusLg
                            color: "transparent"
                            border.width: 1
                            border.color: Theme.accentRing
                            visible: genreCard.activeFocus
                        }

                        MouseArea {
                            id: genrePointer
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                genreCard.forceActiveFocus();
                                root.store.openGenre(genreCard.modelData.name);
                            }
                        }

                        Keys.onPressed: function (event) {
                            if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                                root.store.openGenre(genreCard.modelData.name);
                                event.accepted = true;
                            }
                        }
                    }
                }
            }

            EmptyState {
                visible: root.store.genreCount === 0
                width: parent.width
                height: 260
                anchors.verticalCenter: parent.verticalCenter
                icon: "genres"
                title: qsTr("Sin géneros")
                body: qsTr("Los géneros se crean a partir de las etiquetas de tu música.")
                actionText: qsTr("Añadir música")
                onAction: root.store.requestMusicFolder()
            }
        }
    }

    // ----- Genre detail -----
    Item {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        visible: root.store.selectedGenre.length > 0

        ListView {
            id: detailTracks
            anchors.fill: parent
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.store.selectedGenreTracks
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            footer: Item { width: 1; height: 16 }

            Connections {
                target: root.store
                function onSelectedGenreChanged() { detailTracks.positionViewAtBeginning(); }
            }

            header: Item {
                width: detailTracks.width
                height: genreDetailColumn.implicitHeight + 20

                Column {
                    id: genreDetailColumn
                    x: Theme.pagePadding
                    y: 14
                    width: parent.width - Theme.pagePadding * 2
                    spacing: 16

                    ActionButton {
                        text: qsTr("Todos los géneros")
                        icon: "chevron-left"
                        small: true
                        onClicked: root.store.selectedGenre = ""
                    }

                    Row {
                        width: parent.width
                        spacing: 18

                        Rectangle {
                            width: 128
                            height: 128
                            radius: Theme.radiusLg
                            color: Qt.hsla(root.seedHue(root.store.selectedGenre), Theme.dark ? 0.3 : 0.32,
                                           Theme.dark ? 0.11 : 0.84, 1)
                            border.width: 1
                            border.color: Theme.border

                            Text {
                                anchors.centerIn: parent
                                text: root.store.selectedGenre.substring(0, 2).toUpperCase()
                                color: Theme.textSecondary
                                font.family: Theme.display
                                font.pixelSize: 38
                                font.weight: 700
                            }
                        }

                        Column {
                            width: parent.width - 146
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6

                            Text {
                                width: parent.width
                                text: root.store.selectedGenre
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 34
                                font.weight: 700
                                elide: Text.ElideRight
                            }

                            Text {
                                text: root.store.selectedGenreTracks.length
                                      + (root.store.selectedGenreTracks.length === 1 ? qsTr(" canción") : qsTr(" canciones"))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                            }

                            Row {
                                spacing: 8

                                ActionButton {
                                    text: qsTr("Reproducir")
                                    icon: "play"
                                    primary: true
                                    onClicked: root.store.playGenre(root.store.selectedGenre)
                                }
                                ActionButton {
                                    text: qsTr("Aleatorio")
                                    icon: "shuffle"
                                    onClicked: {
                                        const list = root.store.selectedGenreTracks.slice();
                                        for (let i = list.length - 1; i > 0; --i) {
                                            const j = Math.floor(Math.random() * (i + 1));
                                            const temp = list[i];
                                            list[i] = list[j];
                                            list[j] = temp;
                                        }
                                        root.store.playTracksList(list, 0);
                                    }
                                }
                            }
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: Theme.border
                    }

                }
            }

            delegate: Item {
                id: genreTrackDelegate
                required property var modelData
                required property int index
                x: Theme.pagePadding
                width: ListView.view.width - Theme.pagePadding * 2
                height: 54

                TrackRow {
                    width: parent.width
                    store: root.store
                    track: genreTrackDelegate.modelData
                    index: genreTrackDelegate.index
                    externalPlayback: true
                    onPlayRequested: root.store.playTracksList(root.store.selectedGenreTracks, genreTrackDelegate.index)
                    showAlbum: true
                }
            }
        }
    }
}
