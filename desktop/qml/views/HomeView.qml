import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    component ShelfHeading: Item {
        property string number: ""
        required property string title
        property string link: ""
        signal activated()
        width: parent.width
        height: 28

        Row {
            anchors.left: parent.left
            anchors.right: more.left
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            Text {
                visible: parent.parent.number.length > 0
                text: parent.parent.number
                color: Theme.muted
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 15
                anchors.baseline: headingText.baseline
            }

            Text {
                id: headingText
                text: parent.parent.title
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 18
                font.weight: 700
                font.letterSpacing: -0.35
                elide: Text.ElideRight
            }
        }

        Text {
            id: more
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            text: parent.link
            color: pointer.containsMouse || activeFocus ? Theme.text : Theme.muted
            font.family: Theme.font
            font.pixelSize: 12
            font.weight: 500
            font.underline: activeFocus || pointer.containsMouse
            activeFocusOnTab: !!text
            Accessible.role: Accessible.Button
            Accessible.name: text
            Accessible.onPressAction: parent.activated()
            Keys.onReturnPressed: parent.activated()
            MouseArea {
                id: pointer
                anchors.fill: parent
                anchors.topMargin: -6
                anchors.bottomMargin: -6
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true
                onClicked: more.parent.activated()
            }
        }
    }

    component MetricBlock: Column {
        property string value: "0"
        property string label: ""
        spacing: 2

        Text {
            text: parent.value
            color: Theme.text
            font.family: Theme.editorial
            font.pixelSize: 22
            font.weight: 400
        }

        Text {
            text: parent.label
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: 10
            font.weight: 600
            font.letterSpacing: 1.0
        }
    }

    // Empty library state — pure AMOLED editorial
    Item {
        anchors.fill: parent
        visible: root.store.trackCount === 0

        Column {
            anchors.centerIn: parent
            width: Math.min(460, parent.width - 64)
            spacing: 16

            Rectangle {
                width: 56
                height: 56
                radius: Theme.radiusMd
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder
                anchors.horizontalCenter: parent.horizontalCenter

                AppIcon {
                    anchors.centerIn: parent
                    width: 24
                    height: 24
                    name: "music"
                    color: Theme.text
                }
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: qsTr("Tu música, en un solo lugar")
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 28
                font.weight: 700
                font.letterSpacing: -0.6
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: qsTr("Añade las carpetas donde guardas tus canciones. Ciacco las organiza automáticamente sin mover ni modificar tus archivos.")
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 14
                lineHeight: 1.4
                wrapMode: Text.WordWrap
            }

            Item { width: 1; height: 4 }

            ActionButton {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("Añadir carpeta de música")
                icon: "folder"
                primary: true
                onClicked: root.store.openSettings(0)
            }
        }
    }

    // Main content when library has music
    Flickable {
        id: scroller
        visible: root.store.trackCount > 0
        anchors.fill: parent
        contentWidth: width
        contentHeight: pageColumn.height + Theme.footerHeight + 36
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: pageColumn
            x: Theme.pagePadding
            y: 10
            width: parent.width - Theme.pagePadding * 2
            spacing: 24

            // ----- Editorial Masthead -----
            Item {
                width: parent.width
                height: 76

                Column {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2

                    Text {
                        text: qsTr("CIACCO · BIBLIOTECA")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 600
                        font.letterSpacing: 1.4
                    }

                    Text {
                        text: root.store.greeting
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 32
                        font.weight: 700
                        font.letterSpacing: -0.8
                    }

                    Text {
                        text: root.store.todayLabel.toUpperCase()
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.letterSpacing: 1.1
                    }
                }

                // Editorial serif metrics on the right
                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    visible: parent.width >= 820
                    spacing: 22

                    MetricBlock {
                        value: String(root.store.trackCount)
                        label: qsTr("CANCIONES")
                    }

                    Rectangle { width: 1; height: 30; anchors.verticalCenter: parent.verticalCenter; color: Theme.border }

                    MetricBlock {
                        value: String(root.store.albums.length)
                        label: qsTr("ÁLBUMES")
                    }

                    Rectangle { width: 1; height: 30; anchors.verticalCenter: parent.verticalCenter; color: Theme.border }

                    MetricBlock {
                        value: String(root.store.artists.length)
                        label: qsTr("ARTISTAS")
                    }

                    Rectangle { width: 1; height: 30; anchors.verticalCenter: parent.verticalCenter; color: Theme.border }

                    MetricBlock {
                        value: (root.store.totalHours || 0).toFixed(1)
                        label: qsTr("HORAS")
                    }
                }
            }

            // ----- Two-column editorial stage -----
            Row {
                id: body
                width: parent.width
                spacing: 28

                Column {
                    id: shelves
                    width: rightColumn.visible ? parent.width - rightColumn.width - 28 : parent.width
                    readonly property int columns: Math.max(2, Math.min(5, Math.floor((width + 18) / 172)))
                    readonly property real tile: (width - (columns - 1) * 18) / columns
                    spacing: 28

                    // ----- Hero Card (Text left, Stacked Cover right) -----
                    Rectangle {
                        id: hero
                        width: parent.width
                        height: heroCoverWrap.visible ? 248 : 210
                        radius: Theme.radiusXl
                        clip: true
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: Theme.glassCard }
                            GradientStop {
                                position: 1.0
                                color: Theme.hasAmbientColor
                                       ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, Theme.dark ? 0.08 : 0.10)
                                       : Theme.glassCard
                            }
                        }
                        border.width: 1
                        border.color: Theme.glassBorder

                        // Specular top glass edge
                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.leftMargin: Theme.radiusXl
                            anchors.rightMargin: Theme.radiusXl
                            height: 1
                            color: Theme.glassHighlightSoft
                        }

                        // Left: Track details + progress + pill controls
                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: 30
                            anchors.right: heroCoverWrap.visible ? heroCoverWrap.left : parent.right
                            anchors.rightMargin: 28
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8

                            Row {
                                spacing: 6
                                height: 16

                                Row {
                                    visible: root.store.currentTrack !== null
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 2
                                    height: 11

                                    Rectangle {
                                        width: 2
                                        height: 3 + (Theme.motion && root.store.playing ? 8 * root.store.meters.low : 3)
                                        anchors.bottom: parent.bottom
                                        color: Theme.accent
                                    }
                                    Rectangle {
                                        width: 2
                                        height: 3 + (Theme.motion && root.store.playing ? 8 * root.store.meters.mid : 5)
                                        anchors.bottom: parent.bottom
                                        color: Theme.accent
                                    }
                                    Rectangle {
                                        width: 2
                                        height: 3 + (Theme.motion && root.store.playing ? 8 * root.store.meters.high : 2)
                                        anchors.bottom: parent.bottom
                                        color: Theme.accent
                                    }
                                }

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.store.currentTrack
                                          ? (root.store.playing ? qsTr("EN REPRODUCCIÓN") : qsTr("EN PAUSA"))
                                          : qsTr("CONTINUAR ESCUCHANDO")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 10
                                    font.weight: 700
                                    font.letterSpacing: 1.3
                                }
                            }

                            Text {
                                width: parent.width
                                text: root.store.currentTrack
                                      ? root.store.currentTrack.title
                                      : (root.store.sortedAlbums.length > 0 ? root.store.sortedAlbums[0].title : qsTr("Tu colección"))
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: Math.min(34, Math.max(24, parent.width / 13))
                                font.weight: 800
                                font.letterSpacing: -0.75
                                elide: Text.ElideRight
                            }

                            Text {
                                width: parent.width
                                text: {
                                    if (root.store.currentTrack) {
                                        const artists = (root.store.currentTrack.artists || []).join(", ");
                                        const album = root.store.currentTrack.albumTitle || "";
                                        return album.length > 0 ? artists + "  ·  " + album : artists;
                                    }
                                    if (root.store.sortedAlbums.length > 0) {
                                        return (root.store.sortedAlbums[0].artists || []).join(", ");
                                    }
                                    return root.store.librarySummary;
                                }
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 14
                                elide: Text.ElideRight
                            }

                            // Slim progress bar when a track is loaded
                            Item {
                                visible: root.store.currentTrack !== null
                                width: Math.min(340, parent.width)
                                height: 28

                                SeekBar {
                                    id: heroSeek
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    height: 16
                                    value: root.store.progressFraction
                                    wavy: true
                                    playing: root.store.playing
                                    level: root.store.meters.level
                                    onSeeked: function (fraction) { root.store.seekFraction(fraction); }
                                }

                                Text {
                                    anchors.left: parent.left
                                    anchors.top: heroSeek.bottom
                                    text: root.store.formatTime(root.store.positionMs)
                                    color: Theme.muted
                                    font.family: Theme.mono
                                    font.pixelSize: 11
                                }

                                Text {
                                    anchors.right: parent.right
                                    anchors.top: heroSeek.bottom
                                    text: root.store.formatTime(root.store.durationMs)
                                    color: Theme.muted
                                    font.family: Theme.mono
                                    font.pixelSize: 11
                                }
                            }

                            Item { width: 1; height: 2 }

                            Row {
                                spacing: 10

                                ActionButton {
                                    text: qsTr("Aleatorio")
                                    icon: "shuffle"
                                    onClicked: root.store.shuffleAll()
                                }

                                IconButton {
                                    visible: root.store.currentTrack !== null
                                    icon: "heart"
                                    filledIcon: root.store.currentTrack !== null && root.store.currentTrack.love > 0
                                    baseColor: root.store.currentTrack !== null && root.store.currentTrack.love > 0
                                               ? Theme.love : Theme.textSecondary
                                    tooltip: qsTr("Favorita")
                                    buttonSize: 36
                                    iconSize: 17
                                    onClicked: root.store.toggleLove(root.store.currentTrack)
                                }

                                // Circular accent play/pause button
                                Rectangle {
                                    width: 40
                                    height: 40
                                    radius: 20
                                    color: heroPlayPointer.containsMouse ? Qt.lighter(Theme.accent, 1.07) : Theme.accent
                                    scale: heroPlayPointer.pressed ? 0.92 : (heroPlayPointer.containsMouse ? 1.06 : 1)
                                    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }

                                    PlayGlyph {
                                        anchors.centerIn: parent
                                        size: 17
                                        playing: root.store.currentTrack !== null && root.store.playing
                                        color: Theme.accentText
                                    }

                                    MouseArea {
                                        id: heroPlayPointer
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            if (root.store.currentTrack) {
                                                root.store.togglePlay();
                                            } else if (root.store.sortedAlbums.length > 0) {
                                                root.store.playAlbum(root.store.sortedAlbums[0]);
                                            } else {
                                                root.store.shuffleAll();
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Right: Stacked album cover card
                        Item {
                            id: heroCoverWrap
                            visible: hero.width >= 560
                            anchors.right: parent.right
                            anchors.rightMargin: 32
                            anchors.verticalCenter: parent.verticalCenter
                            width: 186
                            height: 186

                            // Subtle stacked card behind the cover
                            Rectangle {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.topMargin: 8
                                anchors.rightMargin: -8
                                anchors.bottomMargin: -8
                                radius: Theme.radiusLg
                                rotation: 2.5
                                color: Theme.hasAmbientColor
                                       ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, 0.24)
                                       : Theme.glassCardHover
                                border.width: 1
                                border.color: Theme.glassBorder
                            }

                            CoverArt {
                                anchors.fill: parent
                                radius: Theme.radiusLg
                                masked: true
                                title: root.store.currentTrack
                                       ? root.store.currentTrack.albumTitle
                                       : (root.store.sortedAlbums.length > 0 ? root.store.sortedAlbums[0].title : "")
                                source: {
                                    if (root.store.currentTrack && root.store.currentTrack.artworkId) {
                                        return root.store.fileUrl(root.store.currentTrack.artworkId);
                                    }
                                    if (!root.store.currentTrack && root.store.sortedAlbums.length > 0 && root.store.sortedAlbums[0].artworkId) {
                                        return root.store.fileUrl(root.store.sortedAlbums[0].artworkId);
                                    }
                                    return "";
                                }
                                scale: heroCoverMouse.containsMouse ? 1.025 : 1.0
                                Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }

                                MouseArea {
                                    id: heroCoverMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (root.store.currentTrack) {
                                            root.store.openNowPlaying();
                                        } else {
                                            root.store.go("library");
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // ----- 01 Escuchado recientemente -----
                    Column {
                        width: parent.width
                        spacing: 14

                        ShelfHeading {
                            number: "01"
                            title: root.store.recentTracks.length > 0 ? qsTr("Escuchado recientemente")
                                                                      : qsTr("Añadido recientemente")
                            link: qsTr("Ver biblioteca")
                            onActivated: root.store.go("library")
                        }

                        Row {
                            width: parent.width
                            spacing: 18

                            Repeater {
                                model: root.store.recentTracks.length > 0
                                       ? root.store.recentAlbums.slice(0, shelves.columns)
                                       : root.store.recentAddedAlbums.slice(0, shelves.columns)

                                AlbumCard {
                                    required property int index
                                    required property var modelData
                                    store: root.store
                                    album: modelData
                                    cardWidth: shelves.tile
                                    rounded: !root.store.settings.liteMode
                                    badgeIndex: index + 1
                                }
                            }
                        }
                    }

                    // ----- 02 Álbumes -----
                    Column {
                        width: parent.width
                        spacing: 14
                        visible: root.store.homeAlbums.length > 0

                        ShelfHeading {
                            number: "02"
                            title: qsTr("Álbumes")
                            link: qsTr("Ver todos")
                            onActivated: {
                                root.store.libraryTab = "albums";
                                root.store.go("library");
                            }
                        }

                        Row {
                            width: parent.width
                            spacing: 18

                            Repeater {
                                model: root.store.homeAlbums.slice(0, shelves.columns)

                                AlbumCard {
                                    store: root.store
                                    album: modelData
                                    cardWidth: shelves.tile
                                    rounded: !root.store.settings.liteMode
                                }
                            }
                        }
                    }
                }

                // ----- Right column: TOP ARTISTAS + Live Lyrics glass card -----
                Column {
                    id: rightColumn
                    visible: body.width >= 980 && root.store.homeArtists.length > 0
                    width: Math.min(288, Math.round(body.width * 0.245))
                    spacing: 18

                    Column {
                        width: parent.width
                        spacing: 10

                        Item {
                            width: parent.width
                            height: 20

                            Text {
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                text: qsTr("TOP ARTISTAS")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 10
                                font.weight: 700
                                font.letterSpacing: 1.2
                            }

                            Text {
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: qsTr("Ver todos")
                                color: allArtistsHover.containsMouse ? Theme.text : Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11

                                MouseArea {
                                    id: allArtistsHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.store.go("artists")
                                }
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 4

                            Repeater {
                                model: root.store.homeArtists.slice(0, 4)

                                Rectangle {
                                    required property int index
                                    required property var modelData
                                    width: parent.width
                                    height: 48
                                    radius: Theme.radiusSm
                                    color: artistPointer.containsMouse ? Theme.hover : "transparent"

                                    MouseArea {
                                        id: artistPointer
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.store.openArtist(modelData.name)
                                    }

                                    Text {
                                        x: 4
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: String(index + 1).padStart(2, "0")
                                        color: Theme.muted
                                        font.family: Theme.editorial
                                        font.italic: true
                                        font.pixelSize: 12
                                    }

                                    CoverArt {
                                        x: 28
                                        width: 36
                                        height: 36
                                        radius: 8
                                        masked: true
                                        anchors.verticalCenter: parent.verticalCenter
                                        title: modelData.name
                                        source: modelData.artworkId ? root.store.fileUrl(modelData.artworkId) : ""
                                    }

                                    Column {
                                        x: 74
                                        width: parent.width - 96
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 1

                                        Text {
                                            width: parent.width
                                            text: modelData.name
                                            color: Theme.text
                                            font.family: Theme.font
                                            font.pixelSize: 13
                                            font.weight: 600
                                            elide: Text.ElideRight
                                        }

                                        Text {
                                            width: parent.width
                                            text: modelData.trackCount + (modelData.trackCount === 1 ? qsTr(" canción") : qsTr(" canciones"))
                                            color: Theme.muted
                                            font.family: Theme.font
                                            font.pixelSize: 11
                                            elide: Text.ElideRight
                                        }
                                    }

                                    Text {
                                        anchors.right: parent.right
                                        anchors.rightMargin: 6
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: "›"
                                        color: artistPointer.containsMouse ? Theme.text : Theme.muted
                                        font.pixelSize: 16
                                    }
                                }
                            }
                        }
                    }

                    // ----- Live Lyrics Frosted Glass Card -----
                    Rectangle {
                        visible: !!root.store.currentTrack
                        width: parent.width
                        height: lyricsCardCol.implicitHeight + 30
                        radius: Theme.radiusLg
                        color: Theme.hasAmbientColor
                               ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, Theme.dark ? 0.14 : 0.12)
                               : Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.store.openNowPlaying()
                        }

                        Column {
                            id: lyricsCardCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 15
                            spacing: 12

                            // Mini track header
                            Row {
                                width: parent.width
                                spacing: 10

                                CoverArt {
                                    width: 34
                                    height: 34
                                    radius: 6
                                    masked: true
                                    title: root.store.currentTrack ? root.store.currentTrack.albumTitle : ""
                                    source: (root.store.currentTrack && root.store.currentTrack.artworkId)
                                            ? root.store.fileUrl(root.store.currentTrack.artworkId) : ""
                                }

                                Column {
                                    width: parent.width - 44
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 1

                                    Text {
                                        width: parent.width
                                        text: root.store.currentTrack ? root.store.currentTrack.title : ""
                                        color: Theme.text
                                        font.family: Theme.font
                                        font.pixelSize: 13
                                        font.weight: 600
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        width: parent.width
                                        text: root.store.currentTrack ? (root.store.currentTrack.artists || []).join(", ") : ""
                                        color: Theme.muted
                                        font.family: Theme.font
                                        font.pixelSize: 11
                                        elide: Text.ElideRight
                                    }
                                }
                            }

                            // Synced lyric lines preview
                            Column {
                                width: parent.width
                                spacing: 8
                                visible: root.store.lyricLines.length > 0

                                Repeater {
                                    model: Math.min(4, Math.max(0, root.store.lyricLines.length - Math.max(0, root.store.activeLyricIndex)))

                                    Text {
                                        required property int index
                                        width: parent.width
                                        text: {
                                            const lines = root.store.lyricLines;
                                            const base = Math.max(0, root.store.activeLyricIndex);
                                            const line = lines[base + index];
                                            return line ? line.text : "";
                                        }
                                        color: index === 0 ? Theme.text : Theme.textSecondary
                                        opacity: index === 0 ? 1.0 : (index === 1 ? 0.62 : (index === 2 ? 0.42 : 0.25))
                                        font.family: Theme.font
                                        font.pixelSize: 13
                                        font.weight: index === 0 ? 700 : 500
                                        wrapMode: Text.WordWrap
                                        maximumLineCount: 2
                                        elide: Text.ElideRight
                                    }
                                }
                            }

                            Text {
                                visible: root.store.lyricLines.length === 0
                                width: parent.width
                                text: root.store.lyricsLoading ? qsTr("Buscando letra…") : qsTr("Toca para abrir letras y detalles")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }
            }
        }
    }
}
