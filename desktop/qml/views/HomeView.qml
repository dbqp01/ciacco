pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    property real windowWidth: width + Theme.sidebarWidth
    property real chromeClearance: 0
    readonly property color hairline: Theme.dark ? Qt.rgba(1, 1, 1, 0.065) : Qt.rgba(0, 0, 0, 0.08)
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

    function playLead() {
        if (store.currentTrack) store.togglePlay();
        else if (recent.length) store.playTracksList(recent, 0);
    }

    function showArtists() {
        store.selectedArtist = "";
        store.go("artists");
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
    readonly property bool canSearchMusic: store.internetEnabled !== false && store.canFindStreamableMusic === true
    readonly property bool canBrowseMusic: store.internetEnabled !== false && store.canBrowseStreamableMusic === true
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
    readonly property bool showPluginHome: store.internetEnabled !== false && homePluginIds.length > 0
    readonly property bool showRemoteHome: showPluginHome && root.libraryFilter !== "local"
    readonly property var installedPlugins: store.plugins || []
    readonly property bool hasActivePlugin: installedPlugins.some(plugin => plugin && plugin.enabled === true)
    readonly property bool pluginNudgeSupported: typeof store.setSetting === "function"
    readonly property double pluginNudgeIntervalMs: 7 * 24 * 60 * 60 * 1000
    property bool pluginNudgeVisible: false

    function refreshPluginNudge() {
        if (!pluginNudgeSupported || hasActivePlugin || root.store.onboardingOpen === true
                || root.empty || root.store.internetEnabled === false) {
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
        WheelFlow { view: scroller; pixelsPerLine: 40 }
        anchors.fill: parent
        contentWidth: width
        contentHeight: pageColumn.y + pageColumn.height + (root.empty ? 40 : 24)
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: pageColumn
            x: (parent.width - width) / 2
            y: Math.max(22, root.chromeClearance + (root.windowWidth <= 1000 ? 6 : 10))
            width: Math.max(0, Math.min(1360, parent.width - 64))
            spacing: 24

            // A quiet introduction leaves the first screen to music choices.
            // Search belongs to the sidebar and keeps its Todo scope.
            Item {
                id: masthead
                objectName: "homeMasthead"
                width: parent.width
                readonly property int utilityWidth: utilities.visible ? utilities.width + 22 : 0
                height: Math.max(heading.height, utilities.visible ? utilities.height : 0) + 6
                Column {
                    id: heading
                    width: Math.max(0, parent.width - masthead.utilityWidth)
                    spacing: 8
                    Text {
                        objectName: "homeGreeting"
                        width: parent.width
                        text: root.store.greeting
                        color: Theme.text
                        font.family: Theme.font
                        readonly property int px: Math.round(Math.min(32, Math.max(26, root.windowWidth * 0.026)))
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
                        text: qsTr("Elige lo que quieres escuchar")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                        font.weight: 400
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }

                Row {
                    id: utilities
                    visible: root.windowWidth <= 1000 || (root.empty && root.showPluginHome)
                    anchors.right: parent.right
                    anchors.verticalCenter: heading.verticalCenter
                    spacing: 8

                    ActionButton {
                        objectName: "homeSetupPlugins"
                        visible: root.empty && root.showPluginHome && !root.canSearchMusic && !root.canBrowseMusic
                        text: qsTr("Ver plugins")
                        icon: "radio"
                        small: true
                        onClicked: root.openPlugins()
                    }
                    ActionButton {
                        objectName: "homeAddLocalFolder"
                        visible: root.empty && root.showPluginHome
                        text: root.store.scanning ? qsTr("Escaneando…") : qsTr("Añadir carpeta")
                        icon: "folder"
                        small: true
                        enabled: !root.store.scanning
                        onClicked: root.store.requestMusicFolder()
                    }
                    IconButton {
                        objectName: "homeSettings"
                        visible: root.windowWidth <= 1000
                        circular: true
                        buttonSize: 40
                        iconSize: 19
                        icon: "settings"
                        tooltip: qsTr("Ajustes")
                        onClicked: root.store.openSettings(0)
                    }
                }
            }

            Flow {
                objectName: "homeLibraryShortcuts"
                width: parent.width
                visible: !root.empty
                spacing: 8
                ActionButton {
                    objectName: "homeSongs"
                    text: qsTr("Canciones")
                    icon: "music"
                    onClicked: root.store.setLibraryTab("songs")
                }
                ActionButton {
                    objectName: "homeAlbums"
                    text: qsTr("Álbumes")
                    icon: "album"
                    onClicked: root.store.setLibraryTab("albums")
                }
                ActionButton {
                    objectName: "homeArtists"
                    text: qsTr("Artistas")
                    icon: "artists"
                    onClicked: root.showArtists()
                }
                ActionButton {
                    objectName: "homeShuffle"
                    text: qsTr("Mezclar mi música")
                    icon: "shuffle"
                    onClicked: root.store.shuffleAll()
                }
            }

            // With no catalog shelves yet, discovery comes before local imports.
            Loader {
                active: root.empty && !root.showPluginHome
                visible: active
                width: parent.width
                sourceComponent: Column {
                    id: emptyHome
                    objectName: "homeEmpty"
                    readonly property bool online: root.store.internetEnabled !== false
                    topPadding: 8
                    spacing: 18

                    Column {
                        objectName: "homeEmptyCopy"
                        width: Math.min(560, emptyHome.width)
                        spacing: 12

                        Text {
                            width: parent.width
                            text: emptyHome.online ? qsTr("Encuentra algo para escuchar")
                                                   : qsTr("Escucha tu música sin conexión")
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 32
                            font.weight: 700
                            font.letterSpacing: -0.8
                            wrapMode: Text.WordWrap
                        }

                        Text {
                            width: parent.width
                            objectName: "homeEmptyHint"
                            text: root.canSearchMusic ? qsTr("Usa Buscar para escuchar desde tus plugins sin importar archivos.")
                                : emptyHome.online ? qsTr("Elige un plugin para escuchar en línea.")
                                : qsTr("Internet está desactivado. Puedes añadir música de tu equipo.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 15
                            wrapMode: Text.WordWrap
                        }

                        ActionButton {
                            objectName: "homeDiscoverMusic"
                            visible: emptyHome.online && !root.canSearchMusic
                            primary: true
                            height: 44
                            icon: "radio"
                            text: qsTr("Ver plugins")
                            onClicked: root.openPlugins()
                        }
                    }

                    Column {
                        objectName: "homeLocalMusic"
                        width: Math.min(560, emptyHome.width)
                        spacing: 8

                        Rectangle {
                            visible: emptyHome.online
                            width: parent.width
                            height: 1
                            color: root.hairline
                        }
                        Text {
                            width: parent.width
                            visible: emptyHome.online
                            text: qsTr("Música de tu equipo")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            wrapMode: Text.WordWrap
                        }

                        Flow {
                            width: parent.width
                            spacing: 8
                            ActionButton {
                                objectName: "homeAddFolder"
                                primary: !emptyHome.online
                                small: emptyHome.online
                                icon: "folder"
                                text: root.store.scanning ? qsTr("Escaneando…") : qsTr("Agregar carpeta de música")
                                enabled: !root.store.scanning
                                height: emptyHome.online ? 32 : 44
                                onClicked: root.store.requestMusicFolder()
                            }
                            ActionButton {
                                objectName: "homeRetry"
                                visible: root.store.canRetryScan
                                enabled: !root.store.scanning
                                small: emptyHome.online
                                height: emptyHome.online ? 32 : 44
                                icon: "refresh"
                                text: qsTr("Volver a escanear")
                                Keys.onShortcutOverride: function(event) {
                                    if (event.key === Qt.Key_Space) event.accepted = true;
                                }
                                onClicked: root.store.scanLibrary(false)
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
                                    name: "radio"
                                    color: Theme.accent
                                }
                            }

                            Column {
                                id: nudgeCopy
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.max(120, parent.width - nudgeIcon.width - nudgeActions.width - 36)
                                spacing: 2

                                Text {
                                    width: parent.width
                                    text: qsTr("Conecta más música")
                                    color: Theme.text
                                    font.family: Theme.display
                                    font.pixelSize: 15
                                    font.weight: 700
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    text: qsTr("Agrega plugins para buscar y escuchar música de tus servicios.")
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
                                    icon: "radio"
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

                    // A continuation, not a second player. Transport and progress
                    // stay in the persistent player; the library remains in view.
                    Loader {
                        active: !!root.lead
                        visible: active
                        width: parent.width
                        sourceComponent: Rectangle {
                            id: hero
                            objectName: "homeLead"
                            readonly property bool live: !!root.store.currentTrack && root.store.playing
                            readonly property bool stacked: width < 520
                            width: parent.width
                            height: copyBlock.height + (stacked ? continueAction.height + 14 : 0) + 36
                            radius: Theme.radiusMd
                            color: Theme.glassCard
                            border.width: 1
                            border.color: Theme.glassBorder

                            GestureButton {
                                id: sleeve
                                objectName: "homeSleeve"
                                x: 18
                                y: 18
                                width: 64
                                height: 64
                                padding: 0
                                hoverEnabled: true
                                text: root.store.currentTrack ? qsTr("Abrir reproducción actual")
                                                             : qsTr("Escuchar %1").arg(root.lead?.title || "")
                                Keys.onReturnPressed: clicked()
                                background: Rectangle {
                                    radius: Theme.radiusSm
                                    color: sleeve.hovered ? Theme.hover : Theme.elevated
                                    border.width: sleeve.visualFocus ? 2 : 0
                                    border.color: Theme.focusRing
                                }
                                contentItem: Item {
                                    BrandMark {
                                        objectName: "homeBareSleeve"
                                        anchors.centerIn: parent
                                        visible: !root.leadArtwork
                                        size: 30
                                    }
                                    CoverArt {
                                        anchors.fill: parent
                                        visible: !!root.leadArtwork
                                        source: root.leadArtwork
                                        title: root.lead?.albumTitle || root.lead?.title || ""
                                        masked: true
                                        radius: Theme.radiusSm
                                    }
                                }
                                onClicked: {
                                    if (root.store.currentTrack) root.store.openNowPlaying();
                                    else root.playLead();
                                }
                            }
                            Column {
                                id: copyBlock
                                x: sleeve.x + sleeve.width + 16
                                y: 18
                                width: Math.max(0, hero.width - x - 18
                                    - (hero.stacked ? 0 : continueAction.width + 24))
                                spacing: 3
                                Text {
                                    objectName: "homeLeadState"
                                    text: hero.live ? qsTr("En reproducción")
                                        : root.store.currentTrack ? qsTr("En pausa")
                                        : root.store.recentTracks.length ? qsTr("Retoma tu música")
                                        : qsTr("Para empezar")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                }
                                Text {
                                    id: leadTitle
                                    objectName: "homeLeadTitle"
                                    width: parent.width
                                    text: root.lead?.title || root.lead?.fileName || ""
                                    textFormat: Text.PlainText
                                    color: Theme.text
                                    font.family: Theme.font
                                    font.pixelSize: 20
                                    font.weight: 600
                                    maximumLineCount: 2
                                    wrapMode: Text.WordWrap
                                    elide: Text.ElideRight
                                }
                                Row {
                                    width: parent.width
                                    height: 23
                                    spacing: 12
                                    Item {
                                        id: artistClip
                                        visible: root.leadArtists.length > 0
                                        width: Math.min(artistLinks.implicitWidth,
                                            parent.width * (albumName.visible ? 0.6 : 1))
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
                                                    width: Math.min(implicitWidth, copyBlock.width * (albumName.visible ? 0.6 : 1))
                                                    enabled: root.lead?.sessionOnly !== true
                                                    activeFocusOnTab: enabled && x < artistClip.width
                                                    text: modelData + (index + 1 < root.leadArtists.length ? ", " : "")
                                                    font.pixelSize: 13
                                                    onActivated: root.store.openArtist(modelData)
                                                }
                                            }
                                        }
                                    }
                                    LeadLink {
                                        id: albumName
                                        objectName: "homeLeadAlbum"
                                        visible: text.length > 0
                                        enabled: !!root.lead?.albumKey
                                        width: Math.min(implicitWidth, Math.max(0, parent.width - x))
                                        text: root.lead?.albumTitle || ""
                                        font.pixelSize: 13
                                        onActivated: root.store.openAlbum(root.lead.albumKey)
                                    }
                                }
                            }
                            ActionButton {
                                id: continueAction
                                objectName: "homePlay"
                                x: hero.stacked ? copyBlock.x : hero.width - width - 18
                                y: hero.stacked ? copyBlock.y + copyBlock.height + 14
                                               : (hero.height - height) / 2
                                height: 40
                                primary: !hero.live
                                icon: hero.live ? "lyrics" : "play"
                                text: hero.live ? qsTr("Letra y cola")
                                    : root.store.currentTrack ? qsTr("Reanudar") : qsTr("Escuchar")
                                onClicked: {
                                    if (hero.live) root.store.openNowPlayingLyrics();
                                    else root.playLead();
                                }
                            }
                        }
                    }
                    // One library surface: local and every connected source share
                    // the same header and provider filter, without a duplicate summary rail.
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
                                    text: qsTr("Para escuchar")
                                    color: Theme.text
                                    font.family: Theme.display
                                    font.pixelSize: 22
                                    font.weight: 650
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr("Toda tu música, en un lugar")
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
                    // The provider feed already owns its collection cards and their
                    // grouping. Repeating them in a merged rail adds no new choice.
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
                        showExplore: false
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
