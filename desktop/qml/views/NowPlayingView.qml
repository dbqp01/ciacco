import QtQuick
import QtQuick.Effects
import QtQuick.Controls
import QtQuick.Shapes
import Ciacco.Desktop

Item {
    id: root

    clip: true
    required property var store
    property int tab: 0
    readonly property bool ambientVolumeLocked: root.store.settings.ambientMode === true
    readonly property string ambientVolumeHint: qsTr("Ajusta el volumen de Ambiente en Ajustes → Reproducción.")

    // A newly created StageMotion starts settled. Replay the same entry
    // journey when this previously unopened layer is first requested.
    function replayFirstEntry() { flight.replay(); }
    function finishDeparture() {
        if (!store.nowPlayingOpen && flight.running) flight.finish();
    }
    function dismissLyricsAssistant() {
        return tab === 0 && lyricsAssistant.dismiss();
    }
    property Item dockCover: null
    readonly property real arrival: flight.progress
    readonly property bool coverInFlight: dockCover !== null && !!track
                                          && (flight.running || (arrival > 0 && arrival < 1))
    readonly property real contentReveal: Math.min(1, Math.max(0, (arrival - 0.40) / 0.60))
    readonly property bool sceneOpen: visible && store.nowPlayingOpen === true && !!track
    readonly property bool blackStage: Theme.dark && store.settings.bloomIntensity !== "off"
                                       && (backdrop.isLava || backdrop.isRorschach)

    // Only the artwork crosses the window. The page itself never scales,
    // so a lyrics line retains its baseline and controls keep their bounds.
    StageMotion {
        id: flight
        objectName: "coverFlight"
        open: root.dockCover === null || root.store.nowPlayingOpen === true
        enabled: root.dockCover !== null && !!root.track && !root.store.settings.liteMode
                 && hero.contentY < hero.coverSize * 0.4
        enterMs: 425
        exitMs: 335
        curve: Easing.InOutCubic
    }

    // The cover can breathe into the controls' space after a quiet moment.
    // These are stable input regions: crossing the rest of the view, or
    // leaving a pointer-focused volume slider, does not pin the chrome.
    readonly property Item controlsFocus: {
        const focus = root.Window.window?.activeFocusItem ?? null;
        for (let ancestor = focus; ancestor && ancestor !== root; ancestor = ancestor.parent) {
            if (ancestor === controls || ancestor === meta || ancestor === stage) return focus;
        }
        return null;
    }
    property Item pointerFocus: null
    readonly property bool chromeHeld: coverHover.hovered || loveHover.hovered || reactionHover.hovered
                                        || (controlHover.hovered && controlHover.point.position.y >= controls.covered)
                                        || controlPress.active || seekControl.dragging || volumeControl.dragging
                                        || sleepMenu.visible || store.eqOpen || store.queueOpen || store.studioOpen
                                        || (controlsFocus !== null && controlsFocus !== pointerFocus)
    readonly property bool canRest: sceneOpen && dockCover !== null && !coverInFlight && Theme.motion
                                     && !store.settings.liteMode && hero.contentHeight <= hero.height + 1
    property bool resting: false
    onControlsFocusChanged: pointerFocus = controlPress.active || controlsFocus?.pointerFocus === true
                                            ? controlsFocus : null
    onRestingChanged: {
        // Pointer drags may take focus. Never leave arrow keys attached to a
        // slider that is about to disappear, or pin that slider open forever.
        if (resting && controlsFocus && controlsFocus === pointerFocus)
            root.forceActiveFocus(Qt.ShortcutFocusReason);
    }
    onChromeHeldChanged: if (chromeHeld) resting = false
    onCanRestChanged: if (!canRest && !coverInFlight) resting = false
    onVisibleChanged: if (!visible) resting = false
    Timer {
        id: restDelay
        interval: 1600
        running: root.canRest && !root.chromeHeld && !root.resting
        onTriggered: if (root.canRest && !root.chromeHeld) root.resting = true
    }
    StageMotion {
        id: quiet
        objectName: "coverRest"
        open: root.resting
        enterMs: 295
        exitMs: 210
        curve: Easing.InOutCubic
    }
    property int previousTab: 0
    property int tabDirection: 1
    onTabChanged: {
        tabDirection = tab > previousTab ? 1 : -1;
        previousTab = tab;
        paneMotion.replay();
    }
    StageMotion {
        id: paneMotion
        objectName: "nowTabArrival"
        enabled: root.sceneOpen && !root.coverInFlight
        enterMs: root.tab === 2 ? 245 : 185
    }

    readonly property var track: store.currentTrack
    readonly property string fullTrackTitle: track?.title || track?.fileName || ""
    readonly property var fullTrackArtists: {
        const input = track?.artists?.length ? track.artists : track?.albumArtists || [];
        const names = [];
        for (const raw of input) {
            const name = String(raw || "").trim();
            if (name && !names.some(other => creditKey(other) === creditKey(name))) names.push(name);
        }
        return names;
    }
    readonly property string displayTrackTitle: abbreviatedTitle(fullTrackTitle, fullTrackArtists)
    function creditKey(text) {
        return text.trim().toLowerCase().replace(/\s+/g, " ");
    }
    function abbreviatedTitle(title, credits) {
        // Strip only explicit, terminal feature credits already supplied as
        // structured credits. Never split artist names or rewrite metadata.
        const match = title.match(/\s+\((?:feat\.?|ft\.?|featuring)\s+([^()]+)\)\s*$/i)
                   || title.match(/\s+\[(?:feat\.?|ft\.?|featuring)\s+([^\[\]]+)\]\s*$/i);
        if (!match || !credits.length || !title.slice(0, match.index).trim()) return title;
        let rest = creditKey(match[1]);
        const candidates = credits.map(creditKey).sort((a, b) => b.length - a.length);
        for (let i = 0; i < candidates.length && rest; ++i) {
            const name = candidates.find(key => rest === key ||
                (rest.startsWith(key) && /^\s*(?:,|&|;)\s*|^\s+and\s+/i.test(rest.slice(key.length))));
            if (!name) return title;
            rest = rest.slice(name.length);
            if (!rest) return title.slice(0, match.index).replace(/\s+$/, "");
            rest = rest.replace(/^(?:\s*[,;&]\s*|\s+and\s+)/i, "");
        }
        return title;
    }
    // A queue advance is not another trip from the dock. The credit moves
    // with the direction of travel; only a different sleeve also tilts in.
    // Defer until the track, queue index and artwork are the same snapshot.
    readonly property string songKey: track ? (store.playbackInteractionKey || String(track.id)) : ""
    property string previousSong: ""
    property int lyricPreviewOffsetMs: 0
    property bool lyricLineOnly: false
    function adjustLyricPreview(delta) {
        lyricPreviewOffsetMs = Math.max(-2000, Math.min(2000, lyricPreviewOffsetMs + delta));
    }
    property string previousArt: ""
    property int previousIndex: -1
    property int songDirection: 1
    property bool changedArt: false
    function cueSong() {
        const nextArt = String(track?.artworkUrl || track?.artworkId || track?.albumKey
            || track?.path || "");
        const nextIndex = store.currentQueueIndex ?? -1;
        if (previousSong && songKey && songKey !== previousSong) {
            songDirection = nextIndex >= 0 && nextIndex < previousIndex ? -1 : 1;
            changedArt = nextArt !== previousArt;
            trackMotion.replay();
        }
        previousArt = nextArt;
        previousIndex = nextIndex;
        previousSong = songKey;
    }
    onSongKeyChanged: {
        lyricPreviewOffsetMs = 0;
        lyricLineOnly = false;
        selectedCredit = "";
        Qt.callLater(cueSong);
    }
    StageMotion {
        id: trackMotion
        objectName: "trackCue"
        enabled: root.sceneOpen && !root.coverInFlight && !root.store.studioOpen
        enterMs: root.changedArt ? 325 : 220
        readonly property real sleeveOffset: root.changedArt ? remaining : 0
    }
    // A queue description is free text, not a list of identities. Only the
    // indexed track has structured credits; never split a name on punctuation.
    function followArtistCredit(name) {
        if (typeof store.openArtistForTrack === "function") store.openArtistForTrack(store.currentTrack, name);
        else store.openArtist(name);
    }

    readonly property var artistCredits: {
        if (tab !== 2 || temporarySource || !(track?.id > 0) || !(track.artists?.length > 1)) return [];
        const indexed = store.tracks?.find(row => row.id === track.id);
        if (!indexed || indexed.sessionOnly || indexed.artists?.[0] !== track.artists[0]) return [];
        const names = [];
        for (const name of indexed.artists) {
            if (typeof name !== "string" || !name.trim()
                || names.some(other => other.toLowerCase() === name.toLowerCase())) continue;
            names.push(name);
        }
        return names;
    }
    property string selectedCredit: ""
    readonly property string artistName: selectedCredit && artistCredits.includes(selectedCredit)
                                         ? selectedCredit : track?.artists?.[0] || ""
    // The host projects this bit on queue entries even if the source was
    // uninstalled. Do not send this credit to a biography or image provider.
    readonly property bool temporarySource: track?.sessionOnly === true
    readonly property var artistInfo: !temporarySource && artistName.length > 0
                                      ? store.artistInfoFor(artistName) : null
    readonly property var upcoming: {
        const list = store.queue || [];
        const start = store.currentQueueIndex + 1;
        return start > 0 && start < list.length ? list.slice(start) : [];
    }

    function openArtistTab() {
        tab = 2;
        if (!temporarySource && artistName.length > 0) {
            store.loadArtistInfo(artistName, false);
        }
    }

    Item {
        anchors.fill: parent
        opacity: Math.min(1, root.arrival * 1.65)
        // Empty space in the full-screen layer must not trigger controls below it.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onWheel: event => event.accepted = true
        }
        Rectangle {
            anchors.fill: parent
            color: root.blackStage ? "black" : Theme.bg
        }

        // Palette ambient wash: gives both themes a colored base even before the
        // artwork loads or when the library has no covers.
        RadialWash {
            anchors.fill: parent
            visible: !root.blackStage && !root.store.settings.liteMode
            tintA: Theme.dark
                   ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b,
                             Theme.hasAmbientColor ? 0.55 : 0.24)
                   : Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b,
                             Theme.hasAmbientColor ? 0.75 : 0.35)
            tintB: Theme.dark
                   ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.hasAmbientColor ? 0.28 : 0.12)
                   : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.hasAmbientColor ? 0.22 : 0.10)
            tintC: Theme.dark ? "transparent" : Qt.rgba(1, 1, 1, 0.7)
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
            source: root.visible && !root.blackStage && !root.store.settings.liteMode ? root.coverSource : ""
            visible: !root.blackStage
            opacity: status === Image.Ready
                     ? (root.tab === 0 && lyricView.hasText && lyricView.motion && !lyricView.highContrast
                        ? (Theme.dark ? 0.86 : 0.72) : (Theme.dark ? 0.80 : 0.60)) : 0
            Behavior on opacity { NumberAnimation { duration: Theme.motion ? Theme.durSlow : 0 } }
            layer.enabled: source.toString().length > 0
            layer.effect: MultiEffect {
                blurEnabled: true; blur: 1; blurMax: 32
                saturation: Theme.dark ? 0.55 : 0.65; brightness: -0.04
            }
        }

        // 4.6.2 layered scrim: vertical wash plus edge vignette in both themes.
        Rectangle {
            visible: !root.blackStage
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: Theme.npScrimTop }
                GradientStop { position: 0.42; color: Theme.npScrimMid }
                GradientStop { position: 0.62; color: Theme.npScrimMid }
                GradientStop { position: 1.0; color: Theme.npScrimBot }
            }
        }
        Rectangle {
            visible: !root.blackStage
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
            id: backdrop
            anchors.fill: parent
            store: root.store
            intensity: 0.82
            displayedInkCover: isRorschach && root.sceneOpen && !root.coverInFlight && !root.track?.artworkId
                               ? cover.paletteImage : null
            inkReadingOrigin: root.tab === 0 && lyricView.visible && lyricView.hasText
                              ? Qt.vector2d((body.x + pane.x + lyricView.x) / Math.max(1, width),
                                            (body.y + pane.y + tabs.height) / Math.max(1, height))
                              : Qt.vector2d(-1, -1)
            lavaSleeve: isLava && !!root.track && root.coverSource !== ""
                ? Qt.vector4d((body.x + hero.x + heroInner.x + coverSeat.x + stage.x - hero.contentX) / Math.max(1, width),
                              (body.y + hero.y + heroInner.y + coverSeat.y - hero.contentY) / Math.max(1, height),
                              stage.width / Math.max(1, width), stage.height / Math.max(1, height))
                : Qt.vector4d(0, 0, 0, 0)
            synOn: root.visible
        }

    }

    readonly property color secondary: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
    readonly property string coverSource: typeof root.store.coverUrlForTrack === "function"
        ? root.store.coverUrlForTrack(root.track)
        : (root.track?.artworkId ? root.store.fileUrl(root.track.artworkId) : "")
    readonly property color detail: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.textSecondary
    readonly property string qualityLabel: {
        if (!track) return "";
        const playerState = root.store.player || ({});
        const name = track.fileName || "";
        const extension = name.lastIndexOf(".");
        const mime = playerState.streamMime || "";
        const sample = track.sampleRate || 0;
        const rate = track.bitRate || playerState.streamBitrate || 0;
        const audioSource = playerState.streamSource
            ? qsTr("Audio: %1").arg(playerState.streamSource) : "";
        const format = mime
            ? mime.split("/").pop().replace(/^x-/, "").toUpperCase()
            : (extension >= 0 ? name.slice(extension + 1).toUpperCase() : "");
        return [format,
                sample ? (sample / 1000).toFixed(sample % 1000 === 0 ? 0 : 1) + " kHz" : "",
                rate ? Math.round(rate) + " kbps" : "",
                root.pluginSourceName(track.path), audioSource].filter(Boolean).join(" · ");
    }

    function pluginSourceName(path) {
        if (!path || path.indexOf("plugin://") !== 0) return "";
        const id = path.slice(9).split("/")[0];
        const info = (root.store.plugins || []).find(p => p.manifest && p.manifest.id === id);
        return info && info.manifest.name ? info.manifest.name : id;
    }

    component ReactionButton: Button {
        id: button
        required property string label
        required property string identity
        required property bool selected
        required property color neutralInk
        property bool exclusion: false
        property string pressedIdentity: ""
        signal chosen(string expectedIdentity)

        width: 36
        height: 36
        padding: 0
        hoverEnabled: true
        focusPolicy: Qt.NoFocus
        activeFocusOnTab: false
        readonly property color ink: button.selected ? (button.exclusion ? Theme.accentInk : Theme.love) : button.neutralInk
        readonly property string hint: button.selected ? qsTr("Quitar: %1").arg(label) : label

        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.description: button.selected ? qsTr("Pulsa de nuevo para quitar esta reacción.")
                                                : qsTr("Solo en este dispositivo.")
        Accessible.checkable: true
        Accessible.checked: button.selected
        Accessible.onPressAction: if (enabled) button.chosen(identity)
        ToolTip.visible: hovered
        ToolTip.delay: 420
        ToolTip.text: hint

        onPressed: pressedIdentity = identity
        onClicked: chosen(pressedIdentity)
        background: Rectangle {
            radius: width / 2
            color: button.selected ? Theme.accentSoft
                 : button.hovered || button.down ? Theme.hover : "transparent"
        }
        contentItem: Item {
            Shape {
                width: 24
                height: 24
                anchors.centerIn: parent
                scale: 0.81
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: button.ink
                    fillColor: button.selected && !button.exclusion ? button.ink : "transparent"
                    strokeWidth: 1.8
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg {
                        path: button.exclusion
                            ? "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0 M8 12h8"
                            : "M12 20C10 19 4 15 4 10C4 5 9.75 3.6 12 7.6C14.25 3.6 20 5 20 10C20 15 14 19 12 20Z"
                    }
                }
            }
        }
    }

    component MetadataLink: Text {
        id: link
        property bool navigable: true
        property bool pointerFocus: false
        readonly property bool keyboardCue: activeFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) link.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        signal activated()
        elide: Text.ElideRight
        font.family: Theme.font
        font.underline: navigable && (hover.containsMouse || keyboardCue)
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
            font.family: Theme.font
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
        readonly property real gap: Math.max(32, gutter)
        readonly property real inset: Math.max(20, Math.min(40, root.width * 0.025))
        anchors.fill: parent
        anchors.topMargin: Math.max(46, Theme.titlebarHeight) + 4
        anchors.bottomMargin: 28
        anchors.leftMargin: gutter
        anchors.rightMargin: gutter

        Flickable {
            id: hero
            WheelFlow { view: hero }
            objectName: "nowHero"
            width: Math.max(0, (parent.width - body.gap) / 2.1)
            height: parent.height
            readonly property real coverSize: Math.max(128, Math.floor(Math.min(
                492, width - 28, height - 304, root.height * .47)))
            readonly property real restGain: Math.max(0, Math.min(width - 28 - coverSize, coverSize * .18, 68))
            contentWidth: width
            contentHeight: Math.max(height, heroInner.height + 16)
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            flickableDirection: Flickable.VerticalFlick
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            Column {
                id: heroInner
                anchors.horizontalCenter: parent.horizontalCenter
                y: Math.max(8, (hero.height - height) / 2)
                width: Math.min(hero.width, Math.max(288, hero.coverSize))
                spacing: 14

                Item {
                    id: coverSeat
                    width: parent.width
                    height: hero.coverSize + 12

                    Item {
                        objectName: "nowCoverHit"
                        width: hero.coverSize + hero.restGain
                        height: width + 5
                        anchors.horizontalCenter: parent.horizontalCenter
                        HoverHandler { id: coverHover; enabled: root.sceneOpen }
                    }

                    // Light spilled under the artwork, like 4.6.2's cover reflection.
                    RadialWash {
                        x: stage.x - stage.width * 0.08
                        y: stage.y + stage.height - stage.height * 0.08
                        width: stage.width * 1.16
                        height: stage.height * 0.3
                        visible: !!root.track && !root.blackStage && !root.store.settings.liteMode
                        opacity: root.contentReveal * (root.store.playing ? 1 : 0.55)
                        tintA: Theme.dark
                               ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, 0.42)
                               : Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, 0.30)
                        tintB: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.dark ? 0.22 : 0.14)
                        spotA: [0.5, 0.12, 0.52, 0.9]
                        spotB: [0.5, 0.08, 0.36, 0.7]
                    }

                    Item {
                        id: stage
                        objectName: "nowCover"
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: hero.coverSize
                        height: width
                        // Keep the pause scale independent of flight geometry.
                        StageMotion {
                            id: playback
                            open: root.store.playing
                            enabled: root.sceneOpen && !root.coverInFlight
                            enterMs: 330
                            exitMs: 250
                        }
                        transformOrigin: Item.Top
                        y: playback.remaining * 5 + 3 * quiet.progress
                        rotation: root.songDirection * trackMotion.sleeveOffset * 1.6
                        scale: (1 - .088 * playback.remaining) * (1 + quiet.progress * hero.restGain / width)
                               * (1 - .055 * trackMotion.sleeveOffset)
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                        Accessible.onPressAction: root.store.togglePlay()
                        Keys.onReturnPressed: root.store.togglePlay()
                        Keys.onSpacePressed: root.store.togglePlay()

                        // Reparent only this visual, not its hit area. This frees
                        // the actual artwork from the scroller's clip in transit;
                        // there is no snapshot, second texture, or per-frame decode.
                        Item {
                            id: sleeve
                            objectName: "coverSleeve"
                            parent: root.coverInFlight ? root : stage
                            z: root.coverInFlight ? 4 : 0
                            width: stage.width
                            height: width
                            transformOrigin: Item.TopLeft
                            readonly property rect travel: {
                                if (!root.coverInFlight) return Qt.rect(0, 0, width, width);
                                const start = root.dockCover;
                                const t = root.arrival;
                                const from = start.mapToItem(root, 0, 0, start.width, start.height);
                                const to = stage.mapToItem(root, 0, 0, stage.width, stage.height);
                                const side = from.width + (to.width - from.width) * t;
                                const arc = Math.min(32, Math.max(0, from.y - to.y) * 0.06);
                                return Qt.rect(from.x + (to.x - from.x) * t,
                                               from.y + (to.y - from.y) * t - Math.sin(Math.PI * t) * arc,
                                               side, side);
                            }
                            x: travel.x
                            y: travel.y
                            scale: travel.width / Math.max(1, width)

                            SoftShadow {
                                anchors.fill: parent
                                radius: 14
                                color: Theme.shadowColor
                                fillColor: Theme.elevated
                                blur: 0.8
                                verticalOffset: 22
                                blurMax: 32
                                opacity: root.contentReveal
                            }

                            Rectangle {
                                anchors.fill: parent
                                visible: !cover.visible
                                radius: 14
                                color: Theme.coverBg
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
                                anchors.fill: parent
                                visible: root.coverSource.length > 0
                                animateReveal: !root.coverInFlight && !trackMotion.running
                                radius: 14
                                masked: true
                                title: root.track ? root.track.title : ""
                                source: root.coverSource
                                scale: 1 + (Theme.motion && root.store.playing && root.visible && !(root.store.settings?.liteMode ?? false)
                                    ? 0.012 * Math.min(1, (root.store.meters?.low ?? 0) * 2) : 0)
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: 14
                                color: Qt.rgba(0, 0, 0, 0.56)
                                opacity: playback.remaining * root.contentReveal
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 62
                                    height: width
                                    radius: width / 2
                                    color: Theme.accent
                                    scale: root.store.playing ? 0.7 : 1
                                    Behavior on scale { NumberAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutBack } }
                                    PlayGlyph {
                                        anchors.centerIn: parent
                                        size: 28
                                        color: Theme.accentText
                                    }
                                }
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: 14
                                color: "transparent"
                                border.width: stage.activeFocus ? 2 : 0
                                border.color: stage.activeFocus ? Theme.focusRing : Theme.border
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
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            enabled: !root.coverInFlight
                            onClicked: root.store.togglePlay()
                        }
                    }
                }

                Item {
                    id: meta
                    z: 1
                    readonly property real descent: quiet.progress * (hero.restGain + 3)
                    opacity: root.contentReveal
                    transform: Translate {
                        y: meta.descent + 9 * (1 - root.contentReveal)
                    }
                    objectName: "nowMetadata"
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(parent.width, Math.max(210, hero.coverSize))
                    height: Math.max(80, details.implicitHeight)

                    Column {
                        id: details
                        transform: Translate { x: root.songDirection * 10 * trackMotion.remaining }
                        opacity: 1 - .23 * trackMotion.remaining
                        width: Math.max(0, parent.width)
                        spacing: 6
                        Text {
                            id: trackTitle
                            objectName: "nowTrackTitle"
                            width: Math.max(0, Math.min(parent.width, reactions.visible
                                ? meta.width - reactions.width - 16 : parent.width))
                            text: root.displayTrackTitle
                            Accessible.name: root.fullTrackTitle
                            HoverHandler { id: titleHover }
                            ToolTip.visible: titleHover.hovered && (truncated || root.fullTrackTitle !== text)
                            ToolTip.text: root.fullTrackTitle
                            textFormat: Text.PlainText
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: hero.width < 385 ? 23 : 29
                            font.letterSpacing: -0.36
                            font.weight: 600
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            lineHeightMode: Text.FixedHeight
                            lineHeight: hero.width < 385 ? 28 : 35
                            elide: Text.ElideRight
                        }

                        Flow {
                            id: artistRow
                            width: parent.width
                            spacing: 4
                            Row {
                                spacing: 2.5
                                width: 21
                                height: 20
                                Repeater {
                                    model: 3
                                    delegate: Rectangle {
                                        required property int index
                                        readonly property bool eqLive: root.store.playing && root.visible && Theme.motion && !(root.store.settings?.liteMode ?? false)
                                        width: 3
                                        height: 15
                                        radius: 1.5
                                        anchors.bottom: parent.bottom
                                        anchors.bottomMargin: 3
                                        color: Theme.vividAccent(Theme.accent, Theme.dark)
                                        opacity: root.store.playing ? 0.88 : 0.62
                                        transform: Scale {
                                            origin.y: 15
                                            yScale: !eqLive ? 0.27
                                                : Math.max(0.27, Math.min(1, 0.27 + (root.store.meters[["low", "mid", "high"][index]] || 0) * 1.46))
                                            Behavior on yScale {
                                                enabled: eqLive
                                                NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
                                            }
                                        }
                                    }
                                }
                            }
                            Repeater {
                                id: artists
                                model: root.fullTrackArtists.slice(0, root.fullTrackArtists.length > 2 ? 1 : 2)
                                delegate: MetadataLink {
                                    required property string modelData
                                    required property int index
                                    objectName: "nowArtist" + index
                                    navigable: !root.temporarySource
                                    width: Math.min(implicitWidth, artistRow.width * (root.fullTrackArtists.length > 1 ? 0.62 : 0.82))
                                    height: 20
                                    font.pixelSize: 15
                                    color: Theme.text
                                    opacity: 0.82
                                    text: modelData + (index + 1 < artists.count ? "," : "")
                                    onActivated: if (navigable) root.followArtistCredit(modelData)
                                }
                            }
                            GestureButton {
                                id: creditsButton
                                objectName: "nowMoreCredits"
                                property bool pointerFocus: false
                                readonly property bool keyboardCue: visualFocus && !pointerFocus
                                PointHandler { onActiveChanged: if (active) creditsButton.pointerFocus = true }
                                onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                                Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                                Keys.onShortcutOverride: event => {
                                    if (event.key === Qt.Key_Space && !creditsButton.pointerFocus) event.accepted = true;
                                }
                                visible: root.fullTrackArtists.length > artists.count
                                text: qsTr("+%1").arg(root.fullTrackArtists.length - artists.count)
                                width: 37
                                height: 20
                                padding: 0
                                textCue: false
                                background: Rectangle {
                                    radius: height / 2
                                    color: creditsButton.hovered ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.10) : "transparent"
                                    border.width: creditsButton.keyboardCue ? 2 : 0
                                    border.color: Theme.focusRing
                                }
                                contentItem: Text {
                                    text: creditsButton.text
                                    color: Theme.text
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    font.weight: 650
                                }
                                Accessible.name: qsTr("Créditos: %1").arg(root.fullTrackArtists.join(", "))
                                onClicked: creditsMenu.open()
                                Menu {
                                    id: creditsMenu
                                    y: creditsButton.height
                                    Repeater {
                                        model: root.fullTrackArtists
                                        delegate: MenuItem {
                                            required property string modelData
                                            text: modelData
                                            enabled: !root.temporarySource
                                            onTriggered: root.followArtistCredit(modelData)
                                        }
                                    }
                                }
                            }
                            Text {
                                visible: artists.count === 0
                                text: qsTr("Artista desconocido")
                                color: root.secondary
                                font.family: Theme.font
                                font.pixelSize: 15
                            }
                        }

                        Flow {
                            id: albumRow
                            width: parent.width
                            spacing: 14
                            MetadataLink {
                                objectName: "nowAlbum"
                                width: Math.min(implicitWidth, albumRow.width)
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
                                font.family: Theme.mono
                                font.features: ({ "tnum": 1 })
                                font.pixelSize: 13
                            }
                            Text {
                                objectName: "nowQuality"
                                width: Math.min(implicitWidth, albumRow.width)
                                visible: !!text
                                text: root.qualityLabel
                                textFormat: Text.PlainText
                                color: root.detail
                                font.family: Theme.font
                                font.pixelSize: 13
                                elide: Text.ElideRight
                            }
                        }
                        Text {
                            width: parent.width
                            visible: !!text
                            text: root.store.sleepRemainingSec > 0
                                  ? qsTr("Duerme en ") + root.store.formatTime(root.store.sleepRemainingSec * 1000)
                                  : (root.track?.moodLabel || "")
                            color: root.store.sleepRemainingSec > 0 ? Theme.warning : root.secondary
                            textFormat: Text.PlainText
                            font.family: Theme.font
                            font.pixelSize: 13
                            elide: Text.ElideRight
                        }
                    }
                    Item {
                        id: reactions
                        objectName: "nowTrackReactions"
                        width: (local ? love.width : likeButton.width) + (dislikeButton.visible ? dislikeButton.width : 0) + 8
                        height: likeButton.height + 4
                        x: Math.max(0, Math.min(parent.width - width,
                            trackTitle.lineCount > 1 ? parent.width : Math.ceil(trackTitle.contentWidth) + 14))
                        y: Math.max(0, (trackTitle.lineHeight - height) / 2)
                        readonly property bool local: (root.track?.id || 0) > 0 && root.sceneOpen
                        readonly property bool localPreference: local
                            && typeof root.store.isLocalTrackDisliked === "function"
                            && typeof root.store.setLocalTrackDisliked === "function"
                        readonly property bool localDisliked: localPreference && root.store.isLocalTrackDisliked(root.track)
                        readonly property var reference: root.track?.id === 0
                            && typeof root.store.pluginReferenceForPath === "function"
                            ? root.store.pluginReferenceForPath(root.track.path) : null
                        readonly property string identity: local ? ("local:" + root.track.path)
                            : reference && root.sceneOpen
                            && typeof root.store.canReactToPluginTrack === "function"
                            && root.store.canReactToPluginTrack(reference.pluginId)
                            ? root.track.path : ""
                        property string reaction: ""

                        visible: identity !== ""
                        enabled: visible && root.contentReveal > 0.5
                        HoverHandler { id: reactionHover; enabled: reactions.enabled }

                        onIdentityChanged: reaction = identity && reference
                            ? root.store.pluginTrackReaction(reference.pluginId, reference.remoteId) : ""

                        function choose(value, expectedIdentity) {
                            if (!enabled || expectedIdentity !== identity) return;
                            if (localPreference && value === "dislike") {
                                root.store.setLocalTrackDisliked(root.track, !localDisliked);
                                return;
                            }
                            if (!reference) return;
                            const { pluginId, remoteId } = reference;
                            const current = root.store.pluginTrackReaction(pluginId, remoteId);
                            if (expectedIdentity !== identity) return;
                            reaction = current;
                            if (!current) return;
                            const next = current === value ? "none" : value;
                            if (root.store.setPluginTrackReaction(pluginId, remoteId, next)
                                && expectedIdentity === identity)
                                reaction = next;
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: height / 2
                            color: Theme.glassInset
                            border.color: Theme.glassBorderStrong
                        }

                        IconButton {
                            id: love
                            HoverHandler { id: loveHover }
                            objectName: "nowLove"
                            visible: reactions.local
                            anchors.left: parent.left
                            anchors.leftMargin: 4
                            anchors.verticalCenter: parent.verticalCenter
                            focusOnClick: false
                            activeFocusOnTab: false
                            buttonSize: 36
                            iconSize: 22
                            icon: "heart"
                            circular: true
                            motion: "heart"
                            favoriteKey: root.track?.id > 0 ? String(root.track.id) : ""
                            filledIcon: !!root.track && root.track.love > 0
                            tooltip: filledIcon ? qsTr("Quitar de Me gusta") : qsTr("Me gusta")
                            baseColor: filledIcon ? Theme.love : root.secondary
                            onClicked: if (root.track) root.store.toggleLove(root.track)
                        }
                        ReactionButton {
                            id: likeButton
                            visible: !reactions.local
                            objectName: "nowPluginLike"
                            anchors.left: parent.left
                            anchors.leftMargin: 4
                            anchors.verticalCenter: parent.verticalCenter
                            identity: reactions.identity
                            neutralInk: root.secondary
                            label: qsTr("Me gusta")
                            selected: reactions.reaction === "like"
                            onChosen: key => reactions.choose("like", key)
                        }
                        ReactionButton {
                            id: dislikeButton
                            objectName: "nowPluginDislike"
                            anchors.right: parent.right
                            anchors.rightMargin: 4
                            anchors.verticalCenter: parent.verticalCenter
                            identity: reactions.identity
                            neutralInk: root.secondary
                            label: qsTr("No me gusta")
                            visible: !reactions.local || reactions.localPreference
                            selected: reactions.local ? reactions.localDisliked : reactions.reaction === "dislike"
                            exclusion: true
                            onChosen: key => reactions.choose("dislike", key)
                        }
                    }
                }

                Item {
                    id: controls
                    objectName: "nowControls"
                    width: Math.min(360, parent.width)
                    anchors.horizontalCenter: parent.horizontalCenter
                    height: 135
                    opacity: Math.max(0, 1 - quiet.progress * 1.75) * root.contentReveal
                    // As the sleeve expands, the credits can overlap the
                    // former transport. They must not become a hidden button.
                    readonly property real covered: Math.max(0, meta.descent - heroInner.spacing)
                    // Observe the transport itself. A transparent sibling
                    // above it blocks individual controls' hover delivery.
                    HoverHandler { id: controlHover; enabled: root.sceneOpen; blocking: false }
                    PointHandler {
                        id: controlPress
                        enabled: root.sceneOpen
                        onActiveChanged: if (active) root.pointerFocus = root.controlsFocus
                    }
                    // A first tap on hidden transport only reveals it. Keyboard
                    // focus remains available and wakes the same fixed region.
                    MouseArea {
                        z: 2
                        anchors.fill: parent
                        enabled: controls.opacity < .2 || pressed
                        preventStealing: true
                        onPressed: mouse => {
                            if (mouse.y >= controls.covered) root.resting = false;
                        }
                    }
                    readonly property real volume: root.store.player?.volume ?? 0.75
                    Row {
                        id: transport
                        objectName: "nowTransport"
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 14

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
                            objectName: "nowPlay"
                            width: 64
                            height: 64
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: root.store.playing ? qsTr("Pausa") : qsTr("Reproducir")
                            Accessible.onPressAction: root.store.togglePlay()
                            Keys.onReturnPressed: root.store.togglePlay()
                            Keys.onSpacePressed: root.store.togglePlay()
                            Rectangle {
                                scale: !Theme.motion ? 1 : playArea.pressed ? 0.9 : playArea.containsMouse ? 1.08 : 1
                                Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                anchors.fill: parent
                                radius: width / 2
                                color: Theme.accent
                                border.width: parent.activeFocus ? 3 : 0
                                border.color: Theme.accentText
                            }
                            PlayGlyph {
                                anchors.centerIn: parent
                                size: 31
                                hovered: playArea.containsMouse
                                pressed: playArea.pressed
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
                            icon: root.store.pluginNextPending ? "close" : "next"
                            objectName: "nowNext"
                            filledIcon: true
                            buttonSize: 44
                            iconSize: 30
                            tooltip: root.store.pluginNextPending ? qsTr("Cancelar preparación de la siguiente pista")
                                                               : qsTr("Siguiente")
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
                            font.family: Theme.mono
                            font.features: ({ "tnum": 1 })
                            font.pixelSize: 11
                        }
                        SeekBar {
                            id: seekControl
                            onDraggingChanged: if (dragging) root.pointerFocus = seekControl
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
                            playing: root.store.playing && controls.opacity > 0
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
                            font.family: Theme.mono
                            font.features: ({ "tnum": 1 })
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
                            motion: "timer"
                            buttonSize: 36
                            iconSize: 17
                            readonly property string sleepKind: root.store.sleepMode?.kind || "off"
                            tooltip: sleepKind === "minutes" ? qsTr("Temporizador · ")
                                                              + root.store.formatTime((root.store.sleepRemainingSec || 0) * 1000)
                                    : sleepKind === "end_of_track" ? qsTr("Parar al terminar la pista")
                                                                   : qsTr("Temporizador de sueño")
                            active: sleepKind !== "off"
                            timerMenuOpen: sleepMenu.opened
                            onClicked: sleepMenu.popup(timerButton, 0, -sleepMenu.height - 6)

                            Menu {
                                id: sleepMenu
                                objectName: "nowSleepMenu"
                                width: 200

                                component SleepChoice: GestureMenuItem {
                                    id: choice
                                    required property string mode
                                    property int minutes: 0
                                    readonly property bool selected: ((root.store.sleepMode?.kind || "off") === mode)
                                                                     && (mode !== "minutes" || root.store.sleepMode.minutes === minutes)
                                    checkable: true
                                    checked: selected
                                    onTriggered: {
                                        if (mode === "off") root.store.sleepOff();
                                        else if (mode === "end_of_track") root.store.sleepEndOfTrack();
                                        else root.store.sleepMinutes(minutes);
                                        // A checked Qt item toggles on click even when the same duration
                                        // was selected again. Show the canonical choice after dispatch.
                                        checked = Qt.binding(() => choice.selected);
                                        if (choice.selected) timerButton.confirmTimerChoice();
                                    }
                                }

                                SleepChoice { text: qsTr("Desactivar"); mode: "off" }
                                SleepChoice { text: qsTr("Al final de la pista"); mode: "end_of_track" }
                                MenuSeparator {}
                                SleepChoice { text: qsTr("15 minutos"); mode: "minutes"; minutes: 15 }
                                SleepChoice { text: qsTr("30 minutos"); mode: "minutes"; minutes: 30 }
                                SleepChoice { text: qsTr("45 minutos"); mode: "minutes"; minutes: 45 }
                                SleepChoice { text: qsTr("60 minutos"); mode: "minutes"; minutes: 60 }
                            }
                        }
                        IconButton {
                            objectName: "nowEq"
                            panelOpen: !!root.store.eqOpen
                            icon: "eq"
                            buttonSize: 36
                            iconSize: 17
                            tooltip: qsTr("Ecualizador")
                            active: root.store.settings.equalizer?.enabled === true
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
                            tooltip: active ? qsTr("Desactivar modo ambiente") + ". " + root.ambientVolumeHint
                                            : qsTr("Modo ambiente")
                            active: root.ambientVolumeLocked
                            onClicked: root.store.setAmbientMode(!active)
                        }
                        Item {
                            width: 128
                            height: 36
                            HoverHandler { id: lockedVolumeHover; enabled: root.ambientVolumeLocked }
                            ToolTip.visible: lockedVolumeHover.hovered
                            ToolTip.delay: 400
                            ToolTip.text: root.ambientVolumeHint
                            WheelHandler {
                                enabled: !root.ambientVolumeLocked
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
                                objectName: "nowMute"
                                enabled: !root.ambientVolumeLocked
                                Accessible.description: root.ambientVolumeLocked ? root.ambientVolumeHint : ""
                                icon: controls.volume <= 0 ? "volume-mute" : controls.volume < 0.5 ? "volume-low" : "volume"
                                buttonSize: 36
                                iconSize: 17
                                tooltip: controls.volume <= 0 ? qsTr("Activar sonido")
                                         : qsTr("Volumen %1 %").arg(Math.round(controls.volume * 100) || "<1")
                                onClicked: root.store.toggleMute()
                            }
                            SeekBar {
                                id: volumeControl
                                onDraggingChanged: if (dragging) root.pointerFocus = volumeControl
                                objectName: "nowVolume"
                                enabled: !root.ambientVolumeLocked
                                Accessible.description: root.ambientVolumeLocked ? root.ambientVolumeHint : ""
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
            }
        }

        Item {
            id: pane
            objectName: "nowPane"
            opacity: root.contentReveal
            transform: Translate { x: 17 * (1 - root.contentReveal) }
            anchors.left: hero.right
            anchors.leftMargin: body.gap + body.inset + 1
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom

            // One continuous stage; only the lyrics themselves use the feather mask.
            Row {
                id: tabs
                objectName: "nowPaneTabs"
                x: 13
                height: 34
                spacing: 2

                Repeater {
                    id: tabRepeater
                    model: [qsTr("Letra"), qsTr("Cola"), qsTr("Artista")]

                    delegate: GestureButton {
                        id: panelTab
                        required property int index
                        required property string modelData
                        objectName: "nowTab" + index
                        property bool pointerFocus: false
                        readonly property bool keyboardCue: visualFocus && !pointerFocus
                        PointHandler { onActiveChanged: if (active) panelTab.pointerFocus = true }
                        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                        Keys.onShortcutOverride: event => {
                            if (event.key === Qt.Key_Space && !panelTab.pointerFocus) event.accepted = true;
                        }
                        width: Math.max(48, label.implicitWidth + 18)
                        height: tabs.height
                        padding: 0
                        text: modelData
                        Accessible.role: Accessible.PageTab
                        Accessible.selected: root.tab === index
                        onClicked: {
                            if (index === 2) root.openArtistTab();
                            else root.tab = index;
                        }
                        background: Rectangle {
                            radius: 6
                            color: panelTab.hovered && root.tab !== panelTab.index ? Theme.hover : "transparent"
                            border.width: panelTab.keyboardCue ? 2 : 0
                            border.color: panelTab.keyboardCue ? Theme.focusRing : "transparent"
                        }
                        contentItem: Text {
                            id: label
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            text: panelTab.text
                            color: root.tab === panelTab.index || panelTab.hovered ? Theme.text : root.secondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: root.tab === panelTab.index ? 650 : 500
                            elide: Text.ElideRight
                        }
                    }
                }
            }

            Rectangle {
                id: tabUnderline
                objectName: "nowPaneIndicator"
                x: tabs.x
                y: tabs.y + tabs.height - height
                height: 3
                radius: 1.5
                color: Theme.vividAccent(Theme.accent, Theme.dark)
                readonly property Item activeTab: root.tab >= 0 && root.tab < tabRepeater.count
                                                  ? tabRepeater.itemAt(root.tab) : null
                width: activeTab ? Math.min(32, activeTab.width * 0.62) : 0
                visible: activeTab !== null
                transform: Translate {
                    x: tabUnderline.activeTab
                        ? tabUnderline.activeTab.x + (tabUnderline.activeTab.width - tabUnderline.width) / 2
                        : 0
                    Behavior on x { NumberAnimation { duration: Theme.motion ? 280 : 0; easing.type: Easing.OutCubic } }
                }
            }

            // Keep the workbench tools beside the tabs, not spread across
            // the verse. The only permanent right-edge action is contextual.
            Row {
                id: tools
                objectName: "nowPaneTools"
                anchors.left: tabs.right
                anchors.leftMargin: 8
                anchors.verticalCenter: tabs.verticalCenter
                spacing: 3

                Rectangle {
                    width: 1
                    height: 16
                    anchors.verticalCenter: parent.verticalCenter
                    color: Theme.borderStrong
                }

                IconButton {
                    id: nowFloat
                    objectName: "nowFloat"
                    panelOpen: root.store.floatingOpen === true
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
                    id: lyricsInfo
                    objectName: "lyricsMetadataTrigger"
                    icon: "info"
                    tooltip: qsTr("Origen de la letra")
                    buttonSize: 31
                    iconSize: 15
                    visible: root.tab === 0 && lyricView.sourceLabel.length > 0
                    panelOpen: lyricsMetadata.opened
                    Accessible.description: lyricView.sourceLabel
                    onClicked: lyricsMetadata.visible ? lyricsMetadata.close() : lyricsMetadata.open()
                    onVisibleChanged: if (!visible && lyricsMetadata.visible) lyricsMetadata.close()

                    Popup {
                        id: lyricsMetadata
                        readonly property string trackKey: root.store.playbackInteractionKey
                        onTrackKeyChanged: if (visible) close()
                        objectName: "lyricsMetadataPanel"
                        x: 0
                        y: lyricsInfo.height + 6
                        width: 250
                        margins: 8
                        padding: 12
                        popupType: Popup.Item
                        focus: true
                        closePolicy: Popup.CloseOnPressOutside | Popup.CloseOnEscape
                        onClosed: if (lyricsInfo.visible) lyricsInfo.forceActiveFocus(Qt.PopupFocusReason)
                        background: Rectangle {
                            radius: 9
                            color: Theme.elevated
                            border.color: Theme.borderStrong
                        }
                        contentItem: Column {
                            spacing: 10

                            Text {
                                objectName: "lyricsMetadataSource"
                                width: parent.width
                                text: lyricView.sourceLabel + (root.store.lyricsData?.footer
                                       ? "\n" + root.store.lyricsData.footer : "")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.Wrap
                                textFormat: Text.PlainText
                                Accessible.role: Accessible.StaticText
                                Accessible.name: text
                            }

                            Text {
                                objectName: "lyricsMetadataCoverage"
                                width: parent.width
                                visible: lyricView.anchorCoverageLabel.length > 0
                                text: qsTr("%1. No mide la precisión.").arg(lyricView.anchorCoverageLabel)
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.Wrap
                                textFormat: Text.PlainText
                                Accessible.role: Accessible.StaticText
                                Accessible.name: text
                            }

                            GestureButton {
                                objectName: "lyricsLineReadingToggle"
                                width: parent.width
                                height: 34
                                visible: lyricView.synced
                                         && (root.lyricLineOnly || lyricView.wordsByLine.some(words => words.length > 0))
                                text: root.lyricLineOnly ? qsTr("Volver a resaltar palabras") : qsTr("Leer por línea")
                                Accessible.description: qsTr("Solo cambia la lectura durante esta reproducción. No edita la letra.")
                                onClicked: root.lyricLineOnly = !root.lyricLineOnly
                            }

                            Column {
                                width: parent.width
                                visible: lyricView.synced
                                spacing: 6

                                Text {
                                    text: qsTr("Desfase de escucha")
                                    color: Theme.text
                                    font.family: Theme.font
                                    font.weight: 650
                                    font.pixelSize: 13
                                    Accessible.role: Accessible.StaticText
                                    Accessible.name: text
                                }
                                Row {
                                    width: parent.width
                                    spacing: 4
                                    Repeater {
                                        model: [-50, 0, 50]
                                        delegate: GestureButton {
                                            id: shiftBtn
                                            required property int modelData
                                            objectName: "lyricPreviewShift" + modelData
                                            property bool pointerFocus: false
                                            readonly property bool keyboardCue: visualFocus && !pointerFocus
                                            PointHandler { onActiveChanged: if (active) shiftBtn.pointerFocus = true }
                                            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                                            Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                                            Keys.onShortcutOverride: event => {
                                                if (event.key === Qt.Key_Space && !shiftBtn.pointerFocus) event.accepted = true;
                                            }
                                            readonly property int shift: root.lyricPreviewOffsetMs
                                            width: (parent.width - 8) / 3
                                            height: 32
                                            text: modelData === 0
                                                  ? qsTr("%1 ms").arg(shift > 0 ? "+" + shift : shift)
                                                  : modelData < 0 ? qsTr("−50 ms") : qsTr("+50 ms")
                                            font.family: Theme.mono
                                            font.features: ({ "tnum": 1 })
                                            transform: Translate {
                                                x: Theme.motion && shiftBtn.hovered && shiftBtn.enabled
                                                    ? (shiftBtn.modelData < 0 ? -2 : shiftBtn.modelData > 0 ? 2 : 0) : 0
                                                Behavior on x { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
                                            }
                                            Accessible.name: modelData === 0
                                                             ? qsTr("Restablecer el desfase de la letra (%1)").arg(text)
                                                             : modelData < 0 ? qsTr("Retrasar la letra 50 milisegundos")
                                                                             : qsTr("Adelantar la letra 50 milisegundos")
                                            enabled: modelData === 0 ? shift !== 0
                                                    : modelData < 0 ? shift > -2000 : shift < 2000
                                            onClicked: {
                                                if (modelData === 0) root.lyricPreviewOffsetMs = 0;
                                                else root.adjustLyricPreview(modelData);
                                            }
                                        }
                                    }
                                }
                                Text {
                                    width: parent.width
                                    text: qsTr("Solo en esta reproducción. No cambia la letra guardada.")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    wrapMode: Text.Wrap
                                    Accessible.role: Accessible.StaticText
                                    Accessible.name: text
                                }
                            }
                        }
                    }
                }
            }

            IconButton {
                visible: root.tab === 1
                objectName: "nowFullQueue"
                panelOpen: root.store.queueOpen
                anchors.right: parent.right
                anchors.rightMargin: 15
                anchors.verticalCenter: tabs.verticalCenter
                icon: "queue"
                motion: "queue"
                buttonSize: 30
                iconSize: 17
                tooltip: qsTr("Abrir cola completa")
                onClicked: {
                    root.store.eqOpen = false;
                    root.store.queueOpen = true;
                }
            }

            LyricsAssistant {
                id: lyricsAssistant
                z: 3
                objectName: "nowLyricsAssistant"
                anchors.right: pane.right
                anchors.rightMargin: 15
                anchors.verticalCenter: tabs.verticalCenter
                availableWidth: pane.width - tools.x - tools.width - anchors.rightMargin - 8
                clearanceBelow: lyricsTab.y + lyricView.y + lyricView.focusBand - height - 13
                visible: root.tab === 0 && available
                sceneOpen: root.sceneOpen && root.tab === 0
                store: root.store
                hasReference: lyricView.hasText
            }

            // Feedback is anchored to the header, never participates in the
            // position or size of the focal verse, even while a model loads.
            Item {
                id: lyricsTab
                visible: root.tab === 0
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.bottom: parent.bottom

                Text {
                    anchors.left: parent.left
                    anchors.leftMargin: 24
                    anchors.top: parent.top
                    anchors.topMargin: 11
                    visible: lyricView.manualScrollPaused
                    text: qsTr("Desplazamiento automático en pausa")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    Accessible.role: Accessible.StaticText
                }

                SyncedLyrics {
                    id: lyricView
                    objectName: "nowLyrics"
                    transform: Translate { y: paneMotion.remaining * 8 }
                    listeningLayout: true
                    showSourceBadge: false
                    retainViewport: root.sceneOpen
                    visible: !!root.track && (!root.store.lyricsAligning || hasText || lyricsAssistant.generationRequested)
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.topMargin: 46
                    anchors.bottom: parent.bottom
                    trackKey: root.track ? root.store.playbackInteractionKey : ""
                    lyrics: root.track ? root.store.lyricsData : null
                    loading: root.store.lyricsLoading
                    positionMs: root.store.positionMs
                    seekRevision: root.store.seekRevision || 0
                    previewOffsetMs: root.lyricPreviewOffsetMs
                    lineOnly: root.lyricLineOnly
                    playing: root.store.playing && !root.store.studioOpen
                    heuristic: root.store.settings.karaokeHeuristic !== false
                    refreshAvailable: !root.store.lyricsAligning && lyricsAssistant.searchLabel.length > 0
                    emptyActions: Component {
                        Column {
                            visible: !!lyricsAssistant.generationState
                            spacing: 8
                            Text {
                                objectName: "nowGenerationHint"
                                width: parent.width
                                text: lyricsAssistant.generationHint
                                visible: !!text
                                color: lyricsAssistant.generationState.endsWith("-error") ? Theme.warning : Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 13
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                horizontalAlignment: Text.AlignHCenter
                            }
                            ActionButton {
                                objectName: "nowGenerationAction"
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: lyricsAssistant.generationAction
                                visible: !!text
                                icon: lyricsAssistant.generationState === "ready" ? "sparkle" : ""
                                primary: !["running", "installing"].includes(lyricsAssistant.generationState)
                                small: true
                                onClicked: lyricsAssistant.runGenerationAction()
                            }
                            Text {
                                objectName: "nowGenerationModel"
                                width: parent.width
                                text: lyricsAssistant.generationModel
                                visible: !!text
                                Accessible.name: text
                                Accessible.description: ToolTip.text
                                ToolTip.visible: modelLabelHover.hovered && lyricsAssistant.voiceModelBytes > 0
                                ToolTip.text: lyricsAssistant.voiceModelBytes > 0
                                    ? qsTr("Archivo del modelo: %1 bytes.").arg(
                                        lyricsAssistant.voiceModelBytes.toLocaleString(Qt.locale(), "f", 0))
                                    : ""
                                HoverHandler { id: modelLabelHover }
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                horizontalAlignment: Text.AlignHCenter
                            }
                            MetadataLink {
                                objectName: "nowGenerationModels"
                                anchors.horizontalCenter: parent.horizontalCenter
                                visible: !["", "no-audio", "checking", "running", "discarded", "installing"].includes(lyricsAssistant.generationState)
                                text: qsTr("Modelos y ajustes")
                                color: Theme.textSecondary
                                font.pixelSize: 12
                                height: 26
                                verticalAlignment: Text.AlignVCenter
                                onActivated: root.store.go("lyrics")
                            }
                        }
                    }
                    refreshLabel: lyricsAssistant.searchLabel
                    emptyText: root.store.lyricsAligning && lyricsAssistant.generationRequested
                        ? qsTr("Generación de letra") : (lyricsAssistant.fetchError || lyricsAssistant.missingHint)
                    onSeekRequested: function(ms) {
                        const target = Math.max(0, ms - root.lyricPreviewOffsetMs);
                        const duration = root.store.durationMs;
                        root.store.seekTo(duration > 0 ? Math.min(duration, target) : target);
                    }
                    onRefreshRequested: lyricsAssistant.runAction("search")
                }
            }

            // Upcoming queue
            ListView {
                id: upcomingList
                transform: Translate { x: root.tabDirection * paneMotion.remaining * 14 }
                opacity: 1 - .28 * paneMotion.remaining
                visible: root.tab === 1
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: tabs.bottom
                anchors.topMargin: 12
                anchors.bottom: parent.bottom
                clip: true
                model: root.upcoming
                spacing: 2
                boundsBehavior: Flickable.StopAtBounds

                delegate: Rectangle {
                    required property int index
                    required property var modelData
                    width: upcomingList.width
                    height: 50
                    radius: Theme.radiusSm
                    color: rowHover.hovered ? Theme.hover : "transparent"

                    CoverArt {
                        x: 4
                        width: 34
                        height: 34
                        anchors.verticalCenter: parent.verticalCenter
                        radius: Theme.radiusSm
                        title: modelData.title || ""
                         source: typeof root.store.coverUrlForTrack === "function"
                             ? root.store.coverUrlForTrack(modelData)
                             : (modelData.artworkId ? root.store.fileUrl(modelData.artworkId) : "")
                    }

                    Text {
                        x: 50
                        width: parent.width - 50 - 150
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.title || ""
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        width: 140
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignRight
                        text: modelData.artist || ""
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.store.playQueueIndex(root.store.currentQueueIndex + 1 + index)
                    }

                    HoverHandler { id: rowHover }
                }

                Column {
                    anchors.centerIn: parent
                    width: 300
                    spacing: 6
                    visible: root.upcoming.length === 0

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: qsTr("No hay más pistas en la cola.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                    }
                }
            }

            // Artist
            Flickable {
                id: artistTab
                objectName: "nowArtistPane"
                transform: Translate { y: paneMotion.remaining * 15 }
                opacity: 1 - .32 * paneMotion.remaining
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
                flickableDirection: Flickable.VerticalFlick
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                WheelFlow { view: artistTab }

                Column {
                    id: artistColumn
                    width: Math.max(1, artistTab.width - 16)
                    ArtistProfile {
                        width: parent.width
                        viewport: artistTab
                        store: root.store
                        nowPlaying: true
                        artist: root.artistName
                        credits: root.artistCredits
                        onInspectCredit: name => {
                            if (root.temporarySource || !root.artistCredits.includes(name)
                                || root.artistName === name) return;
                            root.selectedCredit = name;
                            root.store.loadArtistInfo(name, false);
                        }
                        restricted: root.temporarySource
                        info: root.artistInfo
                        onChoose: name => root.followArtistCredit(name)
                        onArtistChanged: artistTab.contentY = artistTab.originY
                    }

                    Flow {
                        width: parent.width
                        spacing: 8
                        visible: root.store.canExploreCurrentPlugin === true
                        ActionButton {
                            text: qsTr("Radio de esta pista")
                            icon: "radio"
                            small: true
                            onClicked: root.store.openPluginRadioFromCurrentTrack()
                        }
                        ActionButton {
                            text: qsTr("Contenido relacionado")
                            icon: "search"
                            small: true
                            onClicked: root.store.openPluginRelatedFromCurrentTrack()
                        }
                        ActionButton {
                            visible: root.artistName.length > 0
                            text: qsTr("Buscar artista en el plugin")
                            icon: "search"
                            small: true
                            onClicked: root.store.openPluginArtistSearchForCurrentTrack()
                        }
                    }

                }
            }
        }
    }
}
