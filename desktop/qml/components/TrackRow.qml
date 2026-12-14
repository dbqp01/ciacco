pragma ComponentBehavior: Bound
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
    // Both lists use the compact, numbered row with a small sleeve.
    property bool playlistDetail: false
    property Component playlistAction: null
    property bool folderDetail: playlistDetail
    property bool artistDetail: folderDetail
    // TracksView shares its column measurements with each virtualized row.
    property var songColumns: null
    readonly property bool songList: !!songColumns
    readonly property bool detailRow: albumDetail || artistDetail
    readonly property bool collectionRow: detailRow || songList
    property color currentBackground: Theme.accentSoft
    readonly property bool revealActions: rowPointer.containsMouse || activeFocus
        || ((artistDetail || songList) && (actionHover.hovered || loveAction.activeFocus
                                           || moreAction.activeFocus || addAction.activeFocus
                                           || removeAction.activeFocus))
    // A re-sort can reassign any detail row, not only the songs list.
    // Close the old song's surfaces and drop its draft and feedback together.
    // A press belongs to one occupant, not to the reusable visual row. Track
    // zero is also used for distinct external sources (see playbackInteractionKey).
    readonly property var gestureIdentity: track?.id === 0 ? "0:" + (track.path || track.title || "")
        : (track?.id ?? track?.path ?? null)
    property int gestureRevision: 0
    onGestureIdentityChanged: {
        ++gestureRevision;
        if (rowMenu?.visible) rowMenu.close();
        if (playlistPicker?.visible) playlistPicker.close();
        if (playlistPicker) playlistPicker.draftName = "";
        rowPress?.reset();
        loveAction?.cancelMotion();
        moreAction?.cancelMotion();
        (addAction?.item as IconButton)?.cancelMotion();
    }
    readonly property int number: detailRow && !folderDetail && track?.trackNumber > 0 ? track.trackNumber : index + 1
    readonly property string artistLine: {
        if (!track) return "";
        const artists = (track.artists || []).join(", ");
        if (artistDetail || songList) {
            const line = artists || track.albumArtists?.join(", ") || qsTr("Artista desconocido");
            return folderDetail && !playlistDetail && track.albumTitle ? line + ", " + track.albumTitle : line;
        }
        const credit = albumDetail && artists === albumCredit ? "" : artists;
        const mood = track.moodLabel || "";
        return mood && credit ? credit + "   /   " + mood : (credit || mood);
    }
    signal playRequested()

    readonly property bool current: store && track && store.player.trackId === track.id
    readonly property bool playing: current && store && store.playing
    readonly property bool loved: track && track.love > 0
    readonly property int ratingStars: track ? Math.round(track.rating / 2) : 0

    height: songList ? 56 : folderDetail ? 46 : artistDetail ? 48 : albumDetail ? (artistLine.length ? 56 : 40) : 60
    activeFocusOnTab: true
    Accessible.role: Accessible.ListItem
    Accessible.name: songList || folderDetail ? titleText.text + " — " + artistLine
        : track ? (track.title + " — " + (track.artists || []).join(", ")) : ""
    Accessible.onPressAction: play()

    function play() {
        if (!enabled || !track) return;
        rowPress.tap();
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
        color: (root.artistDetail || root.songList) && root.current ? root.currentBackground
            : rowPointer.pressed && (rowPointer.pressedButtons & Qt.LeftButton) !== 0 ? Theme.active
            : root.songList && actionHover.hovered ? Theme.hover
            : rowPointer.containsMouse ? Theme.hover : (root.current ? root.currentBackground : "transparent")

        Behavior on color {
            ColorAnimation { duration: Theme.controlFade }
        }
    }

    ControlPress {
        id: rowPress
        control: root
        held: rowPointer.pressed && rowPointer.containsMouse && (rowPointer.pressedButtons & Qt.LeftButton) !== 0
    }
    HoverHandler { id: actionHover; enabled: root.artistDetail || root.songList }
    MouseArea {
        id: rowPointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: root.collectionRow ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
        property int pressedRevision: 0
        onPressed: pressedRevision = root.gestureRevision
        onClicked: function (mouse) {
            if (pressedRevision !== root.gestureRevision) return;
            if (root.songList && mouse.button === Qt.LeftButton && mouse.x >= root.width - 108) return;
            root.forceActiveFocus();
            if (mouse.button === Qt.RightButton) root.openRowMenu();
            else root.play();
        }
    }

    Item {
        id: marker
        scale: !root.songList && !root.current ? 1 - 0.12 * rowPress.amount : 1
        anchors.left: parent.left
        anchors.leftMargin: root.songList ? 12 : root.artistDetail ? 8 : 10
        anchors.verticalCenter: parent.verticalCenter
        width: root.songList ? root.songColumns.numberWidth : root.artistDetail ? 24 : 22
        height: 18

        Text {
            anchors.centerIn: parent
            width: root.artistDetail || root.songList ? marker.width : implicitWidth
            horizontalAlignment: root.artistDetail || root.songList ? Text.AlignRight : Text.AlignHCenter
            text: root.number
            visible: (root.songList || !rowPointer.containsMouse) && !root.current
            color: (root.artistDetail || root.songList) && Theme.dark ? "#949494" : Theme.muted
            font.family: root.songList ? "Palatino Linotype" : root.detailRow ? "Segoe UI" : Theme.mono
            font.pixelSize: root.songList ? 14 : root.detailRow ? 13 : 11
            font.italic: root.songList
        }

        AppIcon {
            anchors.centerIn: parent
            width: 13
            height: 13
            name: "play"
            filled: true
            color: Theme.text
            visible: !root.songList && rowPointer.containsMouse && !root.current
        }

        Row {
            anchors.centerIn: parent
            spacing: 2
            visible: root.current
            anchors.horizontalCenterOffset: root.songList ? (marker.width - width) / 2 : 0
            height: 14

            Repeater {
                model: root.artistDetail || root.songList ? 3 : 4
                Rectangle {
                    required property int index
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
        visible: !root.detailRow || root.folderDetail
        anchors.left: marker.right
        anchors.leftMargin: root.songList || root.folderDetail ? 12 : 8
        anchors.verticalCenter: parent.verticalCenter
        width: root.songList ? 40 : root.folderDetail ? 32 : 42
        height: width
        radius: root.songList || root.folderDetail ? 5 : 6
        masked: true
        title: root.track ? root.track.albumTitle : ""
        source: ((!root.detailRow || root.folderDetail) && root.store && root.track && root.track.artworkId) ? root.store.fileUrl(root.track.artworkId) : ""
    }

    Rectangle {
        anchors.fill: cover
        radius: cover.radius
        visible: (root.songList || root.folderDetail) && !root.track?.artworkId
        color: Theme.coverBg
        AppIcon {
            anchors.centerIn: parent
            width: 17; height: 17; name: "album"; strokeWidth: 1.35
            color: Theme.dark ? "#949494" : Theme.muted
        }
    }

    Rectangle {
        anchors.fill: cover
        radius: cover.radius
        visible: opacity > 0
        color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.55)
        opacity: root.songList && (actionHover.hovered || root.activeFocus) ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
        AppIcon {
            anchors.centerIn: parent
            width: 16; height: 16; name: "play"; filled: true; color: Theme.text
            scale: 1 - 0.15 * rowPress.amount
        }
    }

    Item {
        id: albumColumn
        anchors.right: duration.left
        anchors.rightMargin: root.songList ? root.songColumns.albumGap : root.artistDetail ? 48 : 16
        anchors.verticalCenter: parent.verticalCenter
        width: root.songList ? root.songColumns.albumWidth
            : root.artistDetail ? (root.width - 16) * 0.3 : root.width > 760 ? 190 : 0
        height: 32
        visible: root.showAlbum && (root.songList || root.width > (root.artistDetail ? 500 : 760))

        Text {
            anchors.fill: parent
            // Leave room for v5 rating and menu actions as well as the v4 heart.
            anchors.rightMargin: root.artistDetail ? Math.max(0, controls.width - 24) : 0
            text: root.songList ? root.track?.albumTitle || qsTr("Álbum desconocido")
                : root.track ? root.track.albumTitle : ""
            textFormat: root.artistDetail || root.songList ? Text.PlainText : Text.AutoText
            color: root.artistDetail || root.songList ? Theme.textSecondary : Theme.muted
            font.family: root.artistDetail || root.songList ? "Segoe UI" : Theme.font
            font.pixelSize: root.songList ? 14 : 13
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    Item {
        id: titleColumn
        anchors.left: root.detailRow && !root.folderDetail ? marker.right : cover.right
        anchors.leftMargin: 12
        anchors.right: albumColumn.visible ? albumColumn.left : controls.left
        anchors.rightMargin: root.albumDetail ? 6 : root.artistDetail || root.songList ? 12 : 16
        anchors.verticalCenter: parent.verticalCenter
        height: root.albumDetail && !root.artistLine.length ? 22 : 40

        Text {
            id: titleText
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: root.artistDetail || root.songList ? 0 : 2
            text: root.collectionRow ? root.track?.title || root.track?.fileName || "" : (root.track ? root.track.title : "")
            textFormat: root.collectionRow ? Text.PlainText : Text.AutoText
            color: root.current ? (root.songList ? root.songColumns.accentInk : Theme.accent) : Theme.text
            font.family: root.collectionRow ? "Segoe UI" : Theme.font
            font.pixelSize: root.songList ? 15 : 14
            font.weight: root.artistDetail ? Font.Bold : root.albumDetail || root.songList ? Font.DemiBold : 600
            elide: Text.ElideRight
        }

        Text {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: titleText.bottom
            anchors.topMargin: root.artistDetail ? 1 : 2
            text: root.artistLine
            textFormat: root.collectionRow ? Text.PlainText : Text.AutoText
            color: Theme.textSecondary
            font.family: root.collectionRow ? "Segoe UI" : Theme.font
            font.pixelSize: root.songList ? 14 : root.detailRow ? 13 : 12
            elide: Text.ElideRight
        }
    }

    Text {
        objectName: root.songList ? "songYear" : ""
        visible: root.songList && root.songColumns.showYear
        anchors.right: duration.left
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        width: 52
        text: !visible ? "" : root.track?.year > 0 ? root.track.year : "—"
        color: Theme.dark ? "#949494" : Theme.muted
        font.family: "Segoe UI"
        font.pixelSize: 13
        horizontalAlignment: Text.AlignRight
        elide: Text.ElideRight
    }

    Item {
        id: duration
        anchors.right: root.collectionRow ? parent.right : controls.left
        anchors.rightMargin: root.songList ? root.songColumns.durationMargin : root.detailRow ? 8 : 12
        anchors.verticalCenter: parent.verticalCenter
        width: root.songList ? 60 : root.artistDetail ? Math.max(24, durationText.implicitWidth) : 52
        height: 24

        Text {
            id: durationText
            anchors.fill: parent
            text: root.track ? root.store.formatTime(root.track.durationMs) : ""
            color: (root.artistDetail || root.songList) && Theme.dark ? "#949494" : Theme.muted
            font.family: root.collectionRow ? "Segoe UI" : Theme.mono
            font.pixelSize: root.collectionRow ? 13 : 11
            horizontalAlignment: Text.AlignRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    Row {
        id: controls
        anchors.right: parent.right
        anchors.rightMargin: root.songList ? 12 : root.artistDetail ? duration.width + 20 : root.albumDetail ? 56 : 8
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2

        Item {
            id: ratingBox
            width: 64
            height: 24
            visible: !root.songList && root.width > 680
            opacity: (root.revealActions || root.ratingStars > 0) ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }

            Row {
                anchors.centerIn: parent
                spacing: 1

                Repeater {
                    model: 5

                    Item {
                        id: ratingStar
                        required property int index
                        width: 11
                        height: 14

                        AppIcon {
                            anchors.centerIn: parent
                            width: 9
                            height: 9
                            name: "star"
                            scale: !Theme.controlMotion ? 1 : ratingPointer.pressed ? 0.9 : ratingPointer.containsMouse ? 1.16 : 1
                            Behavior on scale { NumberAnimation { duration: Theme.controlFade; easing.type: Easing.OutQuart } }
                            filled: ratingStar.index < root.ratingStars
                            color: ratingStar.index < root.ratingStars ? Theme.textSecondary : Theme.faint
                        }

                        MouseArea {
                            id: ratingPointer
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            property int pressedRevision: 0
                            onPressed: pressedRevision = root.gestureRevision
                            onClicked: if (pressedRevision === root.gestureRevision && root.store && root.track) {
                                root.store.setTrackRating(root.track, ratingStar.index + 1);
                            }
                        }
                    }
                }
            }
        }

        Loader {
            id: removeAction
            active: root.playlistDetail && !!root.playlistAction
            visible: active
            sourceComponent: root.playlistAction
            opacity: root.revealActions ? 1 : 0
        }

        IconButton {
            id: loveAction
            objectName: root.songList ? "songLove" : ""
            gestureRevision: root.gestureRevision
            circular: root.songList
            icon: "heart"
            filledIcon: root.loved
            baseColor: root.loved ? (root.songList && Theme.dark ? "#f43f5e" : Theme.love)
                                 : root.songList ? Theme.textSecondary : Theme.faint
            tooltip: root.loved ? qsTr("Quitar de favoritas") : qsTr("Marcar como favorita")
            buttonSize: root.songList ? 30 : 28
            iconSize: 15
            opacity: (root.revealActions || root.loved) ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
            onClicked: if (root.store && root.track) {
                root.store.toggleLove(root.track);
            }
        }

        Loader {
            id: addAction
            active: root.songList && root.store.customPlaylists.length > 0
            visible: active
            sourceComponent: IconButton {
                objectName: "songAdd"
                gestureRevision: root.gestureRevision
                circular: true
                icon: "plus"
                tooltip: qsTr("Agregar a una lista")
                buttonSize: 30
                iconSize: 16
                opacity: root.revealActions ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
                onClicked: playlistPicker.open()
            }
        }

        IconButton {
            id: moreAction
            objectName: root.songList ? "songMore" : ""
            gestureRevision: root.gestureRevision
            circular: root.songList
            icon: "more"
            tooltip: qsTr("Acciones de la pista")
            buttonSize: root.songList ? 30 : 28
            iconSize: 16
            opacity: root.revealActions ? 1 : root.artistDetail || root.songList ? 0 : 0.35
            Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
            onClicked: root.openRowMenu()
        }
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        visible: !root.collectionRow
        height: 1
        color: Theme.border
    }

    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.width: 1
        border.color: Theme.accentRing
        visible: root.activeFocus && !root.songList
    }

    Keys.onShortcutOverride: function (event) {
        if ((root.detailRow || (root.songList && (root.activeFocus || loveAction.activeFocus
                || addAction.activeFocus || moreAction.activeFocus)))
                && event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier)
            event.accepted = true;
    }
    Keys.onPressed: function (event) {
        if ((root.songList || root.playlistAction) && !root.activeFocus) return;
        if (root.songList && (event.key === Qt.Key_Menu ||
                (event.key === Qt.Key_F10 && event.modifiers === Qt.ShiftModifier))) {
            root.openRowMenu();
            event.accepted = true;
        } else if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            root.play();
            event.accepted = true;
        }
    }

    // Do not construct 16 menu items and their bindings for every row during
    // a jump. Create synchronously on first use; ownership stays with this row.
    property Menu rowMenu: null
    function openRowMenu() {
        if (!enabled || !track) return;
        if (!rowMenu) rowMenu = menuFactory.createObject(root) as Menu;
        rowMenu?.popup();
    }

    readonly property Component menuFactory: Menu {
        parent: root
        objectName: root.albumDetail ? "albumTrackMenu" : root.playlistDetail ? "playlistTrackMenu"
            : root.folderDetail ? "folderTrackMenu"
            : root.artistDetail ? "artistTrackMenu"
            : root.songList ? "songTrackMenu" : ""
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
        margins: 8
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

        // Defer the editor and choices until this specific song needs them.
        // Keep a cancelled draft local to the same song across openings.
        property string draftName: ""
        contentItem: Loader {
            active: playlistPicker.visible
            sourceComponent: Column {
                width: playlistPicker.width - 2 * playlistPicker.padding
                spacing: 8

                SectionLabel { caption: qsTr("Añadir a una lista") }

                Connections {
                    target: playlistPicker
                    function onOpened() {
                        if (choices.count > 0) choices.forceActiveFocus(Qt.TabFocusReason);
                        else newPlaylistName.forceActiveFocus(Qt.TabFocusReason);
                    }
                }

                // Only the choices scroll; the title and Create stay in reach.
                ListView {
                    id: choices
                    width: parent.width
                    visible: count > 0
                    objectName: "trackPlaylistChoices"
                    readonly property int optionHeight: 30
                    readonly property int pageSize: 6
                    spacing: 8
                    implicitHeight: Math.max(0, Math.min(count, pageSize) * (optionHeight + spacing) - spacing)
                    model: root.store?.customPlaylists ?? []
                    boundsBehavior: Flickable.StopAtBounds
                    clip: true
                    focus: true
                    activeFocusOnTab: true
                    keyNavigationEnabled: true
                    highlightMoveDuration: 0
                    Keys.onPressed: function(event) {
                        if (event.key === Qt.Key_Home || event.key === Qt.Key_End) {
                            currentIndex = event.key === Qt.Key_Home ? 0 : count - 1;
                            positionViewAtIndex(currentIndex, ListView.Contain);
                            event.accepted = true;
                        }
                    }
                    ScrollBar.vertical: ScrollBar {
                        policy: choices.count > choices.pageSize ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
                    }

                    delegate: Button {
                        id: choice
                        required property var modelData
                        required property int index
                        width: choices.width - (choices.count > choices.pageSize ? 12 : 0)
                        height: choices.optionHeight
                        padding: 0
                        horizontalPadding: 6
                        focusPolicy: Qt.ClickFocus
                        onActiveFocusChanged: if (activeFocus) choices.currentIndex = index
                        hoverEnabled: true
                        text: modelData.name
                        Accessible.name: text
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        ControlPress { id: choicePress; control: choice; held: choice.down }
                        background: Rectangle {
                            radius: Theme.radiusSm
                            color: choice.down ? Theme.active : choice.hovered ? Theme.hover : "transparent"
                            border.width: choice.activeFocus ? 2 : 0
                            border.color: Theme.focusRing
                            Behavior on color { ColorAnimation { duration: Theme.controlFade } }
                        }
                        contentItem: Text {
                            text: choice.text
                            textFormat: Text.PlainText
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 13
                            elide: Text.ElideRight
                            verticalAlignment: Text.AlignVCenter
                            transform: Translate { x: 2 * choicePress.amount }
                        }
                        Keys.onReturnPressed: clicked()
                        Keys.onEnterPressed: clicked()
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
                        objectName: "trackPlaylistName"
                        text: playlistPicker.draftName
                        onTextEdited: playlistPicker.draftName = text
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

                    ActionButton {
                        id: createButton
                        objectName: "trackPlaylistCreate"
                        width: 68
                        height: 30
                        primary: true
                        small: true
                        text: qsTr("Crear")
                        onClicked: {
                            const name = newPlaylistName.text.trim();
                            if (root.store && name.length > 0) {
                                const store = root.store;
                                const song = root.track;
                                playlistPicker.draftName = "";
                                playlistPicker.close();
                                store.createPlaylistWithTracks(name, [song]);
                            }
                        }
                    }
                }
            }
        }
    }
}
