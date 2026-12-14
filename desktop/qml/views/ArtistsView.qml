import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    readonly property var artistInfo: root.store.selectedArtist.length > 0
                                      ? root.store.artistInfoFor(root.store.selectedArtist) : null

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 88

        Text {
            x: Theme.pagePadding - 1
            y: 15
            text: root.store.selectedArtist.length > 0 ? qsTr("Artista") : qsTr("Artistas")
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
            text: root.store.selectedArtist.length > 0
                  ? root.store.selectedArtist
                  : root.store.artistCount + (root.store.artistCount === 1 ? qsTr(" artista") : qsTr(" artistas"))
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

    // ----- Artist grid -----
    Item {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        visible: root.store.selectedArtist.length === 0

        Item {
            anchors.fill: parent
            anchors.leftMargin: Theme.pagePadding
            anchors.rightMargin: Theme.pagePadding

            GridView {
                id: catalogGrid
                anchors.fill: parent
                anchors.topMargin: 12
                readonly property int columns: Math.max(1, Math.min(7, Math.floor(width / 153)))
                cellWidth: Math.max(1, Math.floor(width / columns))
                cellHeight: cellWidth + 56
                cacheBuffer: cellHeight
                clip: true
                model: root.store.artists
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                delegate: Item {
                    id: cell
                    required property var modelData
                    width: catalogGrid.cellWidth
                    height: catalogGrid.cellHeight

                    Item {
                        id: artistCard
                        x: 8
                        y: 8
                        readonly property var modelData: cell.modelData
                        readonly property int cardWidth: Math.max(1, Math.min(188, cell.width - 18))
                        width: cardWidth
                        height: cardWidth + 52
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.name
                        Accessible.onPressAction: root.store.openArtist(modelData.name)

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: -6
                            radius: Theme.radiusMd
                            color: artistPointer.containsMouse ? Theme.hover : "transparent"
                        }

                        CoverArt {
                            id: portrait
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            height: width
                            radius: Theme.radiusMd
                            title: artistCard.modelData.name
                            source: artistCard.modelData.artworkId
                                    ? root.store.fileUrl(artistCard.modelData.artworkId) : ""
                            scale: Theme.motion && artistPointer.containsMouse ? 1.014 : 1

                            Behavior on scale {
                                NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
                            }
                        }

                        Text {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: portrait.bottom
                            anchors.topMargin: 9
                            text: artistCard.modelData.name
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 14
                            font.weight: 600
                            elide: Text.ElideRight
                        }

                        Text {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: portrait.bottom
                            anchors.topMargin: 27
                            text: artistCard.modelData.albumCount
                                  + (artistCard.modelData.albumCount === 1 ? qsTr(" álbum  /  ") : qsTr(" álbumes  /  "))
                                  + artistCard.modelData.trackCount
                                  + (artistCard.modelData.trackCount === 1 ? qsTr(" canción") : qsTr(" canciones"))
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 12
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: -6
                            radius: Theme.radiusMd
                            color: "transparent"
                            border.width: 1
                            border.color: Theme.accentRing
                            visible: artistCard.activeFocus
                        }

                        MouseArea {
                            id: artistPointer
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                artistCard.forceActiveFocus();
                                root.store.openArtist(artistCard.modelData.name);
                            }
                        }

                        Keys.onPressed: function (event) {
                            if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                                root.store.openArtist(artistCard.modelData.name);
                                event.accepted = true;
                            }
                        }
                    }
                }
            }

            EmptyState {
                visible: root.store.artistCount === 0
                width: parent.width
                height: 260
                anchors.verticalCenter: parent.verticalCenter
                icon: "artists"
                title: qsTr("Sin artistas")
                body: qsTr("Los artistas se crean a partir de las etiquetas de tu música.")
                actionText: qsTr("Añadir música")
                onAction: root.store.requestMusicFolder()
            }
        }
    }

    // ----- Artist detail -----
    Item {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        visible: root.store.selectedArtist.length > 0

        ListView {
            id: detailTracks
            anchors.fill: parent
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.store.selectedArtistTracks
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            footer: Item { width: 1; height: 16 }

            Connections {
                target: root.store
                function onSelectedArtistChanged() { detailTracks.positionViewAtBeginning(); }
            }

            header: Item {
                width: detailTracks.width
                height: detailBody.implicitHeight + 20

                Column {
                    id: detailBody
                    x: Theme.pagePadding
                    y: 14
                    width: parent.width - Theme.pagePadding * 2
                    spacing: 18

                    ActionButton {
                        text: qsTr("Todos los artistas")
                        icon: "chevron-left"
                        small: true
                        onClicked: root.store.selectedArtist = ""
                    }

                    Row {
                        width: parent.width
                        spacing: 24

                        CoverArt {
                            width: 156
                            height: 156
                            radius: Theme.radiusLg
                            masked: true
                            title: root.store.selectedArtist
                            source: {
                                if (root.artistInfo && root.artistInfo.imagePath) {
                                    return root.store.fileUrl(root.artistInfo.imagePath);
                                }
                                if (root.artistInfo && root.artistInfo.imageUrl) {
                                    return root.artistInfo.imageUrl;
                                }
                                const list = root.store.selectedArtistAlbums;
                                for (let i = 0; i < list.length; ++i) {
                                    if (list[i].artworkId) {
                                        return root.store.fileUrl(list[i].artworkId);
                                    }
                                }
                                return "";
                            }
                        }

                        Column {
                            width: parent.width - 180
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 5

                            Text {
                                text: qsTr("Artista")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 10
                                font.weight: 600
                                font.letterSpacing: 0
                            }

                            Text {
                                width: parent.width
                                text: root.store.selectedArtist
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 34
                                font.weight: 700
                                font.letterSpacing: -0.6
                                elide: Text.ElideRight
                            }

                            Text {
                                text: root.store.selectedArtistAlbums.length
                                      + (root.store.selectedArtistAlbums.length === 1 ? qsTr(" álbum  /  ") : qsTr(" álbumes  /  "))
                                      + root.store.selectedArtistTracks.length
                                      + (root.store.selectedArtistTracks.length === 1 ? qsTr(" canción") : qsTr(" canciones"))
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
                                    onClicked: root.store.playArtist(root.store.selectedArtist)
                                }
                                ActionButton {
                                    text: qsTr("Aleatorio")
                                    icon: "shuffle"
                                    onClicked: {
                                        const list = root.store.selectedArtistTracks.slice();
                                        for (let i = list.length - 1; i > 0; --i) {
                                            const j = Math.floor(Math.random() * (i + 1));
                                            const temp = list[i];
                                            list[i] = list[j];
                                            list[j] = temp;
                                        }
                                        root.store.playTracksList(list, 0);
                                    }
                                }
                                ActionButton {
                                    visible: root.artistInfo !== null && root.artistInfo.url
                                    text: qsTr("Wikipedia")
                                    icon: "external"
                                    onClicked: shell.openExternal(root.artistInfo.url)
                                }
                            }
                        }
                    }

                    // Albums
                    Column {
                        width: parent.width
                        spacing: 12
                        visible: root.store.selectedArtistAlbums.length > 0

                        Text {
                            text: qsTr("Álbumes")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 10
                            font.weight: 600
                            font.letterSpacing: 0
                        }

                        Flow {
                            width: parent.width
                            spacing: 16

                            Repeater {
                                model: root.store.selectedArtistAlbums

                                AlbumCard {
                                    required property var modelData
                                    store: root.store
                                    album: modelData
                                    openOnClick: true
                                    cardWidth: 138
                                    onActivated: root.store.openAlbum(modelData.albumKey)
                                }
                            }
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: Theme.border
                    }

                    // Biography
                    Rectangle {
                        width: parent.width
                        radius: Theme.radiusLg
                        color: Theme.cardBg
                        border.width: 1
                        border.color: Theme.border
                        height: biographyColumn.height + 32

                        Column {
                            id: biographyColumn
                            x: 18
                            y: 16
                            width: parent.width - 36
                            spacing: 8

                            Row {
                                width: parent.width

                                Text {
                                    text: qsTr("Información")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 10
                                    font.weight: 600
                                    font.letterSpacing: 0
                                }

                                Item { width: parent.width - 150; height: 1 }

                                Text {
                                    text: root.store.artistInfoLoading.toLowerCase() === root.store.selectedArtist.toLowerCase()
                                          ? qsTr("Cargando…") : qsTr("Actualizar")
                                    color: refreshInfo.containsMouse ? Theme.text : Theme.muted
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    MouseArea {
                                        id: refreshInfo
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.store.loadArtistInfo(root.store.selectedArtist, true)
                                    }
                                }
                            }

                            Text {
                                width: parent.width
                                visible: root.artistInfo !== null && root.artistInfo.biography
                                text: root.artistInfo ? root.artistInfo.biography : ""
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 13
                                lineHeight: 1.35
                                wrapMode: Text.WordWrap
                                maximumLineCount: 12
                                elide: Text.ElideRight
                            }

                            Text {
                                width: parent.width
                                visible: root.artistInfo === null
                                text: root.store.artistInfoLoading.length > 0
                                      ? qsTr("Buscando información del artista…")
                                      : qsTr("Sin información descargada. Activa la descarga en Ajustes o pulsa Actualizar.")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 13
                                wrapMode: Text.WordWrap
                            }

                            Row {
                                width: parent.width
                                spacing: 6
                                visible: root.artistInfo !== null && root.artistInfo.similarArtists
                                         && root.artistInfo.similarArtists.length > 0

                                Repeater {
                                    model: root.artistInfo ? root.artistInfo.similarArtists : []

                                    ActionButton {
                                        required property var modelData
                                        text: modelData.name
                                        small: true
                                        onClicked: {
                                            if (root.store.hasArtist(modelData.name)) {
                                                root.store.openArtist(modelData.name);
                                            } else if (modelData.url) {
                                                shell.openExternal(modelData.url);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Tracks
                    Column {
                        width: parent.width
                        spacing: 6
                        visible: root.store.selectedArtistTracks.length > 0

                        Text {
                            text: qsTr("Canciones")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 10
                            font.weight: 600
                            font.letterSpacing: 0
                        }
                    }
                }
            }

            delegate: Item {
                id: artistTrackDelegate
                required property var modelData
                required property int index
                x: Theme.pagePadding
                width: ListView.view.width - Theme.pagePadding * 2
                height: 54

                TrackRow {
                    width: parent.width
                    store: root.store
                    track: artistTrackDelegate.modelData
                    index: artistTrackDelegate.index
                    externalPlayback: true
                    onPlayRequested: root.store.playTracksList(root.store.selectedArtistTracks, artistTrackDelegate.index)
                    showAlbum: true
                }
            }
        }
    }
}
