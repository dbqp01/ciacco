pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

FocusScope {
    id: root
    objectName: "accountCollectionPanel"

    required property var store
    required property string collection
    required property string backLabel
    signal closeRequested()

    readonly property bool likes: collection === "likes"
    readonly property var providers: store.pluginAccountSources(collection)
    property string chosenSourceId: ""
    readonly property var selectedSource: providers.find(source => source.id === chosenSourceId)
        || (providers.length === 1 ? providers[0] : null)
    readonly property string sourceId: selectedSource?.id || ""
    readonly property string sourceName: selectedSource?.name || ""
    readonly property string access: sourceId ? store.pluginAccountAccess(sourceId, collection) : ""
    property var request: null
    property var rows: []
    property var nextPage: null
    property real failedPage: -1
    property bool loaded: false
    property bool initialAutoLoadChecked: false
    property bool componentReady: false
    property bool accessChangedSinceOpen: false
    readonly property bool loading: request !== null
    readonly property bool canAutoLoad: providers.length === 1 && !!sourceId
        && selectedSource?.sessionOnly !== true && access === "ready"
        && !loaded && !loading && failedPage < 0

    function clear() {
        request = null;
        rows = [];
        nextPage = null;
        failedPage = -1;
        loaded = false;
        shelf?.positionViewAtBeginning();
    }

    function maybeAutoLoad() {
        if (initialAutoLoadChecked || !visible) return;
        initialAutoLoadChecked = true;
        if (!accessChangedSinceOpen && canAutoLoad) fetch(0);
    }

    Component.onCompleted: {
        // Capture initial access synchronously so a mid-visit signed-out -> ready
        // transition before Qt.callLater drains never triggers an auto-load.
        if (access !== "ready") initialAutoLoadChecked = true;
        componentReady = true;
        Qt.callLater(maybeAutoLoad);
    }
    onVisibleChanged: if (visible) Qt.callLater(maybeAutoLoad)

    // A provider losing its connection, permission or account invalidates what
    // this visit saw. Do not fetch under a new connection without another click.
    onAccessChanged: {
        if (componentReady) accessChangedSinceOpen = true;
        if (access !== "ready") {
            initialAutoLoadChecked = true;
            clear();
        }
    }
    onCollectionChanged: clear()
    onSourceIdChanged: clear()

    function chooseSource(source) {
        chosenSourceId = source.id;
        // Showing a lone provider's connection state does not read its account.
        if (sourceId === source.id && !loaded && !loading && access === "ready") fetch(0);
    }

    function fetch(page) {
        if (access !== "ready" || loading) return;
        failedPage = -1;
        const id = store.requestPluginAccountCollection(sourceId, collection, page);
        if (typeof id !== "string" || !id) {
            failedPage = page;
            return;
        }
        request = {id, sourceId, collection, page};
    }

    function accept(id, pluginId, kind, page, result, error) {
        if (!request || request.id !== id || request.sourceId !== pluginId || request.collection !== kind
                || request.page !== page || pluginId !== sourceId || kind !== collection
                || !visible || access !== "ready") return;
        request = null;
        const items = likes ? result?.tracks : result?.playlists;
        if (error || !items || typeof items !== "object" || !Number.isInteger(items.length)) {
            failedPage = page;
            return;
        }
        const available = page > 0 ? rows.slice() : [];
        const seen = new Set(available.map(item => item.remoteId || ""));
        for (const item of Array.from(items)) {
            if (!item || typeof item.title !== "string" || !item.title.trim()) continue;
            const key = item.remoteId || "";
            if (key && seen.has(key)) continue;
            if (key) seen.add(key);
            available.push(item);
        }
        rows = available;
        nextPage = Number.isInteger(result.nextPage) && result.nextPage > page && result.nextPage <= 0xffffffff
            ? result.nextPage : null;
        loaded = true;
    }

    function playable(item) {
        return likes && access === "ready" && store.canPlayPluginAccountTrack(sourceId, item);
    }

    function play(item) {
        if (!playable(item)) return;
        const tracks = rows.filter(playable);
        const index = tracks.findIndex(track => track.remoteId === item.remoteId);
        if (index < 0) return;
        // The existing queue accepts at most 4000 tracks per selection.
        const limit = 4000;
        const start = Math.max(0, Math.min(index - limit / 2, tracks.length - limit));
        store.playPluginTracks(sourceId, tracks.slice(start, start + limit), index - start);
    }

    readonly property string message: {
        switch (access) {
        case "offline": return qsTr("Internet está desactivado en Ciacco. Tus archivos locales siguen disponibles.");
        case "disconnected": return qsTr("La fuente se desconectó. Vuelve a conectarla en Plugins.");
        case "checking": return qsTr("Comprobando el acceso de la cuenta…");
        case "signed-out": return qsTr("Conecta tu cuenta en Plugins para consultar su biblioteca.");
        case "denied": return qsTr("Esta sesión no da acceso a la biblioteca guardada de la fuente.");
        case "unavailable": return sourceId ? qsTr("Esta fuente no ofrece la consulta de esta colección.") : "";
        }
        if (!sourceId) return providers.length ? qsTr("Elige una fuente para consultar tu cuenta.")
                                              : qsTr("No hay fuentes que ofrezcan esta colección.");
        if (loading && request.page === 0) return qsTr("Cargando desde %1…").arg(sourceName);
        if (failedPage === 0) return qsTr("No se pudo consultar %1. Puedes volver a intentarlo.").arg(sourceName);
        if (loaded && !rows.length) {
            if (nextPage !== null) return qsTr("Esta página está vacía. Puedes cargar la siguiente.");
            return likes ? qsTr("Todavía no hay Me gusta en esta cuenta.")
                         : qsTr("Todavía no hay listas en esta cuenta.");
        }
        return "";
    }

    Connections {
        target: root.store
        function onPluginAccountCollectionReceived(requestId, pluginId, kind, page, result, error) {
            root.accept(requestId, pluginId, kind, page, result, error);
        }
    }

    Keys.onEscapePressed: event => {
        event.accepted = true;
        root.closeRequested();
    }

    component Copy: Text {
        font.family: Theme.font
        font.pixelSize: 13
        color: Theme.textSecondary
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }

    ListView {
        id: shelf
        objectName: "accountCollectionRows"
        anchors.fill: parent
        anchors.leftMargin: Theme.pagePadding
        anchors.rightMargin: Theme.pagePadding
        clip: true
        spacing: 6
        model: root.rows
        boundsBehavior: Flickable.StopAtBounds
        WheelFlow { view: shelf }
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        header: Column {
            width: shelf.width
            spacing: 9
            Component.onCompleted: Qt.callLater(() => {
                if (root.visible) back.forceActiveFocus(Qt.TabFocusReason);
            })

            Item { width: 1; height: 3 }
            ActionButton {
                id: back
                objectName: "accountCollectionBack"
                text: root.backLabel
                icon: "arrow-left"
                small: true
                onClicked: root.closeRequested()
            }
            Copy {
                objectName: "accountCollectionTitle"
                width: parent.width
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 26
                font.weight: 700
                text: root.likes ? (root.sourceName ? qsTr("Me gusta de %1").arg(root.sourceName) : qsTr("Me gusta de fuentes"))
                                 : (root.sourceName ? qsTr("Mis listas de %1").arg(root.sourceName) : qsTr("Mis listas"))
            }
            Copy {
                width: parent.width
                text: qsTr("Solo consulta. No cambia tu biblioteca local ni descarga archivos.")
            }
            Flow {
                id: sourceChips
                width: parent.width
                spacing: 7
                Repeater {
                    model: root.providers
                    delegate: GestureButton {
                        id: source
                        required property var modelData
                        objectName: "accountSource-" + modelData.id
                        text: modelData.name
                        hoverEnabled: true
                        focusPolicy: Qt.StrongFocus
                        Accessible.name: text
                        Accessible.selected: root.sourceId === modelData.id
                        width: Math.min(sourceChips.width, caption.implicitWidth + 20)
                        height: 32
                        onClicked: root.chooseSource(modelData)
                        Keys.onReturnPressed: clicked()
                        Keys.onEnterPressed: clicked()
                        background: Rectangle {
                            radius: 14
                            color: root.sourceId === source.modelData.id || source.hovered ? Theme.hover : Theme.glassCard
                            border.color: source.visualFocus ? Theme.focusRing : Theme.border
                        }
                        contentItem: Text {
                            id: caption
                            text: source.text
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 13
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            ToolTip.visible: truncated && source.hovered
                            ToolTip.text: text
                        }
                    }
                }
            }
            Copy {
                objectName: "accountCollectionStatus"
                width: parent.width
                text: root.message
                visible: !!text
            }
            ActionButton {
                objectName: "accountCollectionSources"
                visible: ["disconnected", "signed-out", "denied"].includes(root.access)
                text: qsTr("Ir a Plugins")
                icon: "settings"
                small: true
                onClicked: root.store.go("sources")
            }
            ActionButton {
                objectName: "accountCollectionInternet"
                visible: root.access === "offline"
                text: qsTr("Revisar acceso a Internet")
                small: true
                onClicked: root.store.openInternetSettings()
            }
            ActionButton {
                objectName: "accountCollectionLoad"
                visible: !!root.sourceId && root.access === "ready" && !root.loaded && !root.loading
                    && root.failedPage < 0
                text: qsTr("Cargar")
                primary: true
                small: true
                onClicked: root.fetch(0)
            }
            ActionButton {
                objectName: "accountCollectionRetry"
                visible: root.failedPage === 0 && root.access === "ready" && !root.loading
                text: qsTr("Reintentar")
                primary: true
                small: true
                onClicked: root.fetch(root.failedPage)
            }
            ActionButton {
                objectName: "accountCollectionRefresh"
                visible: root.loaded && root.access === "ready" && !root.loading
                    && root.failedPage < 0
                text: qsTr("Actualizar")
                icon: "refresh"
                small: true
                onClicked: root.fetch(0)
            }
            Copy {
                objectName: "accountCollectionNoPlaylistDetail"
                width: parent.width
                visible: !root.likes && root.rows.length > 0
                text: qsTr("Ciacco muestra estas listas, pero todavía no puede abrir su contenido aquí.")
            }
            Item { width: 1; height: 2 }
        }

        delegate: Rectangle {
            id: row
            required property var modelData
            required property int index
            objectName: "accountCollectionRow-" + index
            width: shelf.width
            height: Math.max(60, labels.implicitHeight + 16)
            radius: Theme.radiusSm
            color: Theme.glassCard
            border.color: Theme.border

            Column {
                id: labels
                anchors.left: parent.left
                anchors.leftMargin: 12
                anchors.right: playTrack.visible ? playTrack.left : parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                spacing: 4

                Copy {
                    objectName: "accountCollectionItemTitle"
                    width: parent.width
                    text: row.modelData.title
                    color: Theme.text
                    font.weight: 600
                }
                Flow {
                    width: parent.width
                    spacing: 8
                    Rectangle {
                        color: Theme.accentSoft
                        radius: height / 2
                        height: sourceChip.implicitHeight + 4
                        width: Math.min(parent.width, sourceChip.implicitWidth + 14)
                        Text {
                            id: sourceChip
                            objectName: "accountCollectionOrigin"
                            anchors.fill: parent
                            anchors.leftMargin: 7
                            anchors.rightMargin: 7
                            text: root.sourceName
                            textFormat: Text.PlainText
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 11
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                        }
                    }
                    Copy {
                        width: Math.min(parent.width, implicitWidth)
                        font.pixelSize: 12
                        text: root.likes ? (row.modelData.artists || []).join(", ")
                            : Number.isInteger(row.modelData.trackCount)
                                ? (row.modelData.trackCount === 1 ? qsTr("1 canción")
                                   : qsTr("%1 canciones").arg(row.modelData.trackCount)) : ""
                        visible: !!text
                    }
                }
            }
            ActionButton {
                id: playTrack
                objectName: "accountCollectionPlay-" + row.index
                visible: root.playable(row.modelData)
                anchors.right: parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Reproducir")
                Accessible.name: qsTr("Reproducir %1").arg(row.modelData.title)
                icon: "play"
                small: true
                onClicked: root.play(row.modelData)
                onActiveFocusChanged: if (activeFocus) shelf.positionViewAtIndex(row.index, ListView.Contain)
            }
        }

        footer: Column {
            width: shelf.width
            spacing: 6

            Item { width: 1; height: 2 }
            Copy {
                width: parent.width
                visible: !!text
                text: root.failedPage > 0 ? qsTr("No se pudo cargar la página siguiente.")
                    : root.request?.page > 0 ? qsTr("Cargando más…") : ""
            }
            ActionButton {
                id: more
                objectName: root.failedPage > 0 ? "accountCollectionRetryPage" : "accountCollectionMore"
                x: 2
                visible: root.nextPage !== null && root.access === "ready"
                enabled: !root.loading
                text: root.failedPage > 0 ? qsTr("Reintentar") : qsTr("Cargar más")
                small: true
                onClicked: root.fetch(root.failedPage > 0 ? root.failedPage : root.nextPage)
                onActiveFocusChanged: if (activeFocus) shelf.positionViewAtEnd()
            }
            Item { width: 1; height: 8 }
        }
    }
}
