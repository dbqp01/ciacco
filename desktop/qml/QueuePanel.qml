pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

FocusScope {
    id: root
    objectName: "queueDrawer"
    required property var store
    property bool savingPlaylist: false
    property bool inlineMode: false
    property bool editingQueue: !inlineMode
    property bool openedInline: false
    signal dismissed()
    onDismissed: if (!inlineMode) store.queueOpen = false
    onVisibleChanged: if (visible && inlineMode && !openedInline) {
        openedInline = true;
        Qt.callLater(function() {
            if (visible && store.currentQueueIndex >= 0 && queueList.count > store.currentQueueIndex)
                queueList.positionViewAtIndex(store.currentQueueIndex, ListView.Beginning);
        });
    }
    function toggleEditing() {
        editingQueue = !editingQueue;
        if (!editingQueue) savingPlaylist = false;
    }
    // Reveal one existing occurrence on pointer open. No selection, move,
    // scrolling or hidden buttons, even after a mid-gesture model refresh.
    property string peekEntry: ""
    property real peekStrength: 0
    readonly property string nextEntry: store.queue[store.currentQueueIndex + 1]?.entryId || ""
    readonly property bool canPeek: !inlineMode && Theme.controlMotion && visible && store.queueOpen
    onCanPeekChanged: if (!canPeek) stopPeek()
    onNextEntryChanged: if (peekEntry !== nextEntry) stopPeek()
    function stopPeek() { peekFade.stop(); peekStrength = 0; peekEntry = ""; }
    function peekNext() {
        if (!canPeek || !nextEntry) return;
        peekEntry = nextEntry;
        peekFade.stop();
        // Visible on the first frame, vanishes without a second bounce.
        peekStrength = 1;
        peekFade.start();
    }
    NumberAnimation {
        id: peekFade
        objectName: "nextTrackCue"
        target: root; property: "peekStrength"; to: 0; duration: 272
        easing.type: Easing.InOutSine
        onFinished: root.peekEntry = ""
    }
    readonly property Item entryFocus: saveForm.visible ? playlistName : inlineMode ? editInline : closeAction
    readonly property int editorialGap: inlineMode ? 13 : 8
    readonly property bool daylight: Theme.light && Theme.accent === Theme.defaultAccent
    readonly property color tint: daylight ? "#2563eb" : Theme.accent
    readonly property color ink: daylight ? "#1d4ed8"
                                         : (Theme.luminance(tint) > 0.2) === Theme.dark ? tint : Theme.text
    readonly property color subdued: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.muted
    readonly property color secondary: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
    readonly property color selected: Theme.accent === Theme.defaultAccent
                                      ? (Theme.dark ? "#1c4883e0" : "#192563eb") : Theme.accentSoft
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
            entryFocus.forceActiveFocus();
            return;
        }
        const slot = Math.min(target, store.queue.length - 1);
        if (store.queue[slot]?.entryId !== neighbor) return;
        arrived = step ? moved : "";
        if (step && Theme.motion) arrival.restart();
        queueList.positionViewAtIndex(slot, ListView.Contain);
        queueList.forceLayout();
        queueList.itemAtIndex(slot)?.entryControl.forceActiveFocus();
    }

    // The desktop drawer is opaque. No controls below its padding may fire.
    Rectangle { visible: !root.inlineMode; anchors.fill: parent; color: Theme.side }
    Rectangle { visible: !root.inlineMode; width: 1; height: parent.height; color: Theme.border }
    MouseArea {
        visible: !root.inlineMode
        anchors.fill: parent; acceptedButtons: Qt.AllButtons
        onWheel: event => event.accepted = true
    }

    component TextAction: Button {
        id: action
        required property string glyph
        required property string tooltip
        implicitWidth: row.implicitWidth + 10
        height: root.inlineMode ? 32 : 26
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
                    color: root.secondary
                }
                Text {
                    text: action.text; color: root.secondary
                    font.family: Theme.font; font.pixelSize: 12
                    font.weight: root.inlineMode ? Font.DemiBold : Font.Normal
                }
            }
        }
        background: Rectangle {
            color: action.hovered || (root.inlineMode && action.down) ? Theme.hover : "transparent"; radius: 4
            border.width: root.inlineMode && action.visualFocus ? 2 : 1
            border.color: action.visualFocus ? Theme.focusRing : "transparent"
        }
    }

    Item {
        id: header
        // Only the full-height drawer must clear the floating window controls.
        readonly property int chromeInset: root.inlineMode ? 0 : 26
        width: parent.width
        height: root.inlineMode ? 43 : 71 + chromeInset

        Rectangle {
            visible: root.inlineMode
            anchors.bottom: parent.bottom
            anchors.left: parent.left; anchors.leftMargin: root.editorialGap
            anchors.right: parent.right; anchors.rightMargin: root.editorialGap
            height: 1
            color: Theme.borderStrong
        }

        Text {
            objectName: "queueHeading"
            visible: !root.inlineMode
            x: 15; y: 14 + header.chromeInset
            width: actions.x - x - 5; height: 23
            text: qsTr("A continuación")
            color: Theme.text; elide: Text.ElideRight
            font.family: Theme.font; font.pixelSize: 16; font.letterSpacing: -0.16
            verticalAlignment: Text.AlignVCenter
        }
        Text {
            objectName: "queueSubtitle"
            x: root.inlineMode ? root.editorialGap + 4 : 15; y: root.inlineMode ? 9 : 38 + header.chromeInset
            width: actions.x - x - 5; height: 21
            text: root.store.queue.length === 1 ? qsTr("1 canción")
                                               : qsTr("%1 canciones").arg(root.store.queue.length)
            color: root.subdued; elide: Text.ElideRight
            font.family: "Segoe UI"; font.pixelSize: 12; font.features: {"tnum": 1}
            verticalAlignment: Text.AlignVCenter
        }
        Row {
            id: actions
            anchors.right: parent.right; anchors.rightMargin: 14
            y: root.inlineMode ? 3 : 22 + header.chromeInset; spacing: 4

            TextAction {
                id: editInline
                objectName: "queueInlineEdit"
                visible: root.inlineMode
                anchors.verticalCenter: parent.verticalCenter
                text: root.editingQueue ? qsTr("Listo") : qsTr("Editar cola")
                glyph: root.editingQueue ? "check" : "edit"
                tooltip: text
                onClicked: root.toggleEditing()
            }

            TextAction {
                id: saveToggle
                objectName: "queueSaveToggle"
                anchors.verticalCenter: parent.verticalCenter
                visible: root.editingQueue && root.store.queue.length > 0
                text: root.inlineMode && root.width >= 380 ? qsTr("Guardar lista") : qsTr("Guardar")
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
                visible: root.editingQueue && root.store.queue.length > 1
                glyph: "trash"
                text: root.inlineMode && root.width >= 380 ? qsTr("Vaciar resto") : qsTr("Vaciar")
                tooltip: qsTr("Vaciar la cola y conservar solo la canción actual")
                onClicked: if (root.store.queueClearExceptCurrent()) saveToggle.forceActiveFocus()
            }
            IconButton {
                id: closeAction
                objectName: "queueClose"
                visible: !root.inlineMode
                icon: "close"
                tooltip: qsTr("Cerrar A continuación")
                buttonSize: 28; iconSize: 16
                baseColor: root.secondary
                onClicked: root.dismissed()
            }
        }
    }

    Item {
        id: saveForm
        anchors.top: header.bottom
        anchors.left: parent.left
        anchors.leftMargin: 13
        anchors.right: parent.right
        anchors.rightMargin: 12
        visible: root.savingPlaylist && root.store.queue.length > 0
        height: visible ? 40 : 0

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
            Keys.onEscapePressed: event => {
                if (!root.inlineMode || playlistName.inputMethodComposing) {
                    event.accepted = false;
                    return;
                }
                root.savingPlaylist = false;
                saveToggle.forceActiveFocus(Qt.ShortcutFocusReason);
                event.accepted = true;
            }
        }

        Button {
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
        anchors.left: parent.left; anchors.leftMargin: root.inlineMode ? 4 : 9
        anchors.right: parent.right; anchors.rightMargin: root.inlineMode ? 7 : 8
        anchors.top: saveForm.bottom; anchors.topMargin: root.inlineMode ? 5 : 8
        anchors.bottom: parent.bottom; anchors.bottomMargin: 8
        clip: true
        model: !root.inlineMode || root.openedInline ? root.store.queue : []
        spacing: 2
        cacheBuffer: 400
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        delegate: Item {
            id: queueEntry
            readonly property Item entryControl: queueRow
            required property var modelData
            required property int index
            width: queueList.width
            height: group.height + queueRow.height
            Item {
                id: group
                x: 12
                width: parent.width - x - 14
                height: groupTitle.text.length ? 28 : 0
                visible: height > 0

                Text {
                    id: groupTitle
                    objectName: "queueGroup-" + queueEntry.index
                    height: parent.height
                    text: !root.inlineMode ? "" : queueRow.current ? qsTr("AHORA")
                           : queueEntry.index === root.store.currentQueueIndex + 1 ? qsTr("SIGUIENTE")
                           : queueEntry.index === root.store.currentQueueIndex + 2 ? qsTr("DESPUÉS")
                           : queueEntry.index === 0 && root.store.currentQueueIndex > 0 ? qsTr("ANTERIORES") : ""
                    Accessible.role: Accessible.Heading
                    verticalAlignment: Text.AlignVCenter
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.letterSpacing: 1.45
                    font.weight: Font.DemiBold
                    color: queueRow.current ? Theme.text : Theme.textSecondary
                }

                Rectangle {
                    anchors.left: groupTitle.right; anchors.leftMargin: 10
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    height: 1
                    color: Theme.border
                }
            }
            Rectangle {
                id: queueRow
                objectName: "queueTrack-" + index
                readonly property var modelData: queueEntry.modelData
                readonly property int index: queueEntry.index
                y: group.height
                readonly property real peek: root.canPeek && root.peekEntry && modelData.entryId === root.peekEntry
                    ? root.peekStrength : 0
                readonly property bool current: root.store.currentQueueIndex === index
                readonly property bool focused: activeFocus || up.activeFocus || down.activeFocus || remove.activeFocus
                readonly property string song: modelData.title || String(modelData.path || "").split(/[\\/]/).pop()
                width: queueList.width
                height: root.inlineMode && current ? 56 : 48; radius: root.inlineMode ? Theme.radiusSm : 4
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Reproducir %1").arg(song)
                Accessible.description: modelData.artist || ""
                Accessible.onPressAction: root.store.playQueueIndex(index)
                Keys.onPressed: function (event) {
                    if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                        root.store.playQueueIndex(index);
                        event.accepted = true;
                    }
                }
                onFocusedChanged: if (focused) queueList.positionViewAtIndex(index, ListView.Contain)
                color: current ? (root.inlineMode ? Theme.glassCard : root.selected)
                               : hover.hovered ? Theme.hover : "transparent"
                border.width: activeFocus ? 2 : root.inlineMode && current ? 1 : 0
                border.color: activeFocus ? Theme.focusRing : Theme.borderStrong

                Rectangle {
                    visible: root.inlineMode && queueRow.current
                    anchors.verticalCenter: parent.verticalCenter
                    width: 2; height: 17; radius: 1
                    x: 4
                    color: Theme.textSecondary
                }

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: queueRow.radius
                    color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.15)
                    border.color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.48)
                    border.width: 1
                    opacity: queueRow.peek
                    visible: opacity > 0.005
                    Rectangle {
                        width: 2; height: parent.height * 0.45; radius: 1
                        anchors.left: parent.left; anchors.leftMargin: 2
                        anchors.verticalCenter: parent.verticalCenter
                        color: Theme.text
                    }
                }
                HoverHandler { id: hover }
                MouseArea {
                    anchors.left: parent.left
                    anchors.right: queueActions.left
                    height: parent.height
                    cursorShape: Qt.PointingHandCursor
                    property string pressedEntry: ""
                    onPressed: pressedEntry = String(queueRow.modelData.entryId || "")
                    onClicked: {
                        if (!pressedEntry || pressedEntry !== String(root.store.queue[queueRow.index]?.entryId || "")) return;
                        queueRow.forceActiveFocus();
                        root.store.playQueueIndex(queueRow.index);
                    }
                }

                CoverArt {
                    id: cover
                    objectName: "queueCover-" + queueRow.index
                    x: root.inlineMode ? 12 : 8; width: 36; height: 36; radius: 5; masked: true
                    anchors.verticalCenter: parent.verticalCenter
                    title: queueRow.modelData.album || ""
                    source: queueRow.modelData.artworkId ? root.store.fileUrl(queueRow.modelData.artworkId) : ""
                }
                Rectangle {
                    anchors.fill: cover; radius: cover.radius
                    visible: !queueRow.modelData.artworkId
                    color: Theme.coverBg
                    AppIcon {
                        anchors.centerIn: parent
                        width: 16; height: 16; name: "album"; strokeWidth: 1.35
                        color: root.subdued
                    }
                }
                Rectangle {
                    anchors.fill: cover; radius: cover.radius
                    color: "#8f000000"; visible: queueRow.current
                    Row {
                        id: bars
                        anchors.centerIn: parent; spacing: 2; height: 13
                        Repeater {
                            model: queueRow.current ? 3 : 0
                            Rectangle {
                                required property int index
                                y: bars.height - height
                                width: 3; radius: 1; color: root.daylight ? root.ink : "#ffffff"
                                height: 4 + 9 * (root.visible && root.store.playing && Theme.motion
                                        ? (index === 0 ? root.store.meters.low
                                           : index === 1 ? root.store.meters.mid : root.store.meters.high)
                                        : 0)
                            }
                        }
                    }
                }
                Column {
                    objectName: "queueMeta-" + queueRow.index
                    transform: Translate { x: 12 * queueRow.peek }
                    anchors.left: cover.right; anchors.leftMargin: 10
                    anchors.right: duration.left; anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        width: parent.width; height: 18
                        text: queueRow.song
                        textFormat: Text.PlainText
                        color: queueRow.current && !root.inlineMode ? root.ink : Theme.text
                        font.family: Theme.font; font.pixelSize: 13
                        font.weight: queueRow.current ? Font.Bold : Font.DemiBold
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                    Text {
                        width: parent.width; height: 19
                        text: queueRow.modelData.artist || qsTr("Artista desconocido")
                        textFormat: Text.PlainText
                        color: root.secondary
                        font.family: Theme.font; font.pixelSize: root.inlineMode ? 12 : 13
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }
                Text {
                    id: duration
                    objectName: "queueDuration-" + queueRow.index
                    transform: Translate { x: 7 * queueRow.peek }
                    anchors.right: queueActions.left; anchors.rightMargin: root.inlineMode ? 11 : 8
                    anchors.verticalCenter: parent.verticalCenter
                    width: root.inlineMode ? Math.max(42, implicitWidth) : implicitWidth
                    horizontalAlignment: Text.AlignRight
                    text: root.store.formatTime(queueRow.modelData.durationMs)
                    color: root.subdued
                    font.family: "Segoe UI"; font.pixelSize: 12; font.features: {"tnum": 1}
                }

                Row {
                    id: queueActions
                    anchors.right: parent.right; anchors.rightMargin: 4
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 1
                    visible: root.editingQueue
                    width: visible ? implicitWidth : 0
                    opacity: root.inlineMode || hover.hovered || queueRow.focused ? 1 : 0
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.motion ? 140 : 0; easing.type: Easing.OutQuart }
                    }
                    IconButton {
                        id: up
                        objectName: "queueUp-" + queueRow.index
                        icon: "chevron-down"; rotation: 180
                        tooltip: qsTr("Subir canción")
                        buttonSize: root.inlineMode ? 26 : 22; iconSize: 13; baseColor: root.subdued
                        enabled: queueRow.index > 0
                        onClicked: root.editRow(queueRow.index, -1)
                    }
                    IconButton {
                        id: down
                        objectName: "queueDown-" + queueRow.index
                        icon: "chevron-down"
                        tooltip: qsTr("Bajar canción")
                        buttonSize: root.inlineMode ? 26 : 22; iconSize: 13; baseColor: root.subdued
                        enabled: queueRow.index < root.store.queue.length - 1
                        onClicked: root.editRow(queueRow.index, 1)
                    }
                    IconButton {
                        id: remove
                        objectName: "queueRemove-" + queueRow.index
                        icon: "close"
                        tooltip: qsTr("Quitar de la cola")
                        buttonSize: root.inlineMode ? 26 : 22; iconSize: 16
                        baseColor: removeHover.hovered ? Theme.danger : root.subdued
                        HoverHandler { id: removeHover }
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
    }

    Column {
        visible: root.store.queue.length === 0
        anchors.top: queueList.top; anchors.topMargin: 32
        anchors.horizontalCenter: queueList.horizontalCenter
        width: queueList.width - 32; spacing: 14
        Text {
            objectName: "queueEmpty"
            width: parent.width
            text: root.inlineMode ? qsTr("La cola está vacía. Reproduce una canción o un álbum para empezar.")
                                  : qsTr("No hay nada a continuación. Reproduce cualquier canción o álbum para llenarla.")
            color: root.subdued
            font.family: Theme.font; font.pixelSize: 13
            lineHeight: 1.15; wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
        }
        TextAction {
            objectName: "queueLibrary"
            anchors.horizontalCenter: parent.horizontalCenter
            glyph: "list"; text: qsTr("Ver biblioteca"); tooltip: text
            onClicked: {
                root.dismissed();
                if (root.inlineMode) root.store.nowPlayingOpen = false;
                root.store.go("library");
            }
        }
    }

    Keys.onEscapePressed: function(event) {
        if (playlistName.inputMethodComposing) {
            event.accepted = false;
            return;
        }
        root.dismissed();
    }
}
