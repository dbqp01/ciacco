pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    property real windowWidth: width + Theme.sidebarWidth
    readonly property color hairline: Theme.dark ? Qt.rgba(1, 1, 1, 0.065) : Qt.rgba(0, 0, 0, 0.08)
    readonly property color heroAccent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property bool audioLive: !!store.currentTrack && store.playing && visible && Theme.motion && !(store.settings?.liteMode ?? false)
    readonly property real bassEnergy: audioLive
        ? Math.max(0, Math.min(1, (store.meters?.low ?? store.meters?.level ?? 0) * 2.2))
        : 0
    readonly property var recent: store.recentTracks.length ? store.recentTracks : store.recentlyAdded
    readonly property var lead: store.currentTrack || recent[0] || null
    readonly property string leadArtwork: typeof store.coverUrlForTrack === "function"
        ? store.coverUrlForTrack(lead) : lead?.artworkId ? store.fileUrl(lead.artworkId) : ""
    readonly property var leadArtists: lead && lead.artists?.length ? lead.artists : (lead?.albumArtists || [])

    // Same compact labels as the WebView shelves, not the full library row.
    function compactTitle(track) {
        const raw = (track?.title || track?.fileName || "").trim();
        if (!raw) return qsTr("Sin título");
        const clean = raw.replace(/\s*[(\[]\s*(?:feat\.?|ft\.?|with|featuring|remaster(?:ed)?|deluxe|bonus|explicit|radio edit|version)[^)\]]*[)\]]/gi, "")
                         .replace(/\s+(?:feat\.?|ft\.?)\s+.+$/i, "").trim() || raw;
        return clean.length > 38 ? clean.slice(0, 37).trim() + "…" : clean;
    }

    function artistLabel(track, compact) {
        const list = track?.artists?.length ? track.artists : (track?.albumArtists || []);
        if (!list.length) return qsTr("Artista desconocido");
        if (!compact) return list.join(", ");
        const names = list.join(", ").split(/\s*(?:,|&|;|\bfeat\.?|\bft\.?|\bx\b)\s*/i)
                          .map(s => s.trim()).filter(Boolean);
        if (names.length <= 1) return names[0] || qsTr("Artista desconocido");
        if (names.length === 2 && names[0].length + names[1].length <= 28) return names.join(", ");
        return names[0] + qsTr(" · +%1 más").arg(names.length - 1);
    }

    function openSearch(host) {
        // Main restores keyboard focus on Escape; embedded views may not own a sidebar.
        if (host && typeof host.focusSearch === "function") host.focusSearch();
        else store.openSearch();
    }

    function playLead() {
        if (store.currentTrack) store.togglePlay();
        else if (recent.length) store.playTracksList(recent, 0);
    }

    function showArtists() {
        store.selectedArtist = "";
        store.go("artists");
    }

    // Keep the original collection destinations, including when returning
    // from a drilled-down album, playlist or artist.
    component MetricBlock: GestureButton {
        id: metric
        required property string value
        required property string label
        property bool first: false
        property bool pointerFocus: false
        readonly property bool keyboardCue: visualFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) metric.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !metric.pointerFocus) event.accepted = true;
        }
        hoverEnabled: enabled
        focusPolicy: enabled ? Qt.StrongFocus : Qt.NoFocus
        padding: 0
        width: labels.implicitWidth + (first ? 18 : 37)
        height: 44
        Accessible.role: enabled ? Accessible.Button : Accessible.StaticText
        Accessible.name: value + " " + label
        Keys.onReturnPressed: if (enabled) clicked()
        background: Rectangle {
            radius: Theme.radiusSm
            color: metric.hovered && metric.enabled ? Theme.hover : "transparent"
            border.width: metric.keyboardCue ? 2 : 0
            border.color: metric.keyboardCue ? Theme.focusRing : "transparent"
            Rectangle {
                width: 1
                height: parent.height
                visible: !metric.first
                color: root.hairline
            }
        }
        contentItem: Item {
            transform: Translate {
                y: Theme.motion && metric.enabled && (metric.hovered || metric.keyboardCue) ? -2 : 0
                Behavior on y {
                    NumberAnimation {
                        duration: Theme.durMed
                        easing.type: Easing.OutBack
                        easing.overshoot: 1.35
                    }
                }
            }
            Column {
                id: labels
                x: metric.first ? 0 : 19
                spacing: 2
                Text {
                    height: 27
                    text: metric.value
                    color: metric.enabled ? Theme.text : Theme.textSecondary
                    font.family: Theme.editorial
                    font.features: ({ "tnum": 1 })
                    font.pixelSize: 27
                    font.letterSpacing: -0.54
                    verticalAlignment: Text.AlignVCenter
                    transform: Translate {
                        y: Theme.motion && metric.enabled && metric.hovered ? -1 : 0
                        Behavior on y {
                            NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                        }
                    }
                }
                Text {
                    height: 15
                    text: metric.label.toUpperCase()
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }

    component LibraryFilterChip: GestureButton {
        id: chip
        required property string captionText
        property bool selected: false
        property bool pointerFocus: false
        readonly property bool keyboardCue: visualFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) chip.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !chip.pointerFocus) event.accepted = true;
        }
        width: caption.implicitWidth + 24
        height: 30
        padding: 0
        textCue: false
        hoverEnabled: true
        Accessible.role: Accessible.Button
        Accessible.name: captionText
        Accessible.selected: selected
        Keys.onReturnPressed: clicked()
        scale: !Theme.motion ? 1 : chip.down ? 0.95 : chip.selected ? 1.03 : chip.hovered ? 1.02 : 1
        Behavior on scale {
            NumberAnimation {
                duration: Theme.durMed
                easing.type: Easing.OutBack
                easing.overshoot: 1.45
            }
        }
        background: Rectangle {
            radius: Theme.radiusMd
            color: chip.selected ? Theme.accentSoft
                : chip.hovered ? Theme.hover : Theme.glassCard
            border.width: chip.keyboardCue ? 2 : 1
            border.color: chip.keyboardCue ? Theme.focusRing
                : chip.selected ? Theme.accentRing : Theme.glassBorder
        }
        contentItem: Text {
            id: caption
            text: chip.captionText
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.family: Theme.font
            font.pixelSize: 12
            font.weight: chip.selected ? 650 : 500
            color: chip.selected ? Theme.accentInk : Theme.text
            elide: Text.ElideRight
        }
    }

    component LeadButton: GestureButton {
        id: button
        required property string glyph
        property string caption: ""
        property bool filled: false
        property bool primary: false
        property bool pointerFocus: false
        readonly property bool keyboardCue: visualFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) button.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !button.pointerFocus) event.accepted = true;
        }
        readonly property bool loved: glyph === "heart" && filled && !caption
        readonly property color ink: primary ? Theme.readableInk(root.heroAccent) : loved ? Theme.love : Theme.text
        padding: 0
        hoverEnabled: true
        height: 48
        width: caption ? content.implicitWidth + 34 : primary ? 48 : 40
        Accessible.name: text
        Keys.onReturnPressed: if (enabled) clicked()
        textCue: false
        scale: !Theme.motion ? 1 : button.down ? 0.94 : (button.hovered || button.keyboardCue) ? (button.primary ? 1.05 : 1.03) : 1
        Behavior on scale {
            NumberAnimation {
                duration: button.down ? Theme.durPress : Theme.durMed
                easing.type: button.down ? Easing.OutQuad : Easing.OutBack
                easing.overshoot: 1.5
            }
        }
        transform: Translate {
            y: !Theme.motion ? 0 : button.down ? 0.5 : (button.hovered || button.keyboardCue) ? -2.5 : 0
            Behavior on y {
                NumberAnimation {
                    duration: button.down ? Theme.durPress : Theme.durMed
                    easing.type: button.down ? Easing.OutQuad : Easing.OutBack
                    easing.overshoot: 1.45
                }
            }
        }
        background: Item {
            Rectangle {
                anchors.centerIn: parent
                width: parent.width
                height: button.primary ? 48 : 40
                radius: Theme.radiusSm
                color: button.primary ? root.heroAccent : button.hovered ? Theme.hover
                     : Theme.dark ? Qt.rgba(0, 0, 0, 0.3) : Qt.rgba(1, 1, 1, 0.72)
                border.width: button.keyboardCue ? 2 : button.primary ? 0 : 1
                border.color: button.keyboardCue ? Theme.focusRing : button.loved ? Theme.love
                            : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.15)
            }
        }
        contentItem: Item {
            Row {
                id: content
                anchors.centerIn: parent
                spacing: 8
                AppIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    width: button.caption ? 15 : 18
                    height: width
                    name: button.glyph
                    gesture: button.gesture
                    filled: button.filled
                    color: button.ink
                }
                Text {
                    visible: button.caption.length > 0
                    anchors.verticalCenter: parent.verticalCenter
                    text: button.caption
                    font.family: Theme.font
                    font.features: ({ "tnum": 1 })
                    font.pixelSize: 14
                    font.weight: 600
                    color: button.ink
                }
            }
        }
        ToolTip.visible: hovered && !caption
        ToolTip.text: text
        ToolTip.delay: 520
    }

    component LeadLink: Text {
        id: link
        property bool pointerFocus: false
        readonly property bool keyboardCue: activeFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) link.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Space && pointerFocus) {
                event.accepted = false;
                return;
            }
            pointerFocus = false;
            event.accepted = false;
        }
        ButtonGesture {
            id: captionGesture
            anchors.fill: parent
            cue: true
            hovered: hover.containsMouse
            held: hover.pressed
        }
        onActivated: captionGesture.activate()
        signal activated()
        height: 23
        textFormat: Text.PlainText
        elide: Text.ElideRight
        font.family: Theme.font
        font.pixelSize: 16
        font.underline: enabled && (hover.containsMouse || keyboardCue)
        color: keyboardCue || hover.containsMouse ? Theme.text : Theme.textSecondary
        verticalAlignment: Text.AlignVCenter
        activeFocusOnTab: enabled
        Accessible.role: enabled ? Accessible.Link : Accessible.StaticText
        Accessible.name: text
        Accessible.onPressAction: if (enabled) activated()
        Keys.onReturnPressed: if (enabled) activated()
        Keys.onSpacePressed: if (enabled && !pointerFocus) activated()
        MouseArea {
            id: hover
            anchors.fill: parent
            enabled: link.enabled
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: link.activated()
        }
    }

    readonly property bool empty: store.trackCount === 0
    readonly property var libraryProviders: typeof store.unifiedLibraryProviders === "function"
        ? store.unifiedLibraryProviders() : []
    readonly property bool unifiedLibrary: (store.streamingSources || []).length > 0
        || libraryProviders.length > 1
    readonly property var libraryProviderChoices: unifiedLibrary
        ? [{ id: "", name: qsTr("Todo"), lossless: false }].concat(libraryProviders) : []
    property string libraryFilter: ""
    readonly property bool showLocalCollections: !root.libraryFilter || root.libraryFilter === "local"
    readonly property string pluginHomeSourceId: (root.store && root.store.pluginHomeSourceId) || ""
    readonly property var homePluginIds: typeof store.pluginHomeFor === "function"
        ? (store.homeSources || []).map(source => source.id) : pluginHomeSourceId ? [""] : []
    readonly property bool showPluginHome: homePluginIds.length > 0
    readonly property bool showRemoteHome: showPluginHome && root.libraryFilter !== "local"
    readonly property var installedPlugins: store.plugins || []
    readonly property bool hasActivePlugin: installedPlugins.some(plugin => plugin && plugin.enabled === true)
    readonly property bool pluginNudgeSupported: typeof store.setSetting === "function"
    readonly property double pluginNudgeIntervalMs: 7 * 24 * 60 * 60 * 1000
    property bool pluginNudgeVisible: false

    function refreshPluginNudge() {
        if (!pluginNudgeSupported || hasActivePlugin || root.store.onboardingOpen === true
                || (root.empty && !root.showPluginHome)) {
            pluginNudgeVisible = false;
            return;
        }
        if (pluginNudgeVisible) return;
        const now = Date.now();
        const last = Number(root.store.settings?.pluginNudgeLastShownMs || 0);
        if (last > 0 && now - last < pluginNudgeIntervalMs) {
            pluginNudgeVisible = false;
            return;
        }
        if (root.store.setSetting("pluginNudgeLastShownMs", now) === false) {
            pluginNudgeVisible = false;
            return;
        }
        pluginNudgeVisible = true;
    }

    function dismissPluginNudge() {
        pluginNudgeVisible = false;
        if (pluginNudgeSupported)
            root.store.setSetting("pluginNudgeLastShownMs", Date.now());
    }

    function openPlugins() {
        pluginNudgeVisible = false;
        root.store.go("sources");
    }

    onEmptyChanged: {
        if (scroller) scroller.contentY = 0;
        refreshPluginNudge();
    }
    onHasActivePluginChanged: refreshPluginNudge()
    onVisibleChanged: if (visible) {
        Qt.callLater(refreshPluginNudge);
        Qt.callLater(resumeSource);
    }
    Component.onCompleted: {
        Qt.callLater(refreshPluginNudge);
        Qt.callLater(resumeSource);
    }
    onLibraryProvidersChanged: {
        if (root.libraryFilter
                && !root.libraryProviders.some(provider => provider.id === root.libraryFilter))
            root.libraryFilter = "";
    }

    Connections {
        target: root.store && root.store.onboardingOpen !== undefined ? root.store : null
        function onOnboardingOpenChanged() {
            if (!root.store.onboardingOpen) Qt.callLater(root.refreshPluginNudge);
        }
    }

    // Main loads a fresh page after closing Search. Return to the exact shelf
    // once, without persisting coordinates or URLs in the user's settings.
    function resumeSource() {
        if (!visible || !store?.pluginHomeBookmark) return;
        const location = store.pluginHomeBookmark;
        if (!root.homePluginIds.includes(location.pluginId)) {
            store.pluginHomeBookmark = null;
            return;
        }
        const feed = unifiedHomeFeed;
        if (!feed) return; // Repeater will try again when the source view exists.
        const restoreY = function () {
            // The Repeater height is not always final at Loader completion.
            // Lay out inner columns before clamping the saved outer offset.
            feed.forceLayout();
            shelves.forceLayout();
            pageColumn.forceLayout();
            scroller.contentY = Math.max(0, Math.min(location.y || 0, scroller.contentHeight - scroller.height));
        };
        store.pluginHomeBookmark = null;
        scroller.cancelFlick();
        restoreY();
        feed.restore(location);
        Qt.callLater(function () {
            if (root.visible && !scroller.moving) restoreY();
        });
    }
    Flickable {
        id: scroller
        objectName: "homeScroll"
        anchors.fill: parent
        contentWidth: width
        contentHeight: pageColumn.y + pageColumn.height + (root.empty ? 40 : 24)
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: pageColumn
            x: (parent.width - width) / 2
            y: 12
            width: Math.max(0, Math.min(1360, parent.width - 64))
            spacing: 24

            // Home owns the 4.6.2 masthead below the native draggable strip.
            Item {
                id: masthead
                objectName: "homeMasthead"
                width: parent.width
                readonly property int utilityWidth: compactActions.visible ? compactActions.width + 16 : 0
                height: Math.max(heading.height, metrics.visible ? metrics.height : 0,
                                 compactActions.visible ? compactActions.height : 0) + 19
                Column {
                    id: heading
                    width: Math.max(0, parent.width - masthead.utilityWidth
                                    - (metrics.visible ? metrics.width + 32 : 0))
                    spacing: 6
                    Text {
                        text: qsTr("Ciacco · biblioteca").toUpperCase()
                        font.family: Theme.font
                        font.pixelSize: 11
                        font.weight: 600
                        font.letterSpacing: 1.6
                        color: Theme.text
                        height: 15
                        verticalAlignment: Text.AlignVCenter
                    }
                    Text {
                        objectName: "homeGreeting"
                        width: parent.width
                        text: root.store.greeting
                        color: Theme.text
                        font.family: Theme.font
                        readonly property int px: Math.round(Math.min(46, Math.max(32, root.windowWidth * 0.038)))
                        font.pixelSize: px
                        font.weight: 700
                        font.letterSpacing: -0.035 * px
                        wrapMode: Text.WordWrap
                        lineHeightMode: Text.FixedHeight
                        lineHeight: px * 1.04
                        height: lineCount * lineHeight
                        verticalAlignment: Text.AlignVCenter
                    }
                    Text {
                        width: parent.width
                        height: 17
                        text: root.store.todayLabel.toUpperCase()
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                        font.weight: 600
                        font.letterSpacing: 0.9
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }

                Item {
                    id: compactActions
                    visible: root.windowWidth <= 1000
                    width: 94
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 19
                    height: 44
                    Row {
                        spacing: 6
                        Repeater {
                            model: 2
                            Rectangle {
                                width: 44
                                height: 44
                                radius: 22
                                color: Theme.glassCard
                                border.color: Theme.glassBorder
                            }
                        }
                    }
                    Row {
                        spacing: 6
                        IconButton {
                            objectName: "homeSearch"
                            circular: true
                            buttonSize: 44
                            iconSize: 20
                            icon: "search"
                            tooltip: qsTr("Buscar")
                            onClicked: root.openSearch(root.Window.window)
                        }
                        IconButton {
                            objectName: "homeSettings"
                            circular: true
                            buttonSize: 44
                            iconSize: 20
                            icon: "settings"
                            tooltip: qsTr("Ajustes")
                            onClicked: root.store.openSettings(0)
                        }
                    }
                }
                Row {
                    id: metrics
                    // Utility actions remain reachable even when the collection counts
                    // share a narrow header with the greeting.
                    visible: (!root.empty || root.showPluginHome)
                        && width + masthead.utilityWidth + 190 <= masthead.width
                    anchors.right: parent.right
                    anchors.rightMargin: masthead.utilityWidth
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 19
                    ActionButton {
                        objectName: "homeAddLocalFolder"
                        visible: root.empty && root.showPluginHome
                        text: qsTr("Añadir carpeta")
                        icon: "folder"
                        small: true
                        anchors.verticalCenter: parent.verticalCenter
                        onClicked: root.store.requestMusicFolder()
                    }
                    MetricBlock {
                        visible: !root.empty
                        first: true
                        objectName: "homeSongs"
                        value: String(root.store.trackCount)
                        label: root.store.trackCount === 1 ? qsTr("canción") : qsTr("canciones")
                        onClicked: root.store.setLibraryTab("songs")
                    }
                    MetricBlock {
                        visible: !root.empty
                        objectName: "homeAlbums"
                        value: String(root.store.albums.length)
                        label: root.store.albums.length === 1 ? qsTr("álbum") : qsTr("álbumes")
                        onClicked: root.store.setLibraryTab("albums")
                    }
                    MetricBlock {
                        visible: !root.empty
                        objectName: "homeArtists"
                        value: String(root.store.artists.length)
                        label: root.store.artists.length === 1 ? qsTr("artista") : qsTr("artistas")
                        onClicked: root.showArtists()
                    }
                    MetricBlock {
                        visible: !root.empty
                        value: String(Math.round((root.store.totalHours || 0) * 10) / 10)
                        label: qsTr("horas")
                        enabled: false
                    }
                }
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: root.hairline
                }
            }

            // The empty library shares the masthead and scroll surface, but no metrics.
            Loader {
                active: root.empty && !root.showPluginHome
                visible: active
                width: parent.width
                sourceComponent: Item {
                    id: emptyHome
                    objectName: "homeEmpty"
                    readonly property real innerWidth: Math.max(0, width - 48)
                    readonly property bool beside: copy.width + notes.width + 56 <= innerWidth
                    readonly property real blockHeight: beside ? Math.max(copy.height, notes.height)
                                                               : copy.height + 56 + notes.height
                    height: Math.max(blockHeight + 48, scroller.height - pageColumn.y
                                     - masthead.height - pageColumn.spacing - 40)

                    Column {
                        id: copy
                        objectName: "homeEmptyCopy"
                        width: Math.min(430, emptyHome.innerWidth)
                        x: (parent.width - width - (emptyHome.beside ? notes.width + 56 : 0)) / 2
                        y: emptyHome.beside ? (parent.height - height) / 2 : 24
                        spacing: 14

                        AppIcon {
                            width: 30
                            height: 30
                            name: "album"
                            strokeWidth: 1.3
                        }

                        Text {
                            width: parent.width
                            text: qsTr("Tu música, tu biblioteca")
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 32
                            font.weight: 700
                            font.letterSpacing: -0.8
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 35.84
                            height: lineCount * lineHeight
                            verticalAlignment: Text.AlignVCenter
                            wrapMode: Text.WordWrap
                        }

                        Text {
                            width: parent.width
                            text: qsTr("Indícale a Ciacco las carpetas donde vive tu música. Lee las etiquetas que ya tienes, arma las portadas y guarda la cola donde la dejaste.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 15
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 23.25
                            height: lineCount * lineHeight
                            verticalAlignment: Text.AlignVCenter
                            wrapMode: Text.WordWrap
                        }

                        Flow {
                            width: parent.width
                            spacing: 10
                            GestureButton {
                                id: chooseFolder
                                objectName: "homeAddFolder"
                                property bool pointerFocus: false
                                readonly property bool keyboardCue: visualFocus && !pointerFocus
                                PointHandler { onActiveChanged: if (active) chooseFolder.pointerFocus = true }
                                onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                                Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
                                text: root.store.scanning ? qsTr("Escaneando…") : qsTr("Agregar carpeta de música")
                                enabled: !root.store.scanning
                                hoverEnabled: true
                                focusPolicy: Qt.StrongFocus
                                height: 44
                                padding: 0
                                horizontalPadding: 28
                                opacity: enabled ? 1 : 0.6
                                textCue: false
                                Keys.onReturnPressed: clicked()
                                Keys.onEnterPressed: clicked()
                                Keys.onShortcutOverride: function(event) {
                                    if (event.key === Qt.Key_Space && !chooseFolder.pointerFocus) event.accepted = true;
                                }
                                onClicked: root.store.requestMusicFolder()
                                background: Rectangle {
                                    color: chooseFolder.hovered ? Qt.lighter(root.heroAccent, 1.07) : root.heroAccent
                                    radius: Theme.radiusSm
                                    border.width: chooseFolder.keyboardCue ? 2 : 0
                                    border.color: Theme.readableInk(root.heroAccent)
                                }
                                contentItem: Row {
                                    spacing: 8
                                    AppIcon {
                                        anchors.verticalCenter: parent.verticalCenter
                                        name: "folder"
                                        gesture: chooseFolder.gesture
                                        width: 16
                                        height: 16
                                        color: Theme.readableInk(root.heroAccent)
                                    }
                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: chooseFolder.text
                                        font.family: Theme.font
                                        font.pixelSize: 15
                                        font.weight: 600
                                        color: Theme.readableInk(root.heroAccent)
                                    }
                                }
                            }
                            ActionButton {
                                objectName: "homeRetry"
                                visible: root.store.canRetryScan
                                enabled: !root.store.scanning
                                height: 44
                                icon: "refresh"
                                text: qsTr("Volver a escanear")
                                Keys.onShortcutOverride: function(event) {
                                    if (event.key === Qt.Key_Space) event.accepted = true;
                                }
                                onClicked: root.store.scanLibrary(false)
                            }
                            ActionButton {
                                objectName: "homeEmptyPlugins"
                                text: qsTr("Explorar plugins")
                                icon: "sparkle"
                                height: 44
                                onClicked: root.openPlugins()
                            }
                        }

                        Text {
                            objectName: "homeFolderFeedback"
                            width: parent.width
                            visible: text.length > 0
                            text: root.store.folderFeedback
                            textFormat: Text.PlainText
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 14
                            wrapMode: Text.Wrap
                        }
                    }

                    Rectangle {
                        id: notes
                        objectName: "homeEmptyNotes"
                        width: Math.min(360, emptyHome.innerWidth)
                        height: rows.height + 12
                        x: emptyHome.beside ? copy.x + copy.width + 56 : (parent.width - width) / 2
                        y: emptyHome.beside ? (parent.height - height) / 2 : copy.y + copy.height + 56
                        radius: 12
                        color: Qt.rgba(Theme.elevated.r, Theme.elevated.g, Theme.elevated.b, 0.6)
                        Column {
                            id: rows
                            x: 6
                            y: 6
                            width: parent.width - 12
                            spacing: 2
                            Repeater {
                                model: [
                                    {icon: "clock", label: qsTr("Escuchado recientemente y lo más escuchado, según lo que escuchas")},
                                    {icon: "album", label: qsTr("Portadas leídas de los archivos, no una imagen genérica")},
                                    {icon: "eq", label: qsTr("Letra a tiempo y ecualizador de 10 bandas")}
                                ]
                                Item {
                                    required property var modelData
                                    width: rows.width
                                    height: note.height + 24
                                    AppIcon {
                                        x: 14
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 16
                                        height: 16
                                        name: parent.modelData.icon
                                        color: Theme.text
                                    }
                                    Text {
                                        id: note
                                        x: 42
                                        y: 12
                                        width: parent.width - x - 14
                                        text: parent.modelData.label
                                        color: Theme.textSecondary
                                        font.family: Theme.font
                                        font.pixelSize: 14
                                        lineHeightMode: Text.FixedHeight
                                        lineHeight: 18.9
                                        height: lineCount * lineHeight
                                        verticalAlignment: Text.AlignVCenter
                                        wrapMode: Text.WordWrap
                                    }
                                }
                            }
                        }
                    }
                }

            }
            // A compact window keeps the context rail below the collection.
            Item {
                id: body
                visible: !root.empty || root.showPluginHome
                width: parent.width
                readonly property bool alongside: root.windowWidth > 1080 && rightColumn.visible
                height: !rightColumn.visible ? shelves.height : alongside
                        ? Math.max(shelves.height, rightColumn.height)
                        : shelves.height + 22 + rightColumn.height

                Column {
                    id: shelves
                    width: body.alongside ? body.width - 310 : body.width
                    spacing: 28

                    Rectangle {
                        id: pluginsNudge
                        objectName: "homePluginsNudge"
                        visible: root.pluginNudgeVisible
                        width: parent.width
                        height: visible ? Math.max(64, nudgeCopy.implicitHeight + 24) : 0
                        radius: Theme.radiusLg
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder

                        Row {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 16
                            anchors.rightMargin: 14
                            spacing: 12

                            Rectangle {
                                id: nudgeIcon
                                anchors.verticalCenter: parent.verticalCenter
                                width: 38
                                height: 38
                                radius: 10
                                color: Theme.accentSoft
                                border.width: 1
                                border.color: Theme.accentRing
                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 18
                                    height: 18
                                    name: "sparkle"
                                    color: root.heroAccent
                                }
                            }

                            Column {
                                id: nudgeCopy
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.max(120, parent.width - nudgeIcon.width - nudgeActions.width - 36)
                                spacing: 2

                                Text {
                                    width: parent.width
                                    text: qsTr("Hay más música en Plugins")
                                    color: Theme.text
                                    font.family: Theme.display
                                    font.pixelSize: 15
                                    font.weight: 700
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    text: qsTr("Conecta radio, catálogos y servicios de música desde Plugins.")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    wrapMode: Text.WordWrap
                                }
                            }

                            Row {
                                id: nudgeActions
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 8

                                ActionButton {
                                    objectName: "homePluginsNudgeOpen"
                                    text: qsTr("Ver plugins")
                                    icon: "sparkle"
                                    primary: true
                                    small: true
                                    onClicked: root.openPlugins()
                                }
                                ActionButton {
                                    objectName: "homePluginsNudgeDismiss"
                                    text: qsTr("Ahora no")
                                    small: true
                                    onClicked: root.dismissPluginNudge()
                                }
                            }
                        }
                    }

                    // In 4.6.2 the lead is a track, not the first album
                    // alphabetically. Its surface opens the player; the
                    // circular control toggles playback independently.
                    Loader {
                        active: !root.empty
                        visible: active
                        width: parent.width
                        sourceComponent: Item {
                            id: heroSlot
                            height: hero.height

                            SoftShadow {
                                anchors.fill: hero
                                radius: hero.radius
                                color: Theme.shadowColor
                                fillColor: Theme.hero
                                blur: 0.78
                                verticalOffset: 16
                                blurMax: 48
                            }

                            Rectangle {
                            id: hero
                            objectName: "homeLead"
                            readonly property real inset: Math.min(38, Math.max(20, root.windowWidth * 0.026)) + 1
                            readonly property real gap: Math.min(44, Math.max(18, root.windowWidth * 0.03))
                            readonly property bool live: !!root.store.currentTrack && root.store.playing
                            readonly property bool loved: (root.lead?.love || 0) === 1
                            readonly property bool lifted: Theme.motion && surface.containsMouse
                            property bool pointerFocus: false
                            readonly property bool keyboardCue: activeFocus && !pointerFocus
                            PointHandler { onActiveChanged: if (active) hero.pointerFocus = true }
                            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
                            Keys.onPressed: event => {
                                if (event.key === Qt.Key_Space && hero.pointerFocus) {
                                    event.accepted = false;
                                    return;
                                }
                                hero.pointerFocus = false;
                                event.accepted = false;
                            }
                            width: parent.width
                            height: Math.max(292, 2 * inset + Math.max(copyBlock.height, sleeve.height + 6))
                            radius: Math.min(28, Math.max(18, root.windowWidth * 0.022))
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: Theme.heroTop }
                                GradientStop { position: 0.55; color: Theme.heroBottom }
                                GradientStop {
                                    position: 1
                                    color: Theme.hasAmbientColor ? Qt.tint(Theme.hero, Theme.accentSoft) : Theme.hero
                                }
                            }
                            border.width: hero.keyboardCue ? 2 : 1
                            border.color: hero.keyboardCue ? Theme.focusRing : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.14)
                            activeFocusOnTab: !!root.lead
                            Accessible.role: Accessible.Button
                            Accessible.name: root.store.currentTrack ? qsTr("Abrir reproducción actual") : qsTr("Reproducir pista destacada")
                            Accessible.onPressAction: openLead()
                            Keys.onReturnPressed: openLead()
                            Keys.onSpacePressed: if (!hero.pointerFocus) openLead()

                            function openLead() {
                                if (root.store.currentTrack) root.store.openNowPlaying();
                                else root.playLead();
                            }

                            // Palette washes and an inset top sheen give the lead
                            // the same lit-glass depth as 4.6.2 instead of a flat
                            // two-stop rectangle.
                            RadialWash {
                                anchors.fill: parent
                                anchors.margins: 1
                                tintA: Theme.dark ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22)
                                                  : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                                tintB: Theme.dark
                                       ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b,
                                                 Theme.hasAmbientColor ? 0.5 : 0.22)
                                       : Qt.rgba(Theme.ambient2Color.r, Theme.ambient2Color.g, Theme.ambient2Color.b,
                                                 Theme.hasAmbientColor ? 0.9 : 0.4)
                                tintC: Theme.dark ? Qt.rgba(1, 1, 1, 0.05) : Qt.rgba(1, 1, 1, 0.7)
                                spotA: [0.78, 0.5, 0.5, 0.95]
                                spotB: [0.08, 0.12, 0.55, 0.85]
                                spotC: [0.3, 0.0, 0.5, 0.45]
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.topMargin: 1
                                height: Math.min(110, parent.height * 0.4)
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: Theme.sheenTint }
                                    GradientStop { position: 1.0; color: "transparent" }
                                }
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.leftMargin: Math.min(hero.radius, 28)
                                anchors.rightMargin: Math.min(hero.radius, 28)
                                height: 1
                                gradient: Gradient {
                                    orientation: Gradient.Horizontal
                                    GradientStop { position: 0.0; color: "transparent" }
                                    GradientStop { position: 0.25; color: Theme.sheenTop }
                                    GradientStop { position: 0.75; color: Theme.sheenTop }
                                    GradientStop { position: 1.0; color: "transparent" }
                                }
                            }

                            // Audio-reactive perimeter rim on hero: opacity only, 0 fps idle.
                            Rectangle {
                                anchors.fill: parent
                                radius: hero.radius
                                color: "transparent"
                                border.width: 1
                                border.color: root.heroAccent
                                visible: root.audioLive
                                opacity: root.audioLive ? (0.08 + root.bassEnergy * 0.30) : 0
                                Behavior on opacity {
                                    enabled: root.audioLive
                                    NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
                                }
                            }

                            MouseArea {
                                id: surface
                                anchors.fill: parent
                                enabled: !!root.lead
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: hero.openLead()
                            }

                            Column {
                                id: copyBlock
                                x: hero.inset
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.max(0, sleeve.x - x - hero.gap)
                                spacing: 8
                                Row {
                                    height: 15
                                    spacing: 7
                                    Row {
                                        visible: hero.live
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 2
                                        height: 11
                                        Repeater {
                                            model: ["low", "mid", "high"]
                                            Rectangle {
                                                required property string modelData
                                                width: 2
                                                height: 11
                                                radius: 1.5
                                                color: root.heroAccent
                                                transform: Scale {
                                                    origin.y: 11
                                                    yScale: root.audioLive
                                                        ? Math.max(0.28, Math.min(1, 0.28 + (root.store.meters?.[modelData] ?? 0) * 1.8))
                                                        : 0.45
                                                    Behavior on yScale {
                                                        enabled: root.audioLive
                                                        NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: (root.store.currentTrack ? qsTr("En reproducción") : qsTr("Última reproducción")).toUpperCase()
                                        color: Theme.text
                                        font.family: Theme.font
                                        font.pixelSize: 11
                                        font.weight: 600
                                        font.letterSpacing: 1.6
                                    }
                                }
                                Item {
                                    width: parent.width
                                    height: leadTitle.lineCount * leadTitle.lineHeight
                                    Text {
                                        id: leadTitle
                                        anchors.verticalCenter: parent.verticalCenter
                                        objectName: "homeLeadTitle"
                                        width: parent.width
                                        text: root.lead?.title || root.lead?.fileName || ""
                                        textFormat: Text.PlainText
                                        color: Theme.text
                                        font.family: Theme.font
                                        readonly property int px: Math.round(Math.min(48, Math.max(30, root.windowWidth * 0.038)))
                                        font.pixelSize: px
                                        font.weight: 700
                                        font.letterSpacing: -0.04 * px
                                        lineHeightMode: Text.FixedHeight
                                        lineHeight: px * 1.05
                                        maximumLineCount: 3
                                        wrapMode: Text.WordWrap
                                        elide: Text.ElideRight
                                    }
                                }
                                Row {
                                    width: parent.width
                                    height: 23
                                    spacing: 12
                                    Item {
                                        id: artistClip
                                        visible: root.leadArtists.length > 0
                                        width: Math.min(artistLinks.implicitWidth, parent.width * (albumName.visible ? 0.65 : 1))
                                        height: parent.height
                                        clip: true
                                        Row {
                                            id: artistLinks
                                            Repeater {
                                                model: root.leadArtists
                                                LeadLink {
                                                    required property int index
                                                    required property string modelData
                                                    objectName: "homeLeadArtist" + index
                                                    width: Math.min(implicitWidth, copyBlock.width * (albumName.visible ? 0.65 : 1))
                                                    enabled: root.lead?.sessionOnly !== true
                                                    activeFocusOnTab: enabled && x < artistClip.width
                                                    text: modelData + (index + 1 < root.leadArtists.length ? ", " : "")
                                                    onActivated: if (enabled) root.store.openArtist(modelData)
                                                }
                                            }
                                        }
                                    }
                                    Text {
                                        visible: albumName.visible && root.leadArtists.length > 0
                                        text: "·"
                                        color: Theme.muted
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                    LeadLink {
                                        id: albumName
                                        objectName: "homeLeadAlbum"
                                        visible: text.length > 0
                                        enabled: !!root.lead?.albumKey
                                        width: Math.min(implicitWidth, Math.max(0, parent.width - x))
                                        text: root.lead?.albumTitle || ""
                                        opacity: activeFocus || Theme.light ? 1 : 0.8
                                        onActivated: root.store.openAlbum(root.lead.albumKey)
                                    }
                                }

                                Item {
                                    visible: !!root.store.currentTrack && root.store.durationMs > 0
                                    width: Math.min(340, parent.width)
                                    height: 32
                                    SeekBar {
                                        objectName: "homeLeadSeek"
                                        x: -2
                                        y: 2
                                        width: parent.width + 4
                                        height: 18
                                        trackThickness: 2
                                        alwaysShowThumb: false
                                        value: root.store.progressFraction
                                        interactionKey: root.store.playbackInteractionKey
                                        stepFraction: root.store.durationMs > 0 ? 5000 / root.store.durationMs : 0.02
                                        onSeeked: function (fraction) { root.store.seekFraction(fraction); }
                                    }
                                    Text {
                                        anchors.bottom: parent.bottom
                                        text: root.store.formatTime(root.store.positionMs)
                                        color: Theme.muted
                                        font.family: Theme.mono
                                        font.features: ({ "tnum": 1 })
                                        font.pixelSize: 10
                                    }
                                    Text {
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                        text: root.store.formatTime(root.store.durationMs)
                                        color: Theme.muted
                                        font.family: Theme.mono
                                        font.features: ({ "tnum": 1 })
                                        font.pixelSize: 10
                                    }
                                }
                                Item {
                                    width: parent.width
                                    height: actions.height + 18
                                    Flow {
                                        id: actions
                                        y: 18
                                        width: parent.width
                                        spacing: 10
                                        LeadButton {
                                            objectName: "homeShuffle"
                                            glyph: "shuffle"
                                            text: qsTr("Aleatorio")
                                            caption: text
                                            onClicked: root.store.shuffleAll()
                                        }
                                        LeadButton {
                                            objectName: "homePlayFavorites"
                                            visible: root.store.favoriteTracks.length > 0
                                            glyph: "heart"
                                            filled: true
                                            caption: String(root.store.favoriteTracks.length)
                                            text: qsTr("Reproducir Me gusta")
                                            onClicked: root.store.playTracksList(root.store.favoriteTracks, 0)
                                        }
                                        LeadButton {
                                            objectName: "homeLove"
                                            visible: !!root.lead && !root.store.pluginLyricRef && root.lead.sessionOnly !== true
                                            glyph: "heart"
                                            filled: hero.loved
                                            text: hero.loved ? qsTr("Quitar de Me gusta") : qsTr("Me gusta")
                                            onClicked: root.store.toggleLove(root.lead)
                                        }
                                        LeadButton {
                                            objectName: "homePlay"
                                            visible: !!root.lead
                                            glyph: hero.live ? "pause" : "play"
                                            filled: true
                                            primary: true
                                            text: hero.live ? qsTr("Pausar") : qsTr("Reproducir")
                                            onClicked: root.playLead()
                                        }
                                    }
                                }
                            }

                            Item {
                                id: sleeve
                                objectName: "homeSleeve"
                                width: Math.min(250, Math.max(176, root.windowWidth * 0.19))
                                height: width
                                anchors.right: parent.right
                                anchors.rightMargin: hero.inset
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.verticalCenterOffset: -3
                                // Audio-reactive halo behind featured cover: transform/opacity only, 0 fps idle.
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: parent.width + 32
                                    height: parent.height + 32
                                    radius: 22
                                    color: root.heroAccent
                                    visible: root.audioLive
                                    opacity: root.audioLive ? (0.08 + root.bassEnergy * 0.22) : 0
                                    scale: root.audioLive ? (0.94 + root.bassEnergy * 0.12) : 0.94
                                    Behavior on opacity {
                                        enabled: root.audioLive
                                        NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
                                    }
                                    Behavior on scale {
                                        enabled: root.audioLive
                                        NumberAnimation { duration: 140; easing.type: Easing.OutCubic }
                                    }
                                }
                                SoftShadow {
                                    anchors.fill: parent
                                    radius: 14
                                    color: Theme.shadowColor
                                    fillColor: Theme.elevated
                                    blur: 0.78
                                    verticalOffset: 18
                                    blurMax: 48
                                }
                                Rectangle {
                                    width: parent.width
                                    height: width
                                    x: 14
                                    y: 14
                                    radius: 14
                                    rotation: hero.lifted ? 3 : 2.2
                                    color: Qt.rgba(root.heroAccent.r, root.heroAccent.g, root.heroAccent.b, 0.26)
                                    transform: Translate {
                                        x: hero.lifted ? 6 : 0
                                        y: hero.lifted ? 6 : 0
                                        Behavior on x { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                        Behavior on y { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                    }
                                    Behavior on rotation { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                }
                                Rectangle {
                                    width: parent.width
                                    height: width
                                    x: -9
                                    y: 17
                                    radius: 14
                                    rotation: hero.lifted ? -2.8 : -2
                                    color: "transparent"
                                    border.color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.14)
                                    transform: Translate {
                                        x: hero.lifted ? -4 : 0
                                        y: hero.lifted ? 6 : 0
                                        Behavior on x { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                        Behavior on y { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                    }
                                    Behavior on rotation { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                }
                                Rectangle {
                                    objectName: "homeBareSleeve"
                                    anchors.fill: parent
                                    visible: !root.leadArtwork
                                    radius: 14
                                    color: Theme.elevated
                                    BrandMark { anchors.centerIn: parent; size: 48 }
                                }
                                CoverArt {
                                    anchors.fill: parent
                                    visible: !!root.leadArtwork
                                    radius: 14
                                    masked: true
                                    animateReveal: true
                                    title: root.lead?.albumTitle || root.lead?.title || ""
                                    source: root.leadArtwork
                                    scale: !Theme.motion ? 1 : surface.pressed ? 0.99 : hero.lifted ? 1.025 : 1
                                    rotation: hero.lifted ? -0.4 : 0
                                    Behavior on scale { NumberAnimation { duration: Theme.motion ? 600 : 0; easing.type: Easing.OutQuart } }
                                    Behavior on rotation { NumberAnimation { duration: Theme.motion ? 600 : 0; easing.type: Easing.OutQuart } }
                                }
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.leftMargin: 16
                                    anchors.rightMargin: 16
                                    height: 1
                                    color: Theme.sheenTop
                                    opacity: 0.75
                                }
                            }
                            }
                        }

                    }
                    // One library surface: local and every connected source share
                    // the same header, provider chips, collections rail and shelves.
                    Item {
                        objectName: "homeLibraryProviders"
                        visible: root.unifiedLibrary
                        width: parent.width
                        height: visible ? providerHeader.height : 0
                        Column {
                            id: providerHeader
                            width: parent.width
                            spacing: 10
                            Row {
                                spacing: 12
                                Text {
                                    id: libraryFilterLabel
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr("Biblioteca")
                                    color: Theme.text
                                    font.family: Theme.display
                                    font.pixelSize: 22
                                    font.weight: 650
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr("Tu música local y los plugins conectados")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                }
                            }
                            Flow {
                                width: parent.width
                                spacing: 6
                                Repeater {
                                    model: root.libraryProviderChoices
                                    LibraryFilterChip {
                                        required property var modelData
                                        captionText: (modelData.name || qsTr("Plugin"))
                                            + (modelData.lossless ? "  Lossless" : "")
                                        selected: root.libraryFilter === modelData.id
                                        objectName: "homeLibraryProvider-" + (modelData.id || "all")
                                        onClicked: root.libraryFilter = modelData.id
                                    }
                                }
                            }
                        }
                    }
                    Loader {
                        active: root.showPluginHome
                        visible: active
                        width: parent.width
                        height: visible ? item?.implicitHeight ?? 0 : 0
                        sourceComponent: UnifiedLibraryShowcase {
                            store: root.store
                            providerFilter: root.libraryFilter
                            showHeading: !root.unifiedLibrary
                        }
                    }
                    Loader {
                        active: !root.empty && root.showLocalCollections
                        visible: active
                        width: parent.width
                        sourceComponent: HomeShelves {
                            id: collections
                            objectName: "homeCollections"
                            visible: root.showLocalCollections
                            store: root.store
                            recent: root.recent
                            leadAlbumKey: root.lead?.albumKey || ""
                            compactTitle: root.compactTitle
                            artistLabel: root.artistLabel
                        }

                    }
                    PluginHomeFeed {
                        id: unifiedHomeFeed
                        objectName: "homePluginFeed"
                        visible: root.showRemoteHome
                        height: visible ? implicitHeight : 0
                        width: shelves.width
                        store: root.store
                        catalogueId: ""
                        combinedSources: true
                        externallyFiltered: root.unifiedLibrary
                        combinedSourceFilter: root.libraryFilter === "local" ? "__local__" : root.libraryFilter
                        onSourceFilterRequested: sourceId => { root.libraryFilter = sourceId }
                        compactLoading: true
                        showExplore: true
                        onShelvesChanged: Qt.callLater(root.resumeSource)
                        onLeaving: location => {
                            if (root.store.pluginHomeBookmark !== undefined)
                                root.store.pluginHomeBookmark = Object.assign({ y: scroller.contentY }, location);
                        }
                    }
                }

                HomeContext {
                    id: rightColumn
                    objectName: "homeContext"
                    store: root.store
                    compactTitle: root.compactTitle
                    artistLabel: root.artistLabel
                    onShowArtists: root.showArtists()
                    width: body.alongside ? 288 : body.width
                    x: body.alongside ? shelves.width + 22 : 0
                    // Keep the summary in view without making the scroll range depend on its position.
                    y: body.alongside
                       ? Math.max(0, Math.min(body.height - height, scroller.contentY - pageColumn.y - body.y
                                   + Math.min(24, scroller.height - height - 12)))
                       : shelves.height + 22
                }
            }
        }
    }
}
