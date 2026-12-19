pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Column {
    id: root

    required property var store
    required property var recent
    required property string leadAlbumKey
    required property var compactTitle
    required property var artistLabel

    spacing: 28
    readonly property color shelfAccent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color rule: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, Theme.dark ? 0.065 : 0.09)
    readonly property var shelf: {
        const seen = new Set();
        const items = [];
        for (const track of recent) {
            if (leadAlbumKey && track.albumKey === leadAlbumKey) continue;
            const key = track.albumKey || "track:" + track.id;
            if (seen.has(key)) continue;
            seen.add(key);
            items.push(track);
            if (items.length === 10) break;
        }
        return items;
    }
    readonly property var ranked: store.mostPlayedTracks.slice(0, 10)
    readonly property var loved: store.favoriteTracks

    component Heading: Item {
        id: head
        required property string number
        required property string title
        width: parent.width
        height: 42
        Row {
            spacing: 10
            Text {
                anchors.baseline: caption.baseline
                text: head.number
                font.family: Theme.editorial
                font.features: ({ "tnum": 1 })
                font.italic: true
                font.pixelSize: 14
                color: Theme.text
            }
            Text {
                id: caption
                text: head.title
                height: 28
                verticalAlignment: Text.AlignVCenter
                font.family: Theme.font
                font.pixelSize: 19
                font.weight: 700
                font.letterSpacing: -0.38
                color: Theme.text
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: root.rule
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
        visible: root.shelf.length > 0
        spacing: 12
        HoverHandler { id: hover }

        function pan(direction) {
            const limit = Math.max(0, rail.contentWidth - rail.width);
            const dest = Math.max(0, Math.min(limit, rail.contentX + direction * 2 * (272 + cards.spacing)));
            rail.cancelFlick();
            travel.stop();
            if (!Theme.motion) rail.contentX = dest;
            else {
                travel.to = dest;
                travel.start();
            }
        }

        Heading {
            number: "01"
            title: root.store.recentTracks.length ? qsTr("Escuchado recientemente") : qsTr("Agregado recientemente")
            Row {
                anchors.right: parent.right
                visible: rail.contentWidth > rail.width
                opacity: hover.hovered || prevArrow.visualFocus || nextArrow.visualFocus ? 1 : 0
                spacing: 6
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                component Arrow: GestureButton {
                    id: arrow
                    textCue: false
                    required property string glyph
                    property bool pointerFocus: false
                    readonly property bool keyboardCue: visualFocus && !pointerFocus
                    PointHandler { onActiveChanged: if (active) arrow.pointerFocus = true }
                    onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                    Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                    Keys.onShortcutOverride: event => {
                        if (event.key === Qt.Key_Space && !arrow.pointerFocus) event.accepted = true;
                    }
                    width: 32
                    height: 32
                    padding: 8
                    Keys.onReturnPressed: clicked()
                    hoverEnabled: true
                    background: Rectangle {
                        radius: 16
                        color: arrow.hovered ? Theme.hover : Theme.glassCard
                        border.width: arrow.keyboardCue ? 2 : 1
                        border.color: arrow.keyboardCue ? Theme.focusRing : Theme.glassBorder
                    }
                    contentItem: AppIcon {
                        name: arrow.glyph
                        gesture: arrow.gesture
                        color: Theme.text
                    }
                }
                Arrow {
                    id: prevArrow
                    objectName: "homeRecentBack"
                    glyph: "chevron-left"
                    text: qsTr("Desplazar a la izquierda")
                    onClicked: recents.pan(-1)
                }
                Arrow {
                    id: nextArrow
                    objectName: "homeRecentNext"
                    glyph: "chevron-right"
                    text: qsTr("Desplazar a la derecha")
                    onClicked: recents.pan(1)
                }
            }
        }

        Flickable {
            id: rail
            objectName: "homeRecentRail"
            width: parent.width
            height: cards.height + 12
            contentWidth: cards.width + 4
            contentHeight: height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.HorizontalFlick
            onMovementStarted: travel.stop()
            onContentWidthChanged: returnToBounds()
            NumberAnimation {
                id: travel
                target: rail
                property: "contentX"
                easing.type: Easing.OutQuart
                duration: 340
            }
            Row {
                id: cards
                x: 2
                y: 2
                spacing: 18
                Repeater {
                    model: root.shelf.length
                    TrackTarget {
                        id: tile
                        objectName: "homeRecent" + index
                        tracks: root.shelf
                        readonly property bool feature: index === 0
                        width: feature ? 272 : 168
                        height: width + (feature ? 58 : 53)
                        onActiveFocusChanged: {
                            if (!activeFocus) return;
                            travel.stop();
                            if (x < rail.contentX) rail.contentX = x;
                            else if (x + width + 4 > rail.contentX + rail.width)
                                rail.contentX = x + width + 4 - rail.width;
                        }
                        Item {
                            width: parent.width
                            height: width
                            scale: !Theme.motion ? 1 : tile.held ? 0.98 : tile.highlighted ? 1.02 : 1
                            transform: Translate {
                                y: Theme.motion && tile.highlighted ? -3 : 0
                                Behavior on y {
                                    NumberAnimation {
                                        duration: Theme.durMed
                                        easing.type: Easing.OutBack
                                        easing.overshoot: 1.35
                                    }
                                }
                            }
                            Behavior on scale {
                                NumberAnimation {
                                    duration: Theme.durMed
                                    easing.type: Easing.OutBack
                                    easing.overshoot: 1.35
                                }
                            }
                            SoftShadow {
                                anchors.fill: parent
                                radius: 10
                                color: Theme.shadowSoft
                                fillColor: Theme.coverBg
                                blur: 0.62
                                verticalOffset: 10
                                blurMax: 32
                            }
                            CoverArt {
                                anchors.fill: parent
                                radius: 10
                                masked: true
                                title: tile.track?.albumTitle || tile.track?.title || ""
                                source: typeof root.store.coverUrlForTrack === "function"
                                    ? root.store.coverUrlForTrack(tile.track) : ""
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: 10
                                color: "transparent"
                                border.color: tile.keyboardCue ? Theme.focusRing : tile.current ? root.shelfAccent : root.rule
                                border.width: tile.keyboardCue || tile.current ? 2 : 1
                            }
                            Rectangle {
                                x: tile.feature ? 12 : 8
                                y: x
                                width: number.implicitWidth + (tile.feature ? 18 : 14)
                                height: tile.feature ? 20 : 16
                                radius: 6
                                color: Qt.rgba(0, 0, 0, 0.46)
                                Text {
                                    id: number
                                    anchors.centerIn: parent
                                    text: String(tile.index + 1).padStart(2, "0")
                                    font.family: Theme.editorial
                                    font.features: ({ "tnum": 1 })
                                    font.italic: true
                                    font.pixelSize: tile.feature ? 13 : 11
                                    color: Qt.rgba(1, 1, 1, 0.96)
                                }
                            }
                            Rectangle {
                                x: parent.width - width - 10
                                y: parent.height - height - 10
                                width: 44
                                height: width
                                radius: 22
                                opacity: tile.highlighted ? 1 : 0
                                scale: Theme.motion && !tile.highlighted ? 0.85 : 1
                                color: root.shelfAccent
                                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                                Behavior on scale {
                                    NumberAnimation {
                                        duration: Theme.durMed
                                        easing.type: Easing.OutBack
                                        easing.overshoot: 1.5
                                    }
                                }
                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 16
                                    height: width
                                    name: "play"
                                    gesture: tile.gesture
                                    filled: true
                                    color: Theme.readableInk(root.shelfAccent)
                                }
                            }
                        }
                        Text {
                            id: tileTitle
                            y: parent.width + 9
                            width: parent.width
                            height: tile.feature ? 26 : 22
                            text: root.compactTitle(tile.track)
                            font.pixelSize: tile.feature ? 18 : 15
                            font.family: Theme.font
                            font.weight: 600
                            textFormat: Text.PlainText
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            color: Theme.text
                        }
                        Text {
                            y: tileTitle.y + tileTitle.height + 3
                            width: parent.width
                            height: 20
                            text: root.artistLabel(tile.track, true)
                            font.pixelSize: 14
                            font.family: Theme.font
                            textFormat: Text.PlainText
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            color: Theme.textSecondary
                        }
                    }
                }
            }
        }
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
            number: "02"
            title: qsTr("Lo más escuchado")
            height: 38
            Text {
                anchors.right: parent.right
                height: 28
                verticalAlignment: Text.AlignVCenter
                text: qsTr("%1 en el índice").arg(root.ranked.length).toUpperCase()
                font.family: Theme.font
                font.features: ({ "tnum": 1 })
                font.pixelSize: 11
                font.weight: 600
                font.letterSpacing: 0.8
                color: Theme.muted
            }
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
        spacing: 12
        topPadding: 4
        Heading {
            number: "03"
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
        Rectangle {
            visible: root.loved.length === 0
            width: parent.width
            height: note.implicitHeight + 36
            color: Theme.glassCard
            radius: 8
            Text {
                id: note
                anchors.centerIn: parent
                width: parent.width - 40
                text: qsTr("Toca el corazón en cualquier canción para armar tu lista de Me gusta.")
                font.family: Theme.font
                font.pixelSize: 14
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
            }
        }
    }
}
