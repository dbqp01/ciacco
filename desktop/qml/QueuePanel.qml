pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

FocusScope {
    id: root
    objectName: "queueDrawer"
    required property var store
    property bool savingPlaylist: false
    signal searchRequested()

    function sourceId(entry) {
        return typeof store.pluginReferenceForPath === "function"
            ? store.pluginReferenceForPath(entry.path)?.pluginId || "" : "";
    }

    readonly property bool showsOrigins: (store.queue || []).some(entry => !!sourceId(entry))
    readonly property string autoOriginLabel: {
        const list = store.queue || [];
        const origins = [];
        let hasLocalAuto = false;
        for (let i = 0; i < list.length; ++i) {
            const entry = list[i];
            if (!entry || entry.autoAdded !== true) continue;
            const pid = sourceId(entry);
            if (!pid) {
                hasLocalAuto = true;
                continue;
            }
            const plugin = typeof store.pluginById === "function" ? store.pluginById(pid) : null;
            const label = plugin?.manifest?.name || pid;
            if (origins.indexOf(label) < 0) origins.push(label);
        }
        if (hasLocalAuto) origins.push(qsTr("Biblioteca local"));
        return origins.length ? origins.join(" · ") : "";
    }
    readonly property Item entryFocus: saveForm.visible ? playlistName : closeAction
    readonly property color tint: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color ink: Theme.accentInk
    readonly property color subdued: Theme.muted
    readonly property color secondary: Theme.textSecondary
    readonly property color selected: Theme.accentSoft
    implicitWidth: 326
    Accessible.name: qsTr("A continuación")

    function saveQueue() {
        if (!saveForm.visible || playlistName.inputMethodComposing) return;
        if (!store.saveQueueAsPlaylist(playlistName.text)) {
            playlistName.forceActiveFocus();
            return;
        }
        playlistName.clear();
        savingPlaylist = false;
        saveToggle.forceActiveFocus();
    }

    // Track ids and paths repeat. Follow the occurrence that actually moved,
    // not the recycled delegate or the first row with the same song.
    property string arrived: ""
    property real glow: 0
    NumberAnimation {
        id: arrival
        target: root; property: "glow"; from: 0.18; to: 0
        duration: 240; easing.type: Easing.OutQuart
    }

    function editRow(index, step) {
        const before = store.queue;
        const target = index + step;
        const moved = before[index]?.entryId;
        if (!moved || target < 0 || target >= before.length) return;
        const neighbor = step ? moved : (before[index + 1] || before[index - 1])?.entryId;
        if (step) store.queueMove(index, target);
        else store.queueRemove(index);
        if (!neighbor && !store.queue.length) {
            closeAction.forceActiveFocus();
            return;
        }
        const slot = Math.min(target, store.queue.length - 1);
        if (store.queue[slot]?.entryId !== neighbor) return;
        arrived = step ? moved : "";
        if (step && Theme.motion) arrival.restart();
        queueList.positionViewAtIndex(slot, ListView.Contain);
        queueList.forceLayout();
        queueList.itemAtIndex(slot)?.forceActiveFocus();
    }

    // The desktop drawer is opaque with elevated glass edge craft. No controls below its padding may fire.
    Rectangle { anchors.fill: parent; color: Theme.side }
    Rectangle { anchors.fill: parent; color: Theme.glassDrawer }
    Rectangle { width: 1; height: parent.height; color: Theme.glassBorder }
    Rectangle {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: 1
        color: Theme.glassHighlightSoft
    }
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: event => event.accepted = true }

    component TextAction: GestureButton {
        id: action
        textCue: false
        required property string glyph
        required property string tooltip
        implicitWidth: row.implicitWidth + 10
        height: 26
        padding: 0
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.name: tooltip
        ToolTip.visible: hovered
        ToolTip.delay: 480
        ToolTip.text: tooltip
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        contentItem: Item {
            Row {
                id: row
                anchors.centerIn: parent
                spacing: 4
                AppIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 13; height: 13; name: action.glyph
                    gesture: action.gesture
                    color: root.secondary
                }
                Text {
                    text: action.text; color: root.secondary
                    font.family: Theme.font; font.pixelSize: 12
                }
            }
        }
        background: Rectangle {
            color: action.hovered ? Theme.hover : "transparent"; radius: 4
            border.color: action.visualFocus ? Theme.focusRing : "transparent"
        }
    }

    // The drawer reaches the top edge; its header clears the floating window controls.
    Item {
        id: header
        width: parent.width
        height: 97

        Text {
            objectName: "queueHeading"
            x: 15; y: 40
            width: actions.x - x - 5; height: 23
            text: qsTr("A continuación")
            color: Theme.text; elide: Text.ElideRight
            font.family: Theme.font; font.pixelSize: 16; font.letterSpacing: -0.16
            verticalAlignment: Text.AlignVCenter
        }
        Text {
            objectName: "queueSubtitle"
            x: 15; y: 64
            width: actions.x - x - 5; height: 21
            text: root.store.queue.length === 1 ? qsTr("1 canción")
                                               : qsTr("%1 canciones").arg(root.store.queue.length)
            color: root.subdued; elide: Text.ElideRight
            font.family: Theme.font; font.pixelSize: 12; font.features: {"tnum": 1}
            verticalAlignment: Text.AlignVCenter
        }
        Row {
            id: actions
            anchors.right: parent.right; anchors.rightMargin: 14
            y: 48; spacing: 4

            TextAction {
                id: saveToggle
                panelOpen: root.savingPlaylist
                objectName: "queueSaveToggle"
                anchors.verticalCenter: parent.verticalCenter
                visible: root.store.queue.length > 0
                text: qsTr("Guardar")
                glyph: "list"
                tooltip: qsTr("Guardar como lista")
                onClicked: {
                    root.savingPlaylist = !root.savingPlaylist;
                    if (root.savingPlaylist) playlistName.forceActiveFocus();
                }
            }
            TextAction {
                objectName: "queueClearRest"
                anchors.verticalCenter: parent.verticalCenter
                visible: root.store.queue.length > 1
                glyph: "trash"
                text: qsTr("Vaciar")
                tooltip: qsTr("Vaciar la cola y conservar solo la canción actual")
                onClicked: if (root.store.queueClearExceptCurrent()) saveToggle.forceActiveFocus()
            }
            IconButton {
                id: closeAction
                objectName: "queueClose"
                icon: "close"
                tooltip: qsTr("Cerrar A continuación")
                buttonSize: 28; iconSize: 16
                baseColor: root.secondary
                onClicked: root.store.queueOpen = false
            }
        }
    }

    Item {
        id: infiniteBar
        objectName: "queueInfiniteBar"
        anchors.top: header.bottom
        anchors.left: parent.left
        anchors.leftMargin: 15
        anchors.right: parent.right
        anchors.rightMargin: 14
        height: autoOriginText.visible ? 44 : 32

        Column {
            anchors.left: parent.left
            anchors.right: infiniteToggle.left
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 0

            Text {
                objectName: "queueInfiniteLabel"
                width: parent.width
                text: qsTr("Cola infinita")
                color: root.secondary
                font.family: Theme.font
                font.pixelSize: 12
                font.weight: Font.Medium
                elide: Text.ElideRight
            }
            Text {
                id: autoOriginText
                objectName: "queueAutoOrigin"
                width: parent.width
                visible: root.autoOriginLabel.length > 0
                text: qsTr("Automático · %1").arg(root.autoOriginLabel)
                color: root.subdued
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
                HoverHandler { id: autoOriginHover }
                ToolTip.visible: autoOriginText.truncated && autoOriginHover.hovered
                ToolTip.delay: 480
                ToolTip.text: autoOriginText.text
            }
        }

        ToggleSwitch {
            id: infiniteToggle
            objectName: "queueInfiniteToggle"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            label: qsTr("Cola infinita")
            checked: root.store.infiniteQueue
            ToolTip.visible: hovered
            ToolTip.delay: 480
            ToolTip.text: qsTr("Añadir canciones automáticamente al llegar al final de la cola")
            onToggled: value => {
                root.store.setInfiniteQueue(value);
                checked = Qt.binding(() => root.store.infiniteQueue);
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.border
            opacity: 0.45
        }
    }

    Item {
        id: saveForm
        anchors.top: infiniteBar.bottom
        anchors.topMargin: visible ? 6 : 0
        anchors.left: parent.left
        anchors.leftMargin: 13
        anchors.right: parent.right
        anchors.rightMargin: 12
        visible: root.savingPlaylist && root.store.queue.length > 0
        height: visible ? 40 : 0
        opacity: visible ? 1 : 0
        property real slideY: visible ? 0 : -8
        transform: Translate { y: saveForm.slideY }
        onVisibleChanged: {
            if (visible && Theme.motion) {
                saveFormEnter.restart();
            } else {
                saveFormEnter.stop();
                opacity = visible ? 1 : 0;
                slideY = visible ? 0 : -8;
            }
        }
        ParallelAnimation {
            id: saveFormEnter
            NumberAnimation {
                target: saveForm; property: "opacity"
                from: 0; to: 1; duration: 190; easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: saveForm; property: "slideY"
                from: -8; to: 0; duration: 220; easing.type: Easing.OutCubic
            }
        }

        TextField {
            id: playlistName
            objectName: "queueSaveName"
            anchors.left: parent.left
            anchors.right: submit.left
            anchors.rightMargin: 6
            height: 30
            leftPadding: 9; rightPadding: 9
            font.family: Theme.font; font.pixelSize: 12
            color: Theme.text
            placeholderText: qsTr("Nombre de la lista (opcional)…")
            placeholderTextColor: Theme.muted
            Accessible.name: qsTr("Nombre de la lista")
            background: Rectangle {
                radius: 4; color: Theme.bg
                border.color: playlistName.activeFocus ? root.ink : Theme.border
            }
            onAccepted: root.saveQueue()
        }

        GestureButton {
            id: submit
            objectName: "queueSaveSubmit"
            anchors.right: parent.right
            width: Math.min(parent.width / 2, Math.max(66, label.implicitWidth + 18))
            height: 30
            text: qsTr("Guardar")
            focusPolicy: Qt.StrongFocus
            Keys.onReturnPressed: root.saveQueue()
            Keys.onEnterPressed: root.saveQueue()
            onClicked: root.saveQueue()
            contentItem: Text {
                id: label
                text: submit.text
                color: Theme.readableInk(root.tint)
                font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }
            background: Rectangle {
                radius: 4; color: root.tint
                opacity: submit.down ? 0.8 : 1
                border.color: submit.visualFocus ? Theme.focusRing : "transparent"
                border.width: 2
            }
        }
    }

    ListView {
        id: queueList
        objectName: "queueTracks"
        anchors.left: parent.left; anchors.leftMargin: 9
        anchors.right: parent.right; anchors.rightMargin: 8
        anchors.top: saveForm.bottom; anchors.topMargin: 8
        anchors.bottom: parent.bottom; anchors.bottomMargin: 8
        clip: true
        model: root.store.queue
        spacing: 2
        cacheBuffer: 400
        // Keep one row's cover, text and handlers while the queue scrolls.
        reuseItems: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        delegate: Rectangle {
            id: queueRow
            ButtonGesture {
                id: rowScore
                hovered: hover.hovered
                held: rowTap.pressed
            }
            objectName: "queueTrack-" + index
            required property var modelData
            required property int index
            readonly property bool current: root.store.currentQueueIndex === index
            readonly property bool focused: activeFocus || up.activeFocus || down.activeFocus || remove.activeFocus
            readonly property bool audioLive: current && root.visible && root.store.playing
                                              && Theme.motion && root.store.settings.liteMode !== true
            property bool pointerFocus: false
            ListView.onPooled: {
                // Pooled rows keep transient pointer/focus state until cleared.
                pointerFocus = false;
                focus = false;
            }
            readonly property bool showKeyFocus: activeFocus && !pointerFocus
            readonly property string song: modelData.title || String(modelData.path || "").split(/[\\/]/).pop()
            readonly property string providerId: root.sourceId(modelData)
            readonly property string origin: {
                if (!root.showsOrigins) return "";
                if (!providerId) return qsTr("En tu equipo");
                const plugin = typeof root.store.pluginById === "function"
                    ? root.store.pluginById(providerId) : null;
                return plugin?.manifest?.name || providerId;
            }
            readonly property string metadata: {
                const artist = modelData.artist || qsTr("Artista desconocido");
                return origin ? qsTr("%1 · %2").arg(origin).arg(artist) : artist;
            }
            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
            width: queueList.width
            height: 48; radius: 4
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Reproducir ahora: %1").arg(song)
            Accessible.description: root.showsOrigins ? metadata : modelData.artist || ""
            Accessible.onPressAction: root.store.playQueueIndex(index)
            Keys.onPressed: function (event) {
                if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    pointerFocus = false;
                    root.store.playQueueIndex(index);
                    event.accepted = true;
                }
            }
            onFocusedChanged: if (focused) queueList.positionViewAtIndex(index, ListView.Contain)
            color: current ? root.selected : hover.hovered ? Theme.hover : "transparent"
            border.width: showKeyFocus ? 2 : 0
            border.color: Theme.focusRing

            HoverHandler { id: hover }
            MouseArea {
                id: rowTap
                anchors.left: parent.left
                anchors.right: queueActions.left
                height: parent.height
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    queueRow.pointerFocus = true;
                    rowScore.activate();
                    root.store.playQueueIndex(queueRow.index);
                }
            }

            CoverArt {
                id: cover
                objectName: "queueCover-" + queueRow.index
                scale: 1 + .09 * rowScore.approach - .13 * rowScore.press
                x: 8; width: 36; height: 36; radius: 5; masked: true
                anchors.verticalCenter: parent.verticalCenter
                title: queueRow.modelData.album || ""
                source: typeof root.store.coverUrlForTrack === "function"
                    ? root.store.coverUrlForTrack(queueRow.modelData)
                    : (queueRow.modelData.artworkId ? root.store.fileUrl(queueRow.modelData.artworkId) : "")
            }
            Rectangle {
                anchors.fill: cover; radius: cover.radius
                visible: String(cover.source).length === 0
                color: Theme.coverBg
                AppIcon {
                    anchors.centerIn: parent
                    width: 16; height: 16; name: "album"; strokeWidth: 1.35
                    gesture: rowScore
                    color: root.subdued
                }
            }
            Rectangle {
                anchors.fill: cover; radius: cover.radius
                color: Theme.scrim; visible: queueRow.current
                Row {
                    id: bars
                    anchors.centerIn: parent; spacing: 2; height: 13
                    Repeater {
                        model: queueRow.current ? 3 : 0
                        Rectangle {
                            required property int index
                            width: 3; height: 13; radius: 1.5
                            color: Qt.rgba(1, 1, 1, 0.94)
                            readonly property real level: queueRow.audioLive
                                ? (index === 0 ? Number(root.store.meters?.low ?? 0)
                                   : index === 1 ? Number(root.store.meters?.mid ?? 0)
                                   : Number(root.store.meters?.high ?? 0))
                                : (index === 0 ? 0.34 : index === 1 ? 0.56 : 0.42)
                            transform: Scale {
                                origin.y: 13
                                yScale: Math.max(0.24, Math.min(1, isFinite(level) ? level : 0.24))
                            }
                        }
                    }
                }
            }
            Column {
                objectName: "queueMeta-" + queueRow.index
                anchors.left: cover.right; anchors.leftMargin: 10
                anchors.right: duration.left; anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    width: parent.width; height: 18
                    text: queueRow.song
                    textFormat: Text.PlainText
                    color: queueRow.current ? root.ink : Theme.text
                    font.family: Theme.font; font.pixelSize: 13
                    font.weight: queueRow.current ? Font.Bold : Font.DemiBold
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                }
                Text {
                    id: metaText
                    objectName: "queueTrackOrigin-" + queueRow.index
                    width: parent.width; height: 19
                    text: queueRow.metadata
                    textFormat: Text.PlainText
                    color: root.secondary
                    font.family: Theme.font; font.pixelSize: 13
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                    HoverHandler { id: metaHover }
                    ToolTip.visible: metaText.truncated && metaHover.hovered
                    ToolTip.delay: 500
                    ToolTip.text: metaText.text
                }
            }
            Text {
                id: duration
                objectName: "queueDuration-" + queueRow.index
                anchors.right: queueActions.left; anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                text: root.store.formatTime(queueRow.modelData.durationMs)
                color: root.subdued
                font.family: Theme.mono; font.pixelSize: 12; font.features: {"tnum": 1}
            }

            Row {
                id: queueActions
                anchors.right: parent.right; anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1
                opacity: hover.hovered || queueRow.focused ? 1 : 0
                transform: Translate {
                    x: hover.hovered || queueRow.focused ? 0 : 6
                    Behavior on x {
                        NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutCubic }
                    }
                }
                Behavior on opacity {
                    NumberAnimation { duration: Theme.motion ? 140 : 0; easing.type: Easing.OutQuart }
                }
                IconButton {
                    id: up
                    objectName: "queueUp-" + queueRow.index
                    icon: "chevron-down"; rotation: 180
                    tooltip: qsTr("Subir canción")
                    buttonSize: 22; iconSize: 13; baseColor: upHover.hovered ? Theme.text : root.subdued
                    enabled: queueRow.index > 0
                    HoverHandler { id: upHover }
                    transform: Translate {
                        y: up.gesture.press > 0.01 ? -3.2 : (upHover.hovered && up.enabled ? -1.8 : 0)
                        Behavior on y {
                            NumberAnimation { duration: Theme.motion ? 135 : 0; easing.type: Easing.OutCubic }
                        }
                    }
                    onClicked: root.editRow(queueRow.index, -1)
                }
                IconButton {
                    id: down
                    objectName: "queueDown-" + queueRow.index
                    icon: "chevron-down"
                    tooltip: qsTr("Bajar canción")
                    buttonSize: 22; iconSize: 13; baseColor: downHover.hovered ? Theme.text : root.subdued
                    enabled: queueRow.index < root.store.queue.length - 1
                    HoverHandler { id: downHover }
                    transform: Translate {
                        y: down.gesture.press > 0.01 ? 3.2 : (downHover.hovered && down.enabled ? 1.8 : 0)
                        Behavior on y {
                            NumberAnimation { duration: Theme.motion ? 135 : 0; easing.type: Easing.OutCubic }
                        }
                    }
                    onClicked: root.editRow(queueRow.index, 1)
                }
                IconButton {
                    id: remove
                    objectName: "queueRemove-" + queueRow.index
                    icon: "close"
                    tooltip: qsTr("Quitar de la cola")
                    buttonSize: 22; iconSize: 16
                    baseColor: removeHover.hovered ? Theme.danger : root.subdued
                    HoverHandler { id: removeHover }
                    transform: Scale {
                        origin.x: remove.width / 2
                        origin.y: remove.height / 2
                        xScale: removeHover.hovered ? 1.12 : 1.0
                        yScale: xScale
                        Behavior on xScale {
                            NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.3 }
                        }
                    }
                    onClicked: root.editRow(queueRow.index, 0)
                }
            }
            Rectangle {
                anchors.fill: parent; radius: parent.radius
                color: root.tint
                opacity: queueRow.modelData.entryId === root.arrived ? root.glow : 0
            }
        }
    }

    Column {
        id: emptyQueue
        readonly property bool hasLocal: root.store.trackCount > 0
        readonly property bool canSearch: root.store.canFindStreamableMusic
        readonly property bool canBrowse: root.store.canBrowseStreamableMusic
        readonly property bool showSources: !canSearch && !canBrowse && !hasLocal
        visible: root.store.queue.length === 0
        anchors.top: queueList.top; anchors.topMargin: 32
        anchors.horizontalCenter: queueList.horizontalCenter
        width: queueList.width - 32; spacing: 14

        Text {
            objectName: "queueEmpty"
            width: parent.width
            text: emptyQueue.canSearch || emptyQueue.canBrowse
                ? qsTr("Elige música de tus fuentes para empezar la cola.")
                : emptyQueue.hasLocal ? qsTr("Reproduce una canción para empezar la cola.")
                : root.store.scanning ? qsTr("Buscando canciones en tu carpeta…")
                : root.store.internetEnabled
                    ? qsTr("Conecta una fuente para escuchar o añade música de tu equipo.")
                    : qsTr("Internet está desactivado. Puedes añadir música de tu equipo.")
            color: root.subdued
            font.family: Theme.font; font.pixelSize: 13
            lineHeight: 1.15; wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
        }

        ActionButton {
            objectName: "queueDiscover"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: emptyQueue.canSearch || emptyQueue.canBrowse || emptyQueue.showSources
            primary: root.store.internetEnabled
            icon: emptyQueue.canSearch ? "search" : emptyQueue.canBrowse ? "home" : "radio"
            text: emptyQueue.canSearch ? qsTr("Buscar música")
                : emptyQueue.canBrowse ? qsTr("Explorar música") : qsTr("Ver fuentes")
            onClicked: {
                const canSearch = emptyQueue.canSearch;
                const canBrowse = emptyQueue.canBrowse;
                const targetStore = root.store;
                if (canSearch) root.searchRequested();
                else targetStore.go(canBrowse ? "home" : "sources");
                targetStore.queueOpen = false;
            }
        }

        ActionButton {
            objectName: "queueLibrary"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: emptyQueue.hasLocal
            primary: !emptyQueue.canSearch && !emptyQueue.canBrowse
            icon: "list"; text: qsTr("Ver canciones")
            onClicked: {
                const targetStore = root.store;
                targetStore.setLibraryTab("songs");
                targetStore.queueOpen = false;
            }
        }

        ActionButton {
            objectName: "queueAddFolder"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: !emptyQueue.hasLocal && !root.store.scanning
            primary: !root.store.internetEnabled
            icon: "folder"; text: qsTr("Añadir carpeta de música")
            onClicked: {
                const targetStore = root.store;
                targetStore.setLibraryTab("songs");
                targetStore.requestMusicFolder();
                targetStore.queueOpen = false;
            }
        }
    }

    Keys.onEscapePressed: function(event) {
        if (playlistName.inputMethodComposing) {
            event.accepted = false;
            return;
        }
        root.store.queueOpen = false;
    }
}
