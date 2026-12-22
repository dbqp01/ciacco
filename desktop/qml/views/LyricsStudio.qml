import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs as Dialogs
import Ciacco.Desktop

// Only the explicit save action writes through the core. Track changes keep
// drafts separate, even if an older lyrics response arrives in the meantime.
FocusScope {
    id: root
    objectName: "lyricsStudio"
    required property var store

    // The scrim stays fitted to the window. Only the editor unfolds from
    // the lyrics side, leaving draft, playhead and keyboard focus intact.
    readonly property real arrival: studioTravel.progress
    function replayFirstEntry() { studioTravel.replay(); }
    StageMotion {
        id: studioTravel
        objectName: "studioTravel"
        open: root.store.studioOpen
        enterMs: 260
        exitMs: 170
    }

    readonly property var track: store.currentTrack
    readonly property bool remoteTrack: !!track && track.id === 0
        && String(track.path || "").startsWith("plugin://")
    readonly property string trackKey: !track || (!remoteTrack && track.id <= 0) ? ""
        : (remoteTrack ? "p:" + String(track.path || "") : "i:" + track.id)
    readonly property bool loaded: !!trackKey && (remoteTrack
        ? store.lyricsTrackId === 0 && store.pluginLyricPath === track.path
        : track.id === store.lyricsTrackId)
    readonly property bool busy: store.lyricsLoading || store.lyricsAligning
    readonly property bool editable: loaded && trackKey === draftKey && !busy && !stale
    readonly property var line: draft[selectedLine] || null
    readonly property var words: line ? line.words : []
    readonly property var marker: words[selectedWord] || line
    readonly property real selectedTime: marker ? marker.timeMs : 0
    readonly property int spanMs: Math.max(1, windowEnd - windowStart)
    readonly property int tickStep: spanMs <= 3000 ? 100 : spanMs <= 6000 ? 250 : 500
    readonly property int firstTick: Math.ceil(windowStart / tickStep) * tickStep
    readonly property color secondary: Theme.textSecondary
    readonly property color muted: Theme.muted
    readonly property color accent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color selection: Theme.accentSoft

    readonly property bool needsModel: store.localAlignSupported === true && !store.localAlignReady
    readonly property bool downloading: store.localAlignPreparing === true || store.localAlignBusy === true
    readonly property bool alignmentEligible: store.localAlignSupported === true && editable && !!line
    readonly property bool alignmentOffline: needsModel && store.internetEnabled === false
    readonly property string trackTitle: track ? track.title || track.fileName || "" : qsTr("Sin pista")
    property bool advanced: false
    property bool estimatedDraft: false
    property bool editingEnd: false
    readonly property real boundTime: editingEnd ? (marker?.endMs ?? marker?.timeMs ?? 0) : selectedTime
    property int previewEnd: -1
    property bool previewEntered: false
    property var draft: []
    Timer {
        id: previewLimit
        repeat: false
        onTriggered: root.stopPreview()
    }

    function previewLine(wordOnly = false) {
        if (previewEnd >= 0) { stopPreview(); return; }
        if (!line || !editable) return;
        const start = wordOnly ? marker.timeMs : startOf(line);
        const next = wordOnly ? marker.endMs : startOf(draft[selectedLine + 1]);
        const end = next > start ? next : Math.max(start + 2500, lastMarker(line) + 800);
        previewEnd = Math.min(store.durationMs || end, end, start + 12000);
        if (previewEnd <= start) { previewEnd = -1; return; }
        previewEntered = false;
        // Pause even if a device stalls or a seek lands directly at EOF.
        // When the media clock advances it stops the fragment at its real end.
        previewLimit.interval = previewEnd - start + 700;
        previewLimit.restart();
        store.seekTo(start);
        if (!store.playing) store.togglePlay();
    }
    function stopPreview() {
        if (previewEnd < 0) return;
        previewEnd = -1;
        previewLimit.stop();
        if (trackKey === draftKey && store.playing) store.pause();
    }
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

    function draftFromRows(rows) {
        return rows.map(row => {
            // Display-only estimates are not edits. Never turn them into
            // permanent word timings when saving a different line.
            const words = (row.words || []).filter(word => !word.synthetic).map(word => ({
                timeMs: word.timeMs, endMs: word.endInferred ? null : (word.endMs ?? null), text: word.text.trim(), before: ""
            }));
            let rest = row.text.trim();
            for (const word of words) {
                const next = rest.replace(/^\s+/, "");
                // Inconsistent provider fragments must not replace the lyric.
                if (!word.text || !next.startsWith(word.text)) {
                    words.length = 0;
                    break;
                }
                word.before = rest.slice(0, rest.length - next.length);
                rest = next.slice(word.text.length);
            }
            return { timeMs: row.timeMs, text: row.text, words: rest.trim() ? [] : words };
        });
    }

    function snapshot() { return draftFromRows(store.lyricLines); }

    function applyComparedDraft() {
        const staged = store.stagedLyricVersion;
        if (!loaded || !staged || staged.trackId !== track.id
            || (staged.path && staged.path !== String(track.path || ""))) return;
        store.stagedLyricVersion = null;
        if (dirty) {
            store.showToast(qsTr("Ya tienes un borrador. Guárdalo o descártalo antes de cargar otra versión."));
            return;
        }
        estimatedDraft = staged.estimated === true;
        draft = draftFromRows(Array.from(staged.lines));
        dirty = JSON.stringify(draft) !== initialJson;
        selectLine(lineAt(store.positionMs));
    }

    function joinSegments(tokens, render) {
        return tokens.map((word, i) => (i ? (word.before ?? " ") : "") + render(word)).join("");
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
            applyComparedDraft();
            return;
        }
        if (nextKey !== draftKey) {
            rememberDraft();
            estimatedDraft = false;
            confirmDiscard.close();
            options.close();
            dragging = false;
        }
        draftKey = nextKey;
        const saved = pending[nextKey];
        initialJson = saved ? saved.source : json;
        draft = saved ? saved.lines : source;
        dirty = !!saved;
        stale = dirty && initialJson !== json;
        selectLine(saved ? saved.row : lineAt(store.positionMs));
        if (saved) selectedWord = saved.word;
        applyComparedDraft();
    }

    function lineAt(position) {
        let row = 0;
        for (let i = 0; i < draft.length && draft[i].timeMs <= position; ++i) row = i;
        return row;
    }

    function selectLine(index) {
        selectedLine = index;
        editingEnd = false;
        selectedWord = words.length ? 0 : -1;
        refreshWindow();
        if (draft.length) lineList.positionViewAtIndex(index, ListView.Center);
    }

    function refreshWindow() {
        const first = startOf(line) || 0;
        const next = startOf(draft[selectedLine + 1]);
        const end = next > first ? next : Math.max(lastMarker(line), line?.words?.[line.words.length - 1]?.endMs ?? 0) + 2500;
        const start = Math.max(0, first - 500);
        windowStart = Math.round(start / 100) * 100;
        windowEnd = Math.round(Math.min(start + 10000, Math.max(start + 2000, end + 250)) / 100) * 100;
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

    function cue(ms) {
        const value = Math.max(0, Math.round(ms));
        return clock(value) + (value % 10 ? String(value % 10) : "");
    }

    // Preserve millisecond cues and real gaps. Missing ends stay open:
    // the renderer may infer a display duration; the file must not.
    function buildLrc() {
        return draft.filter(row => row.text.trim()).map(row => {
            const stamp = "[" + cue(row.timeMs) + "]";
            if (!row.words.length) return stamp + row.text;
            return stamp + joinSegments(row.words, word => {
                const end = word.endMs > word.timeMs ? "<" + cue(word.endMs) + ">" : "";
                return "<" + cue(word.timeMs) + ">" + word.text + end;
            });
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
                        words: row.words.map(word => Object.assign({}, word)) };
        }
        draft = rows;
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
        const trackEnd = store.durationMs > 0 ? store.durationMs : Infinity;
        const wordEnd = selectedWord >= 0 && marker.endMs != null ? marker.endMs - 1 : Infinity;
        const upper = Math.min(wordEnd, trackEnd, after == null ? trackEnd : after - 30);
        if (upper < lower) return;
        const oldStart = marker.timeMs;
        marker.timeMs = Math.min(upper, Math.max(lower, Math.round(ms)));
        if (selectedWord > 0) {
            const prev = words[selectedWord - 1];
            if (prev.endMs != null && prev.endMs > marker.timeMs) prev.endMs = marker.timeMs;
        }
        if (selectedWord >= 0 && marker.endMs !== null && marker.endMs <= marker.timeMs) marker.endMs = null;
        if (selectedWord === 0) line.timeMs = Math.max(0, line.timeMs + marker.timeMs - oldStart);
        changed();
    }

    function endLimit(index) {
        const next = words[index + 1]?.timeMs ?? startOf(draft[selectedLine + 1]);
        const cap = store.durationMs > 0 ? store.durationMs : Infinity;
        return Math.min(next ?? cap, cap);
    }

    function moveEnd(ms) {
        if (!editable || selectedWord < 0 || !marker || !Number.isFinite(ms)) return;
        const lo = marker.timeMs + 1;
        const hi = endLimit(selectedWord);
        if (lo > hi) return;
        marker.endMs = Math.max(lo, Math.min(hi, Math.round(ms)));
        changed();
    }

    function nudge(ms) {
        if (editingEnd) moveEnd(boundTime + ms);
        else moveMarker(selectedTime + ms);
        refreshWindow();
    }

    function markNow() {
        if (editingEnd) {
            moveEnd(store.positionMs);
            refreshWindow();
            return;
        }
        moveMarker(store.positionMs);
        refreshWindow();
        if (selectedWord >= 0 && selectedWord + 1 < words.length) ++selectedWord;
    }

    // Native-only "following lines" shifts the entire word grid with its line.
    function shiftFollowing(delta) {
        if (!editable || !line) return;
        const floor = selectedLine ? lastMarker(draft[selectedLine - 1]) + 30 : 0;
        const shift = Math.max(delta, floor - Math.min(line.timeMs, startOf(line)));
        for (let i = selectedLine; i < draft.length; ++i) {
            draft[i].timeMs += shift;
            for (const word of draft[i].words) {
                word.timeMs += shift;
                if (word.endMs != null) word.endMs += shift;
            }
        }
        changed(true);
        refreshWindow();
    }

    function editText(value) {
        if (!editable || !marker) return;
        marker.text = value;
        if (selectedWord >= 0) line.text = joinSegments(words, word => word.text);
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
        const removed = words.splice(selectedWord, 1)[0];
        if (words.length) {
            if (removed.before && words[selectedWord]?.before === "") words[selectedWord].before = removed.before;
            line.text = joinSegments(words, word => word.text);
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
            store.showToast(qsTr("No hay líneas para guardar."));
            return;
        }
        if (!store.saveLyrics(lrc, saveSidecar && !remoteTrack)) return;
        dirty = false;
        delete pending[draftKey];
        store.studioOpen = false;
        // onLyricsSaved evicts the cache; a forced lookup would instead hit
        // LRCLIB and could replace the manual edit we just saved.
        store.ensureLyrics(false);
    }

    Dialogs.FileDialog {
        id: exportCopy
        title: qsTr("Exportar copia de la letra")
        fileMode: Dialogs.FileDialog.SaveFile
        defaultSuffix: "lrc"
        nameFilters: [qsTr("Letra sincronizada (*.lrc)")]
        property string expectedTrack: ""
        onAccepted: {
            if (root.editable && expectedTrack === root.trackKey)
                if (!root.remoteTrack) root.store.exportLyricsCopy(selectedFile, root.buildLrc());
        }
    }

    function requestClose() {
        if (!store.studioOpen) return;
        if (dirty) confirmDiscard.open();
        else store.studioOpen = false;
    }

    function revealPrecision() {
        if (!advanced || !line || !store.studioOpen) return;
        editor.cancelFlick();
        precision.forceLayout();
        stack.forceLayout();
        const lower = precision.mapToItem(editor.contentItem, 0, precision.height).y;
        editor.contentY = Math.min(Math.max(0, editor.contentHeight - editor.height),
            Math.max(editor.contentY, lower + 8 - editor.height));
    }

    function showStudio() {
        if (!store.studioOpen) return;
        // Studio can open directly from Settings, without visiting Now Playing.
        if (trackKey && !loaded) store.ensureLyrics(false);
        loadDraft();
        root.forceActiveFocus();
    }

    Component.onCompleted: if (store.studioOpen) Qt.callLater(showStudio)
    Component.onDestruction: {
        if (textField.activeFocus || seconds.activeFocus) root.store.typing = false;
    }

    Connections {
        target: root.store
        function onStudioOpenChanged() {
            if (root.store.studioOpen) {
                Qt.callLater(root.showStudio);
            } else {
                root.stopPreview();
                root.rememberDraft();
                options.close();
                confirmDiscard.close();
                if (textField.activeFocus || seconds.activeFocus) root.store.typing = false;
                root.focus = false;
            }
        }
        function onStagedLyricVersionChanged() { if (root.store.studioOpen) Qt.callLater(root.loadDraft); }
        function onLyricsTrackIdChanged() { Qt.callLater(root.loadDraft); }
        function onLyricsRevisionChanged() { Qt.callLater(root.loadDraft); }
        function onPositionMsChanged() {
            if (!root.store.studioOpen || !root.editable || root.dragging) return;
            const position = root.store.positionMs;
            if (root.previewEnd >= 0) {
                if (position < root.previewEnd && position >= (root.startOf(root.line) || 0) - 500)
                    root.previewEntered = true;
                if (root.previewEntered && position >= root.previewEnd) root.stopPreview();
                return;
            }
            if (!root.store.playing || root.dirty) return;
            const row = root.lineAt(position);
            if (row !== root.selectedLine) root.selectLine(row);
        }
    }
    onTrackKeyChanged: {
        previewLimit.stop();
        previewEnd = -1;
        if (store.studioOpen) Qt.callLater(loadDraft);
    }
    Keys.onShortcutOverride: function(event) {
        if (store.studioOpen && event.key === Qt.Key_Escape) event.accepted = true;
    }
    Keys.onEscapePressed: function(event) {
        if (store.studioOpen) requestClose();
        else event.accepted = false;
    }

    component Caption: Text {
        textFormat: Text.PlainText
        font.family: Theme.font
        font.pixelSize: 12
        color: Theme.muted
        elide: Text.ElideRight
    }

    component Tool: GestureButton {
        id: control
        textCue: symbol.length === 0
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
            color: control.primary ? root.accent : (control.checked || control.hovered) ? Theme.hover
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
                gesture: control.gesture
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

    component SkipButton: GestureButton {
        id: jump
        textCue: false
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
                    gesture: jump.gesture
                    color: jump.hovered ? Theme.text : root.secondary
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.66 * root.arrival)
        MouseArea {
            anchors.fill: parent
            onClicked: root.requestClose()
            onWheel: function(event) { event.accepted = true; }
        }
    }

    Rectangle {
        id: panel
        anchors.centerIn: parent
        transformOrigin: root.store.nowPlayingOpen ? Item.TopRight : Item.Center
        scale: 1 - .035 * studioTravel.remaining
        opacity: Math.min(1, root.arrival * 1.25)
        transform: Translate {
            x: root.store.nowPlayingOpen ? 14 * studioTravel.remaining : 0
            y: root.store.nowPlayingOpen ? -6 * studioTravel.remaining : 14 * studioTravel.remaining
        }
        width: Math.min(1060, Math.round(parent.width * 0.94))
        height: Math.min(780, Math.round(parent.height * 0.88))
        readonly property bool compact: height < 600
        color: Theme.elevated
        radius: Theme.radiusXl
        border.color: Theme.borderStrong
        Accessible.role: Accessible.Dialog
        Accessible.name: qsTr("Corregir tiempos de la letra")
        MouseArea { anchors.fill: parent }

        Item {
            id: header
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: Math.max(panel.compact ? 62 : 80, heading.height + (panel.compact ? 18 : 28))
            Column {
                id: heading
                x: 22
                width: Math.max(1, actions.x - x - 16)
                anchors.verticalCenter: parent.verticalCenter
                spacing: 4
                Row {
                    spacing: 8
                    Caption {
                        text: qsTr("Corregir letra")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 18
                        font.weight: Font.Bold
                        font.letterSpacing: -0.3
                    }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: studioBadge.implicitWidth + 14
                        height: 20
                        radius: 10
                        color: Theme.accentSoft
                        border.width: 1
                        border.color: Theme.accentGlow
                        Caption {
                            id: studioBadge
                            anchors.centerIn: parent
                            text: qsTr("Studio")
                            font.pixelSize: 10
                            font.weight: Font.Bold
                            color: root.accent
                        }
                    }
                }
                Caption {
                    objectName: "studioTrackTitle"
                    width: parent.width
                    text: root.trackTitle
                    font.pixelSize: 13
                    color: root.secondary
                    wrapMode: Text.Wrap
                    maximumLineCount: 3
                    HoverHandler { id: titleHover }
                    ToolTip.visible: titleHover.hovered && truncated
                    ToolTip.text: text
                }
            }
            Item {
                id: actions
                anchors.right: parent.right
                anchors.rightMargin: 19
                anchors.verticalCenter: parent.verticalCenter
                readonly property int spacing: 8
                width: more.width + saveAction.width + closeAction.width + 2 * spacing
                     + (precisionAction.visible ? precisionAction.width + spacing : 0)
                height: Math.max(precisionAction.height, more.height, saveAction.height, closeAction.height)
                // The draft arrives after creation. A Row can cull the initially
                // hidden button until its next polish even after visible turns true.
                // Anchors keep this hit target ready with its visibility binding.
                Tool {
                    id: precisionAction
                    objectName: "studioAdvanced"
                    anchors.right: more.left
                    anchors.rightMargin: actions.spacing
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !!root.line
                    text: qsTr("Precisión")
                    tip: qsTr("Ajustar tiempos por milisegundos")
                    checkable: true
                    checked: root.advanced
                    onClicked: {
                        root.advanced = checked;
                        if (root.advanced) root.revealPrecision();
                    }
                }
                IconButton {
                    id: more
                    objectName: "studioMore"
                    anchors.right: saveAction.left
                    anchors.rightMargin: actions.spacing
                    anchors.verticalCenter: parent.verticalCenter
                    panelOpen: options.opened
                    icon: "more"
                    tooltip: qsTr("Opciones de edición")
                    buttonSize: 34
                    iconSize: 16
                    onClicked: options.open()
                }
                Tool {
                    id: saveAction
                    objectName: "studioSave"
                    anchors.right: closeAction.left
                    anchors.rightMargin: actions.spacing
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Aplicar cambios")
                    primary: true
                    enabled: root.dirty && root.editable
                    onClicked: root.save()
                }
                IconButton {
                    id: closeAction
                    objectName: "studioClose"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    panelOpen: confirmDiscard.opened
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

        Rectangle {
            anchors.left: parent.left
            anchors.leftMargin: 1
            anchors.top: header.bottom
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 1
            width: lineList.width + 13
            color: Theme.glassInset
            bottomLeftRadius: Theme.radiusXl - 1
            Accessible.ignored: true
        }

        ListView {
            id: lineList
            anchors.left: parent.left
            anchors.leftMargin: 8
            anchors.top: header.bottom
            anchors.topMargin: 8
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10
            width: Math.min(294, Math.round(panel.width * 0.29))
            spacing: 2
            clip: true
            model: root.draft.length
            currentIndex: root.selectedLine
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: ItemDelegate {
                id: entry
                required property int index
                objectName: "studioLine" + index
                hoverEnabled: true
                ButtonGesture {
                    anchors.fill: parent
                    cue: true
                    hovered: entry.hovered
                    held: entry.down
                }
                readonly property var row: root.draft[index]
                readonly property bool selected: index === root.selectedLine
                width: lineList.width
                height: 38
                padding: 0
                Accessible.name: root.clock(row.timeMs) + " " + row.text
                onClicked: root.selectLine(index)
                background: Rectangle {
                    radius: Theme.radiusSm
                    color: entry.selected ? root.selection : entry.hovered ? Theme.hover : "transparent"
                    border.width: entry.visualFocus ? 2 : (entry.selected ? 1 : 0)
                    border.color: entry.visualFocus ? Theme.focusRing : (entry.selected ? Theme.accentGlow : "transparent")
                    Rectangle {
                        visible: entry.selected
                        x: 4
                        anchors.verticalCenter: parent.verticalCenter
                        width: 3
                        height: 18
                        radius: 1.5
                        color: root.accent
                        Accessible.ignored: true
                    }
                }
                contentItem: Item {
                    Caption {
                        id: stamp
                        x: 13
                        anchors.verticalCenter: parent.verticalCenter
                        font.family: Theme.mono
                        font.features: ({ "tnum": 1 })
                        font.pixelSize: 11
                        color: entry.selected ? root.accent : root.muted
                        text: root.clock(entry.row.timeMs)
                    }
                    Caption {
                        anchors.left: stamp.right
                        anchors.leftMargin: 8
                        anchors.right: countBadge.left
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        font.pixelSize: 13
                        font.weight: entry.selected ? Font.DemiBold : Font.Normal
                        color: entry.selected ? Theme.text : root.secondary
                        text: entry.row.text || "♪"
                    }
                    Rectangle {
                        id: countBadge
                        visible: entry.row.words.length > 0
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        width: visible ? count.implicitWidth + 10 : 0
                        height: 18
                        radius: 9
                        color: entry.selected ? Theme.accentSoft : Theme.glassCard
                        Caption {
                            id: count
                            anchors.centerIn: parent
                            font.family: Theme.mono
                            font.features: ({ "tnum": 1 })
                            font.pixelSize: 10
                            color: entry.selected ? root.accent : root.muted
                            text: entry.row.words.length ? entry.row.words.length + "p" : ""
                        }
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
            objectName: "studioEditorViewport"
            anchors.top: header.bottom
            anchors.left: divider.right
            anchors.leftMargin: 22
            anchors.right: parent.right
            anchors.rightMargin: 23
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8
            contentWidth: width
            contentHeight: stack.implicitHeight + (panel.compact ? 24 : 34)
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            WheelFlow { view: editor }
            Column {
                id: stack
                y: panel.compact ? 10 : 18
                width: editor.width
                spacing: panel.compact ? 8 : 12

                Caption {
                    objectName: "studioStatus"
                    visible: !!text
                    width: parent.width
                    text: root.stale ? qsTr("La letra cambió. Revisa el borrador o descártalo para cargar la versión nueva.")
                        : root.store.lyricsAlignmentStatus || root.store.lyricsError
                    color: root.stale || root.store.lyricsAlignmentState === "failed" || root.store.lyricsError
                           ? Theme.warning : root.store.lyricsAlignmentState === "succeeded" ? Theme.success : Theme.textSecondary
                    wrapMode: Text.Wrap
                }
                Caption {
                    objectName: "studioEmptyMessage"
                    width: parent.width
                    visible: !root.line
                    text: !root.track ? qsTr("Reproduce una canción para corregir su letra.")
                          : root.store.lyricsLoading ? qsTr("Cargando letra…")
                          : root.store.lyricsAligning ? qsTr("Preparando los tiempos de la letra…")
                          : qsTr("Aquí solo se editan letras que ya tienen tiempos. Si quieres leer o buscar la letra, vuelve a En reproducción → Letra.")
                    wrapMode: Text.Wrap
                    font.pixelSize: 14
                    color: root.secondary
                }
                Tool {
                    objectName: "studioAlign"
                    visible: root.downloading || (root.alignmentEligible && !root.alignmentOffline
                        && (root.needsModel || !root.store.lyricsData?.hasWordTiming))
                    enabled: root.downloading || (root.alignmentEligible && !root.alignmentOffline
                        && (root.needsModel || !root.dirty))
                    text: root.downloading ? qsTr("Cancelar descarga")
                        : root.needsModel ? qsTr("Descargar motor (%1)").arg(root.store.localAlignDownloadSize || "")
                        : qsTr("Alinear por palabra")
                    symbol: "sparkle"
                    subtle: true
                    onClicked: {
                        if (root.downloading) root.store.cancelLocalAlignDownload();
                        else if (!root.needsModel) root.store.alignForStudio(true, false);
                        else root.store.prepareLocalAlignModel();
                    }
                }
                Caption {
                    objectName: "studioEngineHint"
                    visible: !!root.line && (root.needsModel || root.store.localAlignSupported === false)
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: root.store.localAlignSupported === false
                        ? qsTr("El motor automático solo está disponible en Windows. Puedes corregir los tiempos manualmente.")
                        : root.store.localAlignActionError || (root.downloading
                        ? (root.store.localAlignState === "extracting" ? qsTr("Instalando el motor…")
                        : root.store.localAlignStatus?.totalBytes > 0 ? qsTr("Descargando: %1 %").arg(Math.floor(root.store.localAlignProgress * 100))
                        : qsTr("Preparando descarga…"))
                        : root.alignmentOffline
                            ? qsTr("Para descargar el motor, activa Internet en Ajustes → Conexiones y Sistema → Integraciones. Puedes seguir editando sin instalarlo.")
                            : qsTr("El motor es opcional. Puedes editar sin instalarlo."))
                }

                Rectangle {
                    visible: !!root.line
                    width: parent.width
                    height: activeLineCol.implicitHeight + (panel.compact ? 18 : 24)
                    radius: Theme.radiusMd
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder

                    Column {
                        id: activeLineCol
                        x: 14
                        y: panel.compact ? 9 : 12
                        width: Math.max(1, parent.width - 28)
                        spacing: 4
                        Caption {
                            width: parent.width
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: panel.compact ? 16 : 18
                            font.weight: Font.Bold
                            font.letterSpacing: -0.25
                            text: root.line ? root.line.text : ""
                            Accessible.name: text
                        }
                        Caption {
                            width: parent.width
                            color: root.secondary
                            wrapMode: Text.Wrap
                            text: root.estimatedDraft
                                  ? qsTr("Propuesta del motor: los tiempos son estimados. Revísalos antes de aplicar.")
                                  : qsTr("Elige una palabra. Mueve su inicio o su fin; los huecos son silencios sin marcar.")
                        }
                    }
                }
                Flow {
                    width: parent.width
                    spacing: 6
                    visible: !!root.line
                    Tool {
                        objectName: "studioPreviewLine"
                        enabled: root.editable
                        text: root.previewEnd >= 0 ? qsTr("Detener fragmento") : qsTr("Escuchar línea")
                        onClicked: root.previewLine()
                    }
                    Tool {
                        objectName: "studioPreviewWord"
                        visible: root.selectedWord >= 0
                        enabled: root.editable && (root.marker?.endMs ?? 0) > root.selectedTime
                        text: qsTr("Escuchar palabra")
                        onClicked: root.previewLine(true)
                    }
                    Tool {
                        objectName: "studioGuidedExport"
                        enabled: root.editable && root.draft.length > 0
                        text: qsTr("Exportar copia")
                        onClicked: {
                            exportCopy.expectedTrack = root.trackKey;
                            exportCopy.open();
                        }
                    }
                }
                Item {
                    id: workbench
                    visible: !!root.line
                    enabled: root.editable
                    width: parent.width
                    height: root.advanced ? (panel.compact ? 378 : 436) : (panel.compact ? 290 : 356)
                    Row {
                        height: panel.compact ? 34 : 38
                        spacing: 6
                        SkipButton { objectName: "studioRewind"; back: true }
                        GestureButton {
                            id: play
                            textCue: false
                            objectName: "studioPlay"
                            width: 38
                            height: 38
                            padding: 0
                            Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                            onClicked: root.store.togglePlay()
                            background: Rectangle {
                                color: root.accent
                                radius: width / 2
                                border.width: play.visualFocus ? 2 : 0
                                border.color: Theme.accentRing
                            }
                            contentItem: Item {
                                PlayGlyph {
                                    anchors.centerIn: parent
                                    size: 19
                                    hovered: play.hovered
                                    pressed: play.down
                                    playing: root.store.playing
                                    color: Theme.readableInk(root.accent)
                                }
                            }
                        }
                        SkipButton { objectName: "studioForward"; back: false }
                        Caption {
                            anchors.verticalCenter: parent.verticalCenter
                            leftPadding: 8
                            text: root.clock(root.store.positionMs)
                            color: Theme.text
                            font.family: Theme.mono
                            font.features: ({ "tnum": 1 })
                            font.pixelSize: 13
                            font.weight: 600
                        }
                        Caption {
                            anchors.verticalCenter: parent.verticalCenter
                            font.family: Theme.mono
                            font.features: ({ "tnum": 1 })
                            font.pixelSize: 12
                            text: "/ " + root.store.formatTime(root.store.durationMs)
                        }
                    }

                    Item {
                        y: panel.compact ? 40 : 50
                        width: parent.width
                        height: 24
                        Repeater {
                            model: Math.max(0, Math.floor((root.windowEnd - root.firstTick) / root.tickStep) + 1)
                            delegate: Rectangle {
                                id: tick
                                required property int index
                                readonly property int ms: root.firstTick + index * root.tickStep
                                readonly property bool major: ms % (root.spanMs > 6000 ? 2000 : 1000) === 0
                                x: Math.round((ms - root.windowStart) * parent.width / root.spanMs)
                                anchors.bottom: parent.bottom
                                width: 1
                                height: major ? 9 : 5
                                color: Theme.borderStrong
                                Caption {
                                    visible: tick.major
                                    anchors.bottom: parent.top
                                    anchors.bottomMargin: 2
                                    x: Math.max(-tick.x, Math.min(-implicitWidth / 2, workbench.width - tick.x - implicitWidth))
                                    text: root.clock(tick.ms)
                                    font.pixelSize: 10
                                }
                            }
                        }
                    }

                    Rectangle {
                        id: ruler
                        objectName: "studioRuler"
                        y: panel.compact ? 66 : 82
                        width: parent.width
                        height: panel.compact ? 68 : 96
                        radius: 10
                        clip: true
                        border.color: Theme.border
                        gradient: Gradient {
                            GradientStop { position: 0; color: Theme.bg }
                            GradientStop { position: 1; color: Theme.bg }
                        }
                        function msAt(px) {
                            return root.windowStart + Math.max(0, Math.min(1, px / width)) * root.spanMs;
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: function(mouse) { root.store.seekTo(ruler.msAt(mouse.x)); }
                        }
                        Rectangle {
                            x: Math.max(0, (root.startOf(root.line) - root.windowStart) * ruler.width / root.spanMs)
                            width: Math.max(0, ((root.startOf(root.draft[root.selectedLine + 1]) ?? root.windowEnd)
                                - root.windowStart) * ruler.width / root.spanMs - x)
                            height: ruler.height
                            color: root.selection
                        }
                        Rectangle {
                            x: Math.round((root.store.positionMs - root.windowStart) * parent.width / root.spanMs)
                            width: 2
                            height: parent.height
                            color: Theme.text
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: -4
                                rotation: 45
                                width: 8
                                height: width
                                color: parent.color
                            }
                        }

                        Repeater {
                            model: root.words.length
                            delegate: Rectangle {
                                id: range
                                required property int index
                                readonly property var word: root.words[index]
                                readonly property bool hasEnd: word?.endMs != null
                                readonly property real visualEnd: hasEnd ? word.endMs
                                    : (root.words[index + 1]?.timeMs ?? Math.min(root.windowEnd, word.timeMs + 1200))
                                x: (word.timeMs - root.windowStart) * ruler.width / root.spanMs
                                width: Math.max(4, (visualEnd - word.timeMs) * ruler.width / root.spanMs - 2)
                                y: panel.compact ? 18 : 29; height: panel.compact ? 30 : 34; radius: 5
                                color: hasEnd ? root.selection : "transparent"
                                border.color: root.selectedWord === index ? root.accent : Theme.borderStrong
                                Text {
                                    anchors.fill: parent; anchors.margins: 3
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                    color: Theme.text; elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: range.word?.text || ""
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: {
                                        root.selectedWord = range.index;
                                        root.editingEnd = false;
                                    }
                                }
                            }
                        }
                        MouseArea {
                            id: finishGrip
                            objectName: "studioEndGrip"
                            visible: root.selectedWord >= 0 && root.marker?.endMs != null
                            x: ((root.marker?.endMs ?? 0) - root.windowStart) * ruler.width / root.spanMs - width / 2
                            y: panel.compact ? 36 : 53; width: 17; height: panel.compact ? 30 : 40; z: 3
                            preventStealing: true
                            cursorShape: Qt.SizeHorCursor
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Slider
                            Accessible.name: qsTr("Fin de %1").arg(root.marker?.text ?? "")
                            Accessible.description: root.clock(root.marker?.endMs ?? 0)
                            onPressed: {
                                root.editingEnd = true;
                                root.dragging = true;
                                forceActiveFocus(Qt.MouseFocusReason);
                            }
                            onPositionChanged: mouse => { if (pressed) root.moveEnd(ruler.msAt(x + mouse.x)); }
                            onCanceled: root.endDrag()
                            onReleased: root.endDrag()
                            onActiveFocusChanged: if (activeFocus) root.editingEnd = true
                            Keys.onLeftPressed: root.nudge(-10)
                            Keys.onRightPressed: root.nudge(10)
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 3; height: parent.height - 4; color: root.accent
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
                                x: cue ? Math.round((cue.timeMs - root.windowStart) * ruler.width / root.spanMs - width / 2) : 0
                                width: 16
                                height: ruler.height
                                z: selected ? 1 : 0
                                preventStealing: true
                                cursorShape: Qt.SizeHorCursor
                                hoverEnabled: true
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Slider
                                Accessible.name: ToolTip.text
                                ToolTip.text: cue ? (wordIndex < 0 ? qsTr("Inicio de línea") : cue.text) + " · " + root.clock(cue.timeMs) : ""
                                ToolTip.visible: containsMouse && !pressed
                                ToolTip.delay: 320
                                onPressed: {
                                    root.dragging = true;
                                    root.selectedWord = wordIndex;
                                    root.editingEnd = false;
                                    forceActiveFocus(Qt.MouseFocusReason);
                                }
                                onPositionChanged: function(mouse) {
                                    if (pressed && root.dragging) root.moveMarker(ruler.msAt(x + mouse.x));
                                }
                                onCanceled: root.endDrag()
                                onReleased: root.endDrag()
                                onActiveFocusChanged: if (activeFocus) { root.selectedWord = wordIndex; root.editingEnd = false; }
                                Keys.onLeftPressed: root.nudge(-10)
                                Keys.onRightPressed: root.nudge(10)
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    y: 10
                                    width: handle.selected ? 2 : 1
                                    height: parent.height - 20
                                    color: handle.selected ? root.accent : root.secondary
                                    opacity: handle.selected || handle.containsMouse ? 1 : 0.55
                                }
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    y: 5
                                    width: handle.selected ? 11 : 9
                                    height: width
                                    rotation: 45
                                    radius: 2
                                    color: handle.selected ? root.accent : root.secondary
                                    border.color: handle.activeFocus ? Theme.focusRing : "transparent"
                                }
                            }
                        }
                    }

                    Row {
                        y: panel.compact ? 142 : 194
                        width: parent.width
                        spacing: 10
                        Caption {
                            id: readout
                            objectName: "studioTime"
                            text: root.editingEnd && root.marker?.endMs == null ? qsTr("Sin fin") : root.clock(root.boundTime)
                            color: Theme.text
                            font.family: Theme.mono
                            font.features: ({ "tnum": 1 })
                            font.pixelSize: panel.compact ? 22 : 26
                            font.weight: 600
                            font.letterSpacing: -0.6
                        }
                        Rectangle {
                            anchors.verticalCenter: readout.verticalCenter
                            width: targetLabel.implicitWidth + 18
                            height: 24
                            radius: 12
                            color: Theme.glassCard
                            border.width: 1
                            border.color: Theme.glassBorder
                            Caption {
                                id: targetLabel
                                anchors.centerIn: parent
                                color: Theme.textSecondary
                                font.weight: Font.Medium
                                text: root.selectedWord < 0 ? qsTr("Inicio de la línea")
                                      : (root.editingEnd ? qsTr("Fin · %1") : qsTr("Inicio · %1")).arg(root.marker?.text || "")
                            }
                        }
                    }

                    Row {
                        id: precision
                        y: panel.compact ? 222 : 282
                        visible: root.advanced
                        spacing: 6
                        Repeater {
                            model: [-100, -10, 10, 100]
                            delegate: Tool {
                                id: nudgeBtn
                                required property int modelData
                                objectName: "studioNudge" + modelData
                                width: 52
                                text: (modelData < 0 ? "−" : "+") + Math.abs(modelData)
                                font.family: Theme.mono
                                font.features: ({ "tnum": 1 })
                                transform: Translate {
                                    x: Theme.motion && nudgeBtn.hovered && nudgeBtn.enabled
                                        ? (nudgeBtn.modelData < 0 ? -2 : 2) : 0
                                    Behavior on x { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
                                }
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
                        objectName: "studioSetEnd"
                        visible: root.selectedWord >= 0
                        x: Math.min(parent.width - width, markNowAction.width + 8)
                        y: panel.compact ? 180 : 244
                        text: root.editingEnd ? qsTr("Editar inicio") : qsTr("Editar fin")
                        onClicked: root.editingEnd = !root.editingEnd
                    }
                    Tool {
                        id: markNowAction
                        objectName: "studioMarkNow"
                        x: 0
                        y: panel.compact ? 180 : 244
                        primary: true
                        text: root.editingEnd ? qsTr("Marcar fin aquí") : qsTr("Marcar aquí")
                        onClicked: root.markNow()
                    }

                    Caption {
                        id: fieldLabel
                        y: root.advanced ? (panel.compact ? 264 : 329) : (panel.compact ? 226 : 291)
                        text: root.selectedWord < 0 ? qsTr("Texto de la línea") : qsTr("Texto de la palabra")
                    }
                    TextField {
                        id: textField
                        objectName: "studioText"
                        y: root.advanced ? (panel.compact ? 286 : 352) : (panel.compact ? 248 : 314)
                        width: parent.width
                        height: panel.compact ? 36 : 38
                        leftPadding: 12
                        rightPadding: 12
                        Accessible.name: fieldLabel.text
                        text: root.marker ? root.marker.text : ""
                        font.family: Theme.font
                        font.pixelSize: 14
                        color: Theme.text
                        selectionColor: root.accent
                        selectedTextColor: Theme.readableInk(root.accent)
                        selectByMouse: true
                        onTextEdited: root.editText(text)
                        onActiveFocusChanged: root.store.typing = activeFocus
                        background: Rectangle {
                            radius: 8
                            color: Theme.bg
                            border.color: textField.activeFocus ? Theme.accentRing : Theme.border
                        }
                    }
                    Tool {
                        id: wordAction
                        objectName: "studioWordAction"
                        y: panel.compact ? 336 : 406
                        visible: root.advanced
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
                        visible: root.advanced
                        anchors.left: wordAction.right
                        anchors.leftMargin: 10
                        anchors.verticalCenter: wordAction.verticalCenter
                        anchors.right: parent.right
                        text: root.remoteTrack
                              ? qsTr("Los cambios se guardan en la letra de esta pista remota.")
                              : root.saveSidecar
                              ? qsTr("Se conservan los tiempos originales. Si se reemplaza tu .lrc, se guarda una copia .bak.")
                              : qsTr("Se conservan los tiempos originales de las palabras que no edites.")
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    // Keep precision edits and exporting a local copy separate from saving the draft.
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
        background: Rectangle { radius: Theme.radiusLg; color: Theme.elevated; border.color: Theme.borderStrong }
        contentItem: Column {
            spacing: 10
            Row {
                visible: !root.remoteTrack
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
                font.family: Theme.mono
                font.features: ({ "tnum": 1 })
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
                objectName: "studioExportCopy"
                text: qsTr("Exportar copia .lrc")
                enabled: !root.remoteTrack && root.editable && root.draft.length > 0
                onClicked: {
                    options.close();
                    exportCopy.expectedTrack = root.trackKey;
                    exportCopy.open();
                }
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
        background: Rectangle { radius: Theme.radiusLg; color: Theme.elevated; border.color: Theme.borderStrong }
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
                        confirmDiscard.close();
                        root.store.studioOpen = false;
                    }
                }
            }
        }
    }
}
