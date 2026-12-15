import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    // A dispatch means "preparing", not "playing". Keep cancellation within
    // this view's own request and let the bridge arbitrate late completion.
    property var pluginBridge: core
    readonly property bool preparing: pluginBridge.pluginPlayPending
    readonly property bool playbackBusy: preparing || store.pluginNextPending === true
    readonly property bool preparingNext: !!sourceId && store.pluginNextPending === true
        && store.pluginNextSourceId === sourceId
    readonly property string sourceId: sources.source ? sources.source.id : ""
    property string pendingSource: ""
    property var pendingOrigin: null
    property bool pendingKeyboard: false
    property bool finishing: false

    // Selecting a source is separate from submitting text. Never send a
    // keystroke, filter or local command to a provider in the background.
    property string selectedId: ""
    property bool libraryOnly: false
    readonly property string explicitId: store.pluginSearchPluginId || ""
    readonly property var services: store.searchSources || []
    readonly property bool localFilter: /^(artist|album|genre):/i.test(store.trimmedQuery || "")
    readonly property bool remote: !!sources.source && !store.commandQuery && !localFilter
    readonly property string serviceName: sources.source?.name || sourceId
    readonly property bool retryable: !!sourceId && !playbackBusy && store.pluginPlaybackRetry?.pluginId === sourceId
    readonly property int inset: width < 550 ? 16 : Theme.pagePadding
    readonly property color accentInk: Theme.foregroundOn(Theme.accent,
        Theme.dark ? [Theme.bg, Theme.ambientColor] : [Theme.ambientColor, Theme.bg], 4.5, Theme.text)

    onExplicitIdChanged: if (explicitId) {
        selectedId = explicitId;
        libraryOnly = false;
    }
    onServicesChanged: if (selectedId && !services.some(s => s.id === selectedId)) selectedId = ""
    // Ctrl+K opens the same empty discovery page as the Explore shortcut.
    // Keep that visible choice when the first character is entered.
    Component.onCompleted: if (!selectedId && !store.trimmedQuery && sourceId) selectedId = sourceId

    function choose(target) {
        selectedId = target;
        libraryOnly = !target;
        if (!target) store.clearSourceResults();
        else store.searchPlugin(target, store.trimmedQuery, "track", 0);
    }

    function startSource(item, origin, tracks, index) {
        if (playbackBusy || !sourceId) return;
        const keyboard = origin && (origin.showGlyphKeyFocus ?? origin.visualFocus);
        const started = !item ? store.retryPluginPlayback()
            : tracks ? store.playPluginTracks(sourceId, tracks, index)
            : store.playPluginTrack(sourceId, item);
        if (started && preparing) {
            pendingSource = sourceId;
            pendingOrigin = origin;
            pendingKeyboard = !!keyboard;
            cancelSource.forceActiveFocus(keyboard ? Qt.TabFocusReason : Qt.MouseFocusReason);
        }
    }

    function abandonSource() {
        if (!pendingSource) return;
        pendingOrigin = null;
        pendingSource = "";
        finishing = false;
        if (pluginBridge && pluginBridge.pluginPlayPending)
            pluginBridge.cancelPluginPlay();
    }

    onPreparingChanged: {
        if (!preparing && pendingSource) {
            const restore = cancelSource.activeFocus ? pendingOrigin : null;
            const keyboard = pendingKeyboard;
            pendingSource = "";
            pendingOrigin = null;
            finishing = false;
            if (restore) Qt.callLater(function () {
                if (root.visible && !root.preparing && restore && restore.visible && restore.enabled
                    && (!root.Window.window?.activeFocusItem || root.Window.window.activeFocusItem === root
                        || root.Window.window.activeFocusItem === cancelSource))
                    restore.forceActiveFocus(keyboard ? Qt.TabFocusReason : Qt.MouseFocusReason);
            });
        }
    }
    onSourceIdChanged: if (sourceId !== pendingSource) abandonSource()
    onVisibleChanged: if (!visible) abandonSource()
    Component.onDestruction: abandonSource()

    function focusFirstResult() {
        if (store.commandQuery && commandResults.count > 0) {
            commandResults.itemAt(0).forceActiveFocus();
        } else if (remote) {
            if (browser.typing) {
                browser.firstOnReply = true;
                choose(sourceId);
            } else if (pluginDetail) {
                back.forceActiveFocus(Qt.TabFocusReason);
            } else {
                browser.first();
            }
        } else if (trackResults.count > 0) {
            trackResults.itemAt(0).focusTrack();
        } else if (albumResults.count > 0) {
            albumResults.itemAt(0).forceActiveFocus();
        } else if (artistResults.count > 0) {
            artistResults.itemAt(0).forceActiveFocus();
        } else if (clearQuery.visible) {
            clearQuery.forceActiveFocus();
        }
    }

    readonly property bool hasResults: store.searchTrackResults.length > 0
                                       || store.searchAlbumResults.length > 0
                                       || store.searchArtistResults.length > 0
                                       || store.searchCommandResults.length > 0
    readonly property var pluginDetail: store.pluginDetail

    function usableCapabilities(source) {
        const caps = (source && source.capabilities) || [];
        return source && source.sessionOnly === true
             ? caps.filter(cap => cap !== "download" && !cap.startsWith("import_"))
             : caps;
    }

    component Choice: GestureButton {
        id: choice
        required property bool selected
        property bool quiet: false
        property real limit: sources.width
        padding: 0
        width: Math.max(0, Math.min(limit, title.implicitWidth + (quiet ? 12 : 28)))
        height: 32
        Accessible.name: text
        Accessible.role: Accessible.PageTab
        Accessible.selected: selected
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        contentItem: Text {
            id: title
            text: choice.text
            textFormat: Text.PlainText
            font.family: Theme.font
            font.pixelSize: 13
            font.weight: choice.selected ? 650 : 500
            color: choice.selected || choice.hovered ? Theme.text : Theme.textSecondary
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            scale: 1 - 0.035 * choice.gesture.press
        }
        background: Rectangle {
            radius: 16
            color: choice.selected && !choice.quiet ? Theme.navActive
                : choice.hovered || choice.visualFocus ? Theme.hover : "transparent"
            border.color: choice.visualFocus ? root.accentInk : Theme.navActiveBorder
            border.width: choice.visualFocus || choice.selected && !choice.quiet ? 1 : 0
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
            Rectangle {
                visible: choice.quiet
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                height: 2
                width: Math.min(36, parent.width - 12)
                radius: 1
                opacity: choice.selected ? 1 : 0
                color: root.accentInk
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
            }
        }
    }

    Column {
        id: header
        x: root.inset
        width: Math.max(0, parent.width - x * 2)
        y: 14
        spacing: 8
        Item {
            width: parent.width
            height: root.pluginDetail ? 38 : 45
            IconButton {
                id: back
                objectName: "pluginDetailBack"
                visible: !!root.pluginDetail
                anchors.verticalCenter: parent.verticalCenter
                icon: "arrow-left"
                tooltip: qsTr("Volver")
                onClicked: root.store.closePluginDetail()
            }
            Text {
                anchors.left: parent.left
                anchors.leftMargin: back.visible ? 42 : 0
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: controls.left
                anchors.rightMargin: 10
                text: root.pluginDetail ? root.serviceName
                    : root.store.trimmedQuery || (root.remote ? qsTr("Explorar") : qsTr("Buscar en tu biblioteca"))
                textFormat: Text.PlainText
                color: root.pluginDetail ? Theme.textSecondary : Theme.text
                font.family: Theme.display
                font.pixelSize: root.pluginDetail ? 14 : root.width < 500 ? 24 : 32
                font.weight: root.pluginDetail ? 600 : 700
                font.letterSpacing: root.pluginDetail ? 0 : -0.6
                elide: Text.ElideRight
            }
            Row {
                id: controls
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6

                ActionButton {
                    id: clearQuery
                    visible: !root.pluginDetail && !!root.store.searchQuery
                    text: qsTr("Limpiar")
                    icon: "close"
                    small: true
                    onClicked: {
                        root.store.searchQuery = "";
                        root.store.clearSourceResults();
                    }
                }
                IconButton {
                    objectName: "pluginExploreRefresh"
                    visible: browser.visible && browser.discovery
                    enabled: !browser.loading
                    tooltip: qsTr("Actualizar %1").arg(root.serviceName)
                    icon: "refresh"
                    onClicked: root.store.refreshPluginHome(true)
                }
            }
        }

        Text {
            width: parent.width
            visible: !root.remote
            text: root.store.commandQuery ? qsTr("Elige un comando para ejecutarlo")
                : qsTr("Filtra con artist:, album: o genre:   /   Escribe > para ver los comandos")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            textFormat: Text.PlainText
            elide: Text.ElideRight
        }

        Column {
            id: sources
            width: parent.width
            spacing: 8
            visible: !root.store.commandQuery && !root.localFilter && !root.pluginDetail && root.services.length > 0
            readonly property var source: {
                if (root.store.activeSource) return root.store.activeSource;
                if (root.libraryOnly) return null;
                const id = root.selectedId || (!root.store.trimmedQuery ? root.store.pluginHomeSourceId : "");
                return root.services.find(s => s.id === id) || null;
            }
            readonly property var caps: root.usableCapabilities(source)

            Flow {
                width: parent.width
                spacing: 6
                Choice {
                    objectName: "pluginLocalLibrary"
                    text: qsTr("Tu biblioteca")
                    selected: !root.remote
                    onClicked: root.choose("")
                }
                Repeater {
                    model: root.services
                    Choice {
                        required property var modelData
                        objectName: "pluginSelect-" + modelData.id
                        readonly property string label: modelData.name || modelData.id
                        selected: root.sourceId === modelData.id
                        text: root.store.trimmedQuery && (!selected || browser.typing)
                            ? qsTr("Buscar en %1").arg(label) : label
                        enabled: !(root.store.pluginSearching && selected)
                        onClicked: root.choose(modelData.id)
                    }
                }
            }
            Flow {
                width: parent.width
                spacing: 10
                visible: root.remote && !!root.store.trimmedQuery && browser.submitted && sources.caps.includes("home")
                Repeater {
                    model: [
                        { kind: "track", label: qsTr("Canciones") },
                        { kind: "album", label: qsTr("Álbumes") },
                        { kind: "artist", label: qsTr("Artistas") },
                        { kind: "playlist", label: qsTr("Listas") }
                    ]
                    Choice {
                        required property var modelData
                        objectName: "pluginKind-" + modelData.kind
                        text: modelData.label
                        selected: root.store.pluginSearchKind === modelData.kind
                        quiet: true
                        enabled: !root.store.pluginSearching
                        onClicked: root.store.searchPlugin(root.sourceId, root.store.trimmedQuery, modelData.kind, 0)
                    }
                }
            }

            // Only show notices for the enabled Audius source. External links
            // are fixed here, never taken from plugin or track input.
            Flow {
                objectName: "audius-notices"
                width: parent.width
                onWidthChanged: if (visible) forceLayout()
                spacing: 6
                visible: !root.pluginDetail
                         && (sources.source ? [sources.source] : root.store.searchSources)
                            .some(p => p.id === "audius" && (p.allowedDomains || []).includes("api.audius.co"))

                Text {
                    width: Math.min(implicitWidth, parent.width)
                    height: Math.max(28, implicitHeight)
                    verticalAlignment: Text.AlignVCenter
                    text: qsTr("Audius recibe tu consulta al buscar en su catálogo.")
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
                ActionButton {
                    small: true
                    text: qsTr("Términos de la API")
                    onClicked: shell.openExternal("https://audius.co/documents/ApiTerms.pdf")
                }
                ActionButton {
                    small: true
                    text: qsTr("Privacidad")
                    onClicked: shell.openExternal("https://audius.co/documents/PrivacyPolicy.pdf")
                }
                ActionButton {
                    small: true
                    text: qsTr("Licencia OML")
                    onClicked: shell.openExternal("https://openaudiofoundation.org/open-music-license.pdf")
                }
            }
        }
        Item {
            visible: root.remote && (!!root.pendingSource || root.preparingNext || root.retryable)
            width: parent.width
            height: 30
            Text {
                width: Math.max(0, parent.width - Math.max(cancelSource.width, retry.width) - 12)
                anchors.verticalCenter: parent.verticalCenter
                text: root.preparingNext ? qsTr("Preparando la siguiente pista…") : root.pendingSource
                    ? (root.finishing ? qsTr("Terminando la solicitud…") : qsTr("Preparando la reproducción…"))
                    : qsTr("No se pudo reproducir «%1».").arg(root.store.pluginPlaybackRetry?.title || "")
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
                elide: Text.ElideRight
            }
            ActionButton {
                id: cancelSource
                objectName: "cancel-plugin-play"
                anchors.right: parent.right
                visible: !!root.pendingSource || root.preparingNext
                small: true
                text: root.preparingNext ? qsTr("Cancelar salto") : qsTr("Cancelar carga")
                Accessible.name: root.preparingNext ? qsTr("Cancelar el salto a la siguiente pista")
                    : qsTr("Cancelar la reproducción pendiente")
                enabled: !root.finishing
                onClicked: {
                    if (root.preparingNext) {
                        root.store.cancelRemoteNext();
                        return;
                    }
                    if (!root.pluginBridge.cancelPluginPlay() && root.preparing)
                        root.finishing = true;
                }
            }
            ActionButton {
                id: retry
                objectName: "pluginPlaybackRetry"
                anchors.right: parent.right
                visible: !root.pendingSource && root.retryable
                enabled: !root.playbackBusy
                small: true
                text: qsTr("Reintentar")
                icon: "refresh"
                onClicked: root.startSource(null, retry, null, 0)
            }
        }
        Rectangle { width: parent.width; height: 1; color: Theme.border }
    }

    PluginBrowser {
        id: browser
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        anchors.leftMargin: root.inset
        anchors.rightMargin: root.inset - 8
        visible: root.remote
        source: sources.source
        store: root.store
        capabilities: sources.caps
        busy: root.playbackBusy
        onPlayRequested: (item, origin, tracks, index) => root.startSource(item, origin, tracks, index)
        onDetailEntered: keyboard => {
            if (keyboard) back.forceActiveFocus(Qt.TabFocusReason);
        }
    }

    Flickable {
        id: scroller
        visible: !root.remote
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: results.height + 32
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: results
            x: Theme.pagePadding
            y: 16
            width: Math.min(1080, parent.width - Theme.pagePadding * 2)
            spacing: 24

            Rectangle {
                objectName: "sourcesHint"
                width: parent.width
                visible: !root.store.commandQuery && !sources.source
                         && (root.store.searchSources || []).length === 0
                height: hintRow.implicitHeight + 20
                radius: Theme.radiusMd
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder

                Row {
                    id: hintRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10

                    AppIcon {
                        id: hintIcon
                        width: 16
                        height: 16
                        anchors.verticalCenter: parent.verticalCenter
                        name: "radio"
                        color: Theme.textSecondary
                    }

                    Text {
                        id: hintText
                        width: parent.width - hintIcon.width - hintButton.width - 20
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("¿Buscas radio u otros catálogos? Añade plugins desde Fuentes.")
                        textFormat: Text.PlainText
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    ActionButton {
                        id: hintButton
                        anchors.verticalCenter: parent.verticalCenter
                        small: true
                        text: qsTr("Abrir Fuentes")
                        icon: "radio"
                        onClicked: root.store.go("sources")
                    }
                }
            }

            // Commands
            Column {
                width: parent.width
                spacing: 10
                visible: root.store.commandQuery

                Text {
                    text: qsTr("Comandos")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 2

                    Repeater {
                        id: commandResults
                        model: root.store.searchCommandResults

                        Rectangle {
                            id: commandRow
                            required property var modelData
                            width: results.width
                            height: 46
                            radius: Theme.radiusSm
                            color: commandPointer.containsMouse || activeFocus ? Theme.hover : "transparent"
                            border.width: activeFocus ? 2 : 0
                            border.color: Theme.focusRing
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.title
                            Accessible.onPressAction: run()
                            Keys.onPressed: function (event) {
                                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                    run();
                                    event.accepted = true;
                                }
                            }
                            function run() {
                                root.store.runCommand(modelData.id);
                                if (modelData.id === "library" || modelData.id === "settings")
                                    root.store.clearSourceResults();
                            }

                            Rectangle {
                                x: 8
                                width: 30
                                height: 30
                                radius: Theme.radiusSm
                                anchors.verticalCenter: parent.verticalCenter
                                color: Theme.coverBg
                                border.width: 1
                                border.color: Theme.border

                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    name: commandRow.modelData.id === "settings" ? "settings"
                                          : commandRow.modelData.id === "queue" ? "queue"
                                          : commandRow.modelData.id === "eq" ? "eq"
                                          : commandRow.modelData.id === "shuffle" ? "shuffle"
                                          : commandRow.modelData.id === "library" ? "library"
                                          : commandRow.modelData.id === "nowplaying" ? "lyrics" : "play"
                                    color: Theme.textSecondary
                                }
                            }

                            Text {
                                x: 50
                                y: 7
                                text: commandRow.modelData.title
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }

                            Text {
                                x: 50
                                y: 25
                                text: commandRow.modelData.subtitle
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: commandPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    commandRow.forceActiveFocus();
                                    commandRow.run();
                                }
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 1
                                color: Theme.border
                            }
                        }
                    }
                }
            }

            // The sidebar owns the input; this page explains the searchable catalog.
            Rectangle {
                width: parent.width
                height: searchPrimer.implicitHeight + 36
                radius: Theme.radiusLg
                color: Theme.glassPanel
                border.width: 1
                border.color: Theme.glassBorder
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0 && root.store.trackCount > 0

                Column {
                    id: searchPrimer
                    x: 18
                    y: 17
                    width: parent.width - 36
                    spacing: 8
                    Text {
                        width: parent.width
                        text: qsTr("Encuentra una canción, un artista o un disco")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 22
                        font.weight: 650
                        wrapMode: Text.WordWrap
                    }
                    Text {
                        width: parent.width
                        text: qsTr("Escribe en la búsqueda lateral. Usa artist:, album: o genre: para acotar los resultados.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                }
            }

            EmptyState {
                width: parent.width
                height: 230
                visible: !sources.source && !root.store.commandQuery && root.store.trackCount === 0
                icon: "folder"
                title: qsTr("Busca en tu música")
                body: root.store.folderFeedback || qsTr("Añade una carpeta para encontrar canciones, álbumes y artistas.")
                actionText: root.store.scanning ? "" : qsTr("Añadir carpeta")
                onAction: root.store.requestMusicFolder()
            }

            // Idle: commands and recent
            Column {
                width: parent.width
                spacing: 10
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0

                Text {
                    text: qsTr("Atajos")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 2

                    Repeater {
                        model: root.store.commandList.slice(0, 6)

                        Rectangle {
                            id: shortcutRow
                            required property var modelData
                            width: results.width
                            height: 38
                            radius: Theme.radiusSm
                            color: shortcutPointer.containsMouse ? Theme.hover : "transparent"

                            Text {
                                x: 10
                                anchors.verticalCenter: parent.verticalCenter
                                text: "> " + shortcutRow.modelData.id
                                color: Theme.text
                                font.family: Theme.mono
                                font.pixelSize: 12
                            }

                            Text {
                                x: 180
                                anchors.verticalCenter: parent.verticalCenter
                                text: shortcutRow.modelData.title
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                            }

                            MouseArea {
                                id: shortcutPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    root.store.searchQuery = ">" + shortcutRow.modelData.id;
                                }
                            }
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 12
                visible: !sources.source && !root.store.commandQuery && root.store.trimmedQuery.length === 0
                         && root.store.recentTracks.length > 0

                Text {
                    text: qsTr("Escuchado recientemente")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Column {
                    width: parent.width
                    spacing: 0

                    Repeater {
                        model: root.store.recentTracks.slice(0, 6)

                        Item {
                            required property var modelData
                            required property int index
                            width: results.width
                            height: 54

                            TrackRow {
                                width: parent.width
                                store: root.store
                                track: parent.modelData
                                index: parent.index
                                showAlbum: true
                            }
                        }
                    }
                }
            }

            // Track results
            Column {
                width: parent.width
                spacing: 10
                visible: !root.store.commandQuery && root.store.searchTrackResults.length > 0

                Item {
                    width: parent.width
                    height: 30

                    Text {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: trackResults.count < root.store.searchTrackResults.length
                              ? qsTr("Canciones · %1 de %2").arg(trackResults.count).arg(root.store.searchTrackResults.length)
                              : qsTr("Canciones · %1").arg(trackResults.count)
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 600
                        font.letterSpacing: 0
                    }

                    ActionButton {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.store.searchTrackResults.length === 1
                              ? qsTr("Reproducir 1 resultado")
                              : qsTr("Reproducir %1 resultados").arg(root.store.searchTrackResults.length)
                        icon: "play"
                        small: true
                        onClicked: root.store.playTracksList(root.store.searchTrackResults, 0)
                    }
                }

                Column {
                    width: parent.width
                    spacing: 0

                    Repeater {
                        id: trackResults
                        model: root.store.searchTrackResults.slice(0, 12)

                        Item {
                            id: trackResult
                            required property var modelData
                            required property int index
                            width: results.width
                            height: 54
                            function focusTrack() { trackResultRow.forceActiveFocus(); }

                            TrackRow {
                                id: trackResultRow
                                width: parent.width
                                store: root.store
                                track: trackResult.modelData
                                index: trackResult.index
                                externalPlayback: true
                                onPlayRequested: root.store.playTracksList(root.store.searchTrackResults, trackResult.index)
                                showAlbum: true
                            }
                        }
                    }
                }
            }

            // Album results
            Column {
                width: parent.width
                spacing: 12
                visible: !root.store.commandQuery && root.store.searchAlbumResults.length > 0

                Text {
                    text: qsTr("Álbumes")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Flow {
                    width: parent.width
                    spacing: 16

                    Repeater {
                        id: albumResults
                        model: root.store.searchAlbumResults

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

            // Artist results
            Column {
                width: parent.width
                spacing: 12
                visible: !root.store.commandQuery && root.store.searchArtistResults.length > 0

                Text {
                    text: qsTr("Artistas")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Flow {
                    width: parent.width
                    spacing: 12

                    Repeater {
                        id: artistResults
                        model: root.store.searchArtistResults

                        Rectangle {
                            id: searchArtistTile
                            required property var modelData
                            width: 180
                            height: 52
                            radius: Theme.radiusSm
                            color: searchArtistPointer.containsMouse ? Theme.hover : "transparent"
                            border.width: 1
                            border.color: activeFocus ? Theme.focusRing : Theme.border
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.name
                            Accessible.onPressAction: root.store.openArtist(modelData.name)
                            Keys.onPressed: function (event) {
                                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                    root.store.openArtist(modelData.name);
                                    event.accepted = true;
                                }
                            }

                            CoverArt {
                                x: 8
                                width: 36
                                height: 36
                                radius: 5
                                anchors.verticalCenter: parent.verticalCenter
                                title: searchArtistTile.modelData.name
                                source: searchArtistTile.modelData.artworkId
                                        ? root.store.fileUrl(searchArtistTile.modelData.artworkId) : ""
                            }

                            Text {
                                x: 54
                                width: parent.width - 62
                                y: 9
                                text: searchArtistTile.modelData.name
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                                elide: Text.ElideRight
                            }

                            Text {
                                x: 54
                                y: 28
                                text: searchArtistTile.modelData.trackCount
                                      + (searchArtistTile.modelData.trackCount === 1 ? qsTr(" canción") : qsTr(" canciones"))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: searchArtistPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.store.openArtist(searchArtistTile.modelData.name)
                            }
                        }
                    }
                }
            }

            EmptyState {
                width: parent.width
                height: 280
                visible: !root.store.commandQuery && root.store.trackCount > 0 && root.store.trimmedQuery.length > 0 && !root.hasResults && !sources.source
                icon: "search"
                title: qsTr("Sin resultados")
                body: qsTr("Prueba con otro título, artista o género. También puedes escribir > para ver los comandos.")
                actionText: qsTr("Limpiar búsqueda")
                onAction: root.store.searchQuery = ""
            }
        }
    }
}
