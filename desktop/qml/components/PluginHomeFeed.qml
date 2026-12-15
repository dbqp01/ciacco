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
    readonly property string sourceId: (root.store && root.store.pluginHomeSourceId) || ""
    readonly property var source: sourceList.find(p => p && p.id === sourceId) || null
    readonly property string sourceName: source ? (source.name || source.id) : sourceId
    readonly property var shelves: {
        const feed = root.store && root.store.pluginHomeFeed;
        return feed && feed.pluginId === sourceId && feed.shelves ? feed.shelves : [];
    }
    readonly property bool loading: !!(root.store && root.store.pluginHomeLoading)
    readonly property string error: (root.store && root.store.pluginHomeError) || ""
    readonly property bool active: sourceId.length > 0
    readonly property bool hasShelves: shelves.length > 0
    readonly property color muted: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.textSecondary
    readonly property color rule: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, Theme.dark ? 0.065 : 0.09)

    visible: active
    spacing: 26

    function refresh() {
        if (root.store && typeof root.store.refreshPluginHome === "function")
            root.store.refreshPluginHome(true);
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

        readonly property var item: modelData || ({})
        readonly property string kind: item.kind || "track"
        readonly property bool collection: kind !== "track"
        readonly property string cardTitle: root.titleFor(item)
        readonly property string cardSubtitle: root.subtitleFor(item)
        readonly property string artwork: item.artworkUrl || ""
        readonly property bool highlighted: enabled && (pointer.containsMouse || activeFocus)
        enabled: !!root.source && (root.source.capabilities || []).includes(collection ? "search" : "stream")
        readonly property bool held: pointer.pressed
        readonly property bool round: kind === "artist"
        readonly property real artRadius: round ? width / 2 : 10

        width: 168
        height: width + 58
        activeFocusOnTab: enabled
        Accessible.role: enabled ? Accessible.Button : Accessible.StaticText
        Accessible.name: cardTitle + " · " + cardSubtitle
        Accessible.onPressAction: activate()
        Keys.onReturnPressed: activate()
        Keys.onEnterPressed: activate()
        Keys.onSpacePressed: activate()

        function activate() {
            if (!card.enabled || !card.pluginId || card.pluginId !== root.sourceId) return;
            if (card.kind === "track") {
                if (typeof root.store.playPluginTrack === "function")
                    root.store.playPluginTrack(card.pluginId, card.item);
            } else if (typeof root.store.openPluginHomeDetail === "function") {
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
                Row {
                    width: parent.width
                    spacing: 9
                    Text {
                        id: shelfTitleLabel
                        width: Math.max(0, Math.min(implicitWidth, parent.width - shelfSource.width - parent.spacing))
                        elide: Text.ElideRight
                        text: shelfRoot.shelfTitle
                        textFormat: Text.PlainText
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 19
                        font.weight: 700
                        font.letterSpacing: -0.38
                    }
                    Text {
                        id: shelfSource
                        width: Math.min(implicitWidth, parent.width * 0.34)
                        elide: Text.ElideRight
                        anchors.baseline: shelfTitleLabel.baseline
                        visible: root.sourceName.length > 0
                        text: root.sourceName.toUpperCase()
                        textFormat: Text.PlainText
                        color: root.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 700
                        font.letterSpacing: 1.1
                    }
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
                onActiveFocusChanged: {
                    if (!activeFocus) return;
                    travel.stop();
                    rail.positionViewAtIndex(index, ListView.Contain);
                }
            }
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
            spacing: 18
            Repeater {
                model: Math.max(1, Math.floor((root.width + 18) / 186))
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
        visible: !root.loading && root.error.length > 0 && !root.hasShelves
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
                    text: qsTr("No se pudo cargar el inicio de %1").arg(root.sourceName)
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
        model: root.shelves
        Shelf {
            required property int index
            objectName: "pluginHomeShelf" + index
            shelfData: root.shelves[index]
            shelfIndex: index
        }
    }
}
