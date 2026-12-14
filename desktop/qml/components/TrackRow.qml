import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    property var store
    property var track
    property int index: 0
    property bool showAlbum: true
    property bool externalPlayback: false
    // AlbumsView already displays the sleeve and primary credit in the header.
    property bool albumDetail: false
    property string albumCredit: ""
    property bool artistDetail: false
    property bool songList: false
    readonly property bool detailRow: albumDetail || artistDetail
    property color currentBackground: Theme.accentSoft
    readonly property bool revealActions: rowPointer.containsMouse || activeFocus
        || (artistDetail && (artistHover.hovered || loveAction.activeFocus || moreAction.activeFocus))
    readonly property int number: detailRow && track?.trackNumber > 0 ? track.trackNumber : index + 1
    readonly property string artistLine: {
        if (!track) return "";
        const artists = (track.artists || []).join(", ");
        if (artistDetail) return artists || track.albumArtists?.join(", ") || qsTr("Artista desconocido");
        const credit = albumDetail && artists === albumCredit ? "" : artists;
        const mood = track.moodLabel || "";
        return mood && credit ? credit + "   /   " + mood : (credit || mood);
    }
    signal playRequested()

    readonly property bool current: store && track && store.player.trackId === track.id
    readonly property bool playing: current && store && store.playing
    readonly property bool loved: track && track.love > 0
    readonly property int ratingStars: track ? Math.round(track.rating / 2) : 0

    height: artistDetail ? 48 : albumDetail ? (artistLine.length ? 56 : 40) : 60
    activeFocusOnTab: true
    Accessible.role: Accessible.ListItem
    Accessible.name: track ? (track.title + " — " + (track.artists || []).join(", ")) : ""
    Accessible.onPressAction: play()

    function play() {
        if (!enabled || !track) return;
        if (externalPlayback) {
            playRequested();
        } else if (store) {
            store.playTrack(track);
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        border.color: root.activeFocus ? Theme.focusRing : "transparent"
        color: root.artistDetail && root.current ? root.currentBackground
            : rowPointer.containsMouse ? Theme.hover : (root.current ? root.currentBackground : "transparent")

        Behavior on color {
            ColorAnimation { duration: Theme.durFast }
        }
    }

    HoverHandler { id: artistHover; enabled: root.artistDetail }
    MouseArea {
        id: rowPointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: root.detailRow ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
        onClicked: function (mouse) {
            root.forceActiveFocus();
            if (mouse.button === Qt.RightButton) rowMenu.popup();
            else root.play();
        }
    }

    Item {
        id: marker
        anchors.left: parent.left
        anchors.leftMargin: root.artistDetail ? 8 : 10
        anchors.verticalCenter: parent.verticalCenter
        width: root.artistDetail ? 24 : 22
        height: 18

        Text {
            anchors.centerIn: parent
            width: root.artistDetail ? marker.width : implicitWidth
            horizontalAlignment: root.artistDetail ? Text.AlignRight : Text.AlignHCenter
            text: root.number
            visible: !rowPointer.containsMouse && !root.current
            color: root.artistDetail && Theme.dark ? "#949494" : Theme.muted
            font.family: root.detailRow ? "Segoe UI" : Theme.mono
            font.pixelSize: root.detailRow ? 13 : 11
        }

        AppIcon {
            anchors.centerIn: parent
            width: 13
            height: 13
            name: "play"
            filled: true
            color: Theme.text
            visible: rowPointer.containsMouse && !root.current
        }

        Row {
            anchors.centerIn: parent
            spacing: 2
            visible: root.current
            height: 14

            Repeater {
                model: root.artistDetail ? 3 : 4
                Rectangle {
                    width: 2
                    height: 3 + 10 * (root.playing && Theme.motion && root.visible && root.store
                                      ? (index === 0 ? root.store.meters.low
                                         : index === 1 ? root.store.meters.mid
                                         : index === 2 ? root.store.meters.high
                                         : root.store.meters.level)
                                      : 0.2)
                    radius: 1
                    // Repeater detaches the meter before destroying a recycled row.
                    anchors.bottom: parent ? parent.bottom : undefined
                    color: root.playing ? Theme.accent : Theme.faint
                }
            }
        }
    }

    CoverArt {
        id: cover
        visible: !root.detailRow
        anchors.left: marker.right
        anchors.leftMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        width: 42
        height: 42
        radius: 6
        masked: true
        title: root.track ? root.track.albumTitle : ""
        source: (!root.detailRow && root.store && root.track && root.track.artworkId) ? root.store.fileUrl(root.track.artworkId) : ""
    }

    Item {
        id: albumColumn
        anchors.right: duration.left
        anchors.rightMargin: root.artistDetail ? 48 : 16
        anchors.verticalCenter: parent.verticalCenter
        width: root.artistDetail ? (root.width - 16) * 0.3 : root.width > 760 ? 190 : 0
        height: 32
        visible: root.showAlbum && root.width > (root.artistDetail ? 500 : 760)

        Text {
            anchors.fill: parent
            // Leave room for v5 rating and menu actions as well as the v4 heart.
            anchors.rightMargin: root.artistDetail ? Math.max(0, controls.width - 24) : 0
            text: root.track ? root.track.albumTitle : ""
            textFormat: root.artistDetail ? Text.PlainText : Text.AutoText
            color: root.artistDetail ? Theme.textSecondary : Theme.muted
            font.family: root.artistDetail ? "Segoe UI" : Theme.font
            font.pixelSize: 13
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    Item {
        id: titleColumn
        anchors.left: root.detailRow ? marker.right : cover.right
        anchors.leftMargin: 12
        anchors.right: albumColumn.visible ? albumColumn.left : controls.left
        anchors.rightMargin: root.albumDetail ? 6 : root.artistDetail ? 12 : 16
        anchors.verticalCenter: parent.verticalCenter
        height: root.albumDetail && !root.artistLine.length ? 22 : 40

        Text {
            id: titleText
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: root.artistDetail ? 0 : 2
            text: root.detailRow ? root.track?.title || root.track?.fileName || "" : (root.track ? root.track.title : "")
            textFormat: root.detailRow ? Text.PlainText : Text.AutoText
            color: root.current ? Theme.accent : Theme.text
            font.family: root.detailRow ? "Segoe UI" : Theme.font
            font.pixelSize: 14
            font.weight: root.artistDetail ? Font.Bold : root.albumDetail ? Font.DemiBold : 600
            elide: Text.ElideRight
        }

        Text {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: titleText.bottom
            anchors.topMargin: root.artistDetail ? 1 : 2
            text: root.artistLine
            textFormat: root.detailRow ? Text.PlainText : Text.AutoText
            color: Theme.textSecondary
            font.family: root.detailRow ? "Segoe UI" : Theme.font
            font.pixelSize: root.detailRow ? 13 : 12
            elide: Text.ElideRight
        }
    }

    Item {
        id: duration
        anchors.right: root.detailRow ? parent.right : controls.left
        anchors.rightMargin: root.detailRow ? 8 : 12
        anchors.verticalCenter: parent.verticalCenter
        width: root.artistDetail ? Math.max(24, durationText.implicitWidth) : 52
        height: 24

        Text {
            id: durationText
            anchors.fill: parent
            text: root.track ? root.store.formatTime(root.track.durationMs) : ""
            color: root.artistDetail && Theme.dark ? "#949494" : Theme.muted
            font.family: root.detailRow ? "Segoe UI" : Theme.mono
            font.pixelSize: root.detailRow ? 13 : 11
            horizontalAlignment: Text.AlignRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    Row {
        id: controls
        anchors.right: parent.right
        anchors.rightMargin: root.artistDetail ? duration.width + 20 : root.albumDetail ? 56 : 8
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2

        Item {
            id: ratingBox
            width: 64
            height: 24
            visible: root.width > 680
            opacity: (root.revealActions || root.ratingStars > 0) ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }

            Row {
                anchors.centerIn: parent
                spacing: 1

                Repeater {
                    model: 5

                    Item {
                        width: 11
                        height: 14

                        AppIcon {
                            anchors.centerIn: parent
                            width: 9
                            height: 9
                            name: "star"
                            filled: index < root.ratingStars
                            color: index < root.ratingStars ? Theme.textSecondary : Theme.faint
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (root.store && root.track) {
                                root.store.setTrackRating(root.track, index + 1);
                            }
                        }
                    }
                }
            }
        }

        IconButton {
            id: loveAction
            icon: "heart"
            filledIcon: root.loved
            baseColor: root.loved ? Theme.love : Theme.faint
            tooltip: root.loved ? qsTr("Quitar de favoritas") : qsTr("Marcar como favorita")
            buttonSize: 28
            iconSize: 15
            opacity: (root.revealActions || root.loved) ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
            onClicked: if (root.store && root.track) {
                root.store.toggleLove(root.track);
            }
        }

        IconButton {
            id: moreAction
            icon: "more"
            tooltip: qsTr("Acciones de la pista")
            buttonSize: 28
            iconSize: 16
            opacity: root.revealActions ? 1 : root.artistDetail ? 0 : 0.35
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
            onClicked: rowMenu.popup()
        }
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        visible: !root.detailRow
        height: 1
        color: Theme.border
    }

    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.width: 1
        border.color: Theme.accentRing
        visible: root.activeFocus
    }

    Keys.onShortcutOverride: function (event) {
        if ((root.detailRow || (root.songList && root.activeFocus))
                && event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier)
            event.accepted = true;
    }
    Keys.onPressed: function (event) {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.play();
            event.accepted = true;
        }
    }

    Menu {
        id: rowMenu
        objectName: root.albumDetail ? "albumTrackMenu" : root.artistDetail ? "artistTrackMenu" : ""
        width: 226

        MenuItem {
            text: qsTr("Reproducir")
            onTriggered: root.play()
        }
        MenuItem {
            text: qsTr("Añadir a la cola")
            onTriggered: if (root.store && root.track) {
                root.store.enqueueTrack(root.track);
            }
        }
        MenuItem {
            text: root.loved ? qsTr("Quitar de favoritas") : qsTr("Marcar como favorita")
            onTriggered: if (root.store && root.track) {
                root.store.toggleLove(root.track);
            }
        }

        Menu {
            title: qsTr("Calificación")
            MenuItem {
                text: qsTr("Sin valorar")
                onTriggered: if (root.store && root.track) {
                    root.store.setTrackRating(root.track, 0);
                }
            }
            MenuItem {
                text: qsTr("1 estrella")
                onTriggered: if (root.store && root.track) {
                    root.store.setTrackRating(root.track, 1);
                }
            }
            MenuItem {
                text: qsTr("2 estrellas")
                onTriggered: if (root.store && root.track) {
                    root.store.setTrackRating(root.track, 2);
                }
            }
            MenuItem {
                text: qsTr("3 estrellas")
                onTriggered: if (root.store && root.track) {
                    root.store.setTrackRating(root.track, 3);
                }
            }
            MenuItem {
                text: qsTr("4 estrellas")
                onTriggered: if (root.store && root.track) {
                    root.store.setTrackRating(root.track, 4);
                }
            }
            MenuItem {
                text: qsTr("5 estrellas")
                onTriggered: if (root.store && root.track) {
                    root.store.setTrackRating(root.track, 5);
                }
            }
        }

        MenuSeparator {}

        MenuItem {
            text: qsTr("Ir al artista")
            enabled: root.track && root.track.artists && root.track.artists.length > 0
            onTriggered: if (root.store && root.track) {
                root.store.openArtist(root.track.artists[0]);
            }
        }
        MenuItem {
            text: qsTr("Ir al álbum")
            enabled: root.track && root.track.albumKey && root.track.albumKey.length > 0
            onTriggered: if (root.store && root.track) {
                root.store.openAlbum(root.track.albumKey);
            }
        }
        MenuItem {
            text: qsTr("Pistas similares")
            onTriggered: if (root.store && root.track) {
                root.store.showSimilarTracks(root.track);
            }
        }
        MenuItem {
            text: qsTr("Añadir a una lista…")
            onTriggered: playlistPicker.open()
        }

        MenuSeparator {}

        MenuItem {
            text: root.current ? qsTr("Abrir reproducción") : qsTr("Reproduce esta pista para ver su letra")
            enabled: root.current
            onTriggered: if (root.current) root.store.openNowPlaying()
        }
        MenuItem {
            text: qsTr("Copiar ruta")
            onTriggered: if (root.track) {
                core.copyToClipboard(root.track.path);
            }
        }
        MenuItem {
            text: qsTr("Mostrar en el Explorador")
            onTriggered: if (root.track) {
                root.store.revealPath(root.track.path);
            }
        }
    }

    Popup {
        id: playlistPicker
        objectName: "trackPlaylistPicker"
        width: 280
        modal: true
        focus: true
        padding: 12
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        x: Math.max(12, root.width - width - 40)
        y: -height - 8

        background: Rectangle {
            radius: Theme.radiusMd
            color: Theme.elevated
            border.width: 1
            border.color: Theme.borderStrong
        }

        contentItem: Column {
            spacing: 8

            SectionLabel { caption: qsTr("Añadir a una lista") }

            Repeater {
                model: root.store ? root.store.customPlaylists : []

                Rectangle {
                    width: playlistPicker.width - 24
                    height: 30
                    radius: Theme.radiusSm
                    color: playlistPointer.containsMouse ? Theme.hover : "transparent"

                    Text {
                        anchors.left: parent.left
                        anchors.leftMargin: 6
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.name
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        id: playlistPointer
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            // Updating the library can destroy this delegate synchronously.
                            const store = root.store;
                            const playlistId = modelData.id;
                            const song = root.track;
                            playlistPicker.close();
                            store.addToPlaylist(playlistId, song);
                        }
                    }
                }
            }

            Text {
                visible: !root.store || root.store.customPlaylists.length === 0
                text: qsTr("Todavía no hay listas propias.")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
            }

            Rectangle {
                width: parent.width
                height: 1
                color: Theme.border
            }

            Row {
                spacing: 8
                width: parent.width

                TextField {
                    id: newPlaylistName
                    width: parent.width - createButton.width - 8
                    height: 30
                    placeholderText: qsTr("Nueva lista")
                    color: Theme.text
                    placeholderTextColor: Theme.muted
                    selectionColor: Theme.accent
                    selectedTextColor: Theme.accentText
                    font.family: Theme.font
                    font.pixelSize: 13
                    background: Rectangle {
                        radius: Theme.radiusSm
                        color: Theme.searchBg
                        border.width: 1
                        border.color: newPlaylistName.activeFocus ? Theme.accentRing : Theme.border
                    }
                }

                Rectangle {
                    id: createButton
                    width: 68
                    height: 30
                    radius: Theme.radiusSm
                    color: createPointer.containsMouse ? Qt.lighter(Theme.accent, 1.08) : Theme.accent

                    Text {
                        anchors.centerIn: parent
                        text: qsTr("Crear")
                        color: Theme.accentText
                        font.family: Theme.font
                        font.pixelSize: 12
                        font.weight: 600
                    }

                    MouseArea {
                        id: createPointer
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (root.store && newPlaylistName.text.trim().length > 0) {
                                root.store.createPlaylistWithTracks(newPlaylistName.text.trim(), [root.track]);
                                newPlaylistName.text = "";
                                playlistPicker.close();
                            }
                        }
                    }
                }
            }
        }
    }
}
