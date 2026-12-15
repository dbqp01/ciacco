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
    readonly property string sourceId: sources.source ? sources.source.id : ""
    property string pendingSource: ""
    property var pendingOrigin: null
    property bool finishing: false

    function startSource(item, origin) {
        if (preparing || !sourceId) return;
        if (store.playPluginTrack(sourceId, item) && preparing) {
            pendingSource = sourceId;
            pendingOrigin = origin;
            cancelSource.forceActiveFocus(Qt.TabFocusReason);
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
            pendingSource = "";
            pendingOrigin = null;
            finishing = false;
            if (restore) Qt.callLater(function () {
                if (root.visible && !root.preparing && restore && restore.visible && restore.enabled
                    && (!root.Window.window?.activeFocusItem || root.Window.window.activeFocusItem === root
                        || root.Window.window.activeFocusItem === cancelSource))
                    restore.forceActiveFocus(Qt.TabFocusReason);
            });
        }
    }
    onSourceIdChanged: if (sourceId !== pendingSource) abandonSource()
    onVisibleChanged: if (!visible) abandonSource()
    Component.onDestruction: abandonSource()

    function focusFirstResult() {
        if (store.commandQuery && commandResults.count > 0) {
            commandResults.itemAt(0).forceActiveFocus();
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

    component PluginHeading: Text {
        color: Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 11
        font.weight: 600
    }

    component PluginTrackRow: Item {
        id: trackRow
        required property var modelData
        readonly property var source: root.store.activeSource
        readonly property var caps: root.usableCapabilities(source)
        readonly property string pluginId: source ? source.id : ""
        width: parent ? parent.width : 0
        height: 52

        IconButton {
            id: trackPlay
            enabled: !root.preparing
            anchors.verticalCenter: parent.verticalCenter
            visible: trackRow.caps.includes("stream")
            icon: "play"
            tooltip: qsTr("Reproducir %1").arg(trackRow.modelData.title || "")
            onClicked: root.startSource(trackRow.modelData, trackPlay)
        }
        Column {
            anchors.left: parent.left
            anchors.leftMargin: trackPlay.visible ? trackPlay.width + 12 : 0
            anchors.right: trackDownload.left
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Text {
                width: parent.width
                text: trackRow.modelData.title || trackRow.modelData.remoteId || ""
                textFormat: Text.PlainText
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: 600
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                visible: text.length > 0
                text: [(trackRow.modelData.artists || []).join(", "),
                       trackRow.modelData.album || ""].filter(Boolean).join("  /  ")
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
            }
        }
        ActionButton {
            id: trackDownload
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: trackRow.caps.includes("download")
            text: qsTr("Descargar")
            small: true
            onClicked: root.store.downloadPluginTrack(trackRow.pluginId, trackRow.modelData)
        }
    }

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 90

        Text {
            x: Theme.pagePadding
            y: 12
            width: parent.width - Theme.pagePadding * 2 - 100
            text: root.store.trimmedQuery || (sources.source ? sources.source.name : qsTr("Buscar en tu biblioteca"))
            textFormat: Text.PlainText
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 32
            font.weight: 700
            font.letterSpacing: -0.6
            elide: Text.ElideRight
        }

        Text {
            x: Theme.pagePadding
            y: 58
            visible: !root.pendingSource
            textFormat: Text.PlainText
            width: parent.width - Theme.pagePadding * 2
            text: root.store.commandQuery ? qsTr("Elige un comando para ejecutarlo")
                : sources.source ? (root.store.trimmedQuery ? qsTr("Biblioteca y %1").arg(sources.source.name)
                    : qsTr("Escribe en Buscar y elige la fuente que quieras consultar."))
                : qsTr("Filtra con artist:, album: o genre:   /   Escribe > para ver los comandos")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            elide: Text.ElideRight
        }

        Item {
            visible: !!root.pendingSource
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: Theme.pagePadding
            y: 51
            height: 28

            Text {
                anchors.left: parent.left
                anchors.right: cancelSource.left
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                text: root.finishing ? qsTr("Terminando la solicitud…") : qsTr("Preparando la reproducción…")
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
                small: true
                text: qsTr("Cancelar")
                Accessible.name: qsTr("Cancelar la reproducción pendiente")
                enabled: !root.finishing
                onClicked: {
                    if (!root.pluginBridge.cancelPluginPlay() && root.preparing)
                        root.finishing = true;
                }
            }
        }

        ActionButton {
            id: clearQuery
            anchors.right: parent.right
            anchors.rightMargin: Theme.pagePadding
            anchors.top: parent.top
            anchors.topMargin: 30
            visible: root.store.searchQuery.length > 0
            text: qsTr("Limpiar")
            icon: "close"
            small: true
            onClicked: {
                root.store.searchQuery = "";
                root.store.clearSourceResults();
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.border
        }
    }

    Flickable {
        id: scroller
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

            Column {
                id: sources
                width: results.width
                spacing: 12
                visible: !root.store.commandQuery && root.store.searchSources.length > 0
                readonly property var source: root.store.activeSource
                readonly property var caps: root.usableCapabilities(source)

                Flow {
                    width: parent.width
                    spacing: 8
                    Repeater {
                        model: root.store.searchSources
                        ActionButton {
                            required property var modelData
                            readonly property string label: modelData.name || modelData.id
                            text: root.store.trimmedQuery ? qsTr("Buscar en %1").arg(label) : qsTr("Explorar %1").arg(label)
                            icon: "search"
                            primary: sources.source !== null && sources.source.id === modelData.id
                            enabled: !root.store.pluginSearching
                            onClicked: root.store.searchPlugin(modelData.id, root.store.trimmedQuery, "track", 0)
                        }
                    }
                    ActionButton {
                        visible: !!sources.source
                        text: qsTr("Solo biblioteca")
                        onClicked: root.store.clearSourceResults()
                    }
                }

                Column {
                    objectName: "pluginDetail"
                    visible: !!root.pluginDetail
                    width: parent.width
                    spacing: 12

                    ActionButton {
                        small: true
                        objectName: "pluginDetailBack"
                        icon: "chevron-left"
                        text: qsTr("Volver")
                        enabled: !root.store.pluginDetailLoading
                        onClicked: root.store.closePluginDetail()
                    }

                    Row {
                        width: parent.width
                        spacing: 14

                        CoverArt {
                            width: 84
                            height: 84
                            radius: Theme.radiusMd
                            title: root.pluginDetail ? (root.pluginDetail.title || "") : ""
                            source: root.pluginDetail ? (root.pluginDetail.artworkUrl || "") : ""
                        }

                        Column {
                            width: parent.width - 84 - 14
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4

                            Text {
                                width: parent.width
                                text: root.pluginDetail ? (root.pluginDetail.title || qsTr("Detalle")) : ""
                                textFormat: Text.PlainText
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 22
                                font.weight: 700
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                visible: text.length > 0
                                text: root.pluginDetail ? (root.pluginDetail.subtitle || "") : ""
                                textFormat: Text.PlainText
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                visible: root.store.pluginDetailLoading === true
                                text: qsTr("Cargando…")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                            }
                            Text {
                                width: parent.width
                                visible: (root.store.pluginDetailError || "").length > 0
                                text: root.store.pluginDetailError || ""
                                textFormat: Text.PlainText
                                color: Theme.danger
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    Text {
                        width: parent.width
                        visible: !!root.pluginDetail && String(root.pluginDetail.description || "").length > 0
                        text: root.pluginDetail ? (root.pluginDetail.description || "") : ""
                        textFormat: Text.PlainText
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        lineHeight: 1.4
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        width: parent.width
                        visible: !!root.pluginDetail && root.pluginDetail.incomplete === true
                        text: qsTr("La fuente devolvió solo parte de esta playlist; se muestran las pistas disponibles.")
                        textFormat: Text.PlainText
                        color: Theme.warning
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }

                    Flow {
                        width: parent.width
                        spacing: 8
                        visible: !!root.pluginDetail && root.store.pluginDetailLoading !== true

                        ActionButton {
                            visible: !!root.pluginDetail && root.pluginDetail.kind === "playlist"
                                     && sources.caps.includes("import_playlists")
                            text: qsTr("Importar playlist")
                            small: true
                            onClicked: root.store.importPluginPlaylist(sources.source ? sources.source.id : "",
                                                                       root.pluginDetail.remoteId)
                        }
                        ActionButton {
                            visible: !!root.pluginDetail && root.pluginDetail.kind === "artist"
                                     && String(root.pluginDetail.radioId || "").length > 0
                                     && sources.caps.includes("search")
                            text: qsTr("Radio del artista")
                            icon: "radio"
                            small: true
                            onClicked: root.store.openPluginRadio(sources.source ? sources.source.id : "",
                                                                  "artist", root.pluginDetail.radioId,
                                                                  (root.pluginDetail.title || "") + " · Radio")
                        }
                        ActionButton {
                            visible: !!root.pluginDetail && root.pluginDetail.kind === "related"
                                     && sources.caps.includes("search")
                            text: qsTr("Radio de esta pista")
                            icon: "radio"
                            small: true
                            onClicked: root.store.openPluginRadio(sources.source ? sources.source.id : "",
                                                                  "track", root.pluginDetail.remoteId,
                                                                  root.pluginDetail.title || "")
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 2
                        visible: !!root.pluginDetail && (root.pluginDetail.tracks || []).length > 0
                        PluginHeading {
                            text: root.pluginDetail && root.pluginDetail.kind === "artist"
                                  ? qsTr("Pistas populares")
                                  : root.pluginDetail && root.pluginDetail.kind === "radio"
                                  ? qsTr("Pistas de radio") : qsTr("Pistas")
                        }
                        Repeater {
                            model: root.pluginDetail ? root.pluginDetail.tracks : []
                            PluginTrackRow {}
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 2
                        visible: !!root.pluginDetail && (root.pluginDetail.otherVersions || []).length > 0
                        PluginHeading { text: qsTr("Otras versiones") }
                        Repeater {
                            model: root.pluginDetail ? root.pluginDetail.otherVersions : []
                            PluginTrackRow {}
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 6
                        visible: !!root.pluginDetail && (root.pluginDetail.albums || []).length > 0
                        PluginHeading { text: qsTr("Álbumes") }
                        Flow {
                            width: parent.width
                            spacing: 6
                            Repeater {
                                model: root.pluginDetail ? root.pluginDetail.albums : []
                                ActionButton {
                                    required property var modelData
                                    text: (modelData.title || modelData.remoteId || "")
                                          + (modelData.year ? " · " + modelData.year : "")
                                    small: true
                                    onClicked: root.store.openPluginAlbum(sources.source ? sources.source.id : "",
                                                                          modelData.remoteId, modelData.title)
                                }
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 6
                        visible: !!root.pluginDetail && (root.pluginDetail.playlists || []).length > 0
                        PluginHeading { text: qsTr("Playlists") }
                        Repeater {
                            model: root.pluginDetail ? root.pluginDetail.playlists : []
                            Row {
                                required property var modelData
                                width: parent ? parent.width : 0
                                spacing: 8
                                ActionButton {
                                    text: (modelData.title || modelData.remoteId || "")
                                          + (modelData.trackCount ? " · " + qsTr("%1 pistas").arg(modelData.trackCount) : "")
                                    small: true
                                    onClicked: root.store.openPluginPlaylist(sources.source ? sources.source.id : "",
                                                                             modelData.remoteId, modelData.title)
                                }
                                ActionButton {
                                    visible: sources.caps.includes("import_playlists")
                                    text: qsTr("Importar")
                                    small: true
                                    onClicked: root.store.importPluginPlaylist(sources.source ? sources.source.id : "",
                                                                              modelData.remoteId)
                                }
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 6
                        visible: !!root.pluginDetail && (root.pluginDetail.similarArtists || []).length > 0
                        PluginHeading { text: qsTr("Artistas similares") }
                        Flow {
                            width: parent.width
                            spacing: 6
                            Repeater {
                                model: root.pluginDetail ? root.pluginDetail.similarArtists : []
                                ActionButton {
                                    required property var modelData
                                    text: modelData.name || modelData.remoteId || ""
                                    small: true
                                    onClicked: root.store.openPluginArtist(sources.source ? sources.source.id : "",
                                                                            modelData.remoteId, modelData.name)
                                }
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 6
                        visible: !!root.pluginDetail && (root.pluginDetail.artists || []).length > 0
                        PluginHeading { text: qsTr("Artistas") }
                        Flow {
                            width: parent.width
                            spacing: 6
                            Repeater {
                                model: root.pluginDetail ? root.pluginDetail.artists : []
                                ActionButton {
                                    required property var modelData
                                    text: modelData.name || modelData.remoteId || ""
                                    small: true
                                    onClicked: root.store.openPluginArtist(sources.source ? sources.source.id : "",
                                                                            modelData.remoteId, modelData.name)
                                }
                            }
                        }
                    }

                    Text {
                        width: parent.width
                        visible: !!root.pluginDetail && root.store.pluginDetailLoading !== true
                                 && !root.store.pluginDetailError
                                 && (root.pluginDetail.tracks || []).length === 0
                                 && (root.pluginDetail.otherVersions || []).length === 0
                                 && (root.pluginDetail.albums || []).length === 0
                                 && (root.pluginDetail.playlists || []).length === 0
                                 && (root.pluginDetail.artists || []).length === 0
                                 && (root.pluginDetail.similarArtists || []).length === 0
                        text: qsTr("La fuente no devolvió pistas para este elemento.")
                        textFormat: Text.PlainText
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                    }
                }

                Row {
                    visible: !!sources.source && !root.pluginDetail
                    spacing: 6
                    Repeater {
                        model: [
                            { kind: "track", label: qsTr("Pistas") },
                            { kind: "album", label: qsTr("Álbumes") },
                            { kind: "artist", label: qsTr("Artistas") },
                            { kind: "playlist", label: qsTr("Playlists") }
                        ]
                        ActionButton {
                            required property var modelData
                            text: modelData.label
                            small: true
                            primary: root.store.pluginSearchKind === modelData.kind
                            enabled: !root.store.pluginSearching
                            onClicked: root.store.searchPlugin(sources.source.id,
                                                               root.store.trimmedQuery,
                                                               modelData.kind, 0)
                        }
                    }
                }

                // Only show notices for the enabled Audius source. External links
                // are fixed here, never taken from plugin or track input.
                Flow {
                    objectName: "audius-notices"
                    width: parent.width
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

                Text {
                    width: parent.width
                    visible: !!sources.source && !root.pluginDetail && root.store.pluginSearchResults.length === 0
                    text: root.store.pluginSearching ? qsTr("Consultando la fuente…")
                        : root.store.pluginSearchError || (root.store.trimmedQuery.length === 0
                            ? qsTr("Escribe en Buscar para explorar la fuente.")
                            : qsTr("No hay coincidencias en esta fuente."))
                    textFormat: Text.PlainText
                    color: root.store.pluginSearchError ? Theme.danger : Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    wrapMode: Text.Wrap
                }

                ListView {
                    id: sourceList
                    width: parent.width
                    height: Math.min(count, 6) * 56
                    visible: count > 0 && !root.pluginDetail
                    clip: true
                    model: sources.source ? root.store.pluginSearchResults : []
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    delegate: Item {
                        id: hit
                        required property var modelData
                        readonly property bool track: modelData.kind === "track"
                        readonly property bool artist: modelData.kind === "artist"
                        readonly property string detailText: {
                            if (modelData.kind === "artist") {
                                return [qsTr("Artista"), modelData.subscriberCount
                                        ? qsTr("%1 suscriptores").arg(modelData.subscriberCount)
                                        : ""].filter(Boolean).join("  ·  ");
                            }
                            if (modelData.kind === "playlist") {
                                return [modelData.trackCount
                                        ? qsTr("%1 pistas").arg(modelData.trackCount) : "",
                                        sources.source ? (sources.source.name || sources.source.id) : ""]
                                        .filter(Boolean).join("  /  ");
                            }
                            const parts = [(modelData.artists || []).join(", "), modelData.album,
                                           modelData.year || "",
                                           sources.source ? (sources.source.name || sources.source.id) : ""];
                            return parts.filter(Boolean).join("  /  ");
                        }
                        width: sourceList.width - 12
                        height: 56
                        IconButton {
                            id: playSource
                            enabled: !root.preparing
                            anchors.verticalCenter: parent.verticalCenter
                            visible: hit.track && sources.caps.includes("stream")
                            icon: "play"
                            tooltip: qsTr("Reproducir %1").arg(hit.modelData.title)
                            onClicked: root.startSource(hit.modelData, playSource)
                        }
                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: playSource.visible ? playSource.width + 12 : 0
                            anchors.right: actions.left
                            anchors.rightMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 3
                            Text {
                                width: parent.width
                                text: hit.modelData.title || hit.modelData.name || hit.modelData.remoteId || ""
                                textFormat: Text.PlainText
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 14
                                font.weight: 600
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: hit.detailText
                                visible: text.length > 0
                                textFormat: Text.PlainText
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }
                        }
                        Row {
                            id: actions
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6
                            ActionButton {
                                visible: (hit.artist || hit.modelData.kind === "album" || hit.modelData.kind === "playlist")
                                         && sources.caps.includes("search")
                                text: qsTr("Abrir")
                                small: true
                                onClicked: {
                                    const id = sources.source.id;
                                    const item = hit.modelData;
                                    if (item.kind === "artist")
                                        root.store.openPluginArtist(id, item.remoteId, item.name);
                                    else if (item.kind === "album")
                                        root.store.openPluginAlbum(id, item.remoteId, item.title);
                                    else
                                        root.store.openPluginPlaylist(id, item.remoteId, item.title);
                                }
                            }
                            ActionButton {
                                visible: hit.track && sources.caps.includes("download")
                                text: qsTr("Descargar")
                                small: true
                                onClicked: root.store.downloadPluginTrack(sources.source.id, hit.modelData)
                            }
                            ActionButton {
                                visible: hit.modelData.kind === "playlist" && sources.caps.includes("import_playlists")
                                text: qsTr("Importar")
                                small: true
                                onClicked: root.store.importPluginPlaylist(sources.source.id, hit.modelData.remoteId)
                            }
                        }
                        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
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
