import QtQuick
import QtQuick.Effects
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    clip: true
    required property var store
    property int tab: 0
    property int returnPane: 0
    objectName: "nowScene"

    function selectPane(index) {
        if (index === 1 && tab !== 1) returnPane = tab;
        if (index === 2) openArtistTab();
        else tab = index;
    }
    function showQueue(focus) {
        selectPane(1);
        if (focus) Qt.callLater(function() {
            if (root.sceneOpen && root.tab === 1) inlineQueue.entryFocus.forceActiveFocus(Qt.ShortcutFocusReason);
        });
    }
    function leaveQueue() {
        if (tab !== 1) return false;
        if (inlineQueue.editingQueue) {
            inlineQueue.toggleEditing();
            inlineQueue.entryFocus.forceActiveFocus(Qt.ShortcutFocusReason);
        } else {
            tab = returnPane;
            tabRepeater.itemAt(tab)?.forceActiveFocus(Qt.ShortcutFocusReason);
        }
        return true;
    }

    readonly property bool sceneOpen: visible && store.nowPlayingOpen && !!track
    readonly property bool mayRest: sceneOpen && Theme.controlMotion
    readonly property bool chromeHeld: coverHover.hovered || controlsHover.hovered || controlsPress.active
                                        || albumHover.hovered || loveHover.hovered || inChromeFocus
                                        || focusRequest !== 0 || sleepMenu.visible || lyricsMenu.visible
                                        || creditsMenu.visible || store.eqOpen || store.similarOpen || store.studioOpen
    readonly property bool inChromeFocus: {
        for (let item = root.Window.window?.activeFocusItem; item; item = item.parent) {
            if (item === controls || item === meta) return true;
            if (item === root) break;
        }
        return false;
    }
    property bool resting: false
    property int focusRequest: 0
    readonly property bool chromeShown: !resting || !mayRest
    readonly property bool restPending: restDelay.running
    readonly property bool chromeAnimating: coverMotion.running || coverLift.running || chromeFade.running

    // One deadline, never a recurring composition loop. Paused playback does
    // not hold the controls open, focused inputs and in-flight gestures do.
    function wakeChrome() {
        if (!sceneOpen) return;
        resting = false;
        if (mayRest && !chromeHeld) restDelay.restart();
    }
    function deliverControlFocus() {
        if (!sceneOpen || !controls.enabled || focusRequest === 0) return;
        const reverse = focusRequest < 0;
        focusRequest = 0;
        (reverse ? muteButton : playButton).forceActiveFocus(
            reverse ? Qt.BacktabFocusReason : Qt.TabFocusReason);
    }
    function focusControls(reverse) {
        focusRequest = reverse ? -1 : 1;
        wakeChrome();
        Qt.callLater(deliverControlFocus);
    }
    onSceneOpenChanged: {
        restDelay.stop();
        resting = false;
        focusRequest = 0;
        if (sceneOpen) wakeChrome();
    }
    onMayRestChanged: {
        restDelay.stop();
        resting = false;
        if (mayRest) wakeChrome();
    }
    onChromeHeldChanged: {
        if (!sceneOpen) return;
        if (chromeHeld) restDelay.stop();
        else if (mayRest && !resting) restDelay.restart();
    }

    Timer {
        id: restDelay
        interval: 1600
        onTriggered: if (root.mayRest && !root.chromeHeld) root.resting = true
    }

    readonly property var track: store.currentTrack
    readonly property string artistName: track && track.artists && track.artists.length > 0
                                         ? track.artists[0] : ""
    // The host projects this bit on queue entries even if the source was
    // uninstalled. Do not send this credit to a biography or image provider.
    readonly property bool temporarySource: track?.sessionOnly === true
    readonly property var artistInfo: !temporarySource && artistName.length > 0
                                      ? store.artistInfoFor(artistName) : null
    function openArtistTab() {
        tab = 2;
        if (!temporarySource && artistName.length > 0) {
            store.loadArtistInfo(artistName, false);
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.bg
    }

    // Palette ambient wash: gives both themes a colored base even before the
    // artwork loads or when the library has no covers.
    RadialWash {
        anchors.fill: parent
        visible: !root.store.settings.liteMode
        tintA: Theme.dark
               ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b,
                         Theme.hasAmbientColor ? 0.55 : 0.24)
               : Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b,
                         Theme.hasAmbientColor ? 0.75 : 0.35)
        tintB: Theme.dark
               ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.hasAmbientColor ? 0.28 : 0.12)
               : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.hasAmbientColor ? 0.22 : 0.10)
        tintC: Theme.dark ? Qt.rgba(1, 1, 1, 0.035) : Qt.rgba(1, 1, 1, 0.7)
        spotA: [0.2, 0.2, 0.75, 0.9]
        spotB: [0.86, 0.78, 0.64, 0.8]
        spotC: [0.52, 0.42, 0.5, 0.5]
    }

    // Blur a small texture once, rather than a window-sized layer every frame.
    Image {
        anchors.centerIn: parent
        width: 144
        height: 144
        scale: Math.max(root.width, root.height) / 110
        sourceSize: Qt.size(144, 144)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        source: root.visible && root.track && root.track.artworkId && !root.store.settings.liteMode
                ? root.store.fileUrl(root.track.artworkId) : ""
        opacity: status === Image.Ready ? (Theme.dark ? 0.80 : 0.60) : 0
        Behavior on opacity { NumberAnimation { duration: Theme.durSlow } }
        layer.enabled: source.toString().length > 0
        layer.effect: MultiEffect {
            blurEnabled: true; blur: 1; blurMax: 48
            saturation: Theme.dark ? 0.55 : 0.65; brightness: -0.04
        }
    }

    // 4.6.2 layered scrim: vertical wash plus edge vignette in both themes.
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: Theme.npScrimTop }
            GradientStop { position: 0.42; color: Theme.npScrimMid }
            GradientStop { position: 0.62; color: Theme.npScrimMid }
            GradientStop { position: 1.0; color: Theme.npScrimBot }
        }
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: Theme.npScrimEdge }
            GradientStop { position: 0.16; color: "transparent" }
            GradientStop { position: 0.78; color: "transparent" }
            GradientStop { position: 1.0; color: Theme.npScrimEdge }
        }
    }

    EffectCanvas {
        objectName: "nowSynesthesia"
        anchors.fill: parent
        store: root.store
        intensity: 0.82
        synOn: root.visible
    }

    // Main owns the native titlebar. Keep Back in the left gutter below its
    // drag surface without reserving another full toolbar across the window.
    IconButton {
        objectName: "nowBack"
        anchors.top: parent.top
        anchors.topMargin: Theme.titlebarHeight
        x: Math.max(2, (body.gutter - width) / 2)
        icon: "chevron-left"
        tooltip: qsTr("Volver (Esc)")
        buttonSize: 34
        iconSize: 18
        onClicked: root.store.nowPlayingOpen = false
    }

    readonly property color secondary: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
    readonly property color detail: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.textSecondary
    readonly property string qualityLabel: {
        if (!track) return "";
        const name = track.fileName || "";
        const extension = name.lastIndexOf(".");
        const sample = track.sampleRate || 0;
        const rate = track.bitRate || 0;
        return [extension >= 0 ? name.slice(extension + 1).toUpperCase() : "",
                sample ? (sample / 1000).toFixed(sample % 1000 === 0 ? 0 : 1) + " kHz" : "",
                rate ? Math.round(rate) + " kbps" : ""].filter(Boolean).join(" · ");
    }

    component MetadataLink: Text {
        id: link
        property bool navigable: true
        signal activated()
        elide: Text.ElideRight
        font.family: "Segoe UI"
        font.underline: navigable && (hover.containsMouse || activeFocus)
        textFormat: Text.PlainText
        activeFocusOnTab: navigable
        Accessible.role: navigable ? Accessible.Link : Accessible.StaticText
        Accessible.name: text
        Accessible.onPressAction: if (navigable) activated()
        Keys.onReturnPressed: if (navigable) activated()
        MouseArea {
            id: hover
            anchors.fill: parent
            enabled: link.navigable
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: link.activated()
        }
    }

    Column {
        anchors.centerIn: parent
        visible: !root.track
        spacing: 12
        AppIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: "album"
            width: 64
            height: width
            color: Theme.muted
        }
        Text {
            text: qsTr("No se está reproduciendo nada")
            color: Theme.text
            font.family: "Segoe UI"
            font.pixelSize: 24
        }
        ActionButton {
            anchors.horizontalCenter: parent.horizontalCenter
            text: qsTr("Volver")
            onClicked: root.store.nowPlayingOpen = false
        }
    }

    // 4.6.2 wide stage: 1 : 1.1 columns, fluid gutters and a bounded art
    // size. Only the left column scrolls when long metadata needs more room.
    Item {
        id: body
        visible: !!root.track
        readonly property real gutter: Math.max(28, Math.min(72, root.width * 0.04))
        readonly property real gap: Math.max(24, Math.min(52, root.width * 0.030))
        readonly property real inset: Math.max(12, Math.min(24, root.width * 0.013))
        anchors.fill: parent
        anchors.topMargin: Math.max(46, Theme.titlebarHeight) + 4
        anchors.bottomMargin: 28
        anchors.leftMargin: gutter
        anchors.rightMargin: gutter

        Flickable {
            id: hero
            objectName: "nowHero"
            width: Math.max(0, (parent.width - body.gap) / 2.1)
            height: parent.height
            // Budget against the available height as well as the column.
            // Resting scales only the artwork/metadata, not the pane or controls.
            readonly property real coverSize: Math.max(128, Math.floor(Math.min(492,
                width - 26, height - 272, root.height * 0.47)))
            readonly property real restSize: Math.min(width - 22, coverSize * 1.20)
            readonly property real coverTravel: Math.min(12, (restSize - coverSize) * 0.16)
            readonly property real metadataTravel: restSize - coverSize - coverTravel
            contentWidth: width
            contentHeight: Math.max(height, heroInner.height + 16)
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            flickableDirection: Flickable.VerticalFlick
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            Column {
                id: heroInner
                anchors.horizontalCenter: parent.horizontalCenter
                y: Math.max(6, (hero.height - height) / 2)
                width: Math.min(hero.width, Math.max(320, hero.coverSize))
                spacing: 5

                Item {
                    width: parent.width
                    height: hero.coverSize + hero.coverTravel + 9

                    // Light spilled under the artwork, like 4.6.2's cover reflection.
                    RadialWash {
                        x: stage.x - stage.width * 0.08
                        y: stage.y + stage.height - stage.height * 0.08
                        width: stage.width * 1.16
                        height: stage.height * 0.3
                        visible: !!root.track && !root.store.settings.liteMode
                        opacity: root.store.playing ? 1 : 0.55
                        tintA: Theme.dark
                               ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, 0.42)
                               : Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, 0.30)
                        tintB: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.dark ? 0.22 : 0.14)
                        spotA: [0.5, 0.12, 0.52, 0.9]
                        spotB: [0.5, 0.08, 0.36, 0.7]
                        Behavior on opacity { NumberAnimation { duration: Theme.motion ? 360 : 0 } }
                    }

                    Item {
                        id: stage
                        objectName: "nowCover"
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: hero.coverSize
                        height: width
                        transformOrigin: Item.Top
                        y: root.chromeShown ? hero.coverTravel : 0
                        Behavior on y {
                            NumberAnimation { id: coverLift; duration: Theme.controlMotion ? 230 : 0; easing.type: Easing.OutCubic }
                        }
                        scale: root.chromeShown ? 1 : hero.restSize / hero.coverSize
                        Behavior on scale {
                            NumberAnimation { id: coverMotion; duration: Theme.controlMotion ? 230 : 0; easing.type: Easing.OutCubic }
                        }

                        SoftShadow {
                            anchors.fill: parent
                            radius: 14
                            color: Theme.shadowColor
                            fillColor: Theme.dark ? "#161618" : "#ffffff"
                            blur: 0.8
                            verticalOffset: 22
                            blurMax: 56
                        }

                        Rectangle {
                            anchors.fill: parent
                            visible: !cover.visible
                            radius: 14
                            color: Theme.dark ? "#121212" : Theme.coverBg
                            AppIcon {
                                anchors.centerIn: parent
                                width: 36
                                height: width
                                name: "album"
                                color: Theme.muted
                                strokeWidth: 1.35
                            }
                        }
                        CoverArt {
                            id: cover
                            objectName: "nowArtwork"
                            anchors.fill: parent
                            visible: !!root.track && !!root.track.artworkId
                            originalSource: root.sceneOpen && root.store.originalArtworkAvailable === true
                                            && root.track.id > 0 && !root.temporarySource
                                            ? "image://listening-cover/" + root.track.id : ""
                            // Quantize the decode against maximum resting size,
                            // not a per-frame scale. Only the cover requests it.
                            originalPixels: Math.min(1536, 128 * Math.ceil(
                                hero.restSize * Math.max(1, root.Screen.devicePixelRatio) * 1.04 / 128))
                            animateReveal: true
                            radius: 14
                            masked: true
                            title: root.track ? root.track.title : ""
                            source: root.track && root.track.artworkId ? root.store.fileUrl(root.track.artworkId) : ""
                            scale: 1 + (Theme.motion && root.store.playing ? 0.012 * Math.min(1, root.store.meters.low * 2) : 0)
                        }
                        // Inset rim highlight along the cover's top edge.
                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.leftMargin: 18
                            anchors.rightMargin: 18
                            height: 1
                            color: Theme.sheenTop
                            opacity: 0.75
                        }
                    }

                    // Use the union of awake and resting cover bounds. The
                    // hit area does not travel with the artwork during hover.
                    Item {
                        objectName: "nowCoverHit"
                        width: Math.ceil(hero.restSize)
                        height: Math.ceil(Math.max(hero.restSize, hero.coverTravel + hero.coverSize))
                        anchors.horizontalCenter: stage.horizontalCenter
                        HoverHandler {
                            id: coverHover
                            enabled: root.sceneOpen
                            onHoveredChanged: if (hovered) root.wakeChrome()
                        }
                        TapHandler { enabled: root.sceneOpen; onTapped: root.wakeChrome() }
                    }
                }

                Item {
                    id: meta
                    objectName: "nowMetadata"
                    width: parent.width
                    height: details.implicitHeight
                    transform: Translate {
                        y: root.chromeShown ? 0 : hero.metadataTravel
                        Behavior on y { NumberAnimation { duration: Theme.controlMotion ? 230 : 0; easing.type: Easing.OutCubic } }
                    }

                    Column {
                        id: details
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: parent.width
                        spacing: 3
                        Text {
                            objectName: "nowTrackTitle"
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: Math.max(1, parent.width - 2 * (love.width + 4))
                            text: root.track ? root.track.title || root.track.fileName || "" : ""
                            textFormat: Text.PlainText
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: root.width < 1080 ? 25 : 29
                            horizontalAlignment: Text.AlignHCenter
                            font.letterSpacing: -0.36
                            font.weight: 600
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 34
                            elide: Text.ElideRight
                            HoverHandler { id: titleHover }
                            ToolTip.visible: truncated && titleHover.hovered
                            ToolTip.text: text
                            ToolTip.delay: 350
                        }

                        Column {
                            id: artistRow
                            width: parent.width
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: 1
                            readonly property var credits: !root.track ? []
                                : root.track.artists?.length ? root.track.artists : (root.track.albumArtists || [])
                            readonly property var packed: {
                                if (!credits.length || width <= 0) return [];
                                const rows = [[], []];
                                let line = 0, used = 0;
                                for (let i = 0; i < credits.length; ++i) {
                                    const prefix = (i && rows[line].length ? "· " : "");
                                    const advance = Math.min(width, Math.ceil(creditMetric.advanceWidth(prefix + credits[i])));
                                    if (rows[line].length && used + advance + 8 + (line === 1 && i < credits.length - 1 ? 48 : 0) > width) {
                                        if (line === 1) break;
                                        ++line;
                                        used = 0;
                                    }
                                    const reserve = line === 1 && i < credits.length - 1 ? 48 : 0;
                                    const size = Math.min(Math.max(28, width - reserve), advance);
                                    rows[line].push({ text: credits[i], index: i, size: Math.ceil(size) });
                                    used += size + 8;
                                }
                                return rows.filter(row => row.length);
                            }
                            readonly property int extra: credits.length - packed.reduce((n, row) => n + row.length, 0)
                            FontMetrics {
                                id: creditMetric
                                font.family: Theme.font
                                font.pixelSize: 14
                            }
                            Repeater {
                                model: artistRow.packed
                                delegate: Row {
                                    id: creditLine
                                    required property int index
                                    required property var modelData
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    spacing: 8
                                    Repeater {
                                        model: creditLine.modelData
                                        delegate: MetadataLink {
                                            required property var modelData
                                            objectName: "nowArtist" + modelData.index
                                            navigable: !root.temporarySource
                                            width: modelData.size
                                            height: 20
                                            font: creditMetric.font
                                            color: Theme.textSecondary
                                            text: modelData.text
                                            horizontalAlignment: Text.AlignHCenter
                                            Accessible.name: modelData.text
                                            onActivated: root.store.openArtist(modelData.text)
                                            HoverHandler { id: creditHover }
                                            ToolTip.visible: (creditHover.hovered || activeFocus) && truncated
                                            ToolTip.text: text
                                            ToolTip.delay: 300
                                        }
                                    }
                                    Button {
                                        id: creditsMore
                                        objectName: "nowMoreCredits"
                                        visible: artistRow.extra > 0 && creditLine.index === artistRow.packed.length - 1
                                        width: visible ? 40 : 0
                                        height: 20
                                        text: qsTr("+%1").arg(artistRow.extra)
                                        Accessible.name: qsTr("Ver todos los artistas")
                                        onClicked: creditsMenu.popup(creditsMore, 0, creditsMore.height + 5)
                                        contentItem: Text {
                                            text: creditsMore.text
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                            font: creditMetric.font
                                            color: Theme.text
                                        }
                                        background: Rectangle {
                                            color: creditsMore.hovered ? Theme.hover : "transparent"
                                            radius: 4
                                            border.color: creditsMore.visualFocus ? Theme.focusRing : "transparent"
                                        }
                                    }
                                }
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                visible: !artistRow.credits.length
                                text: qsTr("Artista desconocido")
                                color: Theme.textSecondary
                                font: creditMetric.font
                            }
                        }
                        Menu {
                            id: creditsMenu
                            objectName: "nowCreditsMenu"
                            popupType: Popup.Item
                            width: Math.min(330, hero.width)
                            Instantiator {
                                model: artistRow.credits
                                delegate: MenuItem {
                                    required property string modelData
                                    text: modelData
                                    enabled: !root.temporarySource
                                    onTriggered: root.store.openArtist(modelData)
                                    Accessible.name: modelData
                                }
                                onObjectAdded: (index, item) => creditsMenu.insertItem(index, item)
                                onObjectRemoved: (index, item) => creditsMenu.removeItem(item)
                            }
                            Connections {
                                target: root.store
                                function onPlaybackInteractionKeyChanged() { creditsMenu.close(); }
                            }
                        }

                        Row {
                            id: albumRow
                            anchors.horizontalCenter: parent.horizontalCenter
                            opacity: root.chromeShown ? 1 : 0
                            enabled: root.chromeShown
                            Accessible.ignored: !enabled
                            Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
                            HoverHandler { id: albumHover; enabled: albumRow.enabled }
                            spacing: 8
                            MetadataLink {
                                objectName: "nowAlbum"
                                width: Math.min(implicitWidth, details.width * 0.46)
                                text: root.track && root.track.albumTitle ? root.track.albumTitle : qsTr("Álbum desconocido")
                                navigable: !!root.track && !!root.track.albumKey
                                font.pixelSize: 13
                                color: root.secondary
                                onActivated: root.store.openAlbum(root.track.albumKey)
                            }
                            Text {
                                visible: !!text
                                text: root.track && root.track.year > 0 ? String(root.track.year) : ""
                                color: root.secondary
                                font.family: "Segoe UI"
                                font.pixelSize: 13
                            }
                            Text {
                                objectName: "nowQuality"
                                width: Math.min(implicitWidth, details.width * 0.40)
                                visible: !!text
                                text: root.qualityLabel
                                textFormat: Text.PlainText
                                color: root.detail
                                font.family: "Segoe UI"
                                font.pixelSize: 13
                                elide: Text.ElideRight
                            }
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            visible: !!text
                            text: root.store.sleepRemainingSec > 0
                                  ? qsTr("Duerme en ") + root.store.formatTime(root.store.sleepRemainingSec * 1000)
                                  : (root.track?.moodLabel || "")
                            color: root.store.sleepRemainingSec > 0 ? Theme.warning : root.secondary
                            textFormat: Text.PlainText
                            font.family: "Segoe UI"
                            font.pixelSize: 13
                            elide: Text.ElideRight
                        }
                    }
                    IconButton {
                        id: love
                        objectName: "nowLove"
                        anchors.right: parent.right
                        anchors.top: parent.top
                        opacity: root.chromeShown ? 1 : 0
                        enabled: root.chromeShown
                        Accessible.ignored: !enabled
                        Behavior on opacity { NumberAnimation { duration: Theme.controlFade } }
                        buttonSize: 30
                        iconSize: 16
                        icon: "heart"
                        circular: true
                        motion: "heart"
                        filledIcon: !!root.track && root.track.love > 0
                        tooltip: qsTr("Me gusta")
                        HoverHandler { id: loveHover; enabled: love.enabled }
                        baseColor: filledIcon ? Theme.love : root.secondary
                        onClicked: if (root.track) root.store.toggleLove(root.track)
                    }
                }

                Item {
                    id: controlsSlot
                    objectName: "nowControlsHit"
                    width: Math.min(heroInner.width, Math.max(320, hero.coverSize))
                    anchors.horizontalCenter: parent.horizontalCenter
                    height: 112
                    HoverHandler {
                        id: controlsHover
                        enabled: root.sceneOpen
                        onHoveredChanged: if (hovered) root.wakeChrome()
                    }
                    PointHandler {
                        id: controlsPress
                        enabled: root.sceneOpen
                        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                    }
                    Item {
                        id: controls
                        objectName: "nowControls"
                        anchors.fill: parent
                        opacity: root.chromeShown ? 1 : 0
                        enabled: root.chromeShown && opacity >= 0.25 && !wakeShield.pressed
                        onEnabledChanged: if (enabled) Qt.callLater(root.deliverControlFocus)
                        Accessible.ignored: !enabled
                        Behavior on opacity {
                            NumberAnimation { id: chromeFade; duration: Theme.controlFade; easing.type: Easing.OutCubic }
                        }
                        // The slot is permanent: hitboxes do not change when
                        // transparency changes or when the cover grows.

                        readonly property real volume: root.store.player?.volume ?? 0.75
                        Row {
                            id: transport
                            objectName: "nowTransport"
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: 12

                            IconButton {
                                icon: "shuffle"
                                objectName: "nowShuffle"
                                buttonSize: 44
                                iconSize: 23
                                active: root.store.shuffle
                                tooltip: qsTr("Aleatorio")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.toggleShuffle()
                            }

                            IconButton {
                                icon: "prev"
                                objectName: "nowPrevious"
                                filledIcon: true
                                buttonSize: 44
                                iconSize: 30
                                tooltip: qsTr("Anterior")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.previous()
                            }

                            Item {
                                id: playButton
                                objectName: "nowPlay"
                                width: 48
                                height: 48
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Button
                                Accessible.name: root.store.playing ? qsTr("Pausa") : qsTr("Reproducir")
                                Accessible.onPressAction: root.store.togglePlay()
                                Keys.onReturnPressed: root.store.togglePlay()
                                Keys.onSpacePressed: root.store.togglePlay()
                                scale: !Theme.motion ? 1 : playArea.pressed ? 0.9 : playArea.containsMouse ? 1.08 : 1
                                Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                Rectangle {
                                    anchors.fill: parent
                                    radius: width / 2
                                    color: Theme.accent
                                    border.width: parent.activeFocus ? 3 : 0
                                    border.color: Theme.accentText
                                }
                                PlayGlyph {
                                    anchors.centerIn: parent
                                    size: 23
                                    playing: root.store.playing
                                    color: Theme.accentText
                                }
                                MouseArea {
                                    id: playArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.store.togglePlay()
                                }
                            }

                            IconButton {
                                icon: "next"
                                objectName: "nowNext"
                                filledIcon: true
                                buttonSize: 44
                                iconSize: 30
                                tooltip: qsTr("Siguiente")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.next()
                            }

                            IconButton {
                                objectName: "nowRepeat"
                                icon: root.store.loopMode === "one" ? "repeat-one" : "repeat"
                                buttonSize: 44
                                iconSize: 23
                                active: root.store.loopMode !== "off"
                                tooltip: qsTr("Repetir")
                                anchors.verticalCenter: parent.verticalCenter
                                onClicked: root.store.cycleLoop()
                            }
                        }

                        Item {
                            anchors.top: transport.bottom
                            anchors.topMargin: 2
                            width: parent.width
                            height: 20
                            Text {
                                id: elapsed
                                width: Math.max(42, implicitWidth)
                                anchors.verticalCenter: parent.verticalCenter
                                horizontalAlignment: Text.AlignRight
                                text: root.store.formatTime(root.store.positionMs)
                                color: root.secondary
                                font.family: "Segoe UI"
                                font.pixelSize: 11
                            }
                            SeekBar {
                                objectName: "nowSeek"
                                anchors.left: elapsed.right
                                anchors.leftMargin: 8
                                anchors.right: duration.left
                                anchors.rightMargin: 8
                                anchors.verticalCenter: parent.verticalCenter
                                value: root.store.progressFraction
                                interactionKey: root.store.playbackInteractionKey
                                stepFraction: root.store.durationMs > 0 ? 5000 / root.store.durationMs : 0.02
                                wavy: true
                                playing: root.store.playing
                                level: root.store.meters.level
                                onSeeked: function(fraction) { root.store.seekFraction(fraction); }
                            }
                            Text {
                                id: duration
                                width: Math.max(42, implicitWidth)
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.store.formatTime(root.store.durationMs)
                                color: root.detail
                                font.family: "Segoe UI"
                                font.pixelSize: 11
                            }
                        }
                        Row {
                            anchors.bottom: parent.bottom
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: 6
                            IconButton {
                                id: timerButton
                                objectName: "nowSleep"
                                icon: "timer"
                                buttonSize: 36
                                iconSize: 17
                                tooltip: qsTr("Temporizador")
                                active: (root.store.sleepMode?.kind || "off") !== "off"
                                onClicked: sleepMenu.popup(timerButton, 0, -sleepMenu.height - 6)

                                Menu {
                                    id: sleepMenu
                                    width: 200

                                    MenuItem {
                                        text: qsTr("Desactivar")
                                        onTriggered: root.store.sleepOff()
                                    }
                                    MenuItem {
                                        text: qsTr("Al final de la pista")
                                        onTriggered: root.store.sleepEndOfTrack()
                                    }
                                    MenuSeparator {}
                                    MenuItem { text: qsTr("15 minutos"); onTriggered: root.store.sleepMinutes(15) }
                                    MenuItem { text: qsTr("30 minutos"); onTriggered: root.store.sleepMinutes(30) }
                                    MenuItem { text: qsTr("45 minutos"); onTriggered: root.store.sleepMinutes(45) }
                                    MenuItem { text: qsTr("60 minutos"); onTriggered: root.store.sleepMinutes(60) }
                                }
                            }
                            IconButton {
                                objectName: "nowEq"
                                icon: "eq"
                                buttonSize: 36
                                iconSize: 17
                                tooltip: qsTr("Ecualizador")
                                active: root.store.settings.eqEnabled === true
                                onClicked: {
                                    root.store.queueOpen = false;
                                    root.store.eqOpen = true;
                                }
                            }
                            IconButton {
                                objectName: "nowAmbient"
                                icon: "moon"
                                buttonSize: 36
                                iconSize: 17
                                tooltip: active ? qsTr("Desactivar modo ambiente") : qsTr("Modo ambiente")
                                active: root.store.settings.ambientMode === true
                                onClicked: root.store.setAmbientMode(!active)
                            }
                            Item {
                                width: 128
                                height: 36
                                WheelHandler {
                                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                                    onWheel: function(event) {
                                        if (event.modifiers & (Qt.ControlModifier | Qt.MetaModifier)) return;
                                        const delta = event.angleDelta.y || event.angleDelta.x;
                                        if (!delta) return;
                                        const step = event.modifiers & Qt.ShiftModifier ? 0.005 : 0.025;
                                        root.store.setVolume(controls.volume + delta / 120 * step);
                                        event.accepted = true;
                                    }
                                }
                                IconButton {
                                    id: muteButton
                                    objectName: "nowMute"
                                    icon: controls.volume <= 0 ? "volume-mute" : controls.volume < 0.5 ? "volume-low" : "volume"
                                    buttonSize: 36
                                    iconSize: 17
                                    tooltip: controls.volume <= 0 ? qsTr("Activar sonido")
                                             : qsTr("Volumen %1 %").arg(Math.round(controls.volume * 100) || "<1")
                                    onClicked: root.store.toggleMute()
                                }
                                SeekBar {
                                    objectName: "nowVolume"
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 84
                                    height: 20
                                    continuous: true
                                    alwaysShowThumb: false
                                    stepFraction: 0.05
                                    trackThickness: 4
                                    value: controls.volume
                                    Accessible.name: qsTr("Volumen")
                                    onSeeked: function(fraction) { root.store.setVolume(fraction); }
                                }
                            }
                        }
                    }
                    // A click/touch delivered without preceding hover wakes
                    // the scene only. Keep the grab until release.
                    MouseArea {
                        id: wakeShield
                        anchors.fill: parent
                        enabled: !controls.enabled || pressed
                        preventStealing: true
                        onPressed: root.wakeChrome()
                    }
                }
            }
        }

        Item {
            id: pane
            objectName: "nowPane"
            anchors.left: hero.right
            anchors.leftMargin: body.gap + body.inset
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom

            Row {
                id: tabs
                objectName: "nowPaneTabs"
                x: 13
                height: 34
                spacing: 2

                Repeater {
                    id: tabRepeater
                    model: [qsTr("Letra"), qsTr("Cola"), qsTr("Artista")]

                    delegate: Button {
                        id: panelTab
                        required property int index
                        required property string modelData
                        objectName: "nowTab" + index
                        width: Math.max(48, label.implicitWidth + 18)
                        height: tabs.height
                        padding: 0
                        text: modelData
                        hoverEnabled: true
                        Accessible.role: Accessible.PageTab
                        Accessible.selected: root.tab === index
                        onClicked: root.selectPane(index)
                        background: Rectangle {
                            radius: 6
                            color: panelTab.hovered ? Theme.hover : "transparent"
                            border.color: panelTab.visualFocus ? Theme.focusRing : "transparent"
                        }
                        contentItem: Text {
                            id: label
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            text: panelTab.text
                            color: root.tab === panelTab.index || panelTab.hovered ? Theme.text : root.secondary
                            font.family: "Segoe UI"
                            font.pixelSize: 13
                            font.weight: root.tab === panelTab.index ? 650 : 500
                            elide: Text.ElideRight
                        }
                    }
                }
            }

            Rectangle {
                id: tabUnderline
                y: tabs.y + tabs.height - height
                height: 3
                radius: 1.5
                color: Theme.ink
                readonly property Item activeTab: root.tab >= 0 && root.tab < tabRepeater.count
                                                  ? tabRepeater.itemAt(root.tab) : null
                x: tabs.x + (activeTab ? activeTab.x + (activeTab.width - width) / 2 : 0)
                width: activeTab ? Math.min(32, activeTab.width * 0.6) : 0
                visible: activeTab !== null
                Behavior on x { NumberAnimation { duration: Theme.motion ? 340 : 0; easing.type: Easing.OutBack; easing.overshoot: 0.72 } }
            }

            // A single, compact navigation/action strip; panel tools stay
            // adjacent to the tab labels rather than floating across the pane.
            Row {
                id: tools
                objectName: "nowPaneTools"
                anchors.left: tabs.right
                anchors.leftMargin: 10
                anchors.verticalCenter: tabs.verticalCenter
                spacing: 4
                Rectangle {
                    width: 1
                    height: 16
                    anchors.verticalCenter: parent.verticalCenter
                    color: Theme.borderStrong
                }

                IconButton {
                    id: nowFloat
                    objectName: "nowFloat"
                    icon: "floating"
                    buttonSize: 31
                    iconSize: 15
                    tooltip: qsTr("Reproductor flotante")
                    active: root.store.settings.floatingPlayerEnabled === true
                    onClicked: {
                        const next = root.store.settings.floatingPlayerEnabled !== true;
                        root.store.setSetting("floatingPlayerEnabled", next);
                        root.store.floatingOpen = next;
                    }
                }

                IconButton {
                    id: lyricsMenuTrigger
                    objectName: "lyricsMenuTrigger"
                    icon: "more"
                    tooltip: qsTr("Opciones de letra")
                    buttonSize: 31
                    iconSize: 17
                    visible: root.tab === 0 && !root.store.remoteLyricsUnavailable
                    enabled: !!root.track
                    active: lyricsMenu.opened
                    Accessible.description: lyricView.sourceLabel
                    onClicked: lyricsMenu.popup(lyricsMenuTrigger, 0, height + 6)
                }
            }

            // Lyrics
            Item {
                id: lyricsTab
                visible: root.tab === 0
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.bottom: parent.bottom

                Menu {
                    id: lyricsMenu
                    objectName: "lyricsMenu"
                    popupType: Popup.Item
                    width: Math.min(300, pane.width)
                    title: qsTr("Opciones de letra")
                    padding: 5
                    readonly property bool busy: root.store.lyricsAligning || root.store.lyricsLoading
                    readonly property bool hasWords: root.store.lyricsData.hasWordTiming === true
                    readonly property bool localOnly: root.store.settings.downloadLyricsOnline === false
                    readonly property string modelNotice: {
                        const st = root.store.localAlignStatus;
                        if (st && st.supported === true && st.ready !== true)
                            return qsTr("Se descargará el modelo local la primera vez.");
                        return qsTr("La primera vez puede descargarse el modelo local.");
                    }
                    readonly property string modelDownloadNotice: {
                        if (!root.store.lyricsAligning || root.store.localAlignBusy !== true) return "";
                        const pct = Math.round((root.store.localAlignProgress || 0) * 100);
                        return pct > 0
                                ? qsTr("Preparando el motor de letras… %1 %").arg(pct)
                                : qsTr("Preparando el motor de letras…");
                    }
                    readonly property string trackKey: root.store.playbackInteractionKey
                    // Basic's ListView defers layout and culls the last added
                    // row. Resolve all four hit targets before the first click.
                    onAboutToShow: {
                        const rows = contentItem as ListView;
                        if (rows) {
                            rows.displayMarginEnd = count * 34;
                            rows.forceLayout();
                        }
                    }
                    onTrackKeyChanged: if (visible) close()
                    background: Rectangle {
                        radius: 10
                        color: Theme.elevated
                        border.color: Theme.borderStrong
                    }

                    component LyricsOption: MenuItem {
                        id: option
                        property string symbol: "lyrics"
                        property bool offered: true
                        property string hint: ""
                        visible: offered
                        height: offered ? 34 : 0
                        Accessible.description: hint
                        ToolTip.visible: highlighted && hint.length > 0
                        ToolTip.text: hint
                        ToolTip.delay: 350
                        leftPadding: 9
                        rightPadding: 9
                        contentItem: Row {
                            spacing: 9
                            opacity: option.enabled ? 1 : 0.48
                            AppIcon {
                                width: 14
                                height: 14
                                anchors.verticalCenter: parent.verticalCenter
                                name: option.symbol
                                color: Theme.textSecondary
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                font.family: Theme.font
                                font.pixelSize: 13
                                text: option.text
                                color: Theme.text
                            }
                        }
                        background: Rectangle {
                            radius: 6
                            color: option.highlighted ? Theme.hover : "transparent"
                        }
                    }

                    MenuItem {
                        objectName: "lyricsMenuSource"
                        enabled: false
                        visible: lyricView.sourceLabel.length > 0
                        height: visible ? 28 : 0
                        leftPadding: 9
                        rightPadding: 9
                        text: lyricView.sourceLabel
                        contentItem: Text {
                            text: parent.text
                            verticalAlignment: Text.AlignVCenter
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            elide: Text.ElideRight
                        }
                    }

                    LyricsOption {
                        objectName: "refreshCurrentLyrics"
                        enabled: !lyricsMenu.busy
                        text: lyricsMenu.localOnly ? qsTr("Actualizar letra local") : qsTr("Buscar letras en LRCLIB")
                        symbol: "refresh"
                        hint: !lyricsMenu.localOnly && root.store.settings.localSyncPlan !== "lite"
                              ? qsTr("Si falta la sincronización, se alineará la letra. ") + lyricsMenu.modelNotice : ""
                        onTriggered: root.store.requestLyrics(!lyricsMenu.localOnly)
                    }
                    LyricsOption {
                        objectName: "openCurrentLyricsStudio"
                        text: qsTr("Corregir tiempos")
                        symbol: "edit"
                        offered: root.store.hasSyncedLyrics
                        enabled: offered && !lyricsMenu.busy
                        onTriggered: root.store.studioOpen = true
                    }
                    LyricsOption {
                        objectName: lyricsMenu.hasWords ? "repairCurrentLyrics" : "alignCurrentLyrics"
                        enabled: !lyricsMenu.busy
                        text: root.store.lyricsAligning ? qsTr("Alineando…")
                              : lyricsMenu.hasWords ? qsTr("Reparar sincronización")
                              : lyricView.hasText ? qsTr("Alinear a la palabra") : qsTr("Generar letras")
                        symbol: "sparkle"
                        hint: !lyricView.hasText && root.store.settings.localSyncPlan === "lite"
                              ? qsTr("Para crear la letra desde el audio, elige Turbo, Studio o Smart.")
                              : lyricsMenu.modelNotice
                        onTriggered: root.store.requestAlignment(lyricsMenu.hasWords, false)
                    }
                    LyricsOption {
                        objectName: "regenerateCurrentLyrics"
                        text: qsTr("Regenerar letra desde el audio")
                        symbol: "sparkle"
                        offered: lyricsMenu.hasWords && root.store.settings.localSyncPlan !== "lite"
                        enabled: offered && !lyricsMenu.busy
                        hint: qsTr("Se reescribirá la letra actual. ") + lyricsMenu.modelNotice
                        onTriggered: root.store.requestAlignment(false, true)
                    }
                }

                // This line belongs to the lyric header, never overlays a
                // verse. Work keeps the existing preview and starts only from
                // an explicit click on the action for the current state.
                Row {
                    id: lyricContext
                    objectName: "nowLyricContext"
                    anchors.left: parent.left
                    anchors.leftMargin: 24
                    anchors.right: parent.right
                    anchors.rightMargin: 10
                    anchors.top: parent.top
                    anchors.topMargin: 4
                    height: 36
                    spacing: 8
                    readonly property bool canAlign: root.store.localAlignSupported !== false
                    readonly property bool generationPlan: ["basic", "turbo", "medium", "studio", "auto", "smart"]
                                     .includes(root.store.settings.localSyncPlan || "lite")
                    readonly property bool hasText: lyricView.hasText
                    readonly property bool canGenerate: canAlign && generationPlan
                    readonly property bool busy: root.store.lyricsAligning || root.store.lyricsLoading
                    readonly property bool hasAction: !root.store.remoteLyricsUnavailable && !busy && !lyricView.synced
                    readonly property bool preparing: root.store.lyricsAligning && root.store.localAlignBusy === true

                    ActionButton {
                        id: contextualAlign
                        objectName: "lyricsPrimaryAction"
                        visible: lyricContext.hasAction
                        anchors.verticalCenter: parent.verticalCenter
                        small: true
                        icon: lyricContext.hasText && lyricContext.canAlign || lyricContext.canGenerate ? "sparkle" : "refresh"
                        text: lyricContext.hasText
                              ? (lyricContext.canAlign ? qsTr("Sincronizar") : qsTr("Actualizar letra"))
                              : (lyricContext.canGenerate ? qsTr("Generar letra") : qsTr("Buscar letra"))
                        onClicked: {
                            if ((lyricContext.hasText && lyricContext.canAlign) || lyricContext.canGenerate)
                                root.store.requestAlignment(false, false);
                            else
                                root.store.requestLyrics(root.store.settings.downloadLyricsOnline === true);
                        }
                    }

                    BusyIndicator {
                        anchors.verticalCenter: parent.verticalCenter
                        width: visible ? 15 : 0
                        height: width
                        visible: lyricContext.busy
                        running: visible && lyricsTab.visible && root.sceneOpen
                    }

                    Text {
                        id: lyricsFeedback
                        objectName: "lyricsFeedback"
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(0, lyricContext.width - (contextualAlign.visible ? contextualAlign.width + 8 : 0)
                                       - (lyricContext.busy ? 23 : 0)
                                       - (cancelEngine.visible ? cancelEngine.width + 8 : 0))
                        visible: text.length > 0
                        text: lyricsMenu.modelDownloadNotice.length > 0 ? lyricsMenu.modelDownloadNotice
                              : root.store.lyricsAligning ? (root.store.lyricsAlignmentStatus || qsTr("Alineando letra…"))
                              : root.store.lyricsLoading ? qsTr("Buscando letra…")
                              : (root.store.lyricsAlignmentStatus || root.store.lyricsError
                                 || (lyricView.manualScrollPaused ? qsTr("Desplazamiento automático en pausa") : ""))
                        textFormat: Text.PlainText
                        font.family: Theme.font
                        font.pixelSize: 13
                        color: root.store.lyricsAlignmentState === "failed" ? Theme.warning
                               : root.store.lyricsAlignmentState === "succeeded" ? Theme.success : Theme.text
                        elide: Text.ElideRight
                        Accessible.role: Accessible.StaticText
                        Accessible.name: text
                        HoverHandler { id: feedbackHover }
                        ToolTip.visible: feedbackHover.hovered && truncated
                        ToolTip.text: text
                    }

                    ActionButton {
                        id: cancelEngine
                        objectName: "lyricsCancelModel"
                        visible: lyricContext.preparing && typeof root.store.cancelLocalAlignDownload === "function"
                        anchors.verticalCenter: parent.verticalCenter
                        small: true
                        text: qsTr("Cancelar descarga")
                        onClicked: root.store.cancelLocalAlignDownload()
                    }
                }

                SyncedLyrics {
                    id: lyricView
                    objectName: "nowLyrics"
                    listeningLayout: true
                    showSourceBadge: false
                    retainViewport: root.sceneOpen
                    motion: Theme.controlMotion
                    visible: !root.store.remoteLyricsUnavailable && (!root.store.lyricsAligning || hasText)
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: lyricContext.bottom
                    anchors.topMargin: 6
                    anchors.bottom: parent.bottom
                    trackKey: root.track ? root.store.playbackInteractionKey : ""
                    lyrics: root.track ? root.store.lyricsData : null
                    loading: root.store.lyricsLoading
                    positionMs: root.store.positionMs
                    playing: root.store.playing && !root.store.studioOpen
                    heuristic: root.store.settings.karaokeHeuristic !== false
                    onSeekRequested: function(ms) { root.store.seekTo(ms); }
                    onRefreshRequested: root.store.requestLyrics()
                }
            }

            // The same surface holds either lyrics or a live editable
            // queue. The drawer belongs to the collection, never this scene.
            QueuePanel {
                id: inlineQueue
                objectName: "nowInlineQueue"
                inlineMode: true
                visible: root.tab === 1
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.topMargin: 8
                anchors.bottom: parent.bottom
                store: root.store
                onDismissed: root.leaveQueue()
            }

            // Artist
            Flickable {
                id: artistTab
                visible: root.tab === 2
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.bottom: parent.bottom
                anchors.topMargin: 12
                contentWidth: width
                contentHeight: artistColumn.height
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                Column {
                    id: artistColumn
                    width: parent.width - 12
                    spacing: 12

                    Row {
                        spacing: 14

                        CoverArt {
                            width: 76
                            height: 76
                            radius: Theme.radiusMd
                            title: root.artistName
                            source: root.artistInfo
                                    ? (root.artistInfo.imagePath
                                       ? root.store.fileUrl(root.artistInfo.imagePath)
                                       : (root.artistInfo.imageUrl || ""))
                                    : ""
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4

                            Text {
                                text: root.artistName.length > 0 ? root.artistName : qsTr("Artista")
                                textFormat: Text.PlainText
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 22
                                font.weight: 700
                            }

                            Text {
                                visible: !root.temporarySource
                                text: root.store.artistInfoLoading === root.artistName
                                      ? qsTr("Cargando biografía…")
                                      : (root.artistInfo ? qsTr("Biografía local") : qsTr("Sin biografía descargada"))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            ActionButton {
                                text: qsTr("Actualizar")
                                icon: "refresh"
                                small: true
                                visible: !root.temporarySource
                                enabled: !root.temporarySource && root.artistName.length > 0
                                onClicked: root.store.loadArtistInfo(root.artistName, true)
                            }
                        }
                    }

                    Text {
                        width: parent.width
                        objectName: "nowArtistBiography"
                        text: root.temporarySource
                              ? qsTr("Para esta fuente, Ciacco no consulta biografías en otros servicios.")
                              : root.artistInfo && root.artistInfo.biography
                              ? root.artistInfo.biography
                              : qsTr("Descarga la información del artista desde Ajustes o con el botón Actualizar.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        lineHeight: 1.45
                        wrapMode: Text.WordWrap
                        textFormat: Text.PlainText
                    }

                    Column {
                        width: parent.width
                        spacing: 4
                        visible: root.artistInfo && root.artistInfo.similarArtists
                                 && root.artistInfo.similarArtists.length > 0

                        SectionLabel { caption: qsTr("Artistas similares") }

                        Repeater {
                            model: root.artistInfo && root.artistInfo.similarArtists
                                   ? root.artistInfo.similarArtists : []

                            ActionButton {
                                text: modelData.name
                                small: true
                                onClicked: root.store.openArtist(modelData.name)
                            }
                        }
                    }
                }
            }
        }
    }
}
