import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    readonly property bool hasResults: store.searchTrackResults.length > 0
                                       || store.searchAlbumResults.length > 0
                                       || store.searchArtistResults.length > 0
                                       || store.searchCommandResults.length > 0

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 90

        Text {
            x: Theme.pagePadding
            y: 12
            width: parent.width - Theme.pagePadding * 2 - 100
            text: root.store.trimmedQuery || (sources.source ? sources.source.name : qsTr("Buscar en tu biblioteca"))
            textFormat: Text.PlainText
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 32
            font.weight: 700
            font.letterSpacing: -0.6
            elide: Text.ElideRight
        }

        Text {
            x: Theme.pagePadding
            y: 58
            textFormat: Text.PlainText
            width: parent.width - Theme.pagePadding * 2
            text: root.store.commandQuery ? qsTr("Elige un comando para ejecutarlo")
                : sources.source ? (root.store.trimmedQuery ? qsTr("Biblioteca y %1").arg(sources.source.name)
                    : qsTr("Escribe en Buscar y elige la fuente que quieras consultar."))
                : qsTr("Filtra con artist:, album: o genre:   /   Escribe > para ver los comandos")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            elide: Text.ElideRight
        }

        ActionButton {
            anchors.right: parent.right
            anchors.rightMargin: Theme.pagePadding
            anchors.top: parent.top
            anchors.topMargin: 20
            visible: root.store.searchQuery.length > 0
            text: qsTr("Limpiar")
            icon: "close"
            small: true
            onClicked: {
                root.store.searchQuery = "";
                root.store.clearSourceResults();
            }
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

    Flickable {
        id: scroller
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: results.height + 32
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: results
            x: Theme.pagePadding
            y: 16
            width: parent.width - Theme.pagePadding * 2
            spacing: 24

            Column {
                id: sources
                width: results.width
                spacing: 12
                visible: !root.store.commandQuery && root.store.searchSources.length > 0
                readonly property var source: root.store.activeSource
                readonly property var caps: source ? source.capabilities : []

                Flow {
                    width: parent.width
                    spacing: 8
                    Repeater {
                        model: root.store.searchSources
                        ActionButton {
                            required property var modelData
                            readonly property string label: modelData.name || modelData.id
                            text: root.store.trimmedQuery ? qsTr("Buscar en %1").arg(label) : qsTr("Explorar %1").arg(label)
                            icon: "search"
                            primary: sources.source !== null && sources.source.id === modelData.id
                            enabled: !root.store.pluginSearching
                            onClicked: root.store.searchPlugin(modelData.id, root.store.trimmedQuery, "track", 0)
                        }
                    }
                    ActionButton {
                        visible: !!sources.source
                        text: qsTr("Solo biblioteca")
                        onClicked: root.store.clearSourceResults()
                    }
                }

                Text {
                    width: parent.width
                    visible: !!sources.source && root.store.pluginSearchResults.length === 0
                    text: root.store.pluginSearching ? qsTr("Consultando la fuente…")
                        : root.store.pluginSearchError || qsTr("No hay coincidencias en esta fuente.")
                    textFormat: Text.PlainText
                    color: root.store.pluginSearchError ? Theme.danger : Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    wrapMode: Text.Wrap
                }

                ListView {
                    id: sourceList
                    width: parent.width
                    height: Math.min(count, 6) * 56
                    visible: count > 0
                    clip: true
                    model: sources.source ? root.store.pluginSearchResults : []
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    delegate: Item {
                        id: hit
                        required property var modelData
                        readonly property bool track: modelData.kind === "track"
                        width: sourceList.width - 12
                        height: 56
                        IconButton {
                            id: playSource
                            anchors.verticalCenter: parent.verticalCenter
                            visible: hit.track && sources.caps.includes("stream")
                            icon: "play"
                            tooltip: qsTr("Reproducir %1").arg(hit.modelData.title)
                            onClicked: root.store.playPluginTrack(sources.source.id, hit.modelData)
                        }
                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: playSource.visible ? playSource.width + 12 : 0
                            anchors.right: actions.left
                            anchors.rightMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 3
                            Text {
                                width: parent.width
                                text: hit.modelData.title || hit.modelData.remoteId || ""
                                textFormat: Text.PlainText
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 14
                                font.weight: 600
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: [(hit.modelData.artists || []).join(", "), hit.modelData.album].filter(Boolean).join("  /  ")
                                visible: text.length > 0
                                textFormat: Text.PlainText
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }
                        }
                        Row {
                            id: actions
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6
                            ActionButton {
                                visible: hit.track && sources.caps.includes("download")
                                text: qsTr("Descargar")
                                small: true
                                onClicked: root.store.downloadPluginTrack(sources.source.id, hit.modelData)
                            }
                            ActionButton {
                                visible: hit.modelData.kind === "playlist" && sources.caps.includes("import_playlists")
                                text: qsTr("Importar")
                                small: true
                                onClicked: root.store.importPluginPlaylist(sources.source.id, hit.modelData.remoteId)
                            }
                        }
                        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
                    }
                }
            }

            // Commands
            Column {
                width: parent.width
                spacing: 10
                visible: root.store.commandQuery

                Text {
                    text: qsTr("Comandos")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 2

                    Repeater {
                        model: root.store.searchCommandResults

                        Rectangle {
                            id: commandRow
                            required property var modelData
                            width: results.width
                            height: 46
                            radius: Theme.radiusSm
                            color: commandPointer.containsMouse ? Theme.hover : "transparent"

                            Rectangle {
                                x: 8
                                width: 30
                                height: 30
                                radius: Theme.radiusSm
                                anchors.verticalCenter: parent.verticalCenter
                                color: Theme.coverBg
                                border.width: 1
                                border.color: Theme.border

                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    name: commandRow.modelData.id === "settings" ? "settings"
                                          : commandRow.modelData.id === "queue" ? "queue"
                                          : commandRow.modelData.id === "eq" ? "eq"
                                          : commandRow.modelData.id === "shuffle" ? "shuffle"
                                          : commandRow.modelData.id === "library" ? "library"
                                          : commandRow.modelData.id === "nowplaying" ? "lyrics" : "play"
                                    color: Theme.textSecondary
                                }
                            }

                            Text {
                                x: 50
                                y: 7
                                text: commandRow.modelData.title
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }

                            Text {
                                x: 50
                                y: 25
                                text: commandRow.modelData.subtitle
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: commandPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    root.store.runCommand(commandRow.modelData.id);
                                    if (commandRow.modelData.id === "library" || commandRow.modelData.id === "settings") {
                                        root.store.clearSourceResults();
                                    }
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
                    }
                }
            }

            // Idle: commands and recent
            Column {
                width: parent.width
                spacing: 10
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0

                Text {
                    text: qsTr("Atajos")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 2

                    Repeater {
                        model: root.store.commandList.slice(0, 6)

                        Rectangle {
                            id: shortcutRow
                            required property var modelData
                            width: results.width
                            height: 38
                            radius: Theme.radiusSm
                            color: shortcutPointer.containsMouse ? Theme.hover : "transparent"

                            Text {
                                x: 10
                                anchors.verticalCenter: parent.verticalCenter
                                text: "> " + shortcutRow.modelData.id
                                color: Theme.text
                                font.family: Theme.mono
                                font.pixelSize: 12
                            }

                            Text {
                                x: 180
                                anchors.verticalCenter: parent.verticalCenter
                                text: shortcutRow.modelData.title
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                            }

                            MouseArea {
                                id: shortcutPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    root.store.searchQuery = ">" + shortcutRow.modelData.id;
                                }
                            }
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 12
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0
                         && root.store.recentTracks.length > 0

                Text {
                    text: qsTr("Escuchado recientemente")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 0

                    Repeater {
                        model: root.store.recentTracks.slice(0, 6)

                        Item {
                            required property var modelData
                            required property int index
                            width: results.width
                            height: 54

                            TrackRow {
                                width: parent.width
                                store: root.store
                                track: parent.modelData
                                index: parent.index
                                showAlbum: true
                            }
                        }
                    }
                }
            }

            // Track results
            Column {
                width: parent.width
                spacing: 10
                visible: !root.store.commandQuery && root.store.searchTrackResults.length > 0

                Row {
                    width: parent.width

                    Text {
                        text: qsTr("Canciones")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 600
                        font.letterSpacing: 0
                    }

                    Item { width: parent.width - 260; height: 1 }

                    ActionButton {
                        text: qsTr("Reproducir resultados")
                        icon: "play"
                        small: true
                        onClicked: root.store.playTracksList(root.store.searchTrackResults, 0)
                    }
                }

                Column {
                    width: parent.width
                    spacing: 0

                    Repeater {
                        model: root.store.searchTrackResults.slice(0, 12)

                        Item {
                            required property var modelData
                            required property int index
                            width: results.width
                            height: 54

                            TrackRow {
                                width: parent.width
                                store: root.store
                                track: parent.modelData
                                index: parent.index
                                showAlbum: true
                            }
                        }
                    }
                }
            }

            // Album results
            Column {
                width: parent.width
                spacing: 12
                visible: !root.store.commandQuery && root.store.searchAlbumResults.length > 0

                Text {
                    text: qsTr("Álbumes")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Row {
                    width: parent.width
                    spacing: 16

                    Repeater {
                        model: root.store.searchAlbumResults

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

            // Artist results
            Column {
                width: parent.width
                spacing: 12
                visible: !root.store.commandQuery && root.store.searchArtistResults.length > 0

                Text {
                    text: qsTr("Artistas")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Row {
                    width: parent.width
                    spacing: 12

                    Repeater {
                        model: root.store.searchArtistResults

                        Rectangle {
                            id: searchArtistTile
                            required property var modelData
                            width: 180
                            height: 52
                            radius: Theme.radiusSm
                            color: searchArtistPointer.containsMouse ? Theme.hover : "transparent"
                            border.width: 1
                            border.color: Theme.border

                            CoverArt {
                                x: 8
                                width: 36
                                height: 36
                                radius: 5
                                anchors.verticalCenter: parent.verticalCenter
                                title: searchArtistTile.modelData.name
                                source: searchArtistTile.modelData.artworkId
                                        ? root.store.fileUrl(searchArtistTile.modelData.artworkId) : ""
                            }

                            Text {
                                x: 54
                                width: parent.width - 62
                                y: 9
                                text: searchArtistTile.modelData.name
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                                elide: Text.ElideRight
                            }

                            Text {
                                x: 54
                                y: 28
                                text: searchArtistTile.modelData.trackCount
                                      + (searchArtistTile.modelData.trackCount === 1 ? qsTr(" canción") : qsTr(" canciones"))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: searchArtistPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.store.openArtist(searchArtistTile.modelData.name)
                            }
                        }
                    }
                }
            }

            EmptyState {
                width: parent.width
                height: 280
                visible: !root.store.commandQuery && root.store.trimmedQuery.length > 0 && !root.hasResults && !sources.source
                icon: "search"
                title: qsTr("Sin resultados")
                body: qsTr("Prueba con otro título, artista o género. También puedes escribir > para ver los comandos.")
                actionText: qsTr("Limpiar búsqueda")
                onAction: root.store.searchQuery = ""
            }
        }
    }
}
