pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "artistsView"
    required property var store

    readonly property string artist: {
        const key = (store.selectedArtist || "").toLowerCase();
        return key ? store.artists.find(a => a.name.toLowerCase() === key)?.name || "" : "";
    }
    readonly property var info: artist ? store.artistInfoFor(artist) : null
    readonly property bool loading: !!artist && (store.artistInfoLoading || "").toLowerCase() === artist.toLowerCase()
    readonly property color accent: Theme.light && Theme.accent === Theme.defaultAccent ? "#2563eb" : Theme.accent
    readonly property color ink: (Theme.luminance(accent) > 0.2) === Theme.dark ? accent : Theme.text
    readonly property var primary: artist ? store.selectedArtistTracks : []
    readonly property int albums: artist ? store.selectedArtistAlbums.length : store.albums.length
    readonly property int tracks: artist ? primary.length : store.tracks.length
    readonly property string summary: albumCount(albums) + "  ·  " + songCount(tracks)
    function albumCount(n) { return n + (n === 1 ? qsTr(" álbum") : qsTr(" álbumes")); }
    function songCount(n) { return n + (n === 1 ? qsTr(" canción") : qsTr(" canciones")); }

    function choose(name) {
        if (name) store.openArtist(name);
        else store.selectedArtist = "";
        details.positionViewAtBeginning();
    }

    function playArtist(name) {
        const key = name.toLowerCase();
        const credited = artist => artist.toLowerCase() === key;
        const list = store.tracks.filter(t => t.artists?.some(credited) || t.albumArtists?.some(credited));
        if (list.length) store.playTracksList(list, 0);
    }

    onArtistChanged: if (details) details.positionViewAtBeginning()

    component LabelText: Text {
        color: Theme.text
        font.family: "Segoe UI"
        textFormat: Text.PlainText
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    // v4 staggers the four lines by 40 ms; reduced motion draws the final state.
    component Rise: Translate {
        id: enter
        required property int delay
        property real progress: 1
        readonly property bool enabled: Theme.motion
        onEnabledChanged: if (!enabled && animation) start()
        y: 8 * (1 - progress)
        property SequentialAnimation animation: SequentialAnimation {
            PauseAnimation { duration: enter.delay }
            NumberAnimation {
                target: enter; property: "progress"
                to: 1; duration: 400; easing.type: Easing.OutQuart
            }
        }
        function start() {
            animation.stop();
            progress = enabled ? 0 : 1;
            if (enabled) animation.start();
        }
    }

    component ArtistButton: Button {
        hoverEnabled: true
        padding: 0; horizontalPadding: 0
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
    }

    component HeroAction: ArtistButton {
        id: control
        property bool main: false
        required property string glyph
        height: 44
        width: Math.max(main ? 145 : 132, caption.implicitWidth + 70)
        scale: Theme.motion && down ? 0.96 : 1
        Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutQuart } }
        contentItem: Item {
            Row {
                anchors.centerIn: parent; spacing: 8
                AppIcon {
                    name: control.glyph
                    width: control.main ? 18 : 17; height: width
                    anchors.verticalCenter: parent.verticalCenter
                    filled: control.main; color: caption.color
                }
                LabelText {
                    id: caption
                    text: control.text; font.pixelSize: 15; font.weight: Font.Bold
                    color: control.main ? Theme.readableInk(root.accent) : Theme.text
                }
            }
        }
        background: Rectangle {
            radius: height / 2
            color: control.main ? (control.hovered ? Qt.lighter(root.accent, 1.07) : root.accent)
                : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, control.hovered ? 0.18 : 0.12)
            border.color: control.visualFocus ? Theme.focusRing : "transparent"
            border.width: control.visualFocus ? 2 : 0
        }
    }

    ArtistIndex {
        id: directory
        width: 300
        height: parent.height
        store: root.store; artist: root.artist
        accent: root.accent; ink: root.ink
        onChoose: name => root.choose(name)
        onPlay: name => root.playArtist(name)
    }

    // The two panes scroll independently. Only visible rows of portraits or
    // tracks are created, even for a large library.
    ListView {
        id: details
        objectName: "artistDetails"
        anchors.left: directory.right
        anchors.right: parent.right
        height: parent.height
        readonly property bool stacked: width <= 560
        readonly property int columns: Math.max(1, Math.floor((width - 36 + 14) / (124 + 14)))
        readonly property real cardWidth: Math.max(1, (width - 36 - 14 * (columns - 1)) / columns)
        readonly property int gridRows: Math.ceil(root.store.artists.length / columns)
        model: root.artist ? root.primary : gridRows
        keyNavigationEnabled: false
        // A list normally pins the first song when its header grows. An artist
        // switch should reveal the portrait, without resetting a scrolled list.
        property bool showingHero: true
        onContentYChanged: {
            if (headerItem && headerItem.height === headerItem.lastHeight)
                showingHero = atYBeginning;
        }
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        bottomMargin: 24
        ScrollBar.vertical: ScrollBar {}

        header: Column {
            width: details.width
            property real lastHeight: 0
            onHeightChanged: {
                if (lastHeight > 0 && details.showingHero) details.contentY = details.originY;
                lastHeight = height;
            }
            Item {
                id: hero
                objectName: "artistHero"
                readonly property real inset: details.stacked ? 20 : 32
                readonly property real topInset: details.stacked ? 6 : 72 - Theme.titlebarHeight
                readonly property real base: details.stacked ? 20 : 28
                width: parent.width
                height: topInset + base + (details.stacked ? portrait.width + 16 + copy.height
                                                        : Math.max(portrait.width, copy.height))
                clip: true
                HoverHandler { id: heroHover }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0; color: Theme.ambient2Color }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }
                Canvas {
                    anchors.fill: parent
                    readonly property color wash: Qt.tint(Theme.ambientColor,
                        Qt.rgba(root.accent.r, root.accent.g, root.accent.b, Theme.light ? 0.22 : 0.19))
                    onWashChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.reset();
                        if (!width || !height) return;
                        ctx.scale(width * 1.2, height * 1.4);
                        const radial = ctx.createRadialGradient(0, 0, 0, 0, 0, 0.70);
                        radial.addColorStop(0, wash);
                        radial.addColorStop(1, Qt.rgba(wash.r, wash.g, wash.b, 0));
                        ctx.fillStyle = radial;
                        ctx.fillRect(0, 0, 1, 1);
                    }
                }
                Image {
                    anchors.fill: parent
                    source: portrait.photo
                    sourceSize: Qt.size(12, 12)
                    fillMode: Image.Stretch
                    asynchronous: true
                    smooth: true
                    opacity: 0.34
                }
                Repeater {
                    model: 2
                    Rectangle {
                        required property int index
                        readonly property bool lifted: Theme.motion && heroHover.hovered
                        x: portrait.x + (index ? (lifted ? -11 : -8) : (lifted ? 13 : 10))
                        y: portrait.y + (index ? 14 : 12) + (lifted ? 4 : 0)
                        width: portrait.width; height: width; radius: width / 2
                        color: index ? "transparent" : Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.22)
                        border.color: index ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.15) : "transparent"
                        Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 480; easing.type: Easing.OutQuart } }
                        Behavior on y { enabled: Theme.motion; NumberAnimation { duration: 480; easing.type: Easing.OutQuart } }
                    }
                }
                Canvas {
                    x: portrait.x - 44; y: portrait.y - 26
                    width: portrait.width + 88; height: width
                    readonly property real strength: Theme.dark ? 0.5 : 0.17
                    onStrengthChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.reset();
                        const r = width / 2;
                        const shadow = ctx.createRadialGradient(r, r, r - 53, r, r, r);
                        shadow.addColorStop(0, Qt.rgba(0, 0, 0, strength));
                        shadow.addColorStop(1, "transparent");
                        ctx.fillStyle = shadow;
                        ctx.fillRect(0, 0, width, height);
                    }
                }
                ArtistPortrait {
                    id: portrait
                    objectName: "artistHeroPortrait"
                    hero: true
                    store: root.store; artist: root.artist; accent: root.accent
                    x: hero.inset
                    y: details.stacked ? hero.topInset : hero.height - hero.base - width
                    width: details.stacked ? 112 : details.width <= 860 ? 150 : 200
                    height: width
                }
                Column {
                    id: copy
                    x: details.stacked ? hero.inset : portrait.x + portrait.width + 28
                    y: hero.height - hero.base - height
                    width: Math.max(1, hero.width - x - hero.inset)
                    spacing: 12
                    function appear() {
                        kickerRise.start(); titleRise.start(); summaryRise.start(); actionsRise.start();
                    }
                    Connections {
                        target: root
                        function onArtistChanged() { copy.appear(); }
                    }
                    Component.onCompleted: appear()
                    LabelText {
                        opacity: kickerRise.progress
                        transform: Rise { id: kickerRise; delay: 30 }
                        text: (root.artist ? qsTr("Artista") : qsTr("Biblioteca")).toUpperCase()
                        color: root.ink
                        height: 15; font.pixelSize: 11; font.letterSpacing: 1.7; font.weight: Font.Bold
                    }
                    LabelText {
                        id: title
                        opacity: titleRise.progress
                        transform: Rise { id: titleRise; delay: 70 }
                        objectName: "artistHeroName"
                        width: parent.width
                        text: root.artist || qsTr("Todos los artistas")
                        height: Math.ceil(font.pixelSize * 1.02) * Math.max(1, lineCount)
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        readonly property int titleSize: details.stacked ? 30 : details.width <= 860 ? 44 : 56
                        font.pixelSize: titleSize; font.bold: true; font.letterSpacing: -0.035 * titleSize
                        ToolTip.visible: truncated && titleHover.hovered
                        ToolTip.text: text
                        HoverHandler { id: titleHover }
                    }
                    LabelText {
                        opacity: summaryRise.progress
                        transform: Rise { id: summaryRise; delay: 110 }
                        objectName: "artistHeroSummary"
                        width: parent.width; height: 15 * Math.max(1, lineCount)
                        text: root.summary.toUpperCase()
                        font.pixelSize: 11; font.letterSpacing: 0.95; font.weight: Font.Bold
                        wrapMode: Text.WordWrap
                        color: directory.muted
                    }
                    Item {
                        opacity: actionsRise.progress
                        transform: Rise { id: actionsRise; delay: 150 }
                        visible: root.primary.length > 0
                        width: parent.width; height: actions.implicitHeight + 6
                        Flow {
                            id: actions
                            width: parent.width; y: 6; spacing: 10
                            HeroAction {
                                objectName: "artistPlay"
                                text: qsTr("Reproducir"); glyph: "play"; main: true
                                onClicked: root.store.playTracksList(root.primary, 0)
                            }
                            HeroAction {
                                objectName: "artistShuffle"
                                text: qsTr("Aleatorio"); glyph: "shuffle"
                                onClicked: root.store.shuffleTracksList(root.primary)
                            }
                        }
                    }
                }
            }
            Item { width: 1; height: 8; visible: !root.artist }
            Column {
                x: 32
                width: parent.width - 64
                visible: !!root.artist && root.albums > 0
                spacing: 12
                LabelText {
                    height: 44; text: qsTr("Álbumes")
                    font.pixelSize: 20; font.bold: true
                }
                Flow {
                    width: parent.width; spacing: 16
                    Repeater {
                        model: root.artist ? root.store.selectedArtistAlbums : []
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
            LabelText {
                x: 32; height: 60
                visible: !!root.artist && root.primary.length > 0
                text: qsTr("Canciones")
                font.pixelSize: 20; font.bold: true
            }
        }

        delegate: Item {
            id: line
            required property int index
            required property var modelData
            readonly property int offset: index * details.columns
            width: details.width
            height: root.artist ? 60 : Math.min(details.cardWidth, 168) + 64

            Row {
                x: 18; spacing: 14
                Repeater {
                    model: root.artist ? 0 : Math.max(0, Math.min(details.columns, root.store.artists.length - line.offset))
                    ArtistButton {
                        id: tile
                        required property int index
                        readonly property var entry: root.store.artists[line.offset + index]
                        objectName: "artistTile-" + (line.offset + index)
                        width: details.cardWidth; height: line.height - 18
                        text: entry?.name || ""
                        onClicked: if (entry) root.choose(entry.name)
                        onActiveFocusChanged: if (activeFocus) details.positionViewAtIndex(line.index, ListView.Contain)
                        background: Rectangle {
                            radius: 8
                            color: "transparent"
                            border.color: tile.visualFocus ? Theme.focusRing : "transparent"
                        }
                        contentItem: Item {
                            ArtistPortrait {
                                id: photo
                                width: Math.min(parent.width, 168); height: width
                                anchors.horizontalCenter: parent.horizontalCenter
                                store: root.store; artist: tile.text; accent: root.accent
                            }
                            LabelText {
                                y: photo.height + 8
                                width: parent.width; height: 19
                                text: tile.text
                                horizontalAlignment: Text.AlignHCenter
                                font.pixelSize: 13; font.weight: Font.Bold
                            }
                            LabelText {
                                y: photo.height + 29
                                width: parent.width; height: 17
                                text: tile.entry ? root.albumCount(tile.entry.albumCount) + ", "
                                    + root.songCount(tile.entry.trackCount) : ""
                                horizontalAlignment: Text.AlignHCenter
                                font.pixelSize: 12; color: directory.muted
                            }
                        }
                    }
                }
            }
            Loader {
                x: 20; width: parent.width - 40
                active: !!line.modelData && typeof line.modelData === "object"
                sourceComponent: TrackRow {
                    store: root.store
                    track: line.modelData
                    index: line.index
                    externalPlayback: true
                    onPlayRequested: root.store.playTracksList(root.primary, line.index)
                }
            }
        }

        // v5 adds biography and related artists. Keep those actions below the
        // collection rather than between the records and their track list.
        footer: Item {
            width: details.width
            height: root.artist ? biography.implicitHeight + 34 : 0
            visible: !!root.artist
            Column {
                id: biography
                x: details.stacked ? 20 : 32; y: 18
                width: parent.width - 2 * x
                spacing: 10
                Rectangle { width: parent.width; height: 1; color: Theme.border }
                Row {
                    width: parent.width
                    spacing: 8
                    LabelText {
                        width: parent.width - refresh.width - (wiki.visible ? wiki.width + 8 : 0) - 8
                        height: 28
                        text: qsTr("Información")
                        font.bold: true; font.pixelSize: 16
                    }
                    ActionButton {
                        id: wiki
                        objectName: "artistWiki"
                        visible: !!root.info?.url
                        text: qsTr("Wikipedia"); small: true; icon: "external"
                        onClicked: shell.openExternal(root.info.url)
                    }
                    ActionButton {
                        id: refresh
                        objectName: "artistRefresh"
                        text: root.loading ? qsTr("Cargando…") : qsTr("Actualizar")
                        enabled: !root.loading; small: true
                        onClicked: root.store.loadArtistInfo(root.artist, true)
                    }
                }
                LabelText {
                    width: parent.width
                    text: root.info?.biography || (root.loading
                          ? qsTr("Buscando información del artista…")
                          : qsTr("Sin información descargada. Activa la descarga en Ajustes o pulsa Actualizar."))
                    color: Theme.textSecondary; font.pixelSize: 13
                    lineHeight: 1.35; wrapMode: Text.WordWrap; maximumLineCount: 12
                }
                Flow {
                    width: parent.width; spacing: 6
                    Repeater {
                        model: root.info?.similarArtists || []
                        ActionButton {
                            required property var modelData
                            small: true; text: modelData.name
                            enabled: root.store.hasArtist(text) || !!modelData.url
                            onClicked: {
                                if (root.store.hasArtist(text)) root.choose(text);
                                else if (modelData.url) shell.openExternal(modelData.url);
                            }
                        }
                    }
                }
            }
        }
    }
}
