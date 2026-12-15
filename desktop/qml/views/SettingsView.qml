import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    readonly property var settings: store.settings || ({})
    readonly property real backdropEpoch: content.contentY + panels.y + panels.height
                                          + content.height + content.width + root.activeGroup
    readonly property var eq: settings.equalizer || ({})
    readonly property var sync: store.syncInfo || ({})
    readonly property var gateway: sync.gateway || ({})
    readonly property var update: store.updateInfo || ({})
    // Keep the nine native destinations addressable, but browse them through
    // the four groups from v4. Opening a group never starts a service.
    readonly property var groups: [
        { label: qsTr("Apariencia"), icon: "palette", start: 3 },
        { label: qsTr("Audio"), icon: "sliders-horizontal", start: 1 },
        { label: qsTr("Biblioteca y Letras"), icon: "library", start: 0 },
        { label: qsTr("Conexiones y Sistema"), icon: "wifi", start: 5 }
    ]
    readonly property var groupForPanel: [2, 1, 1, 0, 2, 3, 3, 3, 3]
    readonly property int activeGroup: groupForPanel[store.settingsTab] ?? 0
    readonly property bool stacked: (Window.window ? Window.window.width : width) <= 768
    readonly property real inset: stacked ? 16 : Math.max(0, (width - 940) / 2) + 28
    readonly property real topInset: stacked ? 12 : Math.max(0, 56 - Theme.titlebarHeight)
    readonly property var controls: [
        { id: "shuffle", label: qsTr("Aleatorio") },
        { id: "previous", label: qsTr("Pista anterior") },
        { id: "next", label: qsTr("Pista siguiente") },
        { id: "loop", label: qsTr("Repetir") },
        { id: "sleep", label: qsTr("Temporizador") },
        { id: "eq", label: qsTr("Ecualizador") },
        { id: "queue", label: qsTr("Cola") },
        { id: "volume", label: qsTr("Volumen") }
    ]

    property string portDraft: "47823"
    property string syncQr: ""
    property string syncWanQr: ""

    // Match v4's onValueCommit: a held pointer changes the preview only.
    // Never replay an old drag after another control changed this setting.
    component AudioSettingSlider: ValueSlider {
        required property real storedValue
        signal committed(real amount)
        property bool editing: false
        property bool canceled: false
        property real draft: 0
        property real initial: 0
        value: editing && !canceled ? draft : storedValue
        Accessible.description: valueText

        function different(a, b) { return Math.abs(a - b) > 0.000001; }

        onStoredValueChanged: if (editing && different(initial, storedValue)) canceled = true
        onVisibleChanged: if (editing && !visible) canceled = true
        onActiveFocusChanged: if (editing && !activeFocus) canceled = true
        onDragStarted: {
            initial = storedValue;
            draft = storedValue;
            canceled = false;
            editing = true;
        }
        onMoved: function (amount) {
            if (editing) draft = amount;
            else if (different(amount, storedValue)) committed(amount);
        }
        onDragFinished: function (released) {
            const save = editing && released && !canceled && visible && enabled
                         && !different(initial, storedValue) && different(draft, storedValue);
            editing = false;
            if (save) committed(draft);
        }
    }

    function save(key, value) {
        return store.setSetting(key, value);
    }

    function saveEq(key, value) {
        const next = JSON.parse(JSON.stringify(eq));
        next[key] = value;
        return store.saveEqualizer(next);
    }

    function ensureSyncQr() {
        if (!sync.running) {
            syncQr = "";
            syncWanQr = "";
            return;
        }
        const qr = core.renderSyncQr(false);
        if (qr.length > 0) {
            syncQr = qr + "?v=" + Date.now();
        }
        const wan = core.renderSyncQr(true);
        if (wan.length > 0) {
            syncWanQr = wan + "?v=" + Date.now();
        }
    }

    function copyText(value, label) {
        if (value && core.copyToClipboard(value)) {
            store.showToast(label + qsTr(" copiado al portapapeles."));
        }
    }

    function controlIcon(id) {
        switch (id) {
        case "shuffle": return "shuffle";
        case "previous": return "prev";
        case "next": return "next";
        case "loop": return "repeat";
        case "sleep": return "timer";
        case "eq": return "eq";
        case "queue": return "queue";
        case "volume": return "volume";
        default: return "play";
        }
    }

    property int lastGroup: -1
    property int groupDirection: 1
    StageMotion {
        id: panelIn
        objectName: "settingsPanelMotion"
        enabled: root.visible && !root.settings.liteMode
        enterMs: 205
        curve: Easing.OutQuart
    }
    onActiveGroupChanged: {
        if (lastGroup >= 0) {
            groupDirection = activeGroup < lastGroup ? -1 : 1;
            panelIn.replay();
        }
        lastGroup = activeGroup;
    }

    Component.onCompleted: {
        lastGroup = activeGroup;
        portDraft = String(settings.syncPort || 47823);
        Qt.callLater(root.revealDestination);
        if (sync.running) {
            ensureSyncQr();
        }
    }

    Connections {
        target: store
        function onSyncInfoChanged() {
            root.ensureSyncQr();
        }
        function onSettingsTabChanged() {
            Qt.callLater(root.revealDestination);
        }
    }

    function openGroup(index) {
        const item = sectionTabs.itemAt(index);
        if (!item) return;
        item.forceActiveFocus(Qt.TabFocusReason);
        if (store.settingsTab === groups[index].start) revealDestination();
        else store.settingsTab = groups[index].start;
    }

    function revealDestination() {
        content.cancelFlick();
        panels.forceLayout();
        const target = panels.children[store.settingsTab];
        const top = !target || store.settingsTab === groups[activeGroup].start
                  ? 0 : panels.y + target.y;
        content.contentY = Math.max(0, Math.min(top, content.contentHeight - content.height));
    }

    // React only to keyboard traversal. A pointer may be dragging a
    // half-visible control; never move it between press and release.
    PointHandler { id: pointer }
    Connections {
        target: root.Window.window
        function onActiveFocusItemChanged() { Qt.callLater(root.revealFocus); }
    }

    function revealFocus() {
        const item = Window.window?.activeFocusItem;
        if (pointer.active || !item || !item.visible || item.height > content.height) return;
        let ancestor = item.parent;
        while (ancestor && ancestor !== content.contentItem) ancestor = ancestor.parent;
        if (!ancestor) return;
        const y = item.mapToItem(content.contentItem, 0, 0).y;
        const bottom = y + item.height;
        if (y < content.contentY) content.contentY = Math.max(0, y - 8);
        else if (bottom > content.contentY + content.height)
            content.contentY = Math.min(content.contentHeight - content.height, bottom - content.height + 8);
    }

    // Local ambient wash so every card blurs real color instead of flat black.
    Item {
        id: settingsBackdrop
        anchors.fill: parent

        Rectangle {
            anchors.fill: parent
            color: Theme.bg
        }
        RadialWash {
            anchors.fill: parent
            visible: !root.settings.liteMode
            baseColor: "transparent"
            tintA: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.dark ? 0.30 : 0.16)
            tintB: Qt.rgba(Qt.lighter(Theme.accent, 1.45).r, Qt.lighter(Theme.accent, 1.45).g,
                           Qt.lighter(Theme.accent, 1.45).b, Theme.dark ? 0.20 : 0.11)
            tintC: Theme.dark ? Qt.rgba(1, 1, 1, 0.045) : Qt.rgba(1, 1, 1, 0.62)
            spotA: [0.76, 0.16, 0.62, 0.62]
            spotB: [0.16, 0.86, 0.56, 0.66]
            spotC: [0.46, 0.48, 0.42, 0.36]
        }
    }

    Column {
        id: rail
        objectName: "settingsRail"
        parent: root.stacked ? content.contentItem : root
        x: root.stacked ? 0 : root.inset
        y: root.topInset
        width: root.stacked ? content.width : 224
        spacing: root.stacked ? 12 : 18

        Item {
            width: rail.width
            height: root.stacked ? 44 : 35

            IconButton {
                id: back
                objectName: "settingsBack"
                x: root.stacked ? -8 : -2
                anchors.verticalCenter: parent.verticalCenter
                icon: "arrow-left"
                iconSize: 16
                buttonSize: root.stacked ? 44 : 32
                circular: true
                tooltip: qsTr("Volver a la biblioteca")
                baseColor: root.stacked ? Theme.text : Theme.textSecondary
                onClicked: root.store.toggleSettings()
            }

            Text {
                x: back.x + back.width + 8
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Ajustes")
                color: Theme.text
                font.family: root.stacked ? Theme.display : Theme.font
                font.pixelSize: root.stacked ? 30 : 24
                font.weight: root.stacked ? 500 : 600
                font.letterSpacing: root.stacked ? -0.45 : -0.24
            }
        }

        GlassSurface {
            id: navigation
            objectName: "settingsNavigation"
            width: rail.width
            height: tabs.implicitHeight + 2 * tabs.y
            radius: 12
            blurEnabled: !root.stacked && !root.settings.liteMode
            blurAmount: 0.72
            blurMax: 34
            tint: root.stacked ? "transparent" : Theme.glassPaneTop
            tintEnd: root.stacked ? "transparent" : Theme.glassPaneBottom
            borderWidth: root.stacked ? 0 : 1
            borderColor: Theme.glassBorder
            topHighlight: !root.stacked
            backdropSource: root.stacked ? null : settingsBackdrop
            backdropX: !root.stacked ? navigation.mapToItem(settingsBackdrop, 0, 0).x : 0
            backdropY: !root.stacked ? navigation.mapToItem(settingsBackdrop, 0, 0).y : 0
            Accessible.role: Accessible.PageTabList
            Accessible.name: qsTr("Secciones de ajustes")

            Flow {
                id: tabs
                x: root.stacked ? 0 : 9
                y: x
                width: parent.width - 2 * x
                spacing: root.stacked ? 8 : 4

                Repeater {
                    id: sectionTabs
                    model: root.groups

                    Rectangle {
                        id: tab
                        required property int index
                        required property var modelData
                        readonly property bool selected: root.activeGroup === index
                        readonly property color ink: !selected ? (tabHover.hovered ? Theme.text : Theme.textSecondary)
                                                   : root.stacked ? Theme.accentText : Theme.text
                        objectName: "settingsTab-" + index
                        width: root.stacked ? Math.min(tabs.width, Math.ceil(measure.advanceWidth) + 56) : tabs.width
                        height: root.stacked ? 40 : 38
                        radius: Theme.radiusSm
                        color: selected ? (root.stacked ? Theme.accent : Theme.accentSoft)
                                        : tabHover.hovered ? Theme.hover : "transparent"
                        border.width: activeFocus ? 2 : (root.stacked ? 1 : 0)
                        border.color: activeFocus ? Theme.focusRing : selected ? Theme.accent : Theme.glassBorderStrong
                        activeFocusOnTab: selected
                        Accessible.role: Accessible.PageTab
                        Accessible.selected: selected
                        Accessible.name: modelData.label
                        Accessible.onPressAction: openTab()
                        function openTab() {
                            tabScore.activate();
                            root.openGroup(index);
                        }
                        Behavior on color { ColorAnimation { duration: Theme.durFast } }

                        Rectangle {
                            visible: tab.selected && !root.stacked
                            x: 0
                            y: 9
                            width: 2.5
                            height: parent.height - 18
                            radius: 1.25
                            color: Theme.accent
                            opacity: tab.selected ? 1 : 0
                            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                        }

                        AppIcon {
                            objectName: "settingsTabIcon-" + tab.index
                            x: root.stacked ? 15 : 12
                            anchors.verticalCenter: parent.verticalCenter
                            width: 16
                            height: 16
                            name: tab.modelData.icon
                            gesture: ButtonGesture {
                                id: tabScore
                                hovered: tabHover.hovered
                                held: tabTap.pressed
                            }
                            color: tab.ink
                            opacity: tab.selected ? 1 : 0.85
                        }
                        TextMetrics {
                            id: measure
                            text: tab.modelData.label
                            font: label.font
                        }
                        Text {
                            id: label
                            x: root.stacked ? 41 : 38
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - x - (root.stacked ? 15 : 12)
                            text: tab.modelData.label
                            color: tab.ink
                            font.family: Theme.font
                            font.pixelSize: 14
                            font.weight: 500
                            elide: Text.ElideRight
                        }
                        HoverHandler { id: tabHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { id: tabTap; onTapped: tab.openTab() }
                        Keys.onPressed: event => {
                            const count = sectionTabs.count;
                            let next = index;
                            if (event.modifiers !== Qt.NoModifier) return;
                            switch (event.key) {
                            case Qt.Key_Left: case Qt.Key_Up: next = (index + count - 1) % count; break;
                            case Qt.Key_Right: case Qt.Key_Down: next = (index + 1) % count; break;
                            case Qt.Key_Home: next = 0; break;
                            case Qt.Key_End: next = count - 1; break;
                            case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space:
                                if (!event.isAutoRepeat) tabScore.activate();
                                break;
                            default: return;
                            }
                            event.accepted = true;
                            root.openGroup(next);
                        }
                    }
                }
            }
        }

        Text {
            width: parent.width
            visible: !root.stacked
            text: (root.store.appVersion ? qsTr("Ciacco ") + root.store.appVersion + " · " : "") +
                  qsTr("Los ajustes ligados al dispositivo no se sincronizan con Android.")
            color: Theme.faint
            font.family: Theme.font
            font.pixelSize: 10
            wrapMode: Text.WordWrap
            lineHeight: 1.25
        }
    }

    // A single silent phrase, played only on intent. The same renderer and
    // cue order are used on the welcome tour. No queue, file or device access.
    component BloomCard: Rectangle {
        id: bloomCard
        required property string styleId
        required property string label
        readonly property bool selected: (root.settings.bloomStyle || "bokeh") === styleId
        readonly property string meaning: styleId === "lava" ? qsTr("Peso del bajo")
                                                : styleId === "rorschach" ? qsTr("Ancho estéreo") : qsTr("Pulso y frase")
        readonly property bool highContrast: Qt.HighContrast !== undefined
                                               && Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
        readonly property bool inView: {
            if (!visible || !Window.window?.visible || Window.window.visibility === Window.Minimized) return false;
            const top = mapToItem(content, 0, 0).y + root.backdropEpoch * 0;
            return top < content.height && top + height > 0;
        }
        readonly property bool canPlay: inView && Window.window.active && !highContrast && Theme.motion
                                         && !root.settings.liteMode && !root.settings.reducedMotion
                                         && root.settings.bloomIntensity !== "off"
        property real part: 0
        objectName: "bloomStyle-" + styleId
        activeFocusOnTab: true
        Accessible.role: Accessible.RadioButton
        Accessible.name: label
        Accessible.description: meaning + (canPlay ? qsTr(". Muestra sin sonido al enfocar.") : "")
        Accessible.checkable: true
        Accessible.checked: selected
        Accessible.onPressAction: choose()
        height: 118
        radius: 12
        color: "transparent"
        border.width: selected ? 2 : 1
        border.color: selected ? Theme.accent
                    : bloomHover.hovered ? Theme.glassBorderStrong : Theme.glassBorder
        ButtonGesture {
            id: bloomScore
            hovered: bloomHover.hovered
            held: tap.pressed
        }

        function rehearse() {
            if (canPlay) sample.restart();
        }

        function choose() {
            bloomScore.activate();
            root.save("bloomStyle", styleId);
            rehearse();
        }

        onCanPlayChanged: if (!canPlay) sample.stop()
        onActiveFocusChanged: {
            if (activeFocus) rehearse();
            else if (!bloomHover.hovered) sample.stop();
        }

        NumberAnimation {
            id: sample
            objectName: "bloomSample-" + bloomCard.styleId
            target: bloomCard
            property: "part"
            from: 0
            to: 1
            duration: 3400
        }

        Rectangle {
            x: 5
            y: 5
            width: parent.width - 10
            scale: 1 + .025 * bloomScore.approach - .06 * bloomScore.press
            height: 62
            radius: 8
            color: Theme.bg
            clip: true
            visible: !bloomCard.highContrast

            Loader {
                anchors.fill: parent
                active: bloomCard.inView && !bloomCard.highContrast
                sourceComponent: SynesthesiaField {
                    objectName: "bloomField-" + bloomCard.styleId
                    levels: sample.running ? Synesthesia.demoMeters(bloomCard.part) : ({})
                    presenting: bloomCard.inView
                    focused: !!bloomCard.Window.window?.active
                    playing: sample.running
                    immersive: true
                    subtle: root.settings.bloomIntensity === "subtle"
                    reduced: !bloomCard.canPlay
                    lite: root.settings.liteMode === true
                    lava: bloomCard.styleId === "lava"
                    rorschach: bloomCard.styleId === "rorschach"
                    entryKey: "sample"
                    coverPath: ""
                }
            }

            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width * bloomCard.part
                height: 1.5
                visible: sample.running
                color: Theme.accent
            }
        }

        Column {
            y: bloomCard.highContrast ? (parent.height - height) / 2 : 72
            width: parent.width
            spacing: 1
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: bloomCard.label
                color: bloomCard.selected ? Theme.text : Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: bloomCard.selected ? 600 : 500
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: bloomCard.meaning
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
            }
        }

        Rectangle {
            visible: bloomCard.activeFocus
            anchors.fill: parent
            anchors.margins: -2
            color: "transparent"
            radius: bloomCard.radius + 2
            border.color: Theme.focusRing
        }

        HoverHandler {
            id: bloomHover
            cursorShape: Qt.PointingHandCursor
            onHoveredChanged: {
                if (hovered) bloomCard.rehearse();
                else if (!bloomCard.activeFocus) sample.stop();
            }
        }
        TapHandler { id: tap; onTapped: bloomCard.choose() }
        // Main owns Space for transport. Claim it here only while this
        // radio option has focus, never for a modified keyboard shortcut.
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
        }
        Keys.onPressed: event => {
            if (event.modifiers !== Qt.NoModifier ||
                    ![Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter].includes(event.key)) return;
            event.accepted = true;
            if (!event.isAutoRepeat) bloomCard.choose();
        }
    }

    component Section: Column {
        required property int destination
        objectName: "settingsPanel-" + destination
        width: panels.width
        spacing: 14
        visible: root.activeGroup === root.groupForPanel[destination]
        Accessible.role: Accessible.Pane
        Accessible.name: root.store.settingsSections[destination]
    }

    // ----- Content -----
    Flickable {
        id: content
        objectName: "settingsContent"
        x: root.inset + (root.stacked ? 0 : rail.width + 28)
        y: root.stacked ? 0 : root.topInset
        width: Math.max(1, parent.width - x - root.inset)
        height: Math.max(1, parent.height - y)
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: panels.y + panels.height + (root.stacked ? 36 : 56)
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: panels
            y: root.stacked ? rail.y + rail.height + 18 : 2
            width: content.width - (root.stacked ? 0 : 4)
            spacing: 26
            // Follow the orientation of the settings rail. Deep links
            // inside a group only scroll; they do not replay the entrance.
            opacity: 1 - .2 * panelIn.remaining
            transform: Translate {
                x: root.stacked ? 15 * root.groupDirection * panelIn.remaining : 0
                y: root.stacked ? 0 : 12 * root.groupDirection * panelIn.remaining
            }

            // ===== 0. Biblioteca =====
            Section {
                destination: 0

                Text {
                    text: qsTr("Biblioteca")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Text {
                    width: parent.width - 8
                    text: qsTr("Carpetas de música, escaneo y análisis de audio.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Card {
                    width: parent.width
                    heading: qsTr("Estado de la colección")
                    detail: root.store.librarySummary + qsTr("  ·  ") + root.store.formatHours(root.store.totalHours) + qsTr(" de música")

                    Flow {
                        width: parent.width
                        spacing: 8

                        ActionButton {
                            text: root.store.scanning ? qsTr("Escaneando…") : qsTr("Escanear cambios")
                            icon: "refresh"
                            enabled: !root.store.scanning && root.store.folders.length > 0
                            onClicked: root.store.scanLibrary(false)
                        }

                        ActionButton {
                            text: qsTr("Reescaneo completo")
                            icon: "scan"
                            enabled: !root.store.scanning && root.store.folders.length > 0
                            onClicked: root.store.scanLibrary(true)
                        }

                        ActionButton {
                            text: qsTr("Analizar pistas")
                            icon: "mood"
                            enabled: !root.store.busy && root.store.trackCount > 0
                            onClicked: root.store.analyzeLibrary(false)
                        }

                        ActionButton {
                            text: qsTr("Reanalizar todo")
                            icon: "mood"
                            enabled: !root.store.busy && root.store.trackCount > 0
                            onClicked: root.store.analyzeLibrary(true)
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Analizar pistas automáticamente")
                        subtitle: qsTr("Calcula Mood y canciones similares al terminar de escanear. Apagado por defecto; puedes analizar manualmente.")
                        ToggleSwitch {
                            objectName: "settingsAutoAnalyzeLibrary"
                            Accessible.name: qsTr("Analizar pistas automáticamente")
                            checked: root.store.settings.autoAnalyzeLibrary === true
                            onToggled: function (value) { root.store.setSetting("autoAnalyzeLibrary", value); }
                        }
                    }

                    JobProgress {
                        width: parent.width
                        store: root.store
                        job: root.store.scanning ? root.store.scanJob : null
                        fallbackLabel: qsTr("Escaneo de la biblioteca")
                    }

                    JobProgress {
                        width: parent.width
                        store: root.store
                        job: root.store.analysisJob
                        fallbackLabel: qsTr("Análisis de audio · Mood y similares")
                    }

                    Text {
                        width: parent.width - 4
                        visible: !root.store.scanning && root.store.folderFeedback.length > 0
                        text: root.store.folderFeedback
                        textFormat: Text.PlainText
                        color: Theme.warning
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Carpetas")
                    detail: qsTr("Ciacco indexa los archivos sin moverlos ni renombrarlos.")

                    Repeater {
                        model: root.store.folders

                        SettingRow {
                            width: parent.width
                            title: modelData.path
                            subtitle: root.store.folderTrackCount(modelData) + (root.store.folderTrackCount(modelData) === 1
                                                                         ? qsTr(" pista") : qsTr(" pistas"))

                            Row {
                                spacing: 8
                                ActionButton {
                                    text: qsTr("Abrir")
                                    icon: "folder"
                                    small: true
                                    onClicked: root.store.revealPath(modelData.path)
                                }
                                ActionButton {
                                    text: qsTr("Quitar")
                                    icon: "trash"
                                    destructive: true
                                    small: true
                                    enabled: !root.store.scanning
                                    onClicked: root.store.removeFolder(modelData)
                                }
                            }
                        }
                    }

                    Text {
                        width: parent.width
                        visible: root.store.folders.length === 0
                        text: qsTr("Todavía no hay carpetas en la biblioteca.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                    }

                    ActionButton {
                        text: qsTr("Añadir carpeta")
                        icon: "plus"
                        primary: true
                        objectName: "settingsAddFolder"
                        enabled: !root.store.scanning
                        onClicked: root.store.requestMusicFolder()
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Mood CLAP")
                    detail: qsTr("Análisis semántico de energía y estado de ánimo. Requiere descargar el modelo la primera vez; después se analiza en local.")

                    Flow {
                        width: parent.width
                        spacing: 8

                        Text {
                            height: 35
                            verticalAlignment: Text.AlignVCenter
                            text: root.store.moodTrackCount + qsTr(" de ") + root.store.trackCount
                                  + qsTr(" canciones analizadas")
                            color: Theme.textSecondary
                            font.family: Theme.mono
                            font.pixelSize: 12
                        }

                        ActionButton {
                            text: qsTr("Descargar y analizar estado de ánimo")
                            icon: "download"
                            primary: true
                            enabled: !root.store.installingMood && !root.store.analyzing
                            onClicked: root.store.installMoodModel()
                        }
                    }

                    JobProgress {
                        width: parent.width
                        store: root.store
                        job: root.store.moodJob
                        fallbackLabel: qsTr("Instalación del modelo Mood")
                    }

                    Rectangle {
                        width: parent.width
                        height: 4
                        radius: 2
                        color: Theme.active
                        visible: root.store.installingMood && !root.store.moodJob

                        Rectangle {
                            width: parent.width * 0.32
                            height: parent.height
                            radius: 2
                            color: Theme.accent
                            SequentialAnimation on x {
                                // parent.visible is always true; without this the hidden
                                // bar re-rendered the whole window at refresh rate.
                                running: root.store.installingMood && !root.store.moodJob
                                loops: Animation.Infinite
                                NumberAnimation { from: 0; to: parent.width * 0.68; duration: 1100; easing.type: Easing.InOutQuad }
                                NumberAnimation { from: parent.width * 0.68; to: 0; duration: 1100; easing.type: Easing.InOutQuad }
                            }
                        }
                    }
                }
            }

            // ===== 1. Audio y EQ =====
            Section {
                destination: 1

                Text {
                    text: qsTr("Audio y EQ")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Text {
                    width: parent.width - 8
                    text: qsTr("Ecualizador de 10 bandas, ajuste paramétrico, perfiles AutoEQ y compresión multibanda.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Card {
                    width: parent.width
                    heading: qsTr("Ecualizador")
                    detail: (root.eq.enabled ? qsTr("Activo") : qsTr("Desactivado"))
                            + qsTr("  ·  Perfil ") + (root.eq.preset || qsTr("Flat"))

                    EqPreview {
                        width: parent.width
                        bands: root.eq.bands || [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
                        enabled: root.eq.enabled === true
                        loudness: root.eq.loudness !== false
                        preset: root.eq.preset || qsTr("Flat")
                        motion: Theme.motion
                        liteMode: root.settings.liteMode === true
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Ecualizador maestro")
                        subtitle: qsTr("El perfil se guarda por dispositivo de salida; los ajustes por canción tienen prioridad.")

                        ToggleSwitch {
                            checked: root.eq.enabled === true
                            onToggled: function (value) { root.saveEq("enabled", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Loudness ISO 226")
                        subtitle: qsTr("Compensa la percepción de graves y agudos según el volumen.")

                        ToggleSwitch {
                            checked: root.eq.loudness !== false
                            onToggled: function (value) { root.saveEq("loudness", value); }
                        }
                    }

                    Flow {
                        width: parent.width
                        spacing: 8

                        ActionButton {
                            text: qsTr("Abrir editor avanzado")
                            icon: "eq"
                            primary: true
                            panelOpen: root.store.eqOpen
                            onClicked: root.store.eqOpen = true
                        }

                        Text {
                            height: 35
                            verticalAlignment: Text.AlignVCenter
                            text: (root.eq.autoEq && root.eq.autoEq.name)
                                  ? (qsTr("AutoEQ: ") + root.eq.autoEq.name)
                                  : qsTr("AutoEQ: sin perfil")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Salida de audio")
                    detail: qsTr("El perfil EQ de la salida abierta se aplica al reproducir. Si el dispositivo no está disponible se usa el perfil predeterminado.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Dispositivo")
                        subtitle: root.settings.outputDevice || qsTr("Predeterminado del sistema")

                        Row {
                            spacing: 6

                            ActionButton {
                                text: qsTr("Elegir…")
                                icon: "list"
                                panelOpen: outputMenu.opened
                                onClicked: outputMenu.popup()

                                Menu {
                                    id: outputMenu
                                    width: 260
                                    // Enumeration blocks the GUI thread; do it only when the picker opens.
                                    onAboutToShow: root.store.refreshOutputDevices()

                                    GestureMenuItem {
                                        text: qsTr("Predeterminado del sistema")
                                        checkable: true
                                        checked: !root.settings.outputDevice
                                        onTriggered: root.save("outputDevice", null)
                                    }

                                    MenuSeparator {}

                                    Repeater {
                                        model: root.store.outputDevicesList

                                        GestureMenuItem {
                                            text: modelData
                                            checkable: true
                                            checked: root.settings.outputDevice === modelData
                                            onTriggered: root.save("outputDevice", modelData)
                                        }
                                    }
                                }
                            }

                            ActionButton {
                                text: qsTr("Actualizar")
                                icon: "refresh"
                                small: true
                                onClicked: {
                                    root.store.refreshOutputDevices(true);
                                    root.store.showToast(qsTr("Salidas de audio actualizadas."));
                                }
                            }
                        }
                    }

                    Text {
                        width: parent.width - 4
                        visible: root.store.outputDevicesList.length === 0 && root.store.outputDevicesLoaded
                        text: qsTr("No se enumeraron salidas; se usará la predeterminada de Windows.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("ReplayGain")
                    detail: qsTr("Normaliza el volumen entre pistas o álbumes sin bombear.");

                    Row {
                        spacing: 2

                        Repeater {
                            model: [
                                { id: "off", label: qsTr("Desactivado") },
                                { id: "track", label: qsTr("Pista") },
                                { id: "album", label: qsTr("Álbum") }
                            ]

                            ActionButton {
                                text: modelData.label
                                primary: (root.settings.replayGainMode || "off") === modelData.id
                                small: true
                                onClicked: root.save("replayGainMode", modelData.id)
                            }
                        }
                    }
                }
            }

            // ===== 2. Reproducción =====
            Section {
                destination: 2

                Text {
                    text: qsTr("Reproducción")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Card {
                    width: parent.width
                    heading: qsTr("Controles de la barra")
                    detail: qsTr("Elige qué controles aparecen en la barra inferior. Los atajos de teclado siguen disponibles.")

                    Rectangle {
                        id: barPreview
                        width: parent.width
                        height: 58
                        radius: 12
                        color: Theme.glassInset
                        border.width: 1
                        border.color: Theme.glassInsetBorder
                        clip: true

                        Rectangle {
                            visible: barPreview.width >= 420
                            x: 10
                            anchors.verticalCenter: parent.verticalCenter
                            width: 34
                            height: 34
                            radius: 8
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: Theme.accent }
                                GradientStop { position: 1.0; color: Theme.ambient2Color }
                            }
                        }
                        Column {
                            visible: barPreview.width >= 420
                            x: 52
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 1
                            Text {
                                text: qsTr("Pista actual")
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 12
                                font.weight: 600
                            }
                            Text {
                                text: qsTr("Vista previa de la barra")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 10
                            }
                        }
                        Row {
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.verticalCenter: parent.verticalCenter
                            height: 28
                            spacing: 2

                            Repeater {
                                model: root.controls

                                Item {
                                    width: root.store.hasControl(modelData.id) ? 24 : 0
                                    height: 28
                                    opacity: root.store.hasControl(modelData.id) ? 1 : 0
                                    clip: true
                                    Behavior on width { NumberAnimation { duration: Theme.motion ? 160 : 0; easing.type: Easing.OutCubic } }
                                    Behavior on opacity { NumberAnimation { duration: Theme.motion ? 140 : 0 } }

                                    AppIcon {
                                        anchors.centerIn: parent
                                        width: 15
                                        height: 15
                                        name: root.controlIcon(modelData.id)
                                        color: modelData.id === "shuffle" || modelData.id === "loop"
                                               ? Theme.text : Theme.textSecondary
                                    }
                                }
                            }
                        }
                    }

                    Repeater {
                        model: root.controls

                        SettingRow {
                            width: parent.width
                            title: modelData.label
                            subtitle: qsTr("Mostrar en la barra de reproducción")

                            ToggleSwitch {
                                checked: root.store.hasControl(modelData.id)
                                onToggled: function (value) {
                                    root.store.setControlEnabled(modelData.id, value);
                                }
                            }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Transiciones")
                    detail: qsTr("Gapless real entre pistas del mismo álbum y crossfade configurable.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Gapless")
                        subtitle: qsTr("Sin silencio entre pistas consecutivas.")

                        ToggleSwitch {
                            checked: root.settings.gaplessPlayback === true
                            onToggled: function (value) { root.save("gaplessPlayback", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Crossfade")
                        subtitle: root.settings.crossfadeSeconds > 0
                                  ? (qsTr("Fundido de ") + root.settings.crossfadeSeconds + qsTr(" s"))
                                  : qsTr("Desactivado")

                        Item {
                            width: 190
                            height: 34

                            AudioSettingSlider {
                                objectName: "settingsCrossfade"
                                anchors.fill: parent
                                Accessible.name: qsTr("Duración del fundido")
                                minimum: 0
                                maximum: 10
                                stepSize: 1
                                storedValue: root.settings.crossfadeSeconds || 0
                                valueText: value === 0 ? qsTr("Desactivado") : Math.round(value) + qsTr(" s")
                                onCommitted: amount => root.store.setCrossfade(amount)
                            }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Modo ambiente")
                    detail: qsTr("Baja el volumen activo para dejar la música de fondo. El volumen normal se conserva y vuelve al desactivarlo.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Activar modo ambiente")
                        subtitle: qsTr("El volumen de la barra edita el nivel activo, sin sobrescribir el normal.")

                        ToggleSwitch {
                            checked: root.settings.ambientMode === true
                            onToggled: function (value) {
                                root.store.setAmbientMode(value);
                                root.store.showToast(value ? qsTr("Modo ambiente activado.")
                                                           : qsTr("Volumen normal restaurado."));
                            }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Nivel ambiente")
                        subtitle: qsTr("Por defecto 5 %.")

                        Item {
                            width: 190
                            height: 34

                            AudioSettingSlider {
                                objectName: "settingsAmbientVolume"
                                anchors.fill: parent
                                Accessible.name: qsTr("Volumen del modo ambiente")
                                minimum: 0.01
                                maximum: 0.30
                                stepSize: 0.01
                                storedValue: root.settings.ambientVolume ?? 0.05
                                valueText: Math.round(value * 100) + " %"
                                onCommitted: amount => root.store.setAmbientVolume(amount)
                            }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Ventana")
                    detail: qsTr("El reproductor flotante es una ventana compacta sobre otras aplicaciones.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Reproductor flotante")
                        subtitle: qsTr("Sigue la pista actual sin abrir la ventana principal.")

                        ToggleSwitch {
                            checked: root.settings.floatingPlayerEnabled === true
                            onToggled: function (value) {
                                root.save("floatingPlayerEnabled", value);
                                root.store.floatingOpen = value;
                            }
                        }
                    }
                }
            }

            // ===== 3. Apariencia =====
            Section {
                destination: 3

                SettingsColors {
                    width: parent.width
                    store: root.store
                    stacked: root.stacked
                    backdropSource: root.stacked ? null : settingsBackdrop
                    backdropEpoch: root.backdropEpoch
                }

                Card {
                    width: parent.width
                    heading: qsTr("Efectos visuales")
                    detail: qsTr("Sinestesia, Lava y Rorschach siguen tu música. Pasa el cursor para probarlos sin sonido. El modo Lite y el movimiento reducido desactivan la animación.")

                    Flow {
                        width: parent.width
                        spacing: 6

                        Repeater {
                            model: [
                                { id: "off", label: qsTr("Apagado") },
                                { id: "subtle", label: qsTr("Sutil") },
                                { id: "intense", label: qsTr("Intenso") }
                            ]

                            ActionButton {
                                text: modelData.label
                                primary: (root.settings.bloomIntensity || "intense") === modelData.id
                                small: true
                                onClicked: root.save("bloomIntensity", modelData.id)
                            }
                        }
                    }

                    Row {
                        id: styleRow
                        width: parent.width
                        spacing: 8

                        Repeater {
                            model: [
                                { styleId: "bokeh", label: qsTr("Sinestesia") },
                                { styleId: "lava", label: qsTr("Lava") },
                                { styleId: "rorschach", label: qsTr("Rorschach") }
                            ]

                            BloomCard {
                                width: (styleRow.width - 2 * styleRow.spacing) / 3
                            }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Modo Lite")
                        subtitle: qsTr("Sin desenfoques ni animaciones fuertes; pensado para equipos sin GPU.")

                        ToggleSwitch {
                            checked: root.settings.liteMode === true
                            onToggled: function (value) { root.save("liteMode", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Movimiento reducido")
                        subtitle: qsTr("Desactiva animaciones fuertes sin ocultar información.")

                        ToggleSwitch {
                            checked: root.settings.reducedMotion === true
                            onToggled: function (value) { root.save("reducedMotion", value); }
                        }
                    }
                }
            }

            // ===== 4. Letras =====
            Section {
                destination: 4

                Text {
                    text: qsTr("Letras")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Card {
                    width: parent.width
                    heading: qsTr("Fuentes")
                    detail: qsTr("LRCLIB y archivos .lrc locales; nunca se inventan letras.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Buscar letras en línea")
                        subtitle: qsTr("Descarga letras de LRCLIB cuando la pista no tiene archivo local.")

                        ToggleSwitch {
                            checked: root.settings.downloadLyricsOnline === true
                            onToggled: function (value) { root.save("downloadLyricsOnline", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Guardar junto al audio")
                        subtitle: qsTr("Escribe un .lrc al lado del archivo cuando la carpeta es escribible.")

                        ToggleSwitch {
                            checked: root.settings.saveLyricsToLrc === true
                            onToggled: function (value) { root.save("saveLyricsToLrc", value); }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Alineado local")
                    detail: {
                        const status = root.store.localAlignStatus || ({});
                        if (status.supported !== true) return qsTr("El motor de letras local solo está disponible en Windows por ahora.");
                        if (root.store.localAlignBusy || root.store.localAlignPreparing) {
                            const pct = Math.round((root.store.localAlignProgress || 0) * 100);
                            return pct > 0
                                    ? qsTr("Instalando el motor de letras… %1 %").arg(pct)
                                    : qsTr("Preparando el motor de letras…");
                        }
                        if (status.state === "error") return status.error || qsTr("La instalación del motor falló.");
                        return status.ready === true
                                ? qsTr("Motor listo. Lite usa wav2vec2; Turbo, Studio y Smart usan Whisper.")
                                : qsTr("Motor sin instalar. Elige un motor y descárgalo desde Letras e IA.");
                    }

                    Row {
                        spacing: 2

                        Repeater {
                            model: [
                                { id: "lite", label: qsTr("Lite") },
                                { id: "basic", label: qsTr("Turbo") },
                                { id: "medium", label: qsTr("Studio") },
                                { id: "auto", label: qsTr("Smart") }
                            ]

                            ActionButton {
                                text: modelData.label
                                primary: (root.settings.localSyncPlan || "lite") === modelData.id
                                small: true
                                enabled: !(modelData.id === "medium"
                                           && (root.store.localAlignStatus || ({})).mediumSupported !== true)
                                onClicked: root.save("localSyncPlan", modelData.id)
                            }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Reparar tiempos")
                        subtitle: qsTr("Corrige desfases y huecos de las letras alineadas.")

                        ToggleSwitch {
                            checked: root.settings.localLyricsRepair !== false
                            onToggled: function (value) { root.save("localLyricsRepair", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Heurística karaoke")
                        subtitle: qsTr("Palabra a palabra cuando hay tiempos; línea a línea si no.")

                        ToggleSwitch {
                            checked: root.settings.karaokeHeuristic !== false
                            onToggled: function (value) { root.save("karaokeHeuristic", value); }
                        }
                    }

                    LyricsSyncPreview {
                        width: parent.width
                        heuristic: root.settings.karaokeHeuristic !== false
                        motion: Theme.motion
                        liteMode: root.settings.liteMode === true
                    }

                    Row {
                        spacing: 8

                        ActionButton {
                            visible: (root.store.localAlignStatus || ({})).supported === true
                                     && !(root.store.localAlignReady === true)
                                     && !(root.store.localAlignBusy === true)
                                     && !(root.store.localAlignPreparing === true)
                            text: qsTr("Descargar motor")
                            icon: "download"
                            small: true
                            onClicked: root.store.prepareLocalAlignModel()
                        }

                        ActionButton {
                            visible: root.store.localAlignBusy === true || root.store.localAlignPreparing === true
                            text: qsTr("Cancelar descarga")
                            icon: "close"
                            small: true
                            onClicked: root.store.cancelLocalAlignDownload()
                        }

                        ActionButton {
                            text: qsTr("Alinear pista actual")
                            icon: "sparkle"
                            small: true
                            enabled: root.store.currentTrack !== null && !root.store.remoteLyricsUnavailable && !root.store.lyricsAligning
                            onClicked: root.store.requestAlignment()
                        }

                        ActionButton {
                            text: qsTr("Abrir Letras e IA")
                            icon: "lyrics"
                            small: true
                            onClicked: root.store.go("lyrics")
                        }
                    }

                    Text {
                        width: parent.width - 4
                        text: root.store.lyricsAlignmentStatus || root.store.lyricsError
                              || (root.store.lyricsLoading ? qsTr("Cargando letra…")
                                                          : (root.store.hasSyncedLyrics ? qsTr("Letra sincronizada disponible.")
                                                                                        : qsTr("Sin letra sincronizada para la pista actual.")))
                        textFormat: Text.PlainText
                        color: root.store.lyricsAlignmentState === "failed"
                               || (!root.store.lyricsAlignmentStatus && root.store.lyricsError) ? Theme.danger : Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }
            }

            // ===== 5. Sincronización =====
            Section {
                destination: 5

                Text {
                    text: qsTr("Sincronización")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Card {
                    width: parent.width
                    heading: qsTr("Servidor LAN")
                    detail: root.sync.running
                            ? (qsTr("Activo en el puerto ") + (root.sync.port || root.settings.syncPort))
                            : qsTr("Detenido. Al activarlo sobrevive reinicios de la app.")

                    Row {
                        spacing: 8

                        ActionButton {
                            text: root.sync.running ? qsTr("Detener servidor") : qsTr("Iniciar servidor")
                            icon: root.sync.running ? "close" : "sync"
                            primary: !root.sync.running
                            onClicked: {
                                if (root.sync.running) {
                                    root.store.stopSync();
                                } else {
                                    root.store.startSync();
                                }
                            }
                        }

                        Rectangle {
                            width: 96
                            height: 30
                            radius: Theme.radiusSm
                            color: Theme.searchBg
                            border.width: 1
                            border.color: portField.activeFocus ? Theme.accentRing : Theme.borderStrong

                            TextInput {
                                id: portField
                                anchors.fill: parent
                                anchors.leftMargin: 9
                                anchors.rightMargin: 9
                                verticalAlignment: TextInput.AlignVCenter
                                text: root.portDraft
                                color: Theme.text
                                font.family: Theme.mono
                                font.pixelSize: 12
                                selectByMouse: true
                                validator: IntValidator { bottom: 1024; top: 65535 }
                                onTextEdited: root.portDraft = text
                            }
                        }

                        ActionButton {
                            text: qsTr("Aplicar puerto")
                            small: true
                            onClicked: {
                                const port = parseInt(root.portDraft, 10);
                                if (isNaN(port) || port < 1024 || port > 65535) {
                                    root.store.showToast(qsTr("Puerto no válido (1024–65535)."));
                                    return;
                                }
                                const wasRunning = root.sync.running === true;
                                root.save("syncPort", port);
                                if (wasRunning) {
                                    root.store.stopSync();
                                    root.store.startSync();
                                }
                            }
                        }
                    }

                    Row {
                        spacing: 2

                        Repeater {
                            model: [
                                { id: "original", label: qsTr("Original") },
                                { id: "compact192", label: qsTr("192 kbps") },
                                { id: "compact256", label: qsTr("256 kbps") }
                            ]

                            ActionButton {
                                text: modelData.label
                                primary: (root.settings.syncProfile || "original") === modelData.id
                                small: true
                                onClicked: root.save("syncProfile", modelData.id)
                            }
                        }
                    }

                    Text {
                        width: parent.width - 4
                        visible: (root.settings.syncProfile || "original") !== "original"
                        text: qsTr("El perfil compacto transcodifica antes de enviar; el original conserva el archivo.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Emparejamiento")
                    detail: qsTr("El móvil escanea el QR o introduce la URL y el token manualmente.")

                    Row {
                        width: parent.width
                        spacing: 18

                        Image {
                            width: 168
                            height: 168
                            source: root.syncQr
                            visible: source.toString().length > 0
                            fillMode: Image.PreserveAspectFit
                            smooth: false
                            cache: false
                        }

                        Column {
                            spacing: 8
                            width: parent.width - 168 - 18

                            Text {
                                text: qsTr("URL")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 10
                                font.weight: 600
                                font.letterSpacing: 0
                            }

                            Text {
                                width: parent.width
                                text: root.sync.url || qsTr("Inicia el servidor para obtener la URL.")
                                color: Theme.text
                                font.family: Theme.mono
                                font.pixelSize: 12
                                wrapMode: Text.WrapAnywhere
                            }

                            Text {
                                text: qsTr("Token")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 10
                                font.weight: 600
                                font.letterSpacing: 0
                            }

                            Text {
                                width: parent.width
                                text: root.sync.token || root.settings.syncToken || qsTr("Se genera al iniciar el servidor.")
                                color: Theme.text
                                font.family: Theme.mono
                                font.pixelSize: 12
                                wrapMode: Text.WrapAnywhere
                            }

                            Row {
                                spacing: 6

                                ActionButton {
                                    text: qsTr("Copiar URL")
                                    icon: "external"
                                    small: true
                                    enabled: (root.sync.url || "").length > 0
                                    onClicked: root.copyText(root.sync.url, qsTr("URL"))
                                }

                                ActionButton {
                                    text: qsTr("Copiar token")
                                    icon: "external"
                                    small: true
                                    enabled: (root.sync.token || root.settings.syncToken || "").length > 0
                                    onClicked: root.copyText(root.sync.token || root.settings.syncToken, qsTr("Token"))
                                }
                            }
                        }
                    }

                    Row {
                        spacing: 14
                        visible: root.syncWanQr.toString().length > 0

                        Image {
                            width: 96
                            height: 96
                            source: root.syncWanQr
                            fillMode: Image.PreserveAspectFit
                            smooth: false
                            cache: false
                        }

                        Column {
                            spacing: 4
                            anchors.verticalCenter: parent.verticalCenter

                            Text {
                                text: qsTr("Acceso remoto")
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 12
                                font.weight: 600
                            }

                            Text {
                                width: 300
                                text: root.sync.wanUrl || ""
                                color: Theme.textSecondary
                                font.family: Theme.mono
                                font.pixelSize: 11
                                wrapMode: Text.WrapAnywhere
                            }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Estado")
                    detail: qsTr("Sesiones y control remoto los expone el core por el protocolo de sync.")

                    Text {
                        width: parent.width
                        text: qsTr("Pistas disponibles: ") + (root.sync.trackCount || 0)
                              + qsTr("   /   perfil: ") + (root.sync.profile || root.settings.syncProfile || "original")
                              + qsTr("   /   puerto: ") + (root.sync.port || root.settings.syncPort || "—")
                        color: Theme.textSecondary
                        font.family: Theme.mono
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        width: parent.width
                        visible: root.gateway.available === true
                        text: qsTr("Gateway: ") + (root.gateway.url || "")
                              + (root.gateway.externalIp ? qsTr("   /   IP externa ") + root.gateway.externalIp : "")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WrapAnywhere
                    }

                    Text {
                        width: parent.width
                        visible: (root.gateway.error || "").length > 0
                        text: root.gateway.error || ""
                        color: Theme.warning
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                }
            }

            // ===== 6. Integraciones =====
            Section {
                destination: 6

                Text {
                    text: qsTr("Integraciones")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Card {
                    width: parent.width
                    heading: qsTr("Discord Rich Presence")
                    detail: qsTr("La presencia la actualiza el shell con el estado real del reproductor.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Rich Presence")
                        subtitle: qsTr("Muestra la pista actual en el perfil de Discord.")

                        ToggleSwitch {
                            checked: root.settings.enableDiscordRichPresence === true
                            onToggled: function (value) { root.save("enableDiscordRichPresence", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Portada")
                        subtitle: qsTr("Envía la carátula como imagen de actividad.")

                        ToggleSwitch {
                            checked: root.settings.discordShowCover !== false
                            onToggled: function (value) { root.save("discordShowCover", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Detalles técnicos")
                        subtitle: qsTr("Álbum, calidad y tiempos de escucha.")

                        ToggleSwitch {
                            checked: root.settings.discordShowTechnical !== false
                            onToggled: function (value) { root.save("discordShowTechnical", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Botones")
                        subtitle: qsTr("Enlaces de reproducción y biblioteca cuando Discord los admite.")

                        ToggleSwitch {
                            checked: root.settings.discordShowButtons !== false
                            onToggled: function (value) { root.save("discordShowButtons", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Modo inactivo")
                        subtitle: qsTr("Mantiene la presencia cuando no hay pista sonando.")

                        ToggleSwitch {
                            checked: root.settings.discordIdlePresence === true
                            onToggled: function (value) { root.save("discordIdlePresence", value); }
                        }
                    }

                    Row {
                        spacing: 2

                        Repeater {
                            model: [
                                { id: "details", label: qsTr("Detalles") },
                                { id: "state", label: qsTr("Estado") },
                                { id: "name", label: qsTr("Nombre") }
                            ]

                            ActionButton {
                                text: modelData.label
                                primary: (root.settings.discordStatusDisplay || "details") === modelData.id
                                small: true
                                onClicked: root.save("discordStatusDisplay", modelData.id)
                            }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Información de artistas")
                    detail: qsTr("Biografía y artistas similares desde la fuente configurada en el core.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Descargar información")
                        subtitle: qsTr("Guarda biografías e imágenes en la caché local.")

                        ToggleSwitch {
                            checked: root.settings.downloadArtistInformation === true
                            onToggled: function (value) { root.save("downloadArtistInformation", value); }
                        }
                    }

                    SettingRow {
                        width: parent.width
                        title: qsTr("Frecuencia de actualización")
                        subtitle: root.settings.artistInfoRefresh || "monthly"

                        Row {
                            spacing: 2

                            Repeater {
                                model: [
                                    { id: "daily", label: qsTr("Diaria") },
                                    { id: "weekly", label: qsTr("Semanal") },
                                    { id: "monthly", label: qsTr("Mensual") },
                                    { id: "never", label: qsTr("Nunca") }
                                ]

                                ActionButton {
                                    text: modelData.label
                                    primary: (root.settings.artistInfoRefresh || "monthly") === modelData.id
                                    small: true
                                    onClicked: root.save("artistInfoRefresh", modelData.id)
                                }
                            }
                        }
                    }

                    ActionButton {
                        text: qsTr("Actualizar artista actual")
                        icon: "refresh"
                        enabled: root.store.currentTrack !== null
                                 && root.store.currentTrack.sessionOnly !== true
                                 && root.store.currentTrack.artists
                                 && root.store.currentTrack.artists.length > 0
                        onClicked: {
                            const artists = root.store.currentTrack.artists;
                            if (artists.length > 0) {
                                root.store.loadArtistInfo(artists[0], true);
                            }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Fuentes y plugins")
                    detail: qsTr("Radio por internet y plugins de la comunidad en un solo lugar, con permisos en lenguaje claro y configuración guiada.")

                    Row {
                        width: parent.width
                        spacing: 12

                        ActionButton {
                            text: qsTr("Abrir Fuentes")
                            icon: "radio"
                            primary: true
                            onClicked: root.store.go("sources")
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 140
                            text: qsTr("Internet Radio está incluida y lista para instalar en un clic.")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

            // ===== 7. Actualizaciones =====
            Section {
                destination: 7

                Text {
                    text: qsTr("Actualizaciones")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Card {
                    width: parent.width
                    heading: qsTr("Canal de GitHub")
                    detail: qsTr("Ciacco consulta las releases del proyecto. La instalación la gestiona el instalador de Windows.")

                    SettingRow {
                        width: parent.width
                        title: qsTr("Buscar automáticamente")
                        subtitle: qsTr("Comprueba al arrancar sin bloquear la interfaz.")

                        ToggleSwitch {
                            checked: root.settings.autoCheckUpdates !== false
                            onToggled: function (value) { root.save("autoCheckUpdates", value); }
                        }
                    }

                    Row {
                        spacing: 8

                        ActionButton {
                            text: qsTr("Buscar actualizaciones")
                            icon: "download"
                            primary: true
                            onClicked: root.store.checkForUpdates()
                        }

                        ActionButton {
                            text: qsTr("Abrir release")
                            icon: "external"
                            enabled: (root.update.releaseUrl || "").length > 0
                            onClicked: root.store.openUpdatePage()
                        }
                    }

                    Text {
                        width: parent.width
                        text: (root.update.currentVersion || root.store.appVersion)
                              + (root.update.available
                                 ? qsTr("  →  ") + root.update.latestVersion + qsTr(" disponible")
                                 : qsTr("   /   sin actualizaciones pendientes"))
                        color: root.update.available ? Theme.success : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        width: parent.width
                        visible: (root.update.releaseNotes || "").length > 0
                        text: root.update.releaseNotes || ""
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                        maximumLineCount: 6
                        elide: Text.ElideRight
                    }

                    Text {
                        width: parent.width
                        visible: root.update.canAutoInstall === false
                        text: qsTr("Esta compilación no se reemplaza en caliente: descarga el instalador firmado desde la release.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                }
            }

            // ===== 8. Acerca de =====
            Section {
                destination: 8

                Text {
                    text: qsTr("Acerca de")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                }

                Card {
                    width: parent.width
                    heading: qsTr("Ciacco")
                    detail: qsTr("Biblioteca, reproducción y sincronización locales. Sin publicidad ni cuentas.")

                    Grid {
                        columns: 2
                        columnSpacing: 28
                        rowSpacing: 6

                        Text { text: qsTr("Versión"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: root.store.appVersion; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }

                        Text { text: qsTr("Core"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: root.store.coreVersion; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }

                        Text { text: qsTr("Qt"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: core.qtVersion; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }

                        Text { text: qsTr("Plataforma"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: Qt.platform.os; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }
                    }

                    Row {
                        spacing: 8

                        ActionButton {
                            text: qsTr("Código fuente")
                            icon: "external"
                            onClicked: shell.openExternal("https://github.com/dbqp01/ciacco")
                        }

                        ActionButton {
                            text: qsTr("Licencia MIT")
                            icon: "external"
                            onClicked: shell.openExternal("https://github.com/dbqp01/ciacco/blob/v2/LICENSE")
                        }

                        ActionButton {
                            text: qsTr("Carpeta de datos")
                            icon: "folder"
                            small: true
                            onClicked: root.store.revealPath(shell.appDataDir)
                        }

                        ActionButton {
                            text: qsTr("Ver el recorrido de bienvenida")
                            icon: "sparkle"
                            small: true
                            onClicked: root.store.replayOnboarding()
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Qt y licencias de terceros")
                    detail: qsTr("Ciacco usa Qt 6 bajo LGPLv3, enlazado dinámicamente. Puedes reemplazar las bibliotecas Qt de la instalación y obtener su código fuente.")

                    Text {
                        width: parent.width - 4
                        text: qsTr("Qt se distribuye bajo GNU LGPL v3. El código fuente correspondiente está disponible en los canales oficiales de Qt.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    Row {
                        spacing: 8

                        ActionButton {
                            text: qsTr("Licencia LGPLv3")
                            icon: "external"
                            small: true
                            onClicked: shell.openExternal("https://www.gnu.org/licenses/lgpl-3.0.html")
                        }

                        ActionButton {
                            text: qsTr("Código fuente de Qt")
                            icon: "external"
                            small: true
                            onClicked: shell.openExternal("https://download.qt.io/official_releases/qt/6.12/")
                        }

                        ActionButton {
                            text: qsTr("Obligaciones LGPL")
                            icon: "external"
                            small: true
                            onClicked: shell.openExternal("https://www.qt.io/licensing/open-source-lgpl-obligations")
                        }
                    }
                }

                Card {
                    width: parent.width
                    detail: qsTr("Rutas y versiones para reportar un problema.")

                    Item {
                        width: parent.width
                        height: 32

                        Text {
                            anchors.left: parent.left
                            anchors.right: copyPathButton.left
                            anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            text: shell.appDataDir
                            color: Theme.textSecondary
                            font.family: Theme.mono
                            font.pixelSize: 11
                            wrapMode: Text.WrapAnywhere
                        }

                        ActionButton {
                            id: copyPathButton
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: qsTr("Copiar ruta")
                            small: true
                            onClicked: root.copyText(shell.appDataDir, qsTr("Ruta"))
                        }
                    }

                    Text {
                        width: parent.width
                        text: root.store.bootError.length > 0
                              ? (qsTr("Error de arranque del core: ") + root.store.bootError)
                              : qsTr("Core y shell inicializados correctamente.")
                        color: root.store.bootError.length > 0 ? Theme.danger : Theme.success
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }
            }

            Item { width: 1; height: 12 }
        }
    }

    // ----- Inline building blocks -----
    component Card: Item {
        id: card
        property string heading: ""
        property string detail: ""
        default property alias content: body.data
        implicitHeight: cardColumn.implicitHeight + 36
        height: implicitHeight

        SoftShadow {
            anchors.fill: surface
            radius: surface.radius
            color: Theme.shadowSoft
            fillColor: Theme.dark ? "#0e0e10" : "#fcfcfe"
            blur: 0.7
            verticalOffset: 12
            blurMax: 40
        }

        GlassSurface {
            id: surface
            anchors.fill: parent
            radius: 16
            blurEnabled: !root.settings.liteMode
            blurAmount: 0.72
            blurMax: 36
            tint: Theme.glassPaneTop
            tintEnd: Theme.glassPaneBottom
            borderColor: Theme.glassBorder
            backdropSource: settingsBackdrop
            backdropX: card.mapToItem(settingsBackdrop, 0, 0).x + root.backdropEpoch * 0
            backdropY: card.mapToItem(settingsBackdrop, 0, 0).y + root.backdropEpoch * 0
        }

        Rectangle {
            anchors.fill: parent
            radius: 16
            color: cardHover.hovered
                   ? (Theme.dark ? Qt.rgba(1, 1, 1, 0.035) : Qt.rgba(1, 1, 1, 0.22))
                   : "transparent"
            Behavior on color { ColorAnimation { duration: Theme.durFast } }
        }
        HoverHandler { id: cardHover }

        Column {
            id: cardColumn
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 17
            spacing: 10

            Text {
                visible: card.heading.length > 0
                text: card.heading
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: 600
            }

            Text {
                visible: card.detail.length > 0
                width: parent.width - 2
                text: card.detail
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
                lineHeight: 1.2
            }

            Column {
                id: body
                width: parent.width
                spacing: 8
            }
        }
    }

}
