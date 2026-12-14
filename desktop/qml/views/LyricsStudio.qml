import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Timing editor for the current track. It never replaces the playing track:
// edits are a local LRC draft until "Guardar" goes through the core.
Rectangle {
    id: root

    required property var store

    property var draft: []
    property int selectedLine: 0
    property bool dirty: false
    property bool saveSidecar: store.settings.saveLyricsToLrc !== false

    readonly property var track: store.currentTrack
    readonly property bool hasTiming: draft.length > 0

    color: Theme.bg

    function cloneLines() {
        try {
            return JSON.parse(JSON.stringify(store.lyricLines || []));
        } catch (error) {
            return [];
        }
    }

    function rebuildDraft() {
        draft = cloneLines();
        selectedLine = draft.length > 0 ? Math.max(0, Math.min(selectedLine, draft.length - 1)) : 0;
        dirty = false;
    }

    function pad(value, size) {
        let text = String(value);
        while (text.length < size) {
            text = "0" + text;
        }
        return text;
    }

    function formatTimestamp(ms) {
        const clamped = Math.max(0, Math.round(ms));
        const minutes = Math.floor(clamped / 60000);
        const seconds = Math.floor((clamped % 60000) / 1000);
        const centis = Math.floor((clamped % 1000) / 10);
        return "[" + pad(minutes, 2) + ":" + pad(seconds, 2) + "." + pad(centis, 2) + "]";
    }

    function buildLrc() {
        let text = "";
        for (let i = 0; i < draft.length; ++i) {
            text += formatTimestamp(draft[i].timeMs) + draft[i].text + "\n";
        }
        return text;
    }

    function nudgeLine(deltaMs) {
        if (!hasTiming || selectedLine < 0 || selectedLine >= draft.length) {
            return;
        }
        const next = JSON.parse(JSON.stringify(draft));
        next[selectedLine].timeMs = Math.max(0, (next[selectedLine].timeMs || 0) + deltaMs);
        draft = next;
        dirty = true;
    }

    function nudgeFollowing(deltaMs) {
        if (!hasTiming || selectedLine < 0 || selectedLine >= draft.length) {
            return;
        }
        const next = JSON.parse(JSON.stringify(draft));
        for (let i = selectedLine; i < next.length; ++i) {
            next[i].timeMs = Math.max(0, (next[i].timeMs || 0) + deltaMs);
        }
        draft = next;
        dirty = true;
    }

    function setSelectedTime(ms) {
        if (!hasTiming) {
            return;
        }
        const next = JSON.parse(JSON.stringify(draft));
        next[selectedLine].timeMs = Math.max(0, Math.round(ms));
        draft = next;
        dirty = true;
    }

    function save() {
        if (!track) {
            return;
        }
        if (!hasTiming) {
            store.showToast("No hay líneas con tiempos para guardar. Alinea la letra primero.");
            return;
        }
        if (store.saveLyrics(buildLrc(), saveSidecar)) {
            dirty = false;
        }
    }

    Component.onCompleted: rebuildDraft()

    Connections {
        target: root.store
        function onLyricsTrackIdChanged() {
            root.rebuildDraft();
        }
        function onLyricsRevisionChanged() {
            if (!root.dirty) {
                root.rebuildDraft();
            }
        }
    }

    // ----- Header -----
    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: Theme.titlebarHeight
        height: 56

        Text {
            x: 21
            y: 12
            text: qsTr("Estudio de letras")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 22
            font.weight: 700
        }

        Row {
            anchors.right: parent.right
            anchors.rightMargin: 16
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6

            ActionButton {
                text: qsTr("Alinear")
                icon: "sparkle"
                small: true
                enabled: root.track !== null && !root.store.lyricsAligning
                onClicked: root.store.requestAlignment()
            }

            ActionButton {
                text: root.store.lyricsAligning ? qsTr("Alineando…") : qsTr("Guardar")
                icon: "check"
                small: true
                primary: true
                enabled: root.track !== null && !root.store.lyricsAligning
                onClicked: root.save()
            }

            IconButton {
                icon: "close"
                tooltip: qsTr("Cerrar Lyrics Studio")
                buttonSize: 28
                iconSize: 13
                onClicked: root.store.studioOpen = false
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

    // ----- Left: track + status -----
    Item {
        id: leftPane
        anchors.left: parent.left
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        width: 280

        Column {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 22
            spacing: 12

            CoverArt {
                width: 176
                height: 176
                radius: Theme.radiusMd
                title: root.track ? root.track.title : ""
                source: root.track && root.track.artworkId ? root.store.fileUrl(root.track.artworkId) : ""
            }

            Text {
                width: parent.width
                text: root.track ? root.track.title : qsTr("Sin pista")
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 20
                font.weight: 700
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }

            Text {
                width: parent.width
                text: root.track ? (root.track.artists || []).join(", ") : ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                elide: Text.ElideRight
            }

            Rectangle {
                width: parent.width
                height: 1
                color: Theme.border
            }

            Text {
                width: parent.width
                text: root.store.lyricsData.isSynced
                      ? qsTr("Letra sincronizada  /  ") + (root.store.lyricsData.source || "local")
                      : (root.store.lyricsData.text ? qsTr("Letra sin tiempos") : qsTr("Sin letra"))
                color: root.store.lyricsError.length > 0 ? Theme.warning
                                                         : (root.store.lyricsData.isSynced ? Theme.success : Theme.muted)
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width
                visible: root.store.lyricsError.length > 0
                text: root.store.lyricsError
                color: Theme.warning
                font.family: Theme.font
                font.pixelSize: 11
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width
                visible: root.store.lyricsData.alignmentQuality !== undefined
                         && root.store.lyricsData.alignmentQuality !== null
                text: qsTr("Calidad del alineado: ")
                      + Math.round((root.store.lyricsData.alignmentQuality || 0) * 100) + "%"
                color: Theme.muted
                font.family: Theme.mono
                font.pixelSize: 11
            }

            SettingRow {
                width: parent.width
                title: qsTr("Guardar .lrc junto al audio")
                subtitle: qsTr("Si falla la escritura, el core guarda en su propia carpeta.")

                ToggleSwitch {
                    checked: root.saveSidecar
                    onToggled: function (value) { root.saveSidecar = value; }
                }
            }

            ActionButton {
                text: qsTr("Descartar cambios")
                icon: "refresh"
                small: true
                enabled: root.dirty
                onClicked: root.rebuildDraft()
            }
        }
    }

    Rectangle {
        anchors.left: leftPane.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        width: 1
        color: Theme.border
    }

    // ----- Right: timing list -----
    Item {
        id: rightPane
        anchors.left: leftPane.right
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom

        Column {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 22
            spacing: 10

            Row {
                width: parent.width
                spacing: 6

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Línea seleccionada")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 0
                }

                Item { width: 10; height: 1 }

                ActionButton {
                    text: qsTr("−0,1 s")
                    small: true
                    enabled: root.hasTiming
                    onClicked: root.nudgeLine(-100)
                }

                ActionButton {
                    text: qsTr("+0,1 s")
                    small: true
                    enabled: root.hasTiming
                    onClicked: root.nudgeLine(100)
                }

                ActionButton {
                    text: qsTr("Todas −0,1 s")
                    small: true
                    enabled: root.hasTiming
                    onClicked: root.nudgeFollowing(-100)
                }

                ActionButton {
                    text: qsTr("Todas +0,1 s")
                    small: true
                    enabled: root.hasTiming
                    onClicked: root.nudgeFollowing(100)
                }

                Item { width: 8; height: 1 }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.hasTiming && root.selectedLine < root.draft.length
                          ? root.formatTimestamp(root.draft[root.selectedLine].timeMs)
                          : "—"
                    color: Theme.text
                    font.family: Theme.mono
                    font.pixelSize: 12
                }
            }

            Text {
                width: parent.width
                visible: !root.hasTiming
                text: root.store.lyricsData.text
                      ? qsTr("Esta letra no tiene tiempos. Usa Alinear para generarlos con el motor local, o guarda una letra sincronizada desde la vista de reproducción.")
                      : qsTr("No hay letra para esta pista.")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            ListView {
                id: lineList
                width: parent.width
                height: Math.max(0, rightPane.height - 132)
                clip: true
                model: root.draft
                spacing: 2
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                delegate: Rectangle {
                    required property int index
                    required property var modelData
                    width: lineList.width
                    height: 38
                    radius: Theme.radiusSm
                    color: index === root.selectedLine ? Theme.active
                                                       : (lineHover.hovered ? Theme.hover : "transparent")

                    Text {
                        x: 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.formatTimestamp(modelData.timeMs)
                        color: index === root.selectedLine ? Theme.accent : Theme.faint
                        font.family: Theme.mono
                        font.pixelSize: 11
                    }

                    Text {
                        x: 104
                        width: parent.width - 114
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.text
                        color: index === root.selectedLine ? Theme.text : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.selectedLine = index;
                            root.store.seekTo(modelData.timeMs);
                        }
                    }

                    HoverHandler { id: lineHover }
                }
            }

            Text {
                width: parent.width
                visible: root.dirty
                text: qsTr("Cambios sin guardar.")
                color: Theme.warning
                font.family: Theme.font
                font.pixelSize: 11
            }
        }
    }

    // Time field for the selected line, kept out of the toolbar to allow typing.
    Rectangle {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 22
        width: 124
        height: 30
        radius: Theme.radiusSm
        color: Theme.searchBg
        border.width: 1
        border.color: timeField.activeFocus ? Theme.accentRing : Theme.borderStrong
        visible: root.hasTiming

        TextInput {
            id: timeField
            anchors.fill: parent
            anchors.leftMargin: 9
            anchors.rightMargin: 9
            verticalAlignment: TextInput.AlignVCenter
            color: Theme.text
            font.family: Theme.mono
            font.pixelSize: 12
            selectByMouse: true
            text: root.hasTiming && root.selectedLine < root.draft.length
                  ? (root.draft[root.selectedLine].timeMs / 1000).toFixed(2) + " s"
                  : ""
            onEditingFinished: {
                const match = text.replace(",", ".").match(/-?\d+(?:\.\d+)?/);
                if (match) {
                    root.setSelectedTime(parseFloat(match[0]) * 1000);
                }
            }
        }

        Text {
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: -14
            text: qsTr("Tiempo (s)")
            color: Theme.faint
            font.family: Theme.font
            font.pixelSize: 10
        }
    }
}
