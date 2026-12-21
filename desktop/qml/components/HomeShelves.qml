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
        const add = function(list) {
            for (const track of (list || [])) {
                if (!track) continue;
                const key = track.id > 0 ? "local:" + track.id
                        : track.uri || track.path || track.fileName || track;
                if (seen.has(key)) continue;
                seen.add(key);
                items.push(track);
            }
        };
        add(recent);
        if (items.length < 6) add(store.mostPlayedTracks);
        if (items.length < 6) add(store.recentlyAdded);
        return items;
    }
    // Group only the preview. Track actions use the original index so all
    // recent tracks retain their chronological order and playback identity.
    readonly property var recentPreview: {
        const seenAlbums = new Set();
        const indices = [];
        const used = new Set();
        for (let i = 0; i < shelf.length && indices.length < 6; ++i) {
            const album = shelf[i].albumKey;
            if (shelf.length > 6 && album) {
                if (seenAlbums.has(album)) continue;
                seenAlbums.add(album);
            }
            indices.push(i);
            used.add(i);
        }
        for (let i = 0; i < shelf.length && indices.length < 6; ++i) {
            if (!used.has(i)) indices.push(i);
        }
        return indices;
    }
    readonly property var localAlbums: localVisible ? (store.homeAlbums || []).slice(0, 10) : []
    readonly property var ranked: localVisible ? (store.mostPlayedTracks || []).slice(0, 10) : []
    readonly property var loved: localVisible ? (store.favoriteTracks || []) : []

    function primaryCredit(media) {
        return String(media?.albumArtists?.[0] || media?.artists?.[0] || "").trim();
    }

    readonly property var recommendations: {
        if (!localVisible) return [];
        const preferences = new Map();
        const feedback = store.localRecommendationExclusions || {};
        const rejectedTracks = new Set(feedback.tracks || []);
        const rejectedArtists = new Set(feedback.artists || []);
        for (const track of loved) {
            const key = primaryCredit(track).toLowerCase();
            if (key && !rejectedTracks.has(track.path) && !rejectedArtists.has(key))
                preferences.set(key, { liked: true, plays: 0 });
        }
        for (const track of ranked) {
            if ((track.playCount || 0) < 2 || rejectedTracks.has(track.path)) continue;
            const key = primaryCredit(track).toLowerCase();
            if (!key || rejectedArtists.has(key)) continue;
            const previous = preferences.get(key);
            preferences.set(key, { liked: previous?.liked === true,
                plays: Math.max(previous?.plays || 0, track.playCount) });
        }
        if (!preferences.size) return [];

        // Use the entire recent window, not only the compact preview.
        const excluded = new Set(shelf.map(track => track.albumKey));
        excluded.add(store.currentTrack?.albumKey);
        const candidates = new Map();
        for (const album of store.albums || []) {
            if (!album?.albumKey || !album.title || excluded.has(album.albumKey)) continue;
            // Without an album credit, do not call compilations one artist's record.
            if (!album.albumArtists?.length && album.artists?.length !== 1) continue;
            const credit = primaryCredit(album);
            const key = credit.toLowerCase();
            const signal = preferences.get(key);
            if (!signal) continue;
            const previous = candidates.get(key)?.album;
            const freshness = Number(album.dateAdded || 0) - Number(previous?.dateAdded || 0);
            if (previous && (freshness < 0 || (freshness === 0 && previous.title <= album.title))) continue;
            candidates.set(key, { album, credit, liked: signal.liked, plays: signal.plays });
        }
        return Array.from(candidates.values()).sort((a, b) =>
            Number(b.liked) - Number(a.liked) || b.plays - a.plays
            || (b.album.dateAdded || 0) - (a.album.dateAdded || 0)
            || a.credit.localeCompare(b.credit)).slice(0, 3);
    }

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
        property int playbackIndex: index
        readonly property var track: tracks[playbackIndex] || null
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
            if (track) root.store.playTracksList(tracks, playbackIndex);
        }
        function openMenu(x, y) {
            if (!track) return;
            const actions = root.ensureTrackMenu();
            if (!actions) return;
            actions.list = tracks;
            actions.at = playbackIndex;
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
        readonly property bool listeningHistory: (root.store.recentTracks || []).length > 0
        readonly property bool canExpand: root.shelf.length > root.recentPreview.length
        onVisibleChanged: if (!visible) expanded = false
        onCanExpandChanged: if (!canExpand) expanded = false
        onListeningHistoryChanged: expanded = false

        Heading {
            objectName: "homeRecentHeading"
            height: 34
            title: recents.listeningHistory ? qsTr("Sigue escuchando") : qsTr("Recién añadido")
            ActionButton {
                objectName: "homeRecentMore"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                visible: recents.canExpand
                small: true
                text: recents.expanded ? qsTr("Ver menos")
                                      : recents.listeningHistory ? qsTr("Ver historial") : qsTr("Ver todos")
                onClicked: recents.expanded = !recents.expanded
            }
        }

        Grid {
            id: recentGrid
            width: parent.width
            columnSpacing: 18
            rowSpacing: 4
            readonly property int itemCount: recents.expanded ? root.shelf.length : root.recentPreview.length
            // Balance columns to the actual item count so short rows never leave a dead half-screen gap.
            columns: Math.max(1, Math.min(Math.min(3, Math.max(1, itemCount)), Math.floor((width + columnSpacing) / 290)))
            Repeater {
                model: recentGrid.itemCount
                TrackTarget {
                    id: entry
                    objectName: "homeRecent" + index
                    tracks: root.shelf
                    playbackIndex: recents.expanded ? index : (root.recentPreview[index] ?? -1)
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
                        id: recentCover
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
                        anchors.left: recentCover.right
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

    // Local album shelf gives Home immediate visual presence and real artwork
    // right below Continue Listening, with or without streaming plugins.
    Column {
        id: localAlbumsShelf
        objectName: "homeLocalAlbums"
        width: parent.width
        visible: root.localVisible && root.localAlbums.length > 0
        spacing: 10

        Heading {
            title: qsTr("Tus álbumes")
            height: 34
            ActionButton {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                small: true
                text: qsTr("Ver todos")
                onClicked: root.store.setLibraryTab("albums")
            }
        }

        Flickable {
            id: albumCarousel
            width: parent.width
            height: 204
            contentWidth: albumRow.implicitWidth
            contentHeight: height
            flickableDirection: Flickable.HorizontalFlick
            boundsBehavior: Flickable.StopAtBounds
            clip: true

            Row {
                id: albumRow
                spacing: 14
                Repeater {
                    model: root.localAlbums
                    GestureButton {
                        id: albumCard
                        required property int index
                        required property var modelData
                        objectName: "homeAlbumCard-" + index
                        width: 148
                        height: 202
                        padding: 0
                        hoverEnabled: true
                        textCue: false
                        Accessible.role: Accessible.Button
                        Accessible.name: (modelData.title || "") + " · " + (modelData.artist || "")
                        Keys.onReturnPressed: clicked()
                        onActiveFocusChanged: {
                            if (!activeFocus) return;
                            const left = x;
                            const right = x + width;
                            if (left < albumCarousel.contentX) albumCarousel.contentX = left;
                            else if (right > albumCarousel.contentX + albumCarousel.width)
                                albumCarousel.contentX = Math.max(0, right - albumCarousel.width);
                        }
                        onClicked: root.store.openAlbum(modelData.albumKey)
                        background: Rectangle {
                            radius: Theme.radiusMd
                            color: albumCard.hovered ? Theme.hover : "transparent"
                            border.width: albumCard.visualFocus ? 2 : 0
                            border.color: Theme.focusRing
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                        }
                        contentItem: Column {
                            anchors.fill: parent
                            anchors.margins: 4
                            spacing: 6
                            CoverArt {
                                width: parent.width
                                height: width
                                radius: Theme.radiusMd
                                masked: true
                                title: albumCard.modelData.title || ""
                                source: typeof root.store.coverUrlForTrack === "function"
                                    ? root.store.coverUrlForTrack(albumCard.modelData)
                                    : (albumCard.modelData.artworkId ? root.store.fileUrl(albumCard.modelData.artworkId) : "")
                            }
                            Text {
                                width: parent.width
                                text: albumCard.modelData.title || ""
                                textFormat: Text.PlainText
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                                color: Theme.text
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: albumCard.modelData.artist || (albumCard.modelData.artists ? albumCard.modelData.artists.join(", ") : "")
                                textFormat: Text.PlainText
                                font.family: Theme.font
                                font.pixelSize: 12
                                color: Theme.textSecondary
                                elide: Text.ElideRight
                            }
                        }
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
        width: parent.width
        visible: root.recommendations.length > 0
        spacing: 8

        Heading {
            objectName: "homeRecommendations"
            title: qsTr("Para descubrir en tu biblioteca")
            height: 34
        }

        Grid {
            id: recommendationGrid
            width: parent.width
            columnSpacing: 18
            rowSpacing: 4
            columns: Math.max(1, Math.min(3, Math.floor((width + columnSpacing) / 290)))
            Repeater {
                model: root.recommendations
                GestureButton {
                    id: albumLink
                    required property int index
                    required property var modelData
                    readonly property var album: modelData.album
                    readonly property string reason: modelData.liked
                        ? qsTr("Por tus Me gusta") : qsTr("Por tus escuchas")
                    objectName: "homeRecommendation" + index
                    width: (recommendationGrid.width - (recommendationGrid.columns - 1)
                           * recommendationGrid.columnSpacing) / recommendationGrid.columns
                    height: 76
                    padding: 0
                    hoverEnabled: true
                    textCue: false
                    Accessible.name: qsTr("Abrir %1, de %2").arg(album.title).arg(modelData.credit)
                    Accessible.description: reason
                    Keys.onReturnPressed: clicked()
                    onClicked: root.store.openAlbum(album.albumKey)
                    background: Rectangle {
                        radius: Theme.radiusSm
                        color: albumLink.hovered || albumLink.visualFocus ? Theme.hover : "transparent"
                        Rectangle {
                            y: parent.height - 1
                            width: parent.width
                            height: 1
                            color: root.rule
                        }
                    }
                    contentItem: Item {
                        CoverArt {
                            id: albumCover
                            x: 3
                            anchors.verticalCenter: parent.verticalCenter
                            width: 60
                            height: width
                            radius: Theme.radiusSm
                            masked: true
                            title: albumLink.album.title
                            source: albumLink.album.artworkId && typeof root.store.coverUrlForTrack === "function"
                                    ? root.store.coverUrlForTrack(albumLink.album) : ""
                        }
                        Column {
                            anchors.left: albumCover.right
                            anchors.leftMargin: 14
                            anchors.right: albumArrow.left
                            anchors.rightMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2
                            Text {
                                width: parent.width
                                text: albumLink.album.title
                                textFormat: Text.PlainText
                                font.family: Theme.font
                                font.pixelSize: 16
                                font.weight: 600
                                color: Theme.text
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: albumLink.modelData.credit
                                textFormat: Text.PlainText
                                font.family: Theme.font
                                font.pixelSize: 13
                                color: Theme.textSecondary
                                elide: Text.ElideRight
                            }
                            Text {
                                objectName: "homeRecommendationReason" + albumLink.index
                                width: parent.width
                                text: albumLink.reason
                                font.family: Theme.font
                                font.pixelSize: 12
                                color: Theme.textSecondary
                                elide: Text.ElideRight
                            }
                        }
                        AppIcon {
                            id: albumArrow
                            anchors.right: parent.right
                            anchors.rightMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            width: 14
                            height: width
                            name: "chevron-right"
                            gesture: albumLink.gesture
                            color: albumLink.hovered || albumLink.visualFocus ? Theme.text : Theme.textSecondary
                        }
                    }
                }
            }
        }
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
