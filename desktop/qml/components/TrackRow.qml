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
    property string metaLabel: ""
    // TracksView shares its column measurements with each virtualized row.
    property var songColumns: null
    readonly property bool songList: !!songColumns
    readonly property bool detailRow: albumDetail || artistDetail
    readonly property bool collectionRow: detailRow || songList
    readonly property bool remoteTrack: !!track && String(track.path || "").startsWith("plugin://")
    readonly property string artworkSource: {
        if (!root.store || !root.track) return "";
        return typeof root.store.coverUrlForTrack === "function"
            ? root.store.coverUrlForTrack(root.track)
            : (root.track.artworkId ? root.store.fileUrl(root.track.artworkId) : "");
    }
    property color currentBackground: Theme.accentSoft
    readonly property bool revealActions: rowPointer.containsMouse || activeFocus || rowMenu?.visible || playlistPicker?.visible
        || ((artistDetail || songList) && (actionHover.hovered || loveAction.activeFocus
                                           || moreAction.activeFocus || addAction.activeFocus
                                           || removeAction.activeFocus))
    // A live re-sort may recycle this delegate for a different song. Do not
    // leave an open menu bound to the new occupant of the same row.
    readonly property string gestureIdentity: !track ? "" : track.id > 0
        ? "local:" + track.id : "remote:" + (track.path || track.title || "")
    property int gestureRevision: 0
    onGestureIdentityChanged: {
        ++gestureRevision;
        if (rowMenu?.visible) rowMenu.close();
        if (playlistPicker?.visible) playlistPicker.close();
    }
    readonly property int number: detailRow && !folderDetail
        ? (track?.trackNumber > 0 ? track.trackNumber : 0)
        : index + 1
    readonly property string artistLine: {
        if (!track) return "";
        const artists = (track.artists || []).join(", ");
        if (artistDetail || songList) {
            const line = artists || track.albumArtists?.join(", ") || qsTr("Artista desconocido");
            const base = folderDetail && !playlistDetail && track.albumTitle
                ? line + ", " + track.albumTitle : line;
            return metaLabel ? base + " · " + metaLabel : base;
        }
        const credit = albumDetail && artists === albumCredit ? "" : artists;
        const mood = track.moodLabel || "";
        const base = mood && credit ? credit + "   /   " + mood : (credit || mood);
        return [base, metaLabel].filter(Boolean).join(" · ");
    }
    signal playRequested(bool replaceQueue)

    readonly property bool current: store && track
        && (remoteTrack ? store.currentTrack?.path === track.path : store.player.trackId === track.id)
    readonly property bool playing: current && store && store.playing
    readonly property bool loved: !!track && !remoteTrack && track.love > 0
    readonly property int ratingStars: track ? Math.round(track.rating / 2) : 0

    property bool pointerFocus: false
    readonly property bool showKeyFocus: activeFocus && !pointerFocus
    height: songList ? 52 : folderDetail ? 50 : artistDetail ? 50 : albumDetail ? (artistLine.length ? 56 : 44) : 60
    activeFocusOnTab: true
    onActiveFocusChanged: if (!activeFocus) pointerFocus = false
    Accessible.role: Accessible.ListItem
    Accessible.name: songList || folderDetail
        ? (track?.title || track?.fileName || "") + " — " + artistLine
        : track ? (track.title + " — " + (track.artists || []).join(", ")) : ""
    Accessible.onPressAction: play()

    ButtonGesture {
        id: rowGesture
        hovered: rowPointer.containsMouse
        held: rowPointer.pressed
        panelOpen: rowMenu?.opened === true
    }

    function play(replaceQueue = false) {
        if (!enabled || !track) return;
        rowGesture.activate();
        if (externalPlayback) {
            playRequested(replaceQueue === true);
        } else if (store) {
            if (replaceQueue === true && typeof store.playTracksList === "function")
                store.playTracksList([track], 0);
            else
                store.playTrack(track);
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        border.color: root.showKeyFocus ? Theme.focusRing : "transparent"
        color: (root.artistDetail || root.songList) && root.current ? root.currentBackground
            : root.songList && rowPointer.pressed ? Theme.active
            : root.songList && actionHover.hovered ? Theme.hover
            : rowPointer.containsMouse ? Theme.hover : (root.current ? root.currentBackground : "transparent")

        Behavior on color {
            ColorAnimation { duration: Theme.durFast }
        }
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
            root.pointerFocus = true;
            root.forceActiveFocus(Qt.MouseFocusReason);
            if (mouse.button === Qt.RightButton) root.openRowMenu();
            else root.play();
        }
    }

    Item {
        id: marker
        transform: Translate { x: 1.8 * rowGesture.approach - 2.5 * rowGesture.press + 1.5 * rowGesture.release }
        anchors.left: parent.left
        anchors.leftMargin: root.songList ? 12 : root.artistDetail ? 8 : 10
        anchors.verticalCenter: parent.verticalCenter
        width: root.songList ? root.songColumns.numberWidth : root.artistDetail ? 24 : 22
        height: 18

        Text {
            anchors.centerIn: parent
            width: root.artistDetail || root.songList ? marker.width : implicitWidth
            horizontalAlignment: root.artistDetail || root.songList ? Text.AlignRight : Text.AlignHCenter
            text: root.number > 0 ? root.number : ""
            visible: (root.songList || !rowPointer.containsMouse) && !root.current
            color: Theme.muted
            font.family: root.songList ? Theme.editorial : root.detailRow ? Theme.font : Theme.mono
            font.features: ({ "tnum": 1 })
            font.pixelSize: root.songList ? 14 : root.detailRow ? 13 : 11
            font.italic: root.songList
        }

        AppIcon {
            anchors.centerIn: parent
            width: 13
            height: 13
            name: "play"
            gesture: rowGesture
            filled: true
            color: Theme.text
            visible: !root.songList && rowPointer.containsMouse && !root.current
        }

        Row {
            id: eqRow
            anchors.centerIn: parent
            spacing: 2
            visible: root.current
            anchors.horizontalCenterOffset: root.songList ? (marker.width - width) / 2 : 0
            height: 14
            readonly property bool barLive: visible && root.visible && root.playing
                                            && Theme.motion && !(root.store?.settings?.liteMode ?? false)

            Repeater {
                model: root.artistDetail || root.songList ? 3 : 4
                Rectangle {
                    id: rowBar
                    required property int index
                    width: 3
                    height: 13
                    radius: 1.5
                    // Repeater detaches the meter before destroying a recycled row.
                    anchors.bottom: parent ? parent.bottom : undefined
                    color: root.playing ? Theme.vividAccent(Theme.accent, Theme.dark) : Theme.muted
                    readonly property real band: {
                        if (!eqRow.barLive) return 0.24;
                        const m = root.store?.meters;
                        if (!m) return 0.24;
                        const raw = index === 0 ? m.low : index === 1 ? m.mid : index === 2 ? m.high : m.level;
                        return Number.isFinite(raw) ? Math.max(0.22, Math.min(1.0, raw)) : 0.24;
                    }
                    transform: Scale {
                        origin.x: rowBar.width / 2
                        origin.y: rowBar.height
                        yScale: rowBar.band
                        Behavior on yScale {
                            enabled: eqRow.barLive
                            NumberAnimation { duration: Theme.durPress; easing.type: Easing.OutQuad }
                        }
                    }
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
        width: root.songList ? 36 : root.folderDetail ? 34 : 42
        height: width
        radius: root.songList || root.folderDetail ? 6 : 6
        masked: true
        title: root.track ? (root.track.albumTitle || "") : ""
        source: (!root.detailRow || root.folderDetail) ? root.artworkSource : ""
    }

    Rectangle {
        anchors.fill: cover
        radius: cover.radius
        // The software Shape renderer paints this scaled glyph past the list
        // clip, so let CoverArt's Shape-free placeholder show instead.
        visible: (root.songList || root.folderDetail) && !root.artworkSource
                 && GraphicsInfo.api !== GraphicsInfo.Software
        color: Theme.coverBg
        AppIcon {
            anchors.centerIn: parent
            width: 17; height: 17; name: "album"; strokeWidth: 1.35
            color: Theme.muted
        }
    }

    Rectangle {
        anchors.fill: cover
        radius: cover.radius
        visible: opacity > 0
        color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.55)
        opacity: root.songList && (actionHover.hovered || root.activeFocus) ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
        AppIcon {
            anchors.centerIn: parent
            width: 16; height: 16; name: "play"; filled: true; color: Theme.text
            gesture: rowGesture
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
                : root.track ? (root.track.albumTitle || "") : ""
            textFormat: root.artistDetail || root.songList ? Text.PlainText : Text.AutoText
            color: root.artistDetail || root.songList ? Theme.textSecondary : Theme.muted
            font.family: Theme.font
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
        height: root.songList ? 34 : root.albumDetail && !root.artistLine.length ? 22 : 40

        Text {
            id: titleText
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: root.artistDetail || root.songList ? 0 : 2
            text: root.collectionRow ? root.track?.title || root.track?.fileName || "" : (root.track ? root.track.title : "")
            textFormat: root.collectionRow ? Text.PlainText : Text.AutoText
            color: root.current ? (root.songList ? root.songColumns.accentInk : Theme.vividAccent(Theme.accent, Theme.dark)) : Theme.text
            font.family: Theme.font
            font.pixelSize: 14
            font.weight: root.artistDetail ? Font.Bold : root.albumDetail || root.songList ? Font.DemiBold : 600
            elide: Text.ElideRight
        }

        Text {
            id: trackCredit
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: titleText.bottom
            anchors.topMargin: root.artistDetail ? 1 : 2
            text: root.artistLine
            textFormat: root.collectionRow ? Text.PlainText : Text.AutoText
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: root.songList ? 12 : root.detailRow ? 13 : 12
            elide: Text.ElideRight
        }
    }

    ToolTip.visible: root.songList && rowPointer.containsMouse && rowPointer.mouseX >= titleColumn.x
        && rowPointer.mouseX < titleColumn.x + titleColumn.width && (titleText.truncated || trackCredit.truncated)
    ToolTip.text: Accessible.name

    Text {
        objectName: root.songList ? "songYear" : ""
        visible: root.songList && root.songColumns.showYear
        anchors.right: duration.left
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        width: 52
        text: !visible ? "" : root.track?.year > 0 ? root.track.year : "—"
        color: Theme.muted
        font.family: Theme.mono
        font.features: ({ "tnum": 1 })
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
            color: Theme.muted
            font.family: Theme.mono
            font.features: ({ "tnum": 1 })
            font.pixelSize: root.collectionRow ? 12 : 11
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
            visible: !root.remoteTrack && !root.songList && root.width > 680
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
                            gesture: ButtonGesture { hovered: ratePointer.containsMouse; held: ratePointer.pressed }
                            filled: index < root.ratingStars
                            color: index < root.ratingStars ? Theme.textSecondary : Theme.faint
                        }

                        MouseArea {
                            id: ratePointer
                            hoverEnabled: true
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            property int pressedRevision: 0
                            onPressed: pressedRevision = root.gestureRevision
                            onClicked: if (pressedRevision === root.gestureRevision && root.store && root.track) {
                                root.store.setTrackRating(root.track, index + 1);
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
            gestureRevision: root.gestureRevision
            favoriteKey: root.track?.id > 0 ? String(root.track.id) : ""
            objectName: root.songList ? "songLove" : ""
            visible: !root.remoteTrack
            circular: root.songList
            icon: "heart"
            filledIcon: root.loved
            baseColor: root.loved ? Theme.love
                                 : root.songList ? Theme.textSecondary : Theme.muted
            tooltip: root.loved ? qsTr("Quitar de favoritas") : qsTr("Marcar como favorita")
            buttonSize: root.songList ? 30 : 28
            iconSize: 15
            opacity: (root.revealActions || root.loved) ? 1 : 0
            transform: Translate {
                x: Theme.motion && (root.revealActions || root.loved) ? 0 : 6
                Behavior on x { NumberAnimation { duration: Theme.motion ? 190 : 0; easing.type: Easing.OutCubic } }
            }
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
            onClicked: if (root.store && root.track) {
                root.store.toggleLove(root.track);
            }
        }

        Loader {
            id: addAction
            active: root.songList && !root.remoteTrack && root.store.customPlaylists.length > 0
            visible: active
            sourceComponent: IconButton {
                id: addBtn
                objectName: "songAdd"
                gestureRevision: root.gestureRevision
                panelOpen: playlistPicker?.opened === true
                circular: true
                icon: "plus"
                tooltip: qsTr("Agregar a una lista")
                buttonSize: 30
                iconSize: 16
                opacity: root.revealActions || addBtn.gesture.returning ? 1 : 0
                transform: Translate {
                    x: Theme.motion && (root.revealActions || addBtn.gesture.returning) ? 0 : 6
                    Behavior on x { NumberAnimation { duration: Theme.motion ? 190 : 0; easing.type: Easing.OutCubic } }
                }
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                onClicked: root.openPlaylistPicker()
            }
        }

        IconButton {
            id: moreAction
            gestureRevision: root.gestureRevision
            panelOpen: rowMenu?.opened === true
            objectName: root.songList ? "songMore" : ""
            circular: root.songList
            icon: "more"
            tooltip: qsTr("Acciones de la pista")
            buttonSize: root.songList ? 30 : 28
            iconSize: 16
            opacity: root.revealActions || moreAction.gesture.returning ? 1 : root.artistDetail || root.songList ? 0 : 0.35
            transform: Translate {
                x: Theme.motion && (root.revealActions || moreAction.gesture.returning || !(root.artistDetail || root.songList)) ? 0 : 6
                Behavior on x { NumberAnimation { duration: Theme.motion ? 190 : 0; easing.type: Easing.OutCubic } }
            }
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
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
        visible: root.showKeyFocus && !root.songList
    }

    Keys.onShortcutOverride: function (event) {
        if ((root.detailRow || (root.songList && (root.activeFocus || loveAction.activeFocus
                || addAction.activeFocus || moreAction.activeFocus)))
                && event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier
                && !root.pointerFocus)
            event.accepted = true;
    }
    Keys.onPressed: function (event) {
        root.pointerFocus = false;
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

    // Virtualized lists must not construct dozens of unopened menus and
    // playlist repeater models while a route is handling a click.
    property var rowMenu: null
    property var playlistPicker: null

    function openRowMenu() {
        if (!track || !enabled) return;
        if (!rowMenu) rowMenu = rowMenuComponent.createObject(root, {parent: root});
        rowMenu?.popup();
    }

    function openPlaylistPicker() {
        if (!track || remoteTrack || !enabled) return;
        if (!playlistPicker) playlistPicker = playlistPickerComponent.createObject(root, {parent: root});
        playlistPicker?.open();
    }

    Component {
        id: rowMenuComponent
        Menu {
            objectName: root.albumDetail ? "albumTrackMenu" : root.playlistDetail ? "playlistTrackMenu"
                : root.folderDetail ? "folderTrackMenu"
                : root.artistDetail ? "artistTrackMenu"
                : root.songList ? "songTrackMenu" : ""
            width: 226
            id: trackActions
            property bool disliked: false
            readonly property bool canExclude: !root.remoteTrack && (root.track?.id || 0) > 0
                && typeof root.store?.isLocalTrackDisliked === "function"
            onAboutToShow: disliked = canExclude && root.store.isLocalTrackDisliked(root.track)


            GestureMenuItem {
                text: (root.store?.queue?.length || 0) > 0
                    ? qsTr("Reproducir y reemplazar cola") : qsTr("Reproducir ahora")
                onTriggered: root.play((root.store?.queue?.length || 0) > 0)
            }
            GestureMenuItem {
                text: (root.store?.queue?.length || 0) > 0
                    ? qsTr("Añadir al final") : qsTr("Reproducir solo esta pista")
                enabled: !!root.store && typeof root.store.enqueueTrack === "function"
                onTriggered: if (root.store && root.track) {
                    root.store.enqueueTrack(root.track);
                }
            }
            GestureMenuItem {
                text: root.loved ? qsTr("Quitar de favoritas") : qsTr("Marcar como favorita")
                enabled: !root.remoteTrack
                onTriggered: if (root.store && root.track) {
                    root.store.toggleLove(root.track);
                }
            }

            GestureMenuItem {
                objectName: "localTrackDislike"
                visible: trackActions.canExclude
                height: visible ? implicitHeight : 0
                text: trackActions.disliked ? qsTr("Quitar «No me gusta»") : qsTr("No me gusta")
                onTriggered: root.store.setLocalTrackDisliked(root.track, !trackActions.disliked)
            }

            Menu {
                title: qsTr("Calificación")
                enabled: !root.remoteTrack
                GestureMenuItem {
                    text: qsTr("Sin valorar")
                    onTriggered: if (root.store && root.track) {
                        root.store.setTrackRating(root.track, 0);
                    }
                }
                GestureMenuItem {
                    text: qsTr("1 estrella")
                    onTriggered: if (root.store && root.track) {
                        root.store.setTrackRating(root.track, 1);
                    }
                }
                GestureMenuItem {
                    text: qsTr("2 estrellas")
                    onTriggered: if (root.store && root.track) {
                        root.store.setTrackRating(root.track, 2);
                    }
                }
                GestureMenuItem {
                    text: qsTr("3 estrellas")
                    onTriggered: if (root.store && root.track) {
                        root.store.setTrackRating(root.track, 3);
                    }
                }
                GestureMenuItem {
                    text: qsTr("4 estrellas")
                    onTriggered: if (root.store && root.track) {
                        root.store.setTrackRating(root.track, 4);
                    }
                }
                GestureMenuItem {
                    text: qsTr("5 estrellas")
                    onTriggered: if (root.store && root.track) {
                        root.store.setTrackRating(root.track, 5);
                    }
                }
            }

            MenuSeparator {}

            GestureMenuItem {
                text: qsTr("Ir al artista")
                enabled: !root.remoteTrack && root.track && root.track.artists && root.track.artists.length > 0
                onTriggered: if (root.store && root.track) {
                    root.store.openArtist(root.track.artists[0]);
                }
            }
            GestureMenuItem {
                text: qsTr("Ir al álbum")
                enabled: !root.remoteTrack && root.track && root.track.albumKey && root.track.albumKey.length > 0
                onTriggered: if (root.store && root.track) {
                    root.store.openAlbum(root.track.albumKey);
                }
            }
            GestureMenuItem {
                text: qsTr("Pistas similares")
                enabled: !root.remoteTrack
                onTriggered: if (root.store && root.track) {
                    root.store.showSimilarTracks(root.track);
                }
            }
            GestureMenuItem {
                text: qsTr("Añadir a una lista…")
                enabled: !root.remoteTrack
                onTriggered: root.openPlaylistPicker()
            }
            GestureMenuItem {
                visible: root.remoteTrack
                text: qsTr("Descargar pista")
                enabled: root.remoteTrack && !!root.store
                    && typeof root.store.downloadPluginTrack === "function"
                    && (root.store.pluginById?.(root.track?._pluginId)?.manifest?.capabilities || [])
                        .includes("download")
                onTriggered: if (root.remoteTrack && root.store && root.track?._remote) {
                    root.store.downloadPluginTrack(root.track._pluginId, root.track._remote);
                }
            }

            MenuSeparator {}

            GestureMenuItem {
                text: root.current ? qsTr("Abrir reproducción") : qsTr("Reproduce esta pista para ver su letra")
                enabled: root.current
                onTriggered: if (root.current) root.store.openNowPlaying()
            }
            GestureMenuItem {
                text: qsTr("Copiar ruta")
                onTriggered: if (root.track) {
                    core.copyToClipboard(root.track.path);
                }
            }
            GestureMenuItem {
                text: qsTr("Mostrar en el Explorador")
                enabled: !root.remoteTrack
                onTriggered: if (root.track) {
                    root.store.revealPath(root.track.path);
                }
            }
        }
    }

    Component {
        id: playlistPickerComponent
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

                        ButtonGesture {
                            anchors.fill: parent
                            cue: true
                            hovered: playlistPointer.containsMouse
                            held: playlistPointer.pressed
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

                        ButtonGesture {
                            anchors.fill: parent
                            cue: true
                            ink: Theme.accentText
                            hovered: createPointer.containsMouse
                            held: createPointer.pressed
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
}
