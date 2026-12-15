import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Native counterpart of 4.6.2 LyricsStudio.svelte + lyrics-timing.ts.
// Only the explicit save action writes through the core. Track changes keep
// drafts separate, even if an older lyrics response arrives in the meantime.
FocusScope {
    id: root
    objectName: "lyricsStudio"
    required property var store

    readonly property var track: store.currentTrack
    readonly property string trackKey: track && track.id > 0 ? track.id + ":" + (track.path || "") : ""
    readonly property bool loaded: !!trackKey && track.id === store.lyricsTrackId
    readonly property bool busy: store.lyricsLoading || store.lyricsAligning
    readonly property bool editable: loaded && trackKey === draftKey && !busy && !stale
    readonly property var line: draft[selectedLine] || null
    readonly property var words: line ? line.words : []
    readonly property var marker: words[selectedWord] || line
    readonly property real selectedTime: marker ? marker.timeMs : 0
    readonly property int spanMs: Math.max(1, windowEnd - windowStart)
    readonly property int tickStep: spanMs <= 3000 ? 100 : spanMs <= 6000 ? 250
                                  : spanMs <= 10000 ? 500 : Math.ceil(spanMs / 6000) * 250
    readonly property int firstTick: Math.ceil(windowStart / tickStep) * tickStep
    readonly property color secondary: Theme.dark ? Qt.rgba(1, 1, 1, 0.72) : Theme.textSecondary
    readonly property color muted: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.muted
    readonly property color accent: Theme.accent === Theme.defaultAccent && Theme.dark ? "#ededed" : Theme.accent
    readonly property color selection: Theme.accent === Theme.defaultAccent && Theme.dark
                                       ? Qt.rgba(72 / 255, 131 / 255, 224 / 255, 0.11) : Theme.accentSoft
    readonly property color rulerSurface: Theme.dark ? "#0b0b0d" : "#f4f4f7"
    readonly property color wordSurface: Theme.accentWash(rulerSurface, accent, Theme.dark ? 0.18 : 0.13, 1)
    readonly property color wordFocusInk: Theme.foregroundOn(accent, [wordSurface, wordSurface], 4.68, Theme.text)
    readonly property color timelineInk: Theme.foregroundOn(accent, [rulerSurface, rulerSurface], 4.68, Theme.text)

    property string saveError: ""

    property var draft: []
    property string draftKey: ""
    property string initialJson: "[]"
    property var pending: ({})
    property bool dirty: false
    property bool stale: false
    property bool dragging: false
    property bool saveSidecar: store.settings.saveLyricsToLrc !== false
    property int selectedLine: 0
    property int selectedWord: -1
    property int windowStart: 0
    property int windowEnd: 4000

    function snapshot() {
        return store.lyricLines.map(row => ({
            timeMs: row.timeMs, text: row.text,
            words: (row.words || []).map(word => ({ timeMs: word.timeMs, text: word.text }))
        }));
    }

    function rememberDraft() {
        if (!draftKey) return;
        if (dirty) {
            pending[draftKey] = { lines: draft, source: initialJson, row: selectedLine, word: selectedWord };
        } else {
            delete pending[draftKey];
        }
    }

    function loadDraft() {
        if (!store.studioOpen) return;
        const nextKey = loaded ? trackKey : "";
        const source = loaded ? snapshot() : [];
        const json = JSON.stringify(source);
        if (nextKey === draftKey && dirty) {
            stale = initialJson !== json;
            return;
        }
        if (nextKey !== draftKey) {
            rememberDraft();
            confirmDiscard.close();
            options.close();
            saveError = "";
            dragging = false;
        }
        draftKey = nextKey;
        const saved = pending[nextKey];
        initialJson = saved ? saved.source : json;
        draft = saved ? saved.lines : source;
        dirty = !!saved;
        stale = dirty && initialJson !== json;
        selectLine(saved ? saved.row : lineAt(store.positionMs));
        if (saved) selectWord(saved.word);
    }

    function lineAt(position) {
        let row = 0;
        for (let i = 0; i < draft.length && draft[i].timeMs <= position; ++i) row = i;
        return row;
    }

    function selectLine(index) {
        selectedLine = draft.length ? Math.max(0, Math.min(draft.length - 1, index)) : 0;
        selectWord(words.length ? 0 : -1);
        if (wordStrip) wordStrip.contentY = 0;
        if (editor) editor.contentY = 0;
        refreshWindow();
        if (draft.length) lineList.positionViewAtIndex(selectedLine, ListView.Contain);
    }

    function selectWord(index, keyboard = false) {
        if (words.length && (index < 0 || index >= words.length)) return;
        selectedWord = words.length ? index : -1;
        if (selectedWord < 0) return;
        const chosen = selectedWord;
        Qt.callLater(function () {
            if (!root.store.studioOpen || chosen !== root.selectedWord) return;
            const item = tokenButtons.itemAt(chosen);
            if (keyboard && item) item.forceActiveFocus(Qt.TabFocusReason);
            root.revealWord(chosen);
        });
    }

    function revealWord(index) {
        const item = tokenButtons.itemAt(index);
        if (!wordStrip.visible || !item) return;
        if (item.y < wordStrip.contentY) wordStrip.contentY = item.y;
        else if (item.y + item.height > wordStrip.contentY + wordStrip.height)
            wordStrip.contentY = item.y + item.height - wordStrip.height + 2;
    }

    function auditionMarker() {
        if (!marker) return;
        // Seek only; leave transport state and current edit selection intact.
        store.seekTo(Math.max(0, selectedTime - 450));
    }

    function markerCaption(index) {
        const word = words[index];
        return word ? qsTr("%1 · %2").arg(index + 1).arg(word.text) : qsTr("Inicio de línea");
    }

    function markerLabels(availableWidth) {
        const count = line ? Math.max(1, words.length) : 0;
        const slots = Array(count).fill(null);
        if (availableWidth < 64 || !count) return slots;
        const used = [];
        const primary = Math.max(0, selectedWord);
        // Labels belong to actual cue positions. Reserve the selected one,
        // then try the others in time order. Overlapping labels disappear,
        // never the cue, chip, full accessible text or tooltip.
        for (const index of [primary, ...Array.from({length: count}, (_, i) => i).filter(i => i !== primary)]) {
            const cue = words[index] || line;
            const center = ruler.pxAt(cue.timeMs);
            const width = Math.min(124, Math.ceil(labelMetrics.advanceWidth(markerCaption(index))) + 3);
            const x = Math.max(5, Math.min(availableWidth - width - 5, center - width / 2));
            if (used.some(slot => !(x + width + 7 <= slot.x || x >= slot.x + slot.width + 7))) continue;
            const slot = { x, width };
            slots[index] = slot;
            used.push(slot);
        }
        return slots;
    }

    FontMetrics { id: labelMetrics; font.family: "Segoe UI"; font.pixelSize: 11; font.weight: 600 }

    function refreshWindow() {
        const first = startOf(line) || 0;
        const next = startOf(draft[selectedLine + 1]);
        const last = lastMarker(line);
        const end = next > first ? next : last + 1800;
        const start = Math.max(0, first - 500);
        windowStart = Math.round(start / 100) * 100;
        // A long verse still exposes its last cue. Tick density is bounded
        // independently rather than hiding marks after ten seconds.
        windowEnd = Math.ceil(Math.max(last + 300, Math.min(start + 10000, Math.max(start + 2000, end + 250))) / 100) * 100;
    }

    function startOf(row) {
        return row ? (row.words.length ? row.words[0].timeMs : row.timeMs) : null;
    }

    function lastMarker(row) {
        return row ? (row.words.length ? row.words[row.words.length - 1].timeMs : row.timeMs) : 0;
    }

    function clock(ms, centiseconds = false) {
        const cs = centiseconds ? Math.round(ms / 10) : Math.floor(Math.round(Math.max(0, ms)) / 10);
        return String(Math.floor(cs / 6000)).padStart(2, "0") + ":"
             + String(Math.floor(cs / 100) % 60).padStart(2, "0") + "." + String(cs % 100).padStart(2, "0");
    }

    // Word starts are authoritative. Rebuild ends on export, never by
    // assigning the old line's words to new text or crossing the next cue.
    function buildLrc() {
        const normalized = [];
        let floor = 0;
        for (const row of draft) {
            const text = row.text.trim();
            if (!text) continue;
            let time = Math.max(floor, Math.round(row.timeMs));
            const tokens = [];
            let wordFloor = time;
            for (const word of row.words) {
                const ms = Math.max(wordFloor, Math.round(word.timeMs / 10) * 10);
                tokens.push({ timeMs: ms, text: word.text });
                wordFloor = ms + 30;
            }
            if (tokens.length) time = tokens[0].timeMs;
            floor = tokens.length ? tokens[tokens.length - 1].timeMs + 50 : time + 200;
            normalized.push({ timeMs: time, text: text, words: tokens });
        }
        return normalized.map((row, i) => {
            const stamp = "[" + clock(row.timeMs, true) + "]";
            if (!row.words.length) return stamp + row.text;
            return stamp + row.words.map((word, j) => {
                const next = row.words[j + 1] || normalized[i + 1];
                const end = next ? Math.max(word.timeMs + 40, Math.min(next.timeMs - 10, word.timeMs + 1200))
                                 : word.timeMs + 600;
                return "<" + clock(word.timeMs, true) + ">" + word.text + "<" + clock(end, true) + ">";
            }).join(" ");
        }).join("\n");
    }

    function changed(following = false) {
        // QML observes assignments, not mutations of nested JS values. Keep
        // the numeric delegate models stable so dragging never drops a grip.
        const rows = draft.slice();
        const end = following ? rows.length : selectedLine + 1;
        for (let i = selectedLine; i < end; ++i) {
            const row = rows[i];
            rows[i] = { timeMs: row.timeMs, text: row.text,
                        words: row.words.map(word => ({ timeMs: word.timeMs, text: word.text })) };
        }
        draft = rows;
        saveError = "";
        dirty = dragging || JSON.stringify(draft) !== initialJson;
    }

    function endDrag() {
        if (!dragging) return;
        dragging = false;
        dirty = JSON.stringify(draft) !== initialJson;
    }

    function moveMarker(ms) {
        if (!editable || !marker || !Number.isFinite(ms)) return;
        const before = selectedWord > 0 ? words[selectedWord - 1].timeMs : lastMarker(draft[selectedLine - 1]);
        const after = selectedWord >= 0 && selectedWord + 1 < words.length
                      ? words[selectedWord + 1].timeMs : startOf(draft[selectedLine + 1]);
        const lower = before + 30;
        const upper = after === null ? Infinity : Math.max(lower, after - 30);
        marker.timeMs = Math.min(upper, Math.max(lower, Math.round(ms / 10) * 10));
        if (selectedWord === 0) line.timeMs = marker.timeMs;
        changed();
    }

    function nudge(ms) {
        moveMarker(selectedTime + ms);
        refreshWindow();
    }

    function markNow() {
        moveMarker(store.positionMs);
        refreshWindow();
        if (selectedWord >= 0 && selectedWord + 1 < words.length) selectWord(selectedWord + 1);
    }

    // Native-only "following lines" shifts the entire word grid with its line.
    function shiftFollowing(delta) {
        if (!editable || !line) return;
        const floor = selectedLine ? lastMarker(draft[selectedLine - 1]) + 30 : 0;
        const shift = Math.max(delta, floor - Math.min(line.timeMs, startOf(line)));
        for (let i = selectedLine; i < draft.length; ++i) {
            draft[i].timeMs += shift;
            for (const word of draft[i].words) word.timeMs += shift;
        }
        changed(true);
        refreshWindow();
    }

    function editText(value) {
        if (!editable || !marker) return;
        marker.text = value;
        if (selectedWord >= 0) line.text = words.map(word => word.text).join(" ");
        changed();
    }

    function splitWords() {
        if (!editable || !line || words.length) return;
        const tokens = line.text.trim().split(/\s+/).filter(Boolean);
        if (tokens.length < 2) return;
        const next = startOf(draft[selectedLine + 1]) ?? line.timeMs + 4000;
        const span = Math.max(600, Math.min(next - line.timeMs, 8000));
        const weights = tokens.map(token => Math.max(1, Array.from(token).length));
        const total = weights.reduce((sum, weight) => sum + weight, 0);
        let consumed = 0;
        line.words = tokens.map((text, index) => {
            const timeMs = line.timeMs + Math.round(span * consumed / total);
            consumed += weights[index];
            return { timeMs: timeMs, text: text };
        });
        line.text = tokens.join(" ");
        selectedWord = 0;
        changed();
        refreshWindow();
    }

    function removeWord() {
        if (!editable || selectedWord < 0) return;
        words.splice(selectedWord, 1);
        if (words.length) {
            line.text = words.map(word => word.text).join(" ");
            if (selectedWord === 0) line.timeMs = words[0].timeMs;
            selectedWord = Math.min(selectedWord, words.length - 1);
        } else {
            selectedWord = -1;
            line.timeMs = Math.round(line.timeMs);
        }
        changed();
        refreshWindow();
    }

    function save() {
        if (!editable || !dirty || !store.studioOpen) return;
        if (JSON.stringify(snapshot()) !== initialJson) {
            stale = true;
            return;
        }
        const lrc = buildLrc();
        if (!lrc) {
            saveError = qsTr("No hay líneas para guardar. Tu borrador sigue abierto.");
            return;
        }
        if (!store.saveLyrics(lrc, saveSidecar)) {
            saveError = saveSidecar
                ? qsTr("No se pudo guardar. El borrador sigue abierto. Si la carpeta no admite escritura, desactiva el archivo .lrc en Opciones.")
                : qsTr("No se pudo guardar. El borrador sigue abierto; vuelve a intentarlo.");
            return;
        }
        saveError = "";
        dirty = false;
        delete pending[draftKey];
        store.studioOpen = false;
        // onLyricsSaved evicts the cache; a forced lookup would instead hit
        // LRCLIB and could replace the manual edit we just saved.
        store.ensureLyrics(false);
    }

    function requestClose() {
        if (!store.studioOpen) return;
        if (dirty) confirmDiscard.open();
        else store.studioOpen = false;
    }

    function showStudio() {
        if (!store.studioOpen) return;
        // Studio can open directly from Settings, without visiting Now Playing.
        if (trackKey && !loaded) store.ensureLyrics(false);
        loadDraft();
        root.forceActiveFocus();
    }

    Component.onCompleted: if (store.studioOpen) Qt.callLater(showStudio)
    Connections {
        target: root.store
        function onStudioOpenChanged() {
            if (root.store.studioOpen) {
                Qt.callLater(root.showStudio);
            } else {
                root.rememberDraft();
                options.close();
                confirmDiscard.close();
                if (textField.activeFocus || seconds.activeFocus) root.store.typing = false;
                root.focus = false;
            }
        }
        function onLyricsTrackIdChanged() { Qt.callLater(root.loadDraft); }
        function onLyricsRevisionChanged() { Qt.callLater(root.loadDraft); }
    }
    onTrackKeyChanged: if (store.studioOpen) Qt.callLater(loadDraft)
    Keys.onShortcutOverride: function(event) {
        if (store.studioOpen && event.key === Qt.Key_Escape) event.accepted = true;
    }
    Keys.onEscapePressed: function(event) {
        if (store.studioOpen) requestClose();
        else event.accepted = false;
    }

    component Caption: Text {
        textFormat: Text.PlainText
        font.family: "Segoe UI"
        font.pixelSize: 12
        color: root.muted
        elide: Text.ElideRight
    }

    component Tool: Button {
        id: control
        property bool primary: false
        property bool subtle: false
        property string symbol: ""
        property string tip: ""
        property int rounding: 8
        implicitWidth: Math.max(34, label.implicitWidth + (symbol ? 44 : 24))
        implicitHeight: 34
        padding: 0
        hoverEnabled: true
        opacity: enabled ? 1 : 0.45
        Accessible.name: text || tip
        ToolTip.visible: hovered && !!tip
        ToolTip.text: tip
        ToolTip.delay: 450
        background: Rectangle {
            radius: control.rounding
            color: control.primary ? root.accent : control.hovered ? Theme.hover
                 : control.subtle ? "transparent" : Theme.bg
            border.width: control.visualFocus ? 2 : 1
            border.color: control.visualFocus ? Theme.focusRing : control.primary ? "transparent" : Theme.border
        }
        contentItem: Row {
            spacing: 6
            leftPadding: Math.max(0, (control.width - label.implicitWidth - (glyph.visible ? 20 : 0)) / 2)
            AppIcon {
                id: glyph
                visible: !!control.symbol
                anchors.verticalCenter: parent.verticalCenter
                width: 14
                height: width
                name: control.symbol
                color: label.color
            }
            Caption {
                id: label
                anchors.verticalCenter: parent.verticalCenter
                text: control.text
                font.weight: control.primary ? 600 : 500
                font.pixelSize: control.subtle ? 12 : 13
                color: control.primary ? Theme.readableInk(root.accent) : control.hovered ? Theme.text : root.secondary
            }
        }
    }

    component SkipButton: Button {
        id: jump
        required property bool back
        width: 36
        height: 38
        padding: 0
        hoverEnabled: true
        Accessible.name: back ? qsTr("Retroceder 3 s") : qsTr("Avanzar 3 s")
        ToolTip.text: Accessible.name
        ToolTip.visible: hovered
        ToolTip.delay: 400
        onClicked: root.store.seekTo(Math.max(0, root.store.positionMs + (back ? -3000 : 3000)))
        background: Rectangle {
            color: jump.hovered ? Theme.hover : "transparent"
            border.color: jump.visualFocus ? Theme.focusRing : "transparent"
            radius: 8
        }
        contentItem: Item {
            Repeater {
                model: 2
                delegate: AppIcon {
                    required property int index
                    width: 16
                    height: width
                    x: 7 + index * 6
                    anchors.verticalCenter: parent.verticalCenter
                    name: jump.back ? "chevron-left" : "chevron-right"
                    color: jump.hovered ? Theme.text : root.secondary
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.66)
        MouseArea {
            anchors.fill: parent
            onClicked: root.requestClose()
            onWheel: function(event) { event.accepted = true; }
        }
    }

    Rectangle {
        id: panel
        anchors.centerIn: parent
        width: Math.min(1040, Math.round(parent.width * 0.94))
        height: Math.min(760, Math.round(parent.height * 0.86))
        color: Theme.dark ? "#141414" : Theme.elevated
        radius: 16
        border.color: Theme.borderStrong
        Accessible.role: Accessible.Dialog
        Accessible.name: qsTr("Corregir tiempos de la letra")
        MouseArea { anchors.fill: parent }

        Item {
            id: header
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: 78
            Caption {
                id: heading
                x: 19
                y: 18
                text: qsTr("Corregir letra")
                color: Theme.text
                font.pixelSize: 17
                font.weight: 700
                font.letterSpacing: -0.2
            }
            Caption {
                x: heading.x
                y: 44
                width: actions.x - x - 16
                text: (root.track ? root.track.title || root.track.fileName || "" : qsTr("Sin pista"))
                      + qsTr(" · %1 líneas").arg(root.draft.length)
            }
            Row {
                id: actions
                anchors.right: parent.right
                anchors.rightMargin: 19
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                Caption {
                    objectName: "studioDirty"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: root.dirty
                    text: qsTr("Cambios sin guardar")
                    color: root.secondary
                }
                IconButton {
                    id: more
                    objectName: "studioMore"
                    icon: "more"
                    tooltip: qsTr("Opciones de edición")
                    buttonSize: 34
                    iconSize: 16
                    onClicked: options.open()
                }
                Tool {
                    objectName: "studioSave"
                    text: root.saveSidecar ? qsTr("Guardar .lrc") : qsTr("Guardar")
                    primary: true
                    enabled: root.dirty && root.editable
                    onClicked: root.save()
                }
                IconButton {
                    objectName: "studioClose"
                    icon: "close"
                    tooltip: qsTr("Cerrar")
                    buttonSize: 34
                    iconSize: 14
                    onClicked: root.requestClose()
                }
            }
            Rectangle {
                anchors.bottom: parent.bottom
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 2
                height: 1
                color: Theme.border
            }
        }

        ListView {
            id: lineList
            objectName: "studioLines"
            anchors.left: parent.left
            anchors.leftMargin: 7
            anchors.top: header.bottom
            anchors.topMargin: 7
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 9
            width: Math.min(287, Math.round(panel.width * 0.29))
            clip: true
            model: root.draft.length
            currentIndex: root.selectedLine
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: ItemDelegate {
                id: entry
                required property int index
                objectName: "studioLine" + index
                readonly property var row: root.draft[index]
                readonly property bool selected: index === root.selectedLine
                width: lineList.width
                height: 34
                padding: 0
                Accessible.name: root.clock(row.timeMs) + " " + row.text
                Accessible.selected: selected
                Keys.onReturnPressed: root.selectLine(index)
                Keys.onEnterPressed: root.selectLine(index)
                onClicked: root.selectLine(index)
                background: Rectangle {
                    radius: 7
                    color: entry.selected ? root.selection : entry.hovered ? Theme.hover : "transparent"
                    border.color: entry.visualFocus ? Theme.focusRing : "transparent"
                }
                contentItem: Item {
                    Caption {
                        id: stamp
                        x: 9
                        anchors.verticalCenter: parent.verticalCenter
                        font.pixelSize: 11
                        color: entry.selected ? root.timelineInk : root.secondary
                        text: root.clock(entry.row.timeMs)
                    }
                    Caption {
                        anchors.left: stamp.right
                        anchors.leftMargin: 8
                        anchors.right: count.left
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        font.pixelSize: 13
                        color: entry.selected ? Theme.text : root.secondary
                        text: entry.row.text || "♪"
                    }
                    Caption {
                        id: count
                        anchors.right: parent.right
                        anchors.rightMargin: 9
                        anchors.verticalCenter: parent.verticalCenter
                        font.pixelSize: 10
                        text: entry.row.words.length ? entry.row.words.length + "p" : ""
                    }
                }
            }
        }

        Rectangle {
            id: divider
            anchors.left: lineList.right
            anchors.leftMargin: 6
            anchors.top: header.bottom
            anchors.bottom: parent.bottom
            width: 1
            color: Theme.border
        }

        Flickable {
            id: editor
            anchors.top: header.bottom
            anchors.left: divider.right
            anchors.leftMargin: 22
            anchors.right: parent.right
            anchors.rightMargin: 23
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8
            contentWidth: width
            contentHeight: stack.implicitHeight + 23
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            Column {
                id: stack
                y: 12
                width: editor.width
                spacing: 8

                Caption {
                    objectName: "studioStatus"
                    visible: !!text
                    width: parent.width
                    text: root.stale ? qsTr("La letra cambió. Revisa el borrador o descártalo para cargar la versión nueva.")
                        : root.saveError || root.store.lyricsAlignmentStatus || root.store.lyricsError
                    color: root.stale || root.saveError || root.store.lyricsAlignmentState === "failed" || root.store.lyricsError
                           ? Theme.warning : root.store.lyricsAlignmentState === "succeeded" ? Theme.success : Theme.textSecondary
                    wrapMode: Text.Wrap
                }
                Caption {
                    width: parent.width
                    visible: !root.line
                    text: root.store.lyricsLoading ? qsTr("Cargando letra…")
                          : qsTr("Esta canción no tiene una letra sincronizada que corregir.")
                    wrapMode: Text.Wrap
                    font.pixelSize: 14
                    color: root.secondary
                }
                Tool {
                    objectName: "studioAlign"
                    visible: !root.store.lyricsData.hasWordTiming || root.store.lyricsAligning
                    enabled: root.editable && !root.dirty
                    text: root.store.lyricsAligning ? qsTr("Alineando…") : qsTr("Alinear a la palabra")
                    tip: qsTr("La primera vez puede descargarse el modelo local.")
                    symbol: "sparkle"
                    subtle: true
                    onClicked: root.store.requestAlignment()
                }

                Column {
                    id: workbench
                    visible: !!root.line
                    enabled: root.editable
                    width: parent.width
                    spacing: 9

                    Item {
                        width: parent.width
                        height: 38
                        Row {
                            id: transport
                            spacing: 5
                            SkipButton { objectName: "studioRewind"; back: true }
                            Button {
                                id: play
                                objectName: "studioPlay"
                                width: 38
                                height: 38
                                padding: 0
                                focusPolicy: Qt.StrongFocus
                                Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                                onClicked: root.store.togglePlay()
                                background: Rectangle {
                                    color: root.accent
                                    radius: width / 2
                                    border.width: play.visualFocus ? 2 : 0
                                    border.color: Theme.focusRing
                                }
                                contentItem: Item {
                                    AppIcon {
                                        anchors.centerIn: parent
                                        width: 19
                                        height: width
                                        name: root.store.playing ? "pause" : "play"
                                        filled: true
                                        color: Theme.readableInk(root.accent)
                                    }
                                }
                            }
                            SkipButton { objectName: "studioForward"; back: false }
                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                leftPadding: 8
                                spacing: 1
                                Caption {
                                    text: qsTr("REPRODUCCIÓN")
                                    font.pixelSize: 9
                                    font.letterSpacing: 1.1
                                }
                                Caption {
                                    objectName: "studioPlaybackTime"
                                    text: root.clock(root.store.positionMs) + " / " + root.store.formatTime(root.store.durationMs)
                                    color: Theme.text
                                    font.pixelSize: 13
                                    font.weight: 600
                                }
                            }
                        }
                        Tool {
                            id: audition
                            objectName: "studioAudition"
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: qsTr("Antes de la marca")
                            tip: qsTr("Sitúa el cabezal 0,45 s antes de la marca sin iniciar ni detener la reproducción.")
                            symbol: "chevron-left"
                            onClicked: root.auditionMarker()
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 5

                        Item {
                            width: parent.width
                            height: 16
                            Caption {
                                text: root.words.length ? qsTr("PALABRAS DE LA LÍNEA") : qsTr("LÍNEA SIN MARCAS POR PALABRA")
                                font.pixelSize: 10
                                font.weight: 600
                                font.letterSpacing: 0.9
                                color: root.secondary
                            }
                            Caption {
                                anchors.right: parent.right
                                text: qsTr("Línea %1 de %2").arg(root.selectedLine + 1).arg(root.draft.length)
                            }
                        }

                        Flickable {
                            id: wordStrip
                            objectName: "studioWordStrip"
                            width: parent.width
                            height: visible ? Math.min(wordFlow.height + 5, 79) : 0
                            contentWidth: width
                            contentHeight: wordFlow.height + 5
                            visible: root.words.length > 0
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                            Flow {
                                id: wordFlow
                                width: wordStrip.width - 8
                                spacing: 5
                                topPadding: 1
                                leftPadding: 1
                                onPositioningComplete: root.revealWord(root.selectedWord)
                                Repeater {
                                    id: tokenButtons
                                    model: root.words.length
                                    delegate: Button {
                                        id: token
                                        required property int index
                                        objectName: "studioWord" + index
                                        readonly property bool selectedWord: index === root.selectedWord
                                        readonly property var cue: root.words[index]
                                        text: cue ? cue.text : ""
                                        hoverEnabled: true
                                        focusPolicy: selectedWord || activeFocus ? Qt.StrongFocus : Qt.ClickFocus
                                        leftPadding: 9
                                        rightPadding: 9
                                        height: 32
                                        width: Math.min(wordFlow.width - 1, Math.max(50, implicitWidth))
                                        padding: 0
                                        Accessible.name: qsTr("Palabra %1: %2").arg(index + 1).arg(text)
                                        Accessible.selected: selectedWord
                                        Accessible.description: cue ? root.clock(cue.timeMs) : ""
                                        ToolTip.text: Accessible.name + " · " + Accessible.description
                                        ToolTip.visible: hovered
                                        ToolTip.delay: 440
                                        onClicked: root.selectWord(index)
                                        // One Tab stop for the line's tokens; arrows traverse
                                        // by occurrence, even for duplicate text and timestamps.
                                        Keys.onLeftPressed: root.selectWord(index - 1, true)
                                        Keys.onRightPressed: root.selectWord(index + 1, true)
                                        Keys.onUpPressed: root.selectWord(index - 1, true)
                                        Keys.onDownPressed: root.selectWord(index + 1, true)
                                        Keys.onReturnPressed: root.selectWord(index)
                                        Keys.onEnterPressed: root.selectWord(index)
                                        onActiveFocusChanged: if (activeFocus) root.revealWord(index)
                                        background: Rectangle {
                                            radius: 7
                                            color: token.selectedWord ? root.wordSurface
                                                   : token.hovered ? Theme.hover : "transparent"
                                            border.width: token.visualFocus ? 2 : 1
                                            border.color: token.visualFocus ? Theme.focusRing
                                                        : token.selectedWord ? root.wordFocusInk : Theme.borderStrong
                                        }
                                        contentItem: Item {
                                            implicitWidth: number.implicitWidth + 7 + wordText.implicitWidth
                                            Caption {
                                                id: number
                                                anchors.left: parent.left
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: String(token.index + 1).padStart(2, "0")
                                                color: token.selectedWord ? root.wordFocusInk : root.secondary
                                                font.pixelSize: 10
                                            }
                                            Caption {
                                                id: wordText
                                                anchors.left: number.right
                                                anchors.leftMargin: 7
                                                anchors.right: parent.right
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: token.text || qsTr("Sin texto")
                                                color: token.selectedWord ? Theme.text : Theme.textSecondary
                                                font.pixelSize: 13
                                                font.weight: token.selectedWord ? 650 : 500
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 3

                        Item {
                            width: parent.width
                            height: 17
                            Row {
                                anchors.left: parent.left
                                spacing: 6
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 8; height: 8; radius: 2
                                    color: root.timelineInk
                                }
                                Caption {
                                    text: root.selectedWord < 0 ? qsTr("Inicio de línea") : qsTr("En edición · %1 de %2").arg(root.selectedWord + 1).arg(root.words.length)
                                    color: root.secondary
                                }
                            }
                            Row {
                                anchors.right: parent.right
                                spacing: 6
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 2; height: 9; color: Theme.text
                                }
                                Caption { text: qsTr("Cabezal"); color: root.secondary }
                            }
                        }

                        Rectangle {
                            id: ruler
                            objectName: "studioRuler"
                            width: parent.width
                            height: 83
                            radius: 8
                            color: root.rulerSurface
                            clip: true
                            border.color: Theme.borderStrong
                            readonly property real inset: 13
                            readonly property var labels: root.markerLabels(width)
                            function pxAt(ms) {
                                return inset + (ms - root.windowStart) * (width - inset * 2) / root.spanMs;
                            }
                            function msAt(px) {
                                return root.windowStart + Math.max(0, Math.min(1, (px - inset) / (width - inset * 2))) * root.spanMs;
                            }

                            MouseArea {
                                objectName: "studioSeekRail"
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: function(mouse) { root.store.seekTo(ruler.msAt(mouse.x)); }
                            }
                            Rectangle {
                                x: ruler.inset
                                width: ruler.width - 2 * ruler.inset
                                y: 46
                                height: 1
                                color: Theme.borderStrong
                            }
                            Repeater {
                                model: Math.max(0, Math.floor((root.windowEnd - root.firstTick) / root.tickStep) + 1)
                                delegate: Rectangle {
                                    id: tick
                                    required property int index
                                    readonly property real ms: root.firstTick + index * root.tickStep
                                    readonly property bool major: Math.round(ms / root.tickStep) % 4 === 0
                                    x: Math.round(ruler.pxAt(ms))
                                    y: 46
                                    width: 1
                                    height: major ? 13 : 5
                                    color: Theme.borderStrong
                                    Caption {
                                        visible: tick.major
                                        y: tick.height + 3
                                        x: Math.max(5 - tick.x, Math.min(-implicitWidth / 2, ruler.width - tick.x - implicitWidth - 4))
                                        text: root.clock(tick.ms)
                                        font.pixelSize: 10
                                    }
                                }
                            }
                            Rectangle {
                                objectName: "studioPlayhead"
                                visible: root.store.positionMs >= root.windowStart && root.store.positionMs <= root.windowEnd
                                x: Math.round(ruler.pxAt(root.store.positionMs))
                                y: 25
                                width: 2
                                height: 51
                                color: Theme.text
                                z: 2
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    y: -4
                                    rotation: 45
                                    width: 7; height: width
                                    color: parent.color
                                }
                            }

                            Repeater {
                                model: root.line ? Math.max(1, root.words.length) : 0
                                delegate: MouseArea {
                                    id: handle
                                    required property int index
                                    objectName: "studioMarker" + index
                                    readonly property int wordIndex: root.words.length ? index : -1
                                    readonly property var cue: root.words[index] || root.line
                                    readonly property bool selected: root.selectedWord === wordIndex
                                    x: cue ? Math.round(ruler.pxAt(cue.timeMs) - width / 2) : 0
                                    y: 23
                                    width: 17
                                    height: 52
                                    z: selected ? 1 : 0
                                    preventStealing: true
                                    cursorShape: Qt.SizeHorCursor
                                    hoverEnabled: true
                                    activeFocusOnTab: wordIndex < 0
                                    Accessible.role: Accessible.Slider
                                    Accessible.name: ToolTip.text
                                    ToolTip.text: cue ? root.markerCaption(index) + " · " + root.clock(cue.timeMs) : ""
                                    ToolTip.visible: containsMouse && !pressed
                                    ToolTip.delay: 320
                                    onPressed: {
                                        root.dragging = true;
                                        root.selectWord(wordIndex);
                                        forceActiveFocus(Qt.MouseFocusReason);
                                    }
                                    onPositionChanged: function(mouse) {
                                        if (pressed && root.dragging) root.moveMarker(ruler.msAt(x + mouse.x));
                                    }
                                    onCanceled: root.endDrag()
                                    onReleased: root.endDrag()
                                    Keys.onLeftPressed: event => root.nudge(event.modifiers & Qt.ShiftModifier ? -100 : -10)
                                    Keys.onRightPressed: event => root.nudge(event.modifiers & Qt.ShiftModifier ? 100 : 10)
                                    Rectangle {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        y: 4
                                        width: handle.selected ? 2 : 1
                                        height: 35
                                        color: handle.selected ? root.timelineInk : root.secondary
                                        opacity: handle.selected || handle.containsMouse ? 1 : 0.67
                                    }
                                    Rectangle {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        y: 17
                                        width: handle.selected ? 10 : 6
                                        height: handle.selected ? 13 : 8
                                        radius: handle.selected ? 3 : 2
                                        color: handle.selected ? root.timelineInk : root.secondary
                                        border.width: handle.activeFocus ? 2 : 0
                                        border.color: Theme.focusRing
                                    }
                                }
                            }

                            Repeater {
                                model: ruler.labels.length
                                delegate: Caption {
                                    required property int index
                                    readonly property var slot: ruler.labels[index]
                                    objectName: "studioCueLabel" + index
                                    visible: !!slot
                                    x: slot ? slot.x : 0
                                    y: 6
                                    width: slot ? slot.width : 0
                                    text: root.markerCaption(index)
                                    color: root.selectedWord === (root.words.length ? index : -1) ? root.timelineInk : root.secondary
                                    font.pixelSize: 11
                                    font.weight: 600
                                    Accessible.ignored: true
                                }
                            }
                        }
                    }

                    Item {
                        width: parent.width
                        height: 35
                        Row {
                            anchors.left: parent.left
                            spacing: 5
                            Caption {
                                objectName: "studioTime"
                                height: 34
                                rightPadding: 8
                                verticalAlignment: Text.AlignVCenter
                                text: root.clock(root.selectedTime)
                                color: Theme.text
                                font.pixelSize: 19
                                font.weight: 650
                            }
                            Repeater {
                                model: [-100, -10, 10, 100]
                                delegate: Tool {
                                    required property int modelData
                                    objectName: "studioNudge" + modelData
                                    width: 45
                                    text: (modelData < 0 ? "−" : "+") + Math.abs(modelData)
                                    tip: qsTr("Ajustar la marca %1 ms").arg(text)
                                    Accessible.name: tip
                                    onClicked: root.nudge(modelData)
                                }
                            }
                            Caption {
                                height: 34
                                verticalAlignment: Text.AlignVCenter
                                text: qsTr("ms")
                            }
                        }
                        Tool {
                            objectName: "studioMarkNow"
                            anchors.right: parent.right
                            primary: true
                            text: qsTr("Marcar ahora")
                            tip: qsTr("Usa el tiempo del cabezal. Después selecciona la siguiente palabra.")
                            onClicked: root.markNow()
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 4
                        Caption {
                            id: fieldLabel
                            text: root.selectedWord < 0 ? qsTr("Texto de la línea") : qsTr("Texto de la palabra")
                        }
                        TextField {
                            id: textField
                            objectName: "studioText"
                            width: parent.width
                            height: 36
                            leftPadding: 10
                            rightPadding: 10
                            Accessible.name: fieldLabel.text
                            text: root.marker ? root.marker.text : ""
                            font.family: "Segoe UI"
                            font.pixelSize: 14
                            color: Theme.text
                            selectionColor: root.timelineInk
                            selectedTextColor: Theme.readableInk(root.timelineInk)
                            selectByMouse: true
                            onTextEdited: root.editText(text)
                            onActiveFocusChanged: root.store.typing = activeFocus
                            background: Rectangle {
                                radius: 8
                                color: Theme.bg
                                border.color: textField.activeFocus ? Theme.focusRing : Theme.borderStrong
                            }
                        }
                    }

                    Item {
                        width: parent.width
                        height: Math.max(wordAction.height, wordHelp.implicitHeight)
                        Tool {
                            id: wordAction
                            objectName: "studioWordAction"
                            height: 30
                            subtle: true
                            text: root.selectedWord < 0 ? qsTr("Dividir en palabras") : qsTr("Quitar palabra")
                            symbol: root.selectedWord < 0 ? "edit" : "trash"
                            onClicked: {
                                if (root.selectedWord < 0) root.splitWords();
                                else root.removeWord();
                            }
                        }
                        Caption {
                            id: wordHelp
                            anchors.left: wordAction.right
                            anchors.leftMargin: 10
                            anchors.verticalCenter: wordAction.verticalCenter
                            anchors.right: parent.right
                            text: root.saveSidecar
                                  ? qsTr("Al reemplazar tu .lrc se conserva una copia .bak.")
                                  : qsTr("Los finales de palabra se recalculan al guardar.")
                            font.pixelSize: 11
                            wrapMode: Text.Wrap
                        }
                    }
                }
            }
        }
    }

    // Keep v5's export switch and batch controls outside the v4 editing surface.
    Popup {
        id: options
        objectName: "studioOptions"
        popupType: Popup.Item
        parent: root
        x: panel.x + panel.width - width - 18
        y: panel.y + header.height - 8
        width: 300
        padding: 16
        focus: true
        modal: true
        background: Rectangle { radius: 12; color: Theme.elevated; border.color: Theme.borderStrong }
        contentItem: Column {
            spacing: 10
            Row {
                spacing: 10
                ToggleSwitch {
                    objectName: "studioSidecar"
                    checked: root.saveSidecar
                    onToggled: function(value) { root.saveSidecar = value; }
                }
                Caption {
                    text: qsTr("Guardar .lrc junto al audio")
                    color: Theme.text
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
            Caption {
                text: qsTr("Tiempo de la marca (s)")
            }
            TextField {
                id: seconds
                objectName: "studioSeconds"
                width: parent.width
                enabled: !!root.line && root.editable
                text: (root.selectedTime / 1000).toFixed(2)
                selectByMouse: true
                color: Theme.text
                font.family: "Segoe UI"
                font.pixelSize: 13
                background: Rectangle {
                    radius: 8
                    color: Theme.bg
                    border.color: seconds.activeFocus ? Theme.accentRing : Theme.border
                }
                property bool edited: false
                onTextEdited: edited = true
                onActiveFocusChanged: root.store.typing = activeFocus
                onEditingFinished: {
                    if (!edited) return;
                    edited = false;
                    const value = text.trim().replace(",", ".");
                    if (root.store.studioOpen && value && Number.isFinite(Number(value))) {
                        root.moveMarker(Number(value) * 1000);
                        root.refreshWindow();
                    }
                    text = Qt.binding(() => (root.selectedTime / 1000).toFixed(2));
                }
            }
            Caption { text: qsTr("Esta línea y las siguientes") }
            Row {
                spacing: 6
                enabled: !!root.line && root.editable
                Tool { text: qsTr("−0,1 s"); onClicked: root.shiftFollowing(-100) }
                Tool { text: qsTr("+0,1 s"); onClicked: root.shiftFollowing(100) }
            }
            Tool {
                width: parent.width
                subtle: true
                text: qsTr("Descartar cambios")
                enabled: root.dirty
                onClicked: {
                    options.close();
                    confirmDiscard.open();
                }
            }
        }
    }

    Popup {
        id: confirmDiscard
        objectName: "studioConfirmDiscard"
        popupType: Popup.Item
        parent: root
        anchors.centerIn: parent
        width: 358
        padding: 20
        focus: true
        modal: true
        closePolicy: Popup.CloseOnEscape
        background: Rectangle { radius: 12; color: Theme.elevated; border.color: Theme.borderStrong }
        contentItem: Column {
            spacing: 18
            Caption {
                font.pixelSize: 15
                font.weight: 600
                color: Theme.text
                text: qsTr("¿Descartar los cambios de la letra?")
            }
            Row {
                anchors.right: parent.right
                spacing: 8
                Tool {
                    objectName: "studioCancel"
                    text: qsTr("Cancelar")
                    onClicked: confirmDiscard.close()
                }
                Tool {
                    objectName: "studioDiscard"
                    text: qsTr("Descartar")
                    primary: true
                    onClicked: {
                        delete root.pending[root.draftKey];
                        root.dirty = false;
                        root.saveError = "";
                        confirmDiscard.close();
                        root.store.studioOpen = false;
                    }
                }
            }
        }
    }
}
