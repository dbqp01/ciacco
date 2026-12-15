pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Effects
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
    property string albumKey: ""
    readonly property var albumGroups: {
        const main = [], guest = [];
        if (artist) {
            const key = artist.toLowerCase();
            for (const album of store.albums) {
                const owns = credited(album.albumArtists, key);
                const appears = credited(album.artists, key);
                if (owns || (!album.albumArtists?.length && appears)) main.push(album);
                else if (appears) guest.push(album);
            }
        }
        return {main, guest};
    }
    function albumForKey(key) {
        if (!key) return null;
        return albumGroups.main.find(a => a.albumKey === key)
            || albumGroups.guest.find(a => a.albumKey === key) || null;
    }
    readonly property var filteredAlbum: albumForKey(albumKey)
    onAlbumGroupsChanged: if (albumKey && !albumForKey(albumKey)) albumKey = ""

    function credited(names, key) {
        return !!names?.some(name => name.toLowerCase() === key);
    }

    // Same numeric, accent-insensitive collation as the album browser. QV4's
    // localeCompare lacks the numeric and sensitivity options used in WebView.
    readonly property bool spanishCollation: Qt.locale().name.startsWith("es")
    function sortKey(text) {
        let key = String(text || "").toLocaleLowerCase().normalize("NFD");
        if (spanishCollation) key = key.replace(/n\u0303/g, "ñ");
        return key.replace(/[\u0300-\u036f]/g, "").replace(/\d+/g, run => {
            const digits = run.replace(/^0+(?=\d)/, "");
            return String(digits.length).padStart(10, "0") + digits;
        });
    }

    // Album and song credits are different. A lead on a guest album is
    // still one of the artist's own songs, as is a song on their record.
    readonly property var songs: {
        const main = [], guest = [], rows = [];
        if (!artist) return {main, guest, rows};
        const key = artist.toLowerCase();
        const source = filteredAlbum ? store.albumTracks(filteredAlbum.albumKey) : store.tracks;
        const available = source.filter(t => credited(t.artists, key) || credited(t.albumArtists, key));
        const tracks = filteredAlbum ? available : available.map((t, index) => ({
            t, index, album: sortKey(t.albumTitle), title: sortKey(t.title)
        })).sort((a, b) => a.album.localeCompare(b.album)
            || (a.t.discNumber || 0) - (b.t.discNumber || 0)
            || (a.t.trackNumber || 0) - (b.t.trackNumber || 0)
            || a.title.localeCompare(b.title) || a.index - b.index).map(row => row.t);
        for (const t of tracks) {
            const lead = credited(t.albumArtists, key) || t.artists?.[0]?.toLowerCase() === key;
            (lead ? main : guest).push(t);
        }
        for (const list of [main, guest]) {
            if (!list.length) continue;
            rows.push({list, featured: list === guest});
            list.forEach((track, position) => rows.push({list, track, position}));
        }
        return {main, guest, rows};
    }
    readonly property var primary: songs.main.length ? songs.main : songs.guest
    readonly property int albums: artist ? albumGroups.main.length : store.albums.length
    readonly property int tracks: artist ? songs.main.length : store.tracks.length
    readonly property string summary: albumCount(albums) + "  ·  " + songCount(tracks)
        + (songs.guest.length ? "  ·  " + qsTr("Colabora en %1").arg(songs.guest.length) : "")
    function albumCount(n) { return n + (n === 1 ? qsTr(" álbum") : qsTr(" álbumes")); }
    function songCount(n) { return n + (n === 1 ? qsTr(" canción") : qsTr(" canciones")); }

    function choose(name) {
        albumKey = "";
        if (name) store.openArtist(name);
        else store.selectedArtist = "";
        details.positionViewAtBeginning();
    }

    function playArtist(name) {
        const key = name.toLowerCase();
        const list = store.tracks.filter(t => credited(t.artists, key) || credited(t.albumArtists, key));
        if (list.length) store.playTracksList(list, 0);
    }

    onArtistChanged: {
        albumKey = "";
        if (details) details.positionViewAtBeginning();
        if (prefetchTimer) root.schedulePortraits();
    }

    // Only queue what is visible once scrolling has settled. Invalidation is
    // immediate: an old reply during the debounce cannot drain old work.
    property var visiblePortraitNames: []
    readonly property bool retryVisible: store.artistDownloadsAllowed && visiblePortraitNames.some(name =>
        !!store.artistPhotoRetryAfter[store.artistKey(name)] && !store.artistInfoFor(name)?.imagePath
        && !store.artistInfoInFlight[store.artistKey(name)])

    Timer {
        id: prefetchTimer
        interval: 250
        onTriggered: {
            const names = root.collectVisiblePortraits();
            root.visiblePortraitNames = names;
            root.store.prefetchArtistPhotos(names);
        }
    }
    function schedulePortraits() {
        store.cancelArtistPrefetch();
        prefetchTimer.stop();
        if (visible && store.artistDownloadsAllowed) prefetchTimer.restart();
    }
    function collectVisiblePortraits() {
        if (!root.visible || !details || !directory) return [];
        const names = directory.visibleArtistNames();
        if (root.artist) {
            if (details.contentY < details.originY + 100) names.unshift(root.artist);
            return names;
        }
        const rows = new Set();
        const top = details.contentY + 1;
        const bottom = details.contentY + details.height - 1;
        for (let y = top; y <= bottom; y += 32) rows.add(details.indexAt(1, y));
        rows.add(details.indexAt(1, bottom));
        for (const index of rows) {
            if (index < 0) continue;
            const start = index * details.columns;
            const end = Math.min(start + details.columns, root.store.artists.length);
            for (let i = start; i < end; ++i) names.push(root.store.artists[i].name);
        }
        return names;
    }
    Component.onCompleted: {
        store.primeArtistInfoCache();
        schedulePortraits();
    }
    Component.onDestruction: if (store) store.cancelArtistPrefetch()
    onVisibleChanged: schedulePortraits()
    Connections {
        target: directory
        function onViewportChanged() { root.schedulePortraits(); }
    }
    Connections {
        target: root.store
        function onArtistsChanged() { root.schedulePortraits(); }
        function onArtistDownloadsAllowedChanged() { root.schedulePortraits(); }
    }

    function toggleAlbum(key) {
        // Changing the number of rows resets a ListView. Leave the visible
        // sleeve under the pointer, as in the WebView's shared detail scroller.
        const offset = details.contentY - details.originY;
        albumKey = albumKey === key ? "" : key;
        details.headerItem.forceLayout();
        details.forceLayout();
        const end = details.contentHeight - details.height + details.bottomMargin;
        details.contentY = details.originY + Math.max(0, Math.min(offset, end));
    }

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

    component FilterButton: ArtistButton {
        id: filterButton
        height: 32
        width: label.implicitWidth + 24
        contentItem: LabelText {
            id: label
            text: filterButton.text; font.pixelSize: 14; font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter; color: root.ink
        }
        background: Rectangle {
            radius: Theme.radiusSm
            color: filterButton.down ? Theme.active : filterButton.hovered ? Theme.hover : directory.selected
            Behavior on color { ColorAnimation { duration: Theme.controlFade } }
            border.color: filterButton.visualFocus ? Theme.focusRing : "transparent"
        }
    }

    component HeroAction: ArtistButton {
        id: heroButton
        property bool main: false
        ControlPress { id: controlPress; control: heroButton; held: heroButton.down }
        onClicked: controlPress.tap()
        required property string glyph
        height: 44
        width: Math.max(main ? 145 : 132, caption.implicitWidth + 70)
        contentItem: Item {
            scale: controlPress.scaleFor(heroButton.main ? 0.96 : 0.975)
            Row {
                anchors.centerIn: parent; spacing: 8
                AppIcon {
                    name: heroButton.glyph
                    width: heroButton.main ? 18 : 17; height: width
                    anchors.verticalCenter: parent.verticalCenter
                    filled: heroButton.main; color: caption.color
                }
                LabelText {
                    id: caption
                    text: heroButton.text; font.pixelSize: 15; font.weight: Font.Bold
                    color: heroButton.main ? Theme.readableInk(root.accent) : Theme.text
                }
            }
        }
        background: Rectangle {
            scale: controlPress.scaleFor(heroButton.main ? 0.96 : 0.975)
            Behavior on color { ColorAnimation { duration: Theme.controlFade } }
            radius: Theme.radiusSm
            color: heroButton.main ? (heroButton.hovered ? Qt.lighter(root.accent, 1.07) : root.accent)
                : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, heroButton.hovered ? 0.18 : 0.12)
            border.color: heroButton.visualFocus ? Theme.focusRing : "transparent"
            border.width: heroButton.visualFocus ? 2 : 0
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
        model: root.artist ? root.songs.rows.length : gridRows
        keyNavigationEnabled: false
        // A list normally pins the first song when its header grows. An artist
        // switch should reveal the portrait, without resetting a scrolled list.
        property bool showingHero: true
        onContentYChanged: {
            if (headerItem && headerItem.height === headerItem.lastHeight)
                showingHero = atYBeginning;
            root.schedulePortraits();
        }
        onMovementEnded: root.schedulePortraits()
        onWidthChanged: root.schedulePortraits()
        onHeightChanged: root.schedulePortraits()
        WheelFlow { view: details }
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
                readonly property bool canBlur: GraphicsInfo.api !== GraphicsInfo.Software
                                                && GraphicsInfo.api !== GraphicsInfo.Unknown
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
                // Blur a small cropped texture once; stretching a tiny image
                // straight to the hero width distorted the portrait.
                Image {
                    anchors.centerIn: parent
                    width: 144; height: 144
                    scale: Math.max(hero.width, hero.height) / width
                    objectName: "artistHeroBackdrop"
                    source: hero.canBlur && !!root.artist ? portrait.photo : ""
                    sourceSize: Qt.size(144, 144)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    smooth: true
                    visible: status === Image.Ready
                    opacity: 0.34
                    layer.enabled: visible
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blur: 1
                        blurMax: 48
                        saturation: Theme.dark ? 0.55 : 0.65
                        brightness: -0.04
                    }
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
                        visible: !root.artist && root.store.artistDownloadsAllowed
                        width: parent.width
                        height: retryPhotos.height
                        ActionButton {
                            id: retryPhotos
                            objectName: "artistPhotosRetry"
                            text: qsTr("Reintentar fotos")
                            icon: "refresh"; small: true
                            visible: root.retryVisible
                            onClicked: root.store.retryArtistPhotos(root.collectVisiblePortraits())
                        }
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
            ArtistShelf {
                width: parent.width
                store: root.store; artist: root.artist
                albums: root.albumGroups.main
                selectedKey: root.albumKey; selection: directory.selected
                onToggle: key => root.toggleAlbum(key)
            }
            ArtistShelf {
                width: parent.width
                store: root.store; artist: root.artist
                albums: root.albumGroups.guest; featured: true
                selectedKey: root.albumKey; selection: directory.selected
                onToggle: key => root.toggleAlbum(key)
            }
            Row {
                x: details.stacked ? 20 : 32
                width: parent.width - x * 2; height: 46
                visible: !!root.filteredAlbum
                topPadding: 14; spacing: 12
                LabelText {
                    height: 32
                    width: Math.max(1, Math.min(implicitWidth, parent.width - showAll.width - goAlbum.width - 24))
                    text: qsTr("Mostrando canciones de %1").arg(root.filteredAlbum?.title || qsTr("este álbum"))
                    color: Theme.textSecondary; font.pixelSize: 14
                    ToolTip.visible: truncated && tip.hovered
                    ToolTip.text: text
                    HoverHandler { id: tip }
                }
                FilterButton {
                    id: showAll
                    objectName: "artistClearFilter"
                    text: qsTr("Mostrar todo")
                    onClicked: root.toggleAlbum("")
                }
                FilterButton {
                    id: goAlbum
                    objectName: "artistOpenAlbum"
                    text: qsTr("Ver en Álbumes")
                    onClicked: if (root.filteredAlbum) root.store.openAlbum(root.filteredAlbum.albumKey)
                }
            }
            LabelText {
                width: parent.width; height: 84
                visible: !!root.artist && root.songs.rows.length === 0
                text: qsTr("No se encontraron canciones.")
                font.pixelSize: 14; color: directory.muted
                horizontalAlignment: Text.AlignHCenter
            }
        }

        delegate: Item {
            id: line
            required property int index
            readonly property var modelData: root.artist ? root.songs.rows[index] : null
            readonly property int offset: index * details.columns
            width: details.width
            readonly property bool songRow: !!modelData
            height: songRow ? (modelData.track ? 48 : 60) : Math.min(details.cardWidth, 168) + 64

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
                                objectName: "artistTilePortrait-" + (line.offset + tile.index)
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
                active: line.songRow && !!line.modelData?.track
                sourceComponent: TrackRow {
                    objectName: "artistTrack-" + line.index
                    artistDetail: true
                    currentBackground: directory.selected
                    showAlbum: (root.Window.window?.width || root.width) > 1100
                    store: root.store
                    track: line.modelData?.track
                    index: line.modelData?.position ?? 0
                    externalPlayback: true
                    onPlayRequested: root.store.playTracksList(line.modelData.list, index)
                    onActiveFocusChanged: if (activeFocus) details.positionViewAtIndex(line.index, ListView.Contain)
                }
            }
            Loader {
                x: 20; width: parent.width - 40
                active: line.songRow && !line.modelData?.track
                sourceComponent: Item {
                    id: section
                    height: 60
                    readonly property bool featured: !!line.modelData?.featured
                    objectName: featured ? "artistFeatures" : "artistSongs"
                    Rectangle {
                        width: parent.width; height: 1
                        visible: section.featured; color: Theme.border
                    }
                    LabelText {
                        id: caption
                        x: 12; y: 18; height: 36
                        text: section.featured ? qsTr("Colaboraciones") : qsTr("Canciones")
                        font.pixelSize: 20; font.bold: true; font.letterSpacing: -0.4
                    }
                    LabelText {
                        id: count
                        x: caption.x + caption.width + 10; y: 18; height: 36
                        text: line.modelData?.list.length || 0
                        font.family: Theme.editorial; font.italic: true; font.pixelSize: 14
                        color: directory.muted
                    }
                    LabelText {
                        visible: section.featured
                        x: count.x + count.width + 10; y: 18; height: 36
                        width: Math.max(0, parent.width - x - (mini.visible ? 54 : 12))
                        text: qsTr("Participaciones en canciones de otros artistas")
                        color: directory.muted; font.pixelSize: 14
                    }
                    ArtistButton {
                        id: mini
                        objectName: "artistPlayFeatures"
                        visible: section.featured && root.songs.main.length > 0
                        x: parent.width - 44; y: 20
                        width: 32; height: 32; padding: 9; horizontalPadding: 9
                        text: qsTr("Reproducir colaboraciones")
                        background: Rectangle {
                            radius: width / 2; color: mini.hovered ? Theme.hover : directory.selected
                            border.color: mini.visualFocus ? Theme.focusRing : "transparent"
                        }
                        contentItem: AppIcon { name: "play"; filled: true; color: root.ink }
                        onClicked: root.store.playTracksList(line.modelData.list, 0)
                    }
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
