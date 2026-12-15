pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Native home shelves published by any enabled plugin with the "home"
// capability. Tracks play through Ciacco's queue; collections open in the
// existing plugin detail view.
Column {
    id: root

    required property var store
    objectName: "pluginHomeFeed"

    readonly property var sourceList: (root.store && root.store.homeSources) || []
    property string catalogueId: ""
    property string onlyKind: ""
    property bool compactLoading: true
    property bool showExplore: true
    readonly property string sourceId: catalogueId || (root.store && root.store.pluginHomeSourceId) || ""
    readonly property var state: typeof root.store?.pluginHomeFor === "function" ? root.store.pluginHomeFor(sourceId) : ({
        feed: root.store.pluginHomeFeed, loading: root.store.pluginHomeLoading,
        error: root.store.pluginHomeError, checked: root.store.pluginHomeChecked, health: root.store.pluginHomeHealth
    })
    readonly property var source: sourceList.find(p => p && p.id === sourceId) || null
    readonly property string sourceName: source ? (source.name || source.id) : sourceId
    readonly property var shelves: {
        const feed = state.feed;
        const list = feed && feed.pluginId === sourceId && feed.shelves ? feed.shelves : [];
        if (!onlyKind) return list;
        return list.map(shelf => Object.assign({}, shelf, { items: shelf.items.filter(item => item.kind === onlyKind) }))
                   .filter(shelf => shelf.items.length > 0);
    }
    readonly property bool loading: !!state.loading
    readonly property string error: state.error || ""
    readonly property bool active: sourceId.length > 0
    readonly property bool hasShelves: shelves.length > 0
    readonly property bool busy: !!store.pendingPluginPlayback || store.pluginNextPending === true
    readonly property bool preparingNext: active && store.pluginNextPending === true && store.pluginNextSourceId === sourceId
    readonly property bool retryable: active && !busy && store.pluginPlaybackRetry?.pluginId === sourceId
    readonly property bool preparing: active && store.pendingPluginPlayback?.pluginId === sourceId
    readonly property bool healthy: !error && !["degraded", "unavailable"].includes(state.health)
        && (state.health === "ok" || state.checked === true)
    readonly property bool canExplore: showExplore && !!source && (source.capabilities || []).includes("search")
        && typeof store.openPluginSource === "function"
    signal leaving(var location)
    readonly property color rule: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, Theme.dark ? 0.065 : 0.09)

    visible: active
    spacing: 26

    function refresh() {
        if (root.store && typeof root.store.refreshPluginHome === "function")
            root.store.refreshPluginHome(true, false, root.sourceId);
    }

    function restore(location) {
        if (!location || location.pluginId !== sourceId) return;
        const shelf = shelves.findIndex(s => s.id === location.shelfId);
        if (shelf >= 0) shelfRepeater.itemAt(shelf)?.restore(location);
    }

    function subtitleFor(item) {
        const kind = item.kind || "track";
        const artists = item.artists || [];
        if (kind === "artist") {
            const count = Number(item.subscriberCount || 0);
            return count > 0 ? qsTr("%1 suscriptores").arg(count) : qsTr("Artista");
        }
        if (kind === "album") {
            const main = artists.length > 0 ? artists.join(", ") : qsTr("Álbum");
            return item.year ? main + " · " + item.year : main;
        }
        if (kind === "playlist") {
            const count = Number(item.trackCount || 0);
            return count > 0 ? qsTr("%1 pistas").arg(count) : qsTr("Lista");
        }
        return artists.length > 0 ? artists.join(", ") : (item.album || qsTr("Pista"));
    }

    function titleFor(item) {
        return (item.kind || "track") === "artist" ? (item.name || "") : (item.title || "");
    }

    function kindLabel(kind) {
        if (kind === "album") return qsTr("ÁLBUM");
        if (kind === "playlist") return qsTr("LISTA");
        if (kind === "artist") return qsTr("ARTISTA");
        return "";
    }

    component RailArrow: GestureButton {
        id: arrow
        textCue: false
        required property string glyph
        width: 30
        height: 30
        padding: 7
        Keys.onReturnPressed: clicked()
        hoverEnabled: true
        background: Rectangle {
            radius: 15
            color: arrow.hovered ? Theme.hover : Theme.glassCard
            border.color: arrow.visualFocus ? Theme.focusRing : Theme.glassBorder
        }
        contentItem: AppIcon {
            name: arrow.glyph
            gesture: arrow.gesture
            color: Theme.text
        }
    }

    component PluginCard: Item {
        id: card
        required property var modelData
        required property int index
        required property string pluginId
        signal leaving(bool keyboard)

        readonly property var item: modelData || ({})
        readonly property string kind: item.kind || "track"
        readonly property bool collection: kind !== "track"
        readonly property string cardTitle: root.titleFor(item)
        readonly property string cardSubtitle: root.subtitleFor(item)
        readonly property string artwork: item.artworkUrl || ""
        readonly property bool highlighted: enabled && (pointer.containsMouse || activeFocus)
        enabled: !!root.source && (collection || !root.busy)
            && (root.source.capabilities || []).includes(collection ? "search" : "stream")
        readonly property bool held: pointer.pressed
        readonly property bool round: kind === "artist"
        readonly property real artRadius: round ? width / 2 : 10

        width: 168
        height: width + 58
        activeFocusOnTab: enabled
        Accessible.role: enabled ? Accessible.Button : Accessible.StaticText
        Accessible.name: cardTitle + " · " + cardSubtitle
        Accessible.onPressAction: activate()
        Keys.onReturnPressed: activate(true)
        Keys.onEnterPressed: activate(true)
        Keys.onSpacePressed: activate(true)

        function activate(keyboard) {
            if (!card.enabled || !card.pluginId || card.pluginId !== root.sourceId) return;
            if (card.kind === "track") {
                if (typeof root.store.playPluginTrack === "function")
                    root.store.playPluginTrack(card.pluginId, card.item);
            } else if (typeof root.store.openPluginHomeDetail === "function") {
                card.leaving(keyboard === true);
                root.store.openPluginHomeDetail(card.pluginId, card.item);
            }
        }

        Item {
            id: cover
            width: parent.width
            height: width
            scale: !Theme.motion ? 1 : card.held ? 0.98 : card.highlighted ? 1.015 : 1
            y: Theme.motion && card.highlighted ? -3 : 0
            Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutQuart } }
            Behavior on y { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutQuart } }

            SoftShadow {
                anchors.fill: parent
                radius: card.artRadius
                color: Theme.shadowSoft
                fillColor: Theme.coverBg
                blur: 0.62
                verticalOffset: 10
                blurMax: 32
            }
            CoverArt {
                anchors.fill: parent
                radius: card.artRadius
                masked: true
                title: card.cardTitle
                source: card.artwork
            }
            Rectangle {
                anchors.fill: parent
                radius: card.artRadius
                color: "transparent"
                border.color: card.activeFocus ? Theme.focusRing : root.rule
                border.width: card.activeFocus ? 2 : 1
            }
            Rectangle {
                visible: card.collection
                x: 9
                y: 9
                width: kindText.implicitWidth + 14
                height: 18
                radius: 5
                color: Qt.rgba(0, 0, 0, 0.52)
                Text {
                    id: kindText
                    anchors.centerIn: parent
                    text: root.kindLabel(card.kind)
                    color: "#f4f4f4"
                    font.family: Theme.font
                    font.pixelSize: 9
                    font.weight: 700
                    font.letterSpacing: 0.8
                }
            }
            Rectangle {
                x: parent.width - width - 10
                y: parent.height - height - 10
                width: 42
                height: width
                radius: 21
                opacity: card.highlighted ? 1 : 0
                scale: Theme.motion && !card.highlighted ? 0.88 : 1
                color: Theme.accent
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutQuart } }
                AppIcon {
                    anchors.centerIn: parent
                    width: 15
                    height: width
                    name: card.collection ? "chevron-right" : "play"
                    gesture: cardGesture
                    filled: !card.collection
                    color: Theme.accentText
                }
            }
            ButtonGesture {
                id: cardGesture
                anchors.fill: parent
                hovered: pointer.containsMouse
                held: pointer.pressed
            }
        }

        Text {
            id: titleLabel
            y: parent.width + 9
            width: parent.width
            height: 24
            text: card.cardTitle
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: 15
            font.weight: 600
            textFormat: Text.PlainText
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        Text {
            y: titleLabel.y + titleLabel.height + 2
            width: parent.width
            height: 20
            text: card.cardSubtitle
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            textFormat: Text.PlainText
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }

        MouseArea {
            id: pointer
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: card.activate()
        }
    }

    component Shelf: Column {
        id: shelfRoot
        required property var shelfData
        required property int shelfIndex

        width: root.width
        spacing: 12

        readonly property var items: (shelfData && shelfData.items) || []
        readonly property string shelfTitle: (shelfData && shelfData.title) || qsTr("Para ti")
        readonly property string shelfSubtitle: (shelfData && shelfData.subtitle) || ""

        HoverHandler { id: shelfHover }

        function restore(location) {
            const index = items.findIndex(it => it.remoteId === location.remoteId && it.kind === location.kind);
            if (index < 0) return;
            rail.forceLayout();
            rail.contentX = Math.max(0, Math.min(location.x, rail.contentWidth - rail.width));
            rail.positionViewAtIndex(index, ListView.Contain);
            if (location.keyboard) Qt.callLater(function () {
                const card = rail.itemAtIndex(index);
                if (card && card.visible && card.enabled) card.forceActiveFocus(Qt.TabFocusReason);
            });
        }

        function pan(direction) {
            const limit = Math.max(0, rail.contentWidth - rail.width);
            const dest = Math.max(0, Math.min(limit, rail.contentX + direction * 2 * (168 + rail.spacing)));
            rail.cancelFlick();
            travel.stop();
            if (!Theme.motion) rail.contentX = dest;
            else {
                travel.to = dest;
                travel.start();
            }
        }

        Item {
            width: parent.width
            height: Math.max(headCopy.height, arrows.height) + 10

            Column {
                id: headCopy
                anchors.left: parent.left
                anchors.right: arrows.left
                anchors.rightMargin: 12
                spacing: 3
                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    text: shelfRoot.shelfTitle
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 20
                    font.weight: 670
                    font.letterSpacing: -0.36
                }
                Text {
                    visible: shelfRoot.shelfSubtitle.length > 0
                    width: parent.width
                    text: shelfRoot.shelfSubtitle
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }

            Row {
                id: arrows
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                visible: rail.contentWidth > rail.width
                opacity: shelfHover.hovered || prevArrow.visualFocus || nextArrow.visualFocus ? 1 : 0
                spacing: 6
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                RailArrow {
                    id: prevArrow
                    objectName: "pluginHomeShelf" + shelfRoot.shelfIndex + "Back"
                    glyph: "chevron-left"
                    onClicked: shelfRoot.pan(-1)
                }
                RailArrow {
                    id: nextArrow
                    objectName: "pluginHomeShelf" + shelfRoot.shelfIndex + "Next"
                    glyph: "chevron-right"
                    onClicked: shelfRoot.pan(1)
                }
            }

            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: root.rule
            }
        }

        // Only materialize visible covers and a small look-ahead buffer.
        ListView {
            id: rail
            objectName: "pluginHomeRail" + shelfRoot.shelfIndex
            width: parent.width
            height: 168 + 58 + 12
            model: shelfRoot.items
            orientation: ListView.Horizontal
            spacing: 18
            cacheBuffer: 190
            currentIndex: -1
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.HorizontalFlick
            onMovementStarted: travel.stop()
            onContentWidthChanged: returnToBounds()
            NumberAnimation {
                id: travel
                target: rail
                property: "contentX"
                easing.type: Easing.OutQuart
                duration: Theme.durMed
            }

            delegate: PluginCard {
                objectName: "pluginHomeItem" + shelfRoot.shelfIndex + "-" + index
                pluginId: root.sourceId
                y: 5
                onLeaving: keyboard => root.leaving({ pluginId: root.sourceId, shelfId: shelfRoot.shelfData.id,
                    remoteId: item.remoteId, kind, x: rail.contentX, keyboard })
                onActiveFocusChanged: {
                    if (!activeFocus) return;
                    travel.stop();
                    rail.positionViewAtIndex(index, ListView.Contain);
                }
            }
        }
    }

    // Credit the source once, above its contents, never on each cover.
    Row {
        width: parent.width
        spacing: 8
        Item {
            width: Math.max(1, parent.width - commands.width - parent.spacing)
            height: 30
            Text {
                visible: !!root.catalogueId || root.sourceList.length < 2
                width: parent.width
                anchors.verticalCenter: parent.verticalCenter
                text: root.sourceName + (root.healthy ? "   ·   " + qsTr("Conectada")
                    : root.state.health === "degraded" ? "   ·   " + qsTr("Conexión limitada") : "")
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.weight: 600
                font.pixelSize: 14
                elide: Text.ElideRight
            }
            ListView {
                anchors.fill: parent
                visible: !root.catalogueId && root.sourceList.length > 1
                orientation: ListView.Horizontal
                model: visible ? root.sourceList : []
                clip: true
                spacing: 6
                boundsBehavior: Flickable.StopAtBounds
                currentIndex: root.sourceList.findIndex(s => s.id === root.sourceId)
                delegate: GestureButton {
                    id: tab
                    required property var modelData
                    required property int index
                    readonly property bool chosen: modelData.id === root.sourceId
                    objectName: "homeSelect-" + modelData.id
                    width: Math.min(title.implicitWidth + 22, ListView.view?.width || 0)
                    height: 30
                    padding: 0
                    Accessible.name: modelData.name || modelData.id
                    Accessible.selected: chosen
                    Keys.onReturnPressed: clicked()
                    onClicked: root.store.selectPluginHomeSource(modelData.id)
                    onActiveFocusChanged: if (activeFocus)
                        ListView.view.positionViewAtIndex(index, ListView.Contain)
                    background: Rectangle {
                        radius: height / 2
                        color: tab.chosen ? Theme.navActive : tab.hovered ? Theme.hover : "transparent"
                        border.width: tab.visualFocus ? 1 : 0
                        border.color: Theme.focusRing
                    }
                    contentItem: Text {
                        id: title
                        font.family: Theme.font
                        font.pixelSize: 13
                        font.weight: tab.chosen ? 650 : 500
                        text: tab.modelData.name || tab.modelData.id
                        textFormat: Text.PlainText
                        color: tab.chosen ? Theme.text : Theme.textSecondary
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }
            }
        }
        Row {
            id: commands
            spacing: 6
            IconButton {
                objectName: "pluginHomeRefresh"
                visible: root.hasShelves && !root.error
                buttonSize: 28
                iconSize: 15
                enabled: !root.loading
                icon: "refresh"
                tooltip: qsTr("Actualizar %1").arg(root.sourceName)
                onClicked: root.refresh()
            }
            ActionButton {
                visible: root.canExplore
                objectName: "pluginHomeExplore"
                small: true
                icon: "search"
                text: qsTr("Explorar")
                Accessible.name: qsTr("Explorar %1").arg(root.sourceName)
                onClicked: {
                    root.leaving({ pluginId: root.sourceId });
                    root.store.openPluginSource(root.sourceId);
                }
            }
        }
    }

    Row {
        width: parent.width
        spacing: 12
        visible: root.retryable || root.preparing || root.preparingNext
        Text {
            width: Math.max(1, parent.width - Math.max(cancelNext.width, retry.width) - parent.spacing)
            anchors.verticalCenter: parent.verticalCenter
            text: root.preparingNext ? qsTr("Preparando la siguiente pista…")
                : root.preparing ? qsTr("Preparando la reproducción…")
                : qsTr("No se pudo reproducir «%1».").arg(root.store.pluginPlaybackRetry?.title || "")
            textFormat: Text.PlainText
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            elide: Text.ElideRight
        }
        ActionButton {
            id: cancelNext
            objectName: "pluginHomeCancelNext"
            visible: root.preparingNext
            small: true
            text: qsTr("Cancelar salto")
            Accessible.name: qsTr("Cancelar el salto a la siguiente pista")
            onClicked: root.store.cancelRemoteNext()
        }
        ActionButton {
            id: retry
            objectName: "pluginHomePlaybackRetry"
            visible: root.retryable
            small: true
            text: qsTr("Reintentar")
            onClicked: root.store.retryPluginPlayback()
        }
    }

    // Loading keeps the same shelf footprint so Home does not jump when the
    // first response arrives.
    Column {
        objectName: "pluginHomeLoading"
        visible: root.loading && !root.hasShelves
        width: parent.width
        spacing: 14
        Text {
            width: parent.width
            elide: Text.ElideRight
            text: qsTr("Cargando recomendaciones de %1…").arg(root.sourceName)
            textFormat: Text.PlainText
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 14
        }
        Row {
            visible: !root.compactLoading
            spacing: 18
            Repeater {
                model: parent.visible ? Math.max(1, Math.floor((root.width + 18) / 186)) : 0
                Rectangle {
                    required property int index
                    width: 168
                    height: 168
                    radius: 10
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder
                    opacity: 0.45 + 0.15 * Math.sin((root.shelves.length + index) * 1.7)
                }
            }
        }
    }

    Rectangle {
        objectName: "pluginHomeError"
        visible: !root.loading && root.error.length > 0
        width: parent.width
        height: errorRow.implicitHeight + 36
        radius: Theme.radiusMd
        color: Theme.glassCard
        border.width: 1
        border.color: Theme.glassBorder

        Row {
            id: errorRow
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 18
            anchors.rightMargin: 18
            spacing: 14

            AppIcon {
                anchors.verticalCenter: parent.verticalCenter
                width: 20
                height: 20
                name: "warning"
                color: Theme.muted
            }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 20 - retryButton.width - 28
                spacing: 2
                Text {
                    width: parent.width
                    text: root.hasShelves ? qsTr("Última selección de %1").arg(root.sourceName)
                        : qsTr("No se pudo cargar el inicio de %1").arg(root.sourceName)
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: 14
                    font.weight: 600
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: root.error
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
            }
            ActionButton {
                id: retryButton
                objectName: "pluginHomeRetry"
                anchors.verticalCenter: parent.verticalCenter
                small: true
                icon: "refresh"
                text: qsTr("Reintentar")
                onClicked: root.refresh()
            }
        }
    }

    Rectangle {
        objectName: "pluginHomeEmpty"
        visible: !root.loading && root.error.length === 0 && !root.hasShelves
        width: parent.width
        height: emptyRow.implicitHeight + 36
        radius: Theme.radiusMd
        color: Theme.glassCard
        border.width: 1
        border.color: Theme.glassBorder

        Row {
            id: emptyRow
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 18
            anchors.rightMargin: 18
            spacing: 14

            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - updateButton.width - 14
                spacing: 2
                Text {
                    width: parent.width
                    text: qsTr("%1 aún no publicó recomendaciones").arg(root.sourceName)
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: 14
                    font.weight: 600
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: root.source && (root.source.capabilities || []).includes("search")
                          ? qsTr("Puedes buscar en la fuente o volver a pedir su inicio.")
                          : qsTr("Vuelve a intentarlo en un momento.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
            }
            ActionButton {
                id: updateButton
                small: true
                icon: "refresh"
                text: qsTr("Actualizar")
                onClicked: root.refresh()
            }
        }
    }

    Repeater {
        id: shelfRepeater
        model: root.shelves
        Shelf {
            required property int index
            objectName: "pluginHomeShelf" + index
            shelfData: root.shelves[index]
            shelfIndex: index
        }
    }
}
