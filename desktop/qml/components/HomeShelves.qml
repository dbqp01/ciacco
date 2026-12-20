pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Column {
    id: root

    required property var store
    required property var recent
    property bool localVisible: true
    property alias discovery: discoverySlot.data
    property alias context: contextSlot.data
    required property var compactTitle
    required property var artistLabel

    spacing: 28
    readonly property color shelfAccent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color rule: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, Theme.dark ? 0.065 : 0.09)
    readonly property var shelf: {
        const seen = new Set();
        const items = [];
        for (const track of recent) {
            if (!track) continue;
            const key = track.id > 0 ? "local:" + track.id
                    : track.uri || track.path || track.fileName || track;

            if (seen.has(key)) continue;
            seen.add(key);
            items.push(track);
            if (items.length === 10) break;
        }
        return items;
    }
    readonly property var ranked: localVisible ? (store.mostPlayedTracks || []).slice(0, 10) : []
    readonly property var loved: localVisible ? (store.favoriteTracks || []) : []

    component Heading: Item {
        id: head
        required property string title
        width: parent.width
        height: 42
        Text {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: head.title
            font.family: Theme.font
            font.pixelSize: 19
            font.weight: 650
            font.letterSpacing: -0.35
            color: Theme.text
        }
    }

    // The selected list and index travel together: a recent tile plays its
    // track in that shelf, never a complete album or an arbitrary queue.
    component TrackTarget: Item {
        id: target
        property bool playCue: false
        readonly property alias gesture: playScore
        ButtonGesture {
            id: playScore
            anchors.fill: parent
            cue: target.playCue
            hovered: touch.containsMouse
            held: touch.pressed
            panelOpen: root.trackMenu?.owner === target && root.trackMenu.opened
        }
        required property int index
        required property var tracks
        readonly property var track: tracks[index] || null
        readonly property bool current: !!track && root.store.currentTrack?.id === track.id
        property bool pointerFocus: false
        readonly property bool keyboardCue: activeFocus && !pointerFocus
        readonly property bool highlighted: touch.containsMouse || keyboardCue
        readonly property bool held: touch.pressed
        PointHandler { onActiveChanged: if (active) target.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        activeFocusOnTab: !!track
        Accessible.role: Accessible.Button
        Accessible.name: (track?.title || track?.fileName || "") + " · " + root.artistLabel(track, false)
        Accessible.onPressAction: play()
        function play() {
        playScore.activate();
            if (track) root.store.playTracksList(tracks, index);
        }
        function openMenu(x, y) {
            if (!track) return;
            const actions = root.ensureTrackMenu();
            if (!actions) return;
            actions.list = tracks;
            actions.at = index;
            actions.owner = target;
            playScore.activate();
            actions.popup(target, x, y);
        }
        Keys.onPressed: function(event) {
            if (event.key === Qt.Key_Space && pointerFocus) {
                event.accepted = false;
                return;
            }
            pointerFocus = false;
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space)
                play();
            else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && event.modifiers & Qt.ShiftModifier))
                openMenu(12, 12);
            else return;
            event.accepted = true;
        }
        MouseArea {
            id: touch
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: function(mouse) {
                if (mouse.button === Qt.RightButton) target.openMenu(mouse.x, mouse.y);
                else target.play();
            }
        }
    }

    // Creating the menu also instantiates its playlist and rating entries.
    // Pay that cost only when requested, then reuse one menu across all shelves.
    property Menu trackMenu: null
    function ensureTrackMenu() {
        if (!trackMenu) trackMenu = trackMenuComponent.createObject(root);
        return trackMenu;
    }
    readonly property Component trackMenuComponent: Menu {
        id: actions
        property Item owner: null
        objectName: "homeTrackMenu"
        width: 224
        property var list: []
        property int at: -1
        readonly property var track: list[at] || null
        onClosed: Qt.callLater(function() {
            if (actions && !actions.visible) { actions.list = []; actions.owner = null; }
        })
        GestureMenuItem {
            text: (root.store.queue?.length || 0) > 0
                ? qsTr("Reproducir y reemplazar cola") : qsTr("Reproducir ahora")
            onTriggered: if (actions.track) root.store.playTracksList(actions.list, actions.at)
        }
        GestureMenuItem {
            objectName: "homeEnqueue"
            text: (root.store.queue?.length || 0) > 0
                ? qsTr("Añadir al final") : qsTr("Reproducir solo esta pista")
            onTriggered: root.store.enqueueTrack(actions.track)
        }
        GestureMenuItem {
            text: actions.track?.love > 0 ? qsTr("Quitar de Me gusta") : qsTr("Me gusta")
            onTriggered: root.store.toggleLove(actions.track)
        }
        Menu {
            objectName: "homePlaylists"
            title: qsTr("Guardar en playlist")
            enabled: root.store.customPlaylists.length > 0
            Repeater {
                model: root.store.customPlaylists
                GestureMenuItem {
                    required property var modelData
                    text: modelData.name
                    onTriggered: root.store.addToPlaylist(modelData.id, actions.track)
                }
            }
        }
        Menu {
            objectName: "homeRatings"
            title: qsTr("Calificación")
            Repeater {
                model: 6
                GestureMenuItem {
                    required property int index
                    text: index ? "★".repeat(index) : qsTr("Sin valorar")
                    onTriggered: root.store.setTrackRating(actions.track, index)
                }
            }
        }
        MenuSeparator {}
        GestureMenuItem {
            text: qsTr("Ir al artista")
            enabled: !!actions.track?.artists?.length
            onTriggered: root.store.openArtist(actions.track.artists[0])
        }
        GestureMenuItem {
            text: qsTr("Ir al álbum")
            enabled: !!actions.track?.albumKey
            onTriggered: root.store.openAlbum(actions.track.albumKey)
        }
        GestureMenuItem {
            text: qsTr("Mostrar en el Explorador")
            enabled: !!actions.track?.path
            onTriggered: root.store.revealPath(actions.track.path)
        }
    }

    Column {
        id: recents
        width: parent.width
        visible: root.localVisible && root.shelf.length > 0
        spacing: 8
        property bool expanded: false
        onVisibleChanged: if (!visible) expanded = false

        Heading {
            objectName: "homeRecentHeading"
            height: 34
            title: root.store.recentTracks.length ? qsTr("Sigue escuchando") : qsTr("Recién añadido")
            ActionButton {
                objectName: "homeRecentMore"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                visible: root.shelf.length > 6
                small: true
                text: recents.expanded ? qsTr("Ver menos") : qsTr("Ver más")
                onClicked: recents.expanded = !recents.expanded
            }
        }

        Grid {
            id: recentGrid
            width: parent.width
            columnSpacing: 18
            rowSpacing: 4
            columns: Math.max(1, Math.min(root.shelf.length, 3, Math.floor((width + columnSpacing) / 290)))
            Repeater {
                model: Math.min(recents.expanded ? 10 : 6, root.shelf.length)
                TrackTarget {
                    id: entry
                    objectName: "homeRecent" + index
                    tracks: root.shelf
                    width: (recentGrid.width - (recentGrid.columns - 1) * recentGrid.columnSpacing) / recentGrid.columns
                    height: 76
                    playCue: true

                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.radiusSm
                        color: entry.highlighted ? Theme.hover : "transparent"
                    }
                    Rectangle {
                        x: 0; y: parent.height - 1
                        width: parent.width; height: 1
                        color: root.rule
                    }
                    CoverArt {
                        id: art
                        x: 3
                        anchors.verticalCenter: parent.verticalCenter
                        width: 60; height: width
                        radius: Theme.radiusSm
                        masked: true
                        title: entry.track?.albumTitle || entry.track?.title || ""
                        source: typeof root.store.coverUrlForTrack === "function"
                                ? root.store.coverUrlForTrack(entry.track) : ""
                    }
                    Column {
                        anchors.left: art.right
                        anchors.leftMargin: 14
                        anchors.right: playCueIcon.left
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4
                        Text {
                            objectName: "homeRecentTitle" + entry.index
                            width: parent.width
                            text: entry.track?.title || entry.track?.fileName || ""
                            textFormat: Text.PlainText
                            font.family: Theme.font
                            font.pixelSize: 16
                            font.weight: 600
                            color: Theme.text
                            elide: Text.ElideRight
                        }
                        Text {
                            width: parent.width
                            text: root.artistLabel(entry.track, false)
                            textFormat: Text.PlainText
                            font.family: Theme.font
                            font.pixelSize: 13
                            color: Theme.textSecondary
                            elide: Text.ElideRight
                        }
                    }
                    AppIcon {
                        id: playCueIcon
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        width: 15; height: width
                        name: "play"
                        filled: true
                        gesture: entry.gesture
                        color: entry.highlighted ? Theme.text : Theme.textSecondary
                    }
                }
            }
        }
    }

    // A single feed lives here in all filter states. Moving between providers
    // changes content, not the instance, scroll bookmark or request lifecycle.
    Column {
        id: discoverySlot
        width: parent.width
    }

    Column {
        id: contextSlot
        width: parent.width
        visible: root.localVisible
    }

    component SongRow: TrackTarget {
        id: song
        playCue: true
        property bool chart: false
        height: chart ? 63 : 52

        Rectangle {
            anchors.fill: parent
            radius: song.chart ? 0 : 4
            color: song.current ? Theme.accentSoft : song.highlighted ? Theme.hover : "transparent"
            border.width: song.keyboardCue ? 2 : 0
            border.color: song.keyboardCue ? Theme.focusRing : "transparent"
            Rectangle {
                visible: song.chart
                width: parent.width
                height: 1
                color: root.rule
            }
        }
        Text {
            x: song.chart ? 6 : 8
            width: song.chart ? 34 : 22
            horizontalAlignment: Text.AlignRight
            anchors.verticalCenter: parent.verticalCenter
            text: song.chart ? String(song.index + 1).padStart(2, "0") : String(song.index + 1)
            font.family: song.chart ? Theme.editorial : Theme.mono
            font.features: ({ "tnum": 1 })
            font.pixelSize: song.chart ? 20 : 12
            font.italic: song.chart
            color: song.highlighted || (song.chart && song.index < 3) ? Theme.text : Theme.muted
        }
        CoverArt {
            id: art
            x: song.chart ? 54 : 42
            anchors.verticalCenter: parent.verticalCenter
            width: song.chart ? 44 : 40
            height: width
            masked: true
            radius: 5
            title: song.track?.albumTitle || song.track?.title || ""
            source: typeof root.store.coverUrlForTrack === "function"
                ? root.store.coverUrlForTrack(song.track) : ""
        }
        Column {
            anchors.left: art.right
            anchors.leftMargin: song.chart ? 14 : 12
            anchors.right: song.chart ? stat.left : command.left
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            Text {
                width: parent.width
                text: song.track?.title || song.track?.fileName || ""
                textFormat: Text.PlainText
                font.family: Theme.font
                font.pixelSize: 14
                font.weight: 600
                color: song.current ? Theme.accentInk : Theme.text
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                text: root.artistLabel(song.track, false)
                      + (!song.chart && song.track?.albumTitle ? "   " + song.track.albumTitle : "")
                font.family: Theme.font
                font.pixelSize: 12
                color: Theme.textSecondary
                textFormat: Text.PlainText
                elide: Text.ElideRight
            }
        }
        Text {
            id: stat
            anchors.right: parent.right
            anchors.rightMargin: song.chart ? 52 : 8
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.muted
            text: song.chart ? String(song.track?.playCount || 0) + "×" : root.store.formatTime(song.track?.durationMs || 0)
            font.family: Theme.mono
            font.features: ({ "tnum": 1 })
            font.pixelSize: 12
        }
        IconButton {
            id: command
            objectName: song.chart ? "homeChartPlay" + song.index : "homeRemoveLove" + song.index
            anchors.right: song.chart ? parent.right : stat.left
            anchors.rightMargin: song.chart ? 6 : 12
            anchors.verticalCenter: parent.verticalCenter
            buttonSize: 32
            iconSize: 14
            circular: true
            icon: song.chart ? "play" : "heart"
            filledIcon: true
            motion: song.chart ? "pop" : "heart"
            tooltip: song.chart ? qsTr("Reproducir") : qsTr("Quitar de Me gusta")
            opacity: song.highlighted || activeFocus || rowHover.hovered ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
            onClicked: {
                if (song.chart) song.play();
                else if (song.track) root.store.toggleLove(song.track);
            }
        }
        HoverHandler { id: rowHover }
    }

    Column {
        width: parent.width
        visible: root.ranked.length > 0
        spacing: 12
        Heading {
            title: qsTr("Lo más escuchado")
            height: 38

        }
        Column {
            width: parent.width
            Repeater {
                model: root.ranked.length
                SongRow {
                    objectName: "homeRanked" + index
                    width: parent.width
                    tracks: root.ranked
                    chart: true
                }
            }
            Rectangle { width: parent.width; height: 1; color: root.rule }
        }
    }

    Column {
        width: parent.width
        visible: root.loved.length > 0
        spacing: 12
        topPadding: 4
        Heading {
            title: qsTr("Me gusta")
            GestureButton {
                id: playLoved
                textCue: false
                property bool pointerFocus: false
                readonly property bool keyboardCue: visualFocus && !pointerFocus
                PointHandler { onActiveChanged: if (active) playLoved.pointerFocus = true }
                onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Space && !playLoved.pointerFocus) event.accepted = true;
                }
                anchors.right: parent.right
                objectName: "homePlayAll"
                visible: root.loved.length > 0
                width: 155
                height: 32
                padding: 0
                text: qsTr("Reproducir todo")
                Keys.onReturnPressed: clicked()
                onClicked: root.store.playTracksList(root.loved, 0)
                scale: !Theme.motion ? 1 : playLoved.down ? 0.96 : playLoved.hovered ? 1.025 : 1
                Behavior on scale {
                    NumberAnimation {
                        duration: Theme.durMed
                        easing.type: Easing.OutBack
                        easing.overshoot: 1.4
                    }
                }
                background: Rectangle {
                    color: playLoved.hovered ? Theme.hover : Theme.accentSoft
                    border.width: playLoved.keyboardCue ? 2 : 1
                    border.color: playLoved.keyboardCue ? Theme.focusRing : Theme.accentGlow
                    radius: Theme.radiusSm
                }
                contentItem: Item {
                    Row {
                        anchors.centerIn: parent
                        spacing: 6
                        AppIcon { gesture: playLoved.gesture; anchors.verticalCenter: parent.verticalCenter; name: "play"; width: 12; height: 12; filled: true }
                        Text { text: playLoved.text; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: 500 }
                    }
                }
            }
        }
        Grid {
            id: grid
            visible: root.loved.length > 0
            width: parent.width
            columnSpacing: 16
            rowSpacing: 2
            columns: Math.max(1, Math.floor((width + columnSpacing) / (340 + columnSpacing)))
            Repeater {
                model: Math.min(12, root.loved.length)
                SongRow {
                    objectName: "homeLoved" + index
                    tracks: root.loved
                    width: (grid.width - (grid.columns - 1) * grid.columnSpacing) / grid.columns
                }
            }
        }
    }
}
