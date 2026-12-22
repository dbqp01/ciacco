import QtQuick
import QtQuick.Controls
import QtQuick.Window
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
    // An index of real destinations, never of actions. Matching a permission
    // or an update only opens its section; it cannot change the preference.
    readonly property var destinations: [
        { hint: qsTr("Carpetas, escaneo y análisis de audio"), terms: qsTr("archivo indexación detectar cambios ánimo CLAP") },
        { hint: qsTr("Dispositivo de salida, ecualizador y ReplayGain"), terms: qsTr("altavoces auriculares volumen graves agudos EQ ganancia normalizar") },
        { hint: qsTr("Transiciones, modo ambiente y reproductor flotante"), terms: qsTr("crossfade fundido entre pistas gapless sin pausas volumen ventana mini barra controles") },
        { hint: qsTr("Tema, colores, efectos y movimiento"), terms: qsTr("oscuro claro sinestesia lava Rorschach animación lite paleta contraste") },
        { hint: qsTr("Origen de la letra, sincronización de voz y modelos"), terms: qsTr("Whisper LRC TTML karaoke transcribir Turbo Studio descarga") },
        { hint: qsTr("Servidor local y emparejamiento con otros dispositivos"), terms: qsTr("Android móvil QR puerto red token dispositivos") },
        { hint: qsTr("Acceso a Internet, plugins, Discord e información de artistas"), terms: qsTr("permiso privacidad conexión Wikipedia fuentes datos") },
        { hint: qsTr("Versiones de Ciacco y comprobación de actualizaciones"), terms: qsTr("actualizar actualización GitHub nueva versión") },
        { hint: qsTr("Versión instalada, licencias y diagnóstico"), terms: qsTr("Qt LGPL MIT registro ruta código fuente información") }
    ]
    property int searchIndex: 0
    readonly property bool finding: searchField.text.trim().length > 0
    readonly property var matches: {
        const tokens = searchable(searchField.text).split(/\s+/).filter(x => x);
        if (!tokens.length) return [];
        return destinations.map((entry, i) => ({
            tab: i,
            title: store.settingsSections[i],
            hint: entry.hint,
            group: groups[groupForPanel[i]].label,
            terms: entry.terms
        })).filter(entry => {
            const haystack = searchable([entry.title, entry.group, entry.hint, entry.terms].join(" "));
            return tokens.every(token => haystack.includes(token));
        }).sort((left, right) => rankDestination(left, tokens) - rankDestination(right, tokens)
                               || left.tab - right.tab);
    }
    function searchable(text) {
        return text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
    }
    function rankDestination(entry, tokens) {
        const title = searchable(entry.title);
        if (title === tokens.join(" ")) return 0;
        if (tokens.every(token => title.includes(token))) return 1;
        if (tokens.every(token => searchable(entry.group).includes(token))) return 2;
        return 3;
    }
    function clearSearch() {
        searchField.clear();
        searchIndex = 0;
    }
    function focusResult(index) {
        const row = resultRows.itemAt(index);
        if (!row) return;
        searchIndex = index;
        row.forceActiveFocus(Qt.TabFocusReason);
        const top = row.mapToItem(searchResults.contentItem, 0, 0).y;
        const bottom = top + row.height;
        if (top < searchResults.contentY) searchResults.contentY = top;
        else if (bottom > searchResults.contentY + searchResults.height)
            searchResults.contentY = bottom - searchResults.height;
    }
    function openResult(tab) {
        clearSearch();
        const target = sectionTabs.itemAt(groupForPanel[tab]);
        target?.forceActiveFocus(Qt.TabFocusReason);
        if (store.settingsTab === tab) requestDestinationReveal();
        else store.settingsTab = tab;
    }

    // Measure the available canvas, not the screen. Opening the expanded
    // collection rail can take 152 logical pixels away at a breakpoint.
    readonly property bool stacked: width < 720
    // Keep labels and controls in the same reading area on maximized desktops.
    // At most two ~600-pixel lanes; spare space becomes an outer margin.
    readonly property real pagePadding: stacked ? 16 : Math.round(Math.min(60, width * .035))
    readonly property real inset: Math.max(pagePadding, (width - 1240) / 2)
    // A true two-column layout needs room for both labels and their controls.
    // The app's 960 px minimum (less the navigation rail) stays a single lane.
    readonly property bool paired: content.width >= 1020
    readonly property real gutter: paired ? Math.round(Math.min(34, width * .022)) : 16
    readonly property real columnWidth: paired ? (panels.width - gutter) / 2 : panels.width
    readonly property bool strong: Qt.HighContrast !== undefined
                                   && Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    readonly property bool motion: Theme.motion && !strong && !settings.liteMode && !settings.reducedMotion
    readonly property color pigment: Theme.foregroundOn(Theme.accent, [Theme.bg, Theme.elevated],
                                                       strong ? 7 : 4.7, Theme.text)
    property int topInset: 25  // Keep hit targets below the frameless window controls.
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
    // Never expose a saved token (including its QR) merely by visiting Settings.
    property bool pairingVisible: false
    readonly property string pairingToken: sync.token || settings.syncToken || ""
    onVisibleChanged: {
        if (visible) scheduleDestinationReveal();
        else {
            pairingVisible = false;
            waitingKeyboardTab = null;
            clearSearch();
        }
    }
    onPairingVisibleChanged: ensureSyncQr()
    property string syncQr: ""
    property string syncWanQr: ""

    // Match v4's onValueCommit: a held pointer changes the preview only.
    // Never replay an old drag after another control changed this setting.
    component AudioSettingSlider: ValueSlider {
        required property real storedValue
        compact: true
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

    readonly property var libraryWatch: store.libraryWatchStatus || ({})
    property string libraryWatchError: ""

    function libraryWatchSummary(status) {
        if (status.available !== true || status.support === "unsupported")
            return qsTr("La detección automática no está disponible aquí.");
        if (status.preferred !== true) {
            if (status.support === "pending") return qsTr("Comprobando si este equipo admite la detección.");
            if (status.support === "failed") return qsTr("No se pudo comprobar la detección en este equipo.");
            return "";
        }
        const summary = [];
        if (status.pending === true || status.support === "pending")
            summary.push(qsTr("Preparando las carpetas de tu colección."));
        else if (status.active !== true)
            summary.push(qsTr("La detección no está en marcha."));
        if (status.active === true) {
            if (status.watching > 0)
                summary.push(status.watching === 1 ? qsTr("Detectando cambios en 1 carpeta.")
                                                    : qsTr("Detectando cambios en %1 carpetas.").arg(status.watching));
            if (status.unsupported > 0)
                summary.push(qsTr("Hay ubicaciones que no admiten detección automática."));
            if (status.missing > 0 || status.failed > 0)
                summary.push(qsTr("Hay carpetas que no se pueden vigilar ahora."));
        }
        if (!summary.length)
            summary.push(qsTr("Aún no hay carpetas de la colección para vigilar."));
        return summary.join(" ");
    }

    function saveLibraryWatch(value) {
        const result = store.setLibraryWatchPreference(value);
        if (result?.ok === true || result?.code === "pending") {
            libraryWatchError = "";
            return;
        }
        libraryWatchError = result?.code === "save_failed"
            ? qsTr("No se pudo guardar el ajuste. Vuelve a intentarlo.")
            : qsTr("No se pudo aplicar el ajuste. Puedes escanear las carpetas manualmente.");
    }

    function saveEq(key, value) {
        const next = JSON.parse(JSON.stringify(eq));
        next[key] = value;
        return store.saveEqualizer(next);
    }

    function ensureSyncQr() {
        if (!pairingVisible || !sync.running) {
            syncQr = "";
            syncWanQr = "";
            return;
        }
        const qr = core.renderSyncQr(false);
        const wan = core.renderSyncQr(true);
        const revision = "?v=" + Date.now();
        syncQr = qr.length ? qr + revision : "";
        syncWanQr = wan.length ? wan + revision : "";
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
        enabled: root.visible && root.motion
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
        root.requestDestinationReveal();
    }

    Connections {
        target: store
        function onSyncInfoChanged() {
            if (!root.sync.running) root.pairingVisible = false;
            else if (root.pairingVisible) root.ensureSyncQr();
        }
        function onSettingsTabChanged() {
            root.pairingVisible = false;
            root.clearSearch();
            root.requestDestinationReveal();
        }
    }

    function openGroup(index, pointer) {
        const item = sectionTabs.itemAt(index);
        if (!item) return;
        clearSearch();
        item.forceActiveFocus(pointer ? Qt.MouseFocusReason : Qt.TabFocusReason);
        if (store.settingsTab === groups[index].start) requestDestinationReveal();
        else store.settingsTab = groups[index].start;
    }

    // Initial/deep-link placement is asynchronous; never take the viewport
    // back from someone who has already begun scrolling this destination.
    property bool destinationOverridden: false
    function holdViewport() {
        destinationOverridden = true;
    }
    function requestDestinationReveal() {
        destinationOverridden = false;
        scheduleDestinationReveal();
    }
    function scheduleDestinationReveal() {
        if (visible && !destinationOverridden) Qt.callLater(root.revealDestination);
    }
    property Item waitingKeyboardTab: null
    readonly property bool settingsContentReady: panels.children[store.settingsTab]?.status === Loader.Ready

    function finishPanelFocus(slot, destination) {
        const from = waitingKeyboardTab;
        if (!visible || !slot || slot.status !== Loader.Ready
            || destination !== store.settingsTab || !from?.activeFocus
            || from.Window.window !== Window.window) return;
        waitingKeyboardTab = null;
        let next = from.nextItemInFocusChain(true);
        const first = next;
        while (next && next !== from) {
            let ancestor = next;
            while (ancestor && ancestor !== slot.item) ancestor = ancestor.parent;
            if (ancestor && next.visible && next.enabled) {
                next.forceActiveFocus(Qt.TabFocusReason);
                return;
            }
            next = next.nextItemInFocusChain(true);
            if (next === first) break;
        }
    }

    function revealDestination() {
        if (!visible || destinationOverridden) return;
        const groupStart = store.settingsTab === groups[activeGroup].start;
        const target = panels.children[store.settingsTab];
        if (!groupStart && target?.status !== Loader.Ready) return;
        const top = groupStart ? 0 : Math.floor(panels.y + target.y);
        const offset = Math.max(0, Math.min(top, content.contentHeight - content.height));
        if (content.contentY !== offset) {
            content.cancelFlick();
            content.contentY = offset;
        }
    }

    function showAppearanceBlock(item, alignTop) {
        holdViewport();
        content.cancelFlick();
        const top = item.mapToItem(content.contentItem, 0, 0).y;
        const limit = Math.max(content.originY, content.originY + content.contentHeight - content.height);
        const target = alignTop ? top : Math.max(content.contentY, top + item.height + 10 - content.height);
        content.contentY = Math.min(limit, Math.max(content.originY, target));
    }

    // Qt's software Shape renderer can paint glyph paths outside Flickable's
    // clip at 100% DPI. Cull the decoration, not the focusable control.
    function glyphFits(item) {
        if (!content.visible) return false;
        const top = item.mapToItem(content, 0, 0).y + (backdropEpoch + item.y) * 0;
        return top >= 0 && top + item.height <= content.height;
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
        if (y < content.contentY) {
            holdViewport();
            content.contentY = Math.max(0, y - 8);
        } else if (bottom > content.contentY + content.height) {
            holdViewport();
            content.contentY = Math.min(content.contentHeight - content.height, bottom - content.height + 8);
        }
    }

    // Settings use the shared color tokens without a separate shader pass.
    Rectangle { anchors.fill: parent; color: Theme.bg }

    // The four motives stay within reach while a long section scrolls.
    // Smaller windows wrap the labels instead of hiding them behind a menu.
    Item {
        id: rail
        objectName: "settingsRail"
        x: root.inset
        y: root.topInset
        width: Math.max(1, root.width - 2 * x)
        height: navigation.y + navigation.height + 1

        IconButton {
            id: back
            objectName: "settingsBack"
            x: -6
            y: 2
            icon: "arrow-left"
            iconSize: 17
            buttonSize: 36
            circular: true
            tooltip: qsTr("Volver a la biblioteca")
            baseColor: Theme.textSecondary
            onClicked: root.store.toggleSettings()
        }

        Text {
            id: title
            x: back.x + back.width + 6
            anchors.verticalCenter: back.verticalCenter
            text: qsTr("Ajustes")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: root.stacked ? 25 : 30
            font.weight: 650
            font.letterSpacing: -.55
        }

        TextField {
            id: searchField
            objectName: "settingsSearch"
            anchors.right: parent.right
            anchors.verticalCenter: back.verticalCenter
            width: Math.min(330, Math.max(170, rail.width * .43))
            height: 38
            leftPadding: 35
            rightPadding: clearButton.visible ? 37 : 12
            placeholderText: qsTr("Buscar en ajustes")
            placeholderTextColor: Theme.textSecondary
            Accessible.name: placeholderText
            Accessible.description: qsTr("Busca una sección sin modificar tus preferencias.")
            selectByMouse: true
            font.family: Theme.font
            font.pixelSize: 13
            color: Theme.text
            selectionColor: root.pigment
            selectedTextColor: Theme.readableInk(root.pigment)
            background: Rectangle {
                radius: 10
                color: Theme.glassCard
                border.width: searchField.activeFocus && root.strong ? 2 : 1
                border.color: searchField.activeFocus ? Theme.focusRing : Theme.glassBorderStrong
            }
            onTextChanged: {
                root.searchIndex = 0;
                searchResults.contentY = 0;
            }
            Keys.onShortcutOverride: event => {
                if (event.key === Qt.Key_Escape && root.finding) event.accepted = true;
            }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Escape && root.finding) {
                    root.clearSearch();
                } else if (root.matches.length && (event.key === Qt.Key_Down || event.key === Qt.Key_Up)) {
                    root.focusResult(event.key === Qt.Key_Down ? 0 : root.matches.length - 1);
                } else if (root.matches.length && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) {
                    root.openResult(root.matches[root.searchIndex].tab);
                } else {
                    return;
                }
                event.accepted = true;
            }
            AppIcon {
                x: 12
                anchors.verticalCenter: parent.verticalCenter
                width: 15; height: 15
                name: "search"
                color: Theme.textSecondary
            }
            IconButton {
                id: clearButton
                objectName: "settingsSearchClear"
                anchors.right: parent.right
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                buttonSize: 30
                iconSize: 13
                icon: "close"
                tooltip: qsTr("Borrar búsqueda")
                visible: searchField.text.length > 0
                onClicked: {
                    root.clearSearch();
                    searchField.forceActiveFocus(Qt.OtherFocusReason);
                }
            }
        }

        Item {
            id: navigation
            objectName: "settingsNavigation"
            y: 48
            width: rail.width
            height: tabs.implicitHeight
            Accessible.role: Accessible.PageTabList
            Accessible.name: qsTr("Secciones de ajustes")

            Flow {
                id: tabs
                width: navigation.width
                spacing: 8
                readonly property bool twoColumn: width < 600

                Repeater {
                    id: sectionTabs
                    model: root.groups
                    Control {
                        id: tab
                        required property int index
                        required property var modelData
                        readonly property bool selected: root.activeGroup === index
                        readonly property color ink: selected || tabHover.hovered ? Theme.text : Theme.textSecondary
                        objectName: "settingsTab-" + index
                        width: Math.floor((tabs.width - (tabs.twoColumn ? 1 : 3) * tabs.spacing)
                                          / (tabs.twoColumn ? 2 : 4))
                        height: 40
                        padding: 0
                        activeFocusOnTab: selected || activeFocus
                        Accessible.role: Accessible.PageTab
                        Accessible.selected: selected
                        Accessible.name: modelData.label
                        Accessible.onPressAction: openTab(false)
                        function openTab(pointer) {
                            tabScore.activate();
                            root.openGroup(index, pointer);
                        }
                        background: Rectangle {
                            radius: 10
                            color: tab.selected ? Theme.accentSoft : tabHover.hovered ? Theme.hover : "transparent"
                            border.width: tab.visualFocus ? (root.strong ? 3 : 2) : 0
                            border.color: Theme.focusRing
                            Behavior on color { ColorAnimation { duration: root.motion ? 130 : 0 } }
                        }
                        AppIcon {
                            objectName: "settingsTabIcon-" + tab.index
                            x: 11
                            anchors.verticalCenter: parent.verticalCenter
                            width: 16
                            height: 16
                            name: tab.modelData.icon
                            gesture: ButtonGesture {
                                id: tabScore
                                hovered: tabHover.hovered
                                held: tabTap.pressed
                            }
                            color: tab.selected ? root.pigment : tab.ink
                        }
                        Text {
                            id: label
                            x: 35
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - x - 5
                            text: tab.modelData.label
                            color: tab.ink
                            font.family: Theme.font
                            font.pixelSize: 14
                            font.weight: 550
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                        }
                        HoverHandler { id: tabHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { id: tabTap; onTapped: tab.openTab(true) }
                        Keys.onShortcutOverride: event => {
                            if (event.key === Qt.Key_Space && !event.modifiers) event.accepted = true;
                        }
                        Keys.onTabPressed: event => {
                            // Keep a real Tab request while the selected group
                            // is loading; don't send focus outside the settings.
                            event.accepted = !root.settingsContentReady;
                            if (event.accepted) root.waitingKeyboardTab = tab;
                        }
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
                            root.openGroup(next, false);
                        }
                    }
                }
            }
            Rectangle {
                id: tabIndicator
                readonly property var target: sectionTabs.count ? sectionTabs.itemAt(root.activeGroup) : null
                x: 0
                y: target ? target.y + target.height - 2 : 0
                width: 100
                height: root.strong ? 3 : 2
                radius: 1
                color: root.pigment
                transform: [
                    Scale {
                        origin.x: 0
                        origin.y: 0
                        xScale: tabIndicator.target ? Math.max(0, (tabIndicator.target.width - 24) / 100) : 0
                        Behavior on xScale { enabled: root.motion; NumberAnimation { duration: 190; easing.type: Easing.OutCubic } }
                    },
                    Translate {
                        x: tabIndicator.target ? tabIndicator.target.x + 12 : 0
                        Behavior on x { enabled: root.motion; NumberAnimation { duration: 235; easing.type: Easing.OutQuart } }
                    }
                ]
            }
        }
        Rectangle { y: parent.height; width: parent.width; height: 1; color: Theme.glassBorder }
    }

    // One real renderer for the selected style and all three auditions.
    // The still is the idle preview; load the scene only for a requested sample.
    component Lens: Item {
        id: lens
        property var audition: null
        readonly property string current: root.settings.bloomStyle || "bokeh"
        readonly property string style: audition ? audition.mode : current
        readonly property string label: style === "lava" ? qsTr("Lava")
                                        : style === "rorschach" ? qsTr("Rorschach") : qsTr("Sinestesia")
        readonly property string meaning: style === "lava" ? qsTr("El bajo mueve la luz")
                                        : style === "rorschach" ? qsTr("La imagen se abre con el estéreo")
                                        : qsTr("El pulso enciende el color")
        readonly property bool inView: {
            if (!visible || !Window.window?.visible || Window.window.visibility === Window.Minimized) return false;
            const top = mapToItem(content, 0, 0).y + root.backdropEpoch * 0;
            return top < content.height && top + height > 0;
        }
        readonly property bool canPlay: inView && !!Window.window?.active && root.motion
                                         && root.settings.bloomIntensity !== "off"
        property real part: 0
        objectName: "settingsLens"
        implicitHeight: width < 375 ? 120 : root.paired ? 138 : 112
        height: implicitHeight
        clip: true
        Accessible.role: Accessible.Graphic
        Accessible.name: label + ". " + meaning

        function rehearse(option) {
            if (option !== audition) sample.stop();
            audition = option;
        }
        function release(option) {
            if (option === audition) { sample.stop(); audition = null; }
        }
        onCanPlayChanged: if (!canPlay) sample.stop()
        onCurrentChanged: if (!audition) sample.stop()
        NumberAnimation {
            id: sample
            objectName: "settingsSilentPhrase"
            target: lens
            property: "part"
            from: 0
            to: 1
            duration: 3400
        }
        Rectangle {
            anchors.fill: parent
            radius: 12
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Theme.hero }
                GradientStop { position: 1; color: Theme.accentWash(Theme.elevated, Theme.accent, .28, 1) }
            }
        }
        Loader {
            anchors.fill: parent
            active: lens.canPlay && sample.running
            sourceComponent: SynesthesiaField {
                objectName: "bloomField-" + lens.style
                levels: sample.running ? Synesthesia.demoMeters(lens.part) : ({})
                presenting: lens.inView
                focused: !!lens.Window.window?.active
                playing: sample.running
                immersive: true
                subtle: root.settings.bloomIntensity === "subtle"
                reduced: !lens.canPlay
                lite: root.settings.liteMode === true
                lava: lens.style === "lava"
                rorschach: lens.style === "rorschach"
                entryKey: "settings-sample"
                coverPath: ""
            }
        }
        Rectangle {
            anchors.fill: parent
            radius: 12
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Theme.bg }
                GradientStop { position: .4; color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, .7) }
                GradientStop { position: .86; color: "transparent" }
            }
            border.color: Theme.glassBorder
        }
        // A still signature keeps each mode identifiable when the song is
        // paused. Paint only on a mode, palette or size change. The renderer
        // above, not this engraving, is responsible for the live audition.
        Canvas {
            id: engraving
            readonly property string style: lens.style
            readonly property bool light: Theme.light
            readonly property color tint: root.pigment
            readonly property bool bold: root.strong
            objectName: "settingsEngraving"
            anchors.right: parent.right
            anchors.rightMargin: Math.min(18, lens.width * .026)
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(1, Math.min(lens.height, lens.width * .43))
            height: width
            opacity: sample.running ? .16 : .94
            scale: sample.running ? 1.13 : 1
            Behavior on opacity { NumberAnimation { duration: root.motion ? 260 : 0 } }
            Behavior on scale { NumberAnimation { duration: root.motion ? 350 : 0; easing.type: Easing.OutCubic } }
            onLightChanged: requestPaint()
            onBoldChanged: requestPaint()
            onTintChanged: requestPaint()
            onStyleChanged: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
                if (width < 2 || height < 2) return;
                ctx.translate(width / 2, height / 2);
                ctx.scale(width / 180, height / 180);
                const ink = ctx.createLinearGradient(-64, -55, 61, 80);
                ink.addColorStop(0, bold ? Theme.text : light ? Theme.accentWash(Theme.warning, Theme.text, 0.35, 1) : Theme.accentWash(Theme.warning, Theme.text, 0.55, 1));
                ink.addColorStop(.38, tint);
                ink.addColorStop(.69, bold ? Theme.text : Theme.bloomMidColor);
                ink.addColorStop(1, bold ? Theme.text : Theme.accentWash(Theme.success, Theme.bloomHighColor, 0.45, 1));
                ctx.strokeStyle = ink;
                ctx.lineWidth = bold ? 1.9 : 1.14;
                const count = bold ? 10 : 21;
                for (let ring = 0; ring < count; ring++) {
                    const f = ring / (count - 1);
                    ctx.globalAlpha = .5 + .45 * Math.sin(Math.PI * f);
                    ctx.beginPath();
                    if (style === "lava") {
                        const q = 1 - f;
                        ctx.moveTo(-51 + 28 * f, 65);
                        ctx.bezierCurveTo(-104 + 69 * f, -25, 37 - 35 * f, 56 - f * 71, -31 + f * 19, -68);
                        ctx.bezierCurveTo(35 - 27 * f, -42 + 31 * f, 45 - 41 * f, -14, 23 - f * 16, 22);
                        ctx.bezierCurveTo(-10 - 50 * q, 104 - 73 * f, 90 - f * 45, 78, 55 - 29 * f, -46);
                    } else if (style === "rorschach") {
                        for (const sign of [-1, 1]) {
                            const x = n => sign * n;
                            ctx.moveTo(x(2), -55 + 45 * f);
                            ctx.bezierCurveTo(x(17), -6, x(37), -92, x(72 - f * 50), -52);
                            ctx.bezierCurveTo(x(92 - f * 31), -7, x(17), -18, x(34 - f * 21), 2);
                            ctx.bezierCurveTo(x(93 - 66 * f), 40, x(26), 68, x(29 - 22 * f), 31);
                            ctx.bezierCurveTo(x(0), 15, x(14), 66 - f * 18, x(2), 62 - f * 50);
                        }
                    } else {
                        for (let i = 0; i <= 112; i++) {
                            const a = Math.PI * 2 * i / 112;
                            const r = 16 + 57 * f + (Math.sin(3 * a + 5 * f) * 9
                                      + Math.cos(6 * a - 6 * f) * 4) * Math.sin(f * Math.PI);
                            const x = r * Math.cos(a);
                            const y = r * Math.sin(a) + 5 * Math.sin(4 * a);
                            if (i) ctx.lineTo(x, y); else ctx.moveTo(x, y);
                        }
                        ctx.closePath();
                    }
                    ctx.stroke();
                }
            }
        }
        Column {
            x: 20
            width: Math.max(1, parent.width - engraving.width - 34)
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            Text {
                text: lens.label
                color: Theme.text
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: lens.width > 420 ? 29 : lens.width < 352 ? 21 : 25
                transform: Translate { y: 2 * (sample.running ? Math.sin(lens.part * 2 * Math.PI) : 0) }
            }
            Text {
                width: parent.width
                text: root.settings.bloomIntensity === "off" ? qsTr("Efectos apagados")
                    : root.settings.liteMode ? qsTr("En pausa en modo Lite")
                    : lens.meaning
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }
            Row {
                spacing: 2
                visible: lens.canPlay
                IconButton {
                    id: playSample
                    objectName: "settingsPlayPreview"
                    icon: sample.running ? "pause" : "play"
                    buttonSize: 32
                    iconSize: 15
                    tooltip: sample.running ? qsTr("Detener muestra") : qsTr("Probar sin sonido")
                    circular: true
                    baseColor: root.pigment
                    onClicked: {
                        if (sample.running) sample.stop();
                        else sample.restart();
                    }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: playSample.tooltip
                    color: root.pigment
                    font.family: Theme.font
                    font.pixelSize: 12
                    font.weight: 600
                    TapHandler { onTapped: playSample.triggerAction() }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                }
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width * lens.part
            height: 1.5
            visible: sample.running
            color: root.pigment
        }
    }

    component BloomCard: Control {
        id: bloomCard
        required property string mode
        required property string label
        property Lens lens: null
        readonly property bool selected: (root.settings.bloomStyle || "bokeh") === mode
        readonly property string meaning: mode === "lava" ? qsTr("Peso del bajo")
                                                : mode === "rorschach" ? qsTr("Ancho estéreo") : qsTr("Pulso y frase")
        objectName: "bloomStyle-" + mode
        activeFocusOnTab: true
        Accessible.role: Accessible.RadioButton
        Accessible.name: label
        Accessible.description: meaning + (lens?.canPlay ? qsTr(". Hay una muestra sin sonido.") : "")
        Accessible.checkable: true
        Accessible.checked: selected
        Accessible.onPressAction: choose()
        height: 38
        padding: 0
        background: Rectangle {
            radius: 9
            color: bloomCard.selected ? Theme.accentSoft : bloomHover.hovered ? Theme.hover : "transparent"
            border.width: bloomCard.visualFocus ? 2 : 0
            border.color: Theme.focusRing
            Behavior on color { ColorAnimation { duration: root.motion ? 150 : 0 } }
        }
        ButtonGesture { id: bloomScore; hovered: bloomHover.hovered; held: tap.pressed }
        contentItem: Row {
            spacing: 5
            leftPadding: Math.max(0, (width - caption.implicitWidth - (check.visible ? 18 : 0)) / 2)
            AppIcon {
                id: check
                visible: bloomCard.selected && bloomCard.width >= 98
                width: 13; height: 13
                anchors.verticalCenter: parent.verticalCenter
                name: "check"
                color: root.pigment
                gesture: bloomScore
            }
            Text {
                id: caption
                anchors.verticalCenter: parent.verticalCenter
                text: bloomCard.label
                color: bloomCard.selected || bloomHover.hovered ? Theme.text : Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: bloomCard.selected ? 650 : 500
                scale: 1 + .04 * bloomScore.approach - .08 * bloomScore.press
            }
        }
        function choose() {
            bloomScore.activate();
            root.save("bloomStyle", mode);
            lens?.rehearse(bloomCard);
        }
        onActiveFocusChanged: {
            if (activeFocus) lens?.rehearse(bloomCard);
            else if (!bloomHover.hovered) lens?.release(bloomCard);
        }
        HoverHandler {
            id: bloomHover
            cursorShape: Qt.PointingHandCursor
            onHoveredChanged: {
                if (hovered) bloomCard.lens?.rehearse(bloomCard);
                else if (!bloomCard.activeFocus) bloomCard.lens?.release(bloomCard);
            }
        }
        TapHandler { id: tap; onTapped: bloomCard.choose() }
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

    component SectionTitle: Text {
        color: Theme.text
        font.family: Theme.display
        font.pixelSize: root.stacked ? 21 : 24
        font.weight: 680
        font.letterSpacing: -.4
    }

    // Labels keep their full measure even next to a long device name or
    // several actions. On narrow layouts the control moves below its text.
    component Preference: Item {
        id: preference
        required property string title
        property string subtitle: ""
        default property alias actions: controls.data
        readonly property bool below: controls.width > Math.max(120, width - 152)
        implicitHeight: 22 + (below ? copy.height + 8 + controls.height
                                   : Math.max(copy.height, controls.height))
        height: implicitHeight

        Column {
            id: copy
            width: Math.max(1, preference.width - (preference.below ? 0 : controls.width + 18))
            y: preference.below ? 11 : (preference.height - height) / 2
            spacing: 3
            Text {
                width: parent.width
                text: preference.title
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 14
                font.weight: Font.DemiBold
            }
            Text {
                width: parent.width
                text: preference.subtitle
                textFormat: Text.PlainText
                visible: text.length > 0
                wrapMode: Text.Wrap
                lineHeight: 1.32
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
            }
        }
        Item {
            id: controls
            width: childrenRect.width
            height: childrenRect.height
            x: preference.below ? 0 : preference.width - width
            y: preference.below ? copy.y + copy.height + 8 : (preference.height - height) / 2
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: Theme.glassBorder
            Accessible.ignored: true
        }
    }

    // A typographic readout, never a second set of counters or a network request.
    component SignalRoute: Item {
        id: route
        required property var stages
        width: parent.width
        height: 60
        Accessible.role: Accessible.Graphic
        Accessible.name: stages.map(s => s.label).join(" → ")
        Row {
            anchors.fill: parent
            Repeater {
                model: route.stages
                Item {
                    required property var modelData
                    required property int index
                    width: route.width / route.stages.length
                    height: route.height
                    Rectangle {
                        x: parent.width / 2
                        y: 13
                        width: parent.index === route.stages.length - 1 ? 0 : parent.width
                        height: 1
                        color: Theme.borderStrong
                    }
                    Rectangle {
                        id: routeDot
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 7
                        width: 13
                        height: 13
                        radius: 6.5
                        color: parent.modelData.active ? root.pigment : Theme.elevated
                        border.color: root.pigment
                        transform: Scale {
                            origin.x: routeDot.width / 2
                            origin.y: routeDot.height / 2
                            xScale: routeDot.parent.modelData.active ? 1.0 : 8 / 13
                            yScale: xScale
                            Behavior on xScale {
                                enabled: root.motion && route.visible
                                NumberAnimation { duration: 210; easing.type: Easing.OutBack }
                            }
                        }
                    }
                    Text {
                        y: 25
                        width: parent.width - 5
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        text: parent.modelData.label
                        color: parent.modelData.active ? Theme.text : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 11
                    }
                }
            }
        }
    }

    component LevelPair: Row {
        id: levels
        width: parent.width
        height: 42
        spacing: 16
        property real ambientLevel: 0
        Accessible.role: Accessible.Graphic
        Accessible.name: qsTr("Normal: %1 %. Ambiente: %2 %. Activo: %3.")
                         .arg(Math.round((root.settings.volume ?? 1) * 100))
                         .arg(Math.round(ambientLevel * 100))
                         .arg(root.settings.ambientMode ? qsTr("Ambiente") : qsTr("Normal"))
        Repeater {
            model: [
                { label: qsTr("Normal"), value: root.settings.volume ?? 1, active: !root.settings.ambientMode },
                { label: qsTr("Ambiente"), value: levels.ambientLevel, active: !!root.settings.ambientMode }
            ]
            Column {
                required property var modelData
                width: (levels.width - levels.spacing) / 2
                spacing: 7
                Text {
                    text: modelData.label + "  " + Math.round(modelData.value * 100) + " %"
                    color: modelData.active ? root.pigment : Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                }
                Rectangle {
                    width: parent.width
                    height: 4
                    radius: 2
                    color: Theme.borderStrong
                    Rectangle {
                        width: parent.width * Math.max(0, Math.min(1, modelData.value))
                        height: parent.height
                        radius: 2
                        color: modelData.active ? root.pigment : Theme.textSecondary
                        Behavior on color {
                            enabled: root.motion && levels.visible
                            ColorAnimation { duration: 210 }
                        }
                    }
                }
            }
        }
    }

    component Readout: Row {
        id: readout
        required property var entries
        width: parent.width
        spacing: 10
        Repeater {
            model: readout.entries
            Rectangle {
                required property var modelData
                width: Math.max(1, (readout.width - 2 * readout.spacing) / 3)
                height: metricCol.implicitHeight + 20
                radius: Theme.radiusMd
                color: Theme.glassInset
                border.width: 1
                border.color: Theme.glassInsetBorder
                Column {
                    id: metricCol
                    x: 12; y: 10
                    width: Math.max(1, parent.width - 24)
                    spacing: 2
                    Text {
                        width: parent.width
                        text: modelData.value
                        color: root.pigment
                        font.family: Theme.display
                        font.weight: Font.Bold
                        font.features: ({ "tnum": 1 })
                        font.pixelSize: readout.width < 340 ? 22 : 26
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: 14
                    }
                    Text {
                        width: parent.width
                        text: modelData.caption
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        font.weight: Font.Medium
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    component SectionHeader: Item {
        id: sectionHeading
        required property int destination
        required property int jump
        width: parent.width
        height: Math.max(30, heading.implicitHeight)
        SectionTitle {
            id: heading
            anchors.verticalCenter: parent.verticalCenter
            text: root.store.settingsSections[sectionHeading.destination]
        }
        GestureButton {
            id: jumpButton
            objectName: "settingsJump-" + sectionHeading.jump
            width: Math.max(0, Math.min(implicitWidth, parent.width - heading.width - 6))
            height: parent.height
            anchors.right: parent.right
            text: root.store.settingsSections[sectionHeading.jump]
            textCue: false
            padding: 6
            Accessible.name: qsTr("Ir a %1").arg(text)
            Keys.onShortcutOverride: event => {
                if (event.key === Qt.Key_Space && !event.modifiers) event.accepted = true;
            }
            background: Rectangle {
                color: jumpButton.hovered ? Theme.hover : "transparent"
                radius: 7
                border.color: jumpButton.visualFocus ? Theme.focusRing : "transparent"
            }
            contentItem: Row {
                spacing: 5
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: jumpButton.text
                    color: root.pigment
                    font.family: Theme.font
                    font.pixelSize: 12
                    font.weight: 550
                }
                AppIcon {
                    id: jumpGlyph
                    anchors.verticalCenter: parent.verticalCenter
                    width: 13; height: 13
                    visible: root.glyphFits(jumpGlyph)
                    name: "chevron-down"
                    rotation: sectionHeading.jump < sectionHeading.destination ? 180 : 0
                    gesture: jumpButton.gesture
                    color: root.pigment
                }
            }
            onClicked: {
                const next = sectionHeading.jump;
                const viaKeys = visualFocus;
                if (root.store.settingsTab === next) root.requestDestinationReveal();
                else root.store.settingsTab = next;
                if (viaKeys) Qt.callLater(function () {
                    const panel = panels.children[next]?.item;
                    if (panel?.visible) panel.forceActiveFocus(Qt.TabFocusReason);
                });
            }
        }
    }

    component Section: Column {
        required property int destination
        property real endPadding: 40
        objectName: "settingsPanel-" + destination
        width: destination === 3 ? panels.width : root.columnWidth
        spacing: 15
        visible: root.activeGroup === root.groupForPanel[destination]
        Accessible.role: Accessible.Pane
        Accessible.name: root.store.settingsSections[destination]
    }

    // Construct only the currently selected settings group. Incubation lets
    // Qt yield between subtrees rather than building all nine sections on click.
    component LazyPanel: Loader {
        id: slot
        required property int destination
        width: destination === 3 ? panels.width : root.columnWidth
        height: item?.implicitHeight || 0
        property bool populated: false
        active: root.activeGroup === root.groupForPanel[destination] && (root.visible || populated)
        onActiveChanged: if (!active) populated = false
        asynchronous: true
        // Incubation can expose a partial item before its layout and hit targets are ready.
        visible: active && status === Loader.Ready
        enabled: visible
        onLoaded: {
            populated = true;
            if (root.waitingKeyboardTab && destination === root.store.settingsTab)
                Qt.callLater(root.finishPanelFocus, slot, destination);
            if (destination === root.store.settingsTab) root.scheduleDestinationReveal();
        }
    }

    function eqPresetLabel(key) {
        switch (key) {
        case "":
        case undefined:
        case null:
        case "Flat": return qsTr("Plano");
        case "Bass Boost": return qsTr("Más graves");
        case "Electronic": return qsTr("Electrónica");
        case "Acoustic": return qsTr("Acústica");
        case "Vocal": return qsTr("Voces");
        case "Custom":
        case "Personalizada": return qsTr("Personalizado");
        default: return String(key);
        }
    }

    Flickable {
        id: content
        objectName: "settingsContent"
        WheelFlow { view: content; pixelsPerLine: 40; onStepped: root.holdViewport() }
        onMovementStarted: root.holdViewport()
        x: root.inset
        y: rail.y + rail.height + 10
        visible: !root.finding
        width: Math.max(1, parent.width - 2 * x)
        height: Math.max(1, parent.height - y)
        clip: true
        // Qt's software Shape renderer can paint transformed glyph paths past
        // Flickable's clip at 1x. A software layer at 2x misplaces the viewport.
        layer.enabled: root.visible && GraphicsInfo.api === GraphicsInfo.Software
                       && Screen.devicePixelRatio <= 1
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: panels.y + panels.height
            + (panels.children[root.store.settingsTab]?.item?.endPadding ?? 40)
        onContentHeightChanged: root.scheduleDestinationReveal()
        onHeightChanged: root.scheduleDestinationReveal()
        ScrollBar.vertical: ScrollBar {
            policy: ScrollBar.AsNeeded
            onPressedChanged: if (pressed) root.holdViewport()
        }
        Text {
            x: 2
            y: 8
            visible: !root.settingsContentReady
            text: qsTr("Cargando ajustes…")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
        }

        Grid {
            id: panels
            y: 1
            width: content.width - 8
            columns: root.paired && root.activeGroup !== 0 ? 2 : 1
            columnSpacing: root.gutter
            rowSpacing: 25
            // A section above the selected one may settle after its Loader.
            onPositioningComplete: root.scheduleDestinationReveal()
            opacity: 1 - .18 * panelIn.remaining
            transform: Translate {
                x: 18 * root.groupDirection * panelIn.remaining
            }

            // ===== 0. Biblioteca =====
            LazyPanel {
                destination: 0
                sourceComponent: Section {
                destination: 0

                SectionTitle { text: qsTr("Biblioteca") }

                Card {
                    width: parent.width
                    heading: qsTr("Tu colección")
                    detail: root.store.trackCount > 0
                          ? qsTr("%1 de música · Los archivos se quedan en sus carpetas.").arg(root.store.formatHours(root.store.totalHours))
                          : qsTr("Añade una carpeta para empezar. Los archivos no se mueven ni se renombran.")

                    Readout {
                        objectName: "settingsCollectionCounts"
                        entries: [
                            { value: root.store.trackCount, caption: qsTr("Canciones") },
                            { value: root.store.albumCount, caption: qsTr("Álbumes") },
                            { value: root.store.artistCount, caption: qsTr("Artistas") }
                        ]
                    }

                    Flow {
                        width: parent.width
                        spacing: 8

                        ActionButton {
                            text: qsTr("Añadir carpeta")
                            icon: "plus"
                            primary: true
                            objectName: "settingsAddFolder"
                            enabled: !root.store.scanning
                            onClicked: root.store.requestMusicFolder()
                        }
                        ActionButton {
                            objectName: "settingsScanChanges"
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
                    }

                    Preference {
                        id: autoWatch
                        objectName: "settingsLibraryWatchPreference"
                        width: parent.width
                        title: qsTr("Detectar cambios automáticamente")
                        subtitle: [
                            qsTr("Actualiza la biblioteca solo cuando cambian archivos en carpetas compatibles. Escanear cambios sigue disponible."),
                            root.libraryWatchSummary(root.libraryWatch), root.libraryWatchError
                        ].filter(Boolean).join("\n")

                        ToggleSwitch {
                            id: autoWatchToggle
                            objectName: "settingsLibraryWatch"
                            label: autoWatch.title
                            Accessible.description: autoWatch.subtitle
                            checked: root.libraryWatch.preferred === true
                            enabled: root.libraryWatch.preferred === true
                                ? (root.libraryWatch.available === true || Qt.platform.os === "windows")
                                : root.libraryWatch.available === true && root.libraryWatch.support === "available"
                            onToggled: value => {
                                root.saveLibraryWatch(value);
                                autoWatchToggle.checked = Qt.binding(() => root.libraryWatch.preferred === true);
                            }
                        }
                    }

                    JobProgress {
                        width: parent.width
                        store: root.store
                        job: root.store.scanning ? root.store.scanJob : null
                        fallbackLabel: qsTr("Escaneo de la biblioteca")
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

                    Repeater {
                        model: root.store.folders

                        Preference {
                            required property var modelData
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
                }

                Preference {
                    width: parent.width
                    title: qsTr("Música en línea")
                    subtitle: qsTr("Explora catálogos aunque tu biblioteca local esté vacía.")
                    ActionButton {
                        objectName: "settingsLibraryPlugins"
                        text: qsTr("Abrir Plugins")
                        icon: "chevron-right"
                        small: true
                        onClicked: root.store.go("sources")
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Análisis de audio")
                    detail: qsTr("Detecta el estado de ánimo y busca canciones similares. El escaneo por sí solo no analiza el audio.")

                    Preference {
                        width: parent.width
                        title: qsTr("Analizar pistas automáticamente")
                        subtitle: qsTr("Al terminar cada escaneo. Si lo desactivas, puedes iniciar el análisis aquí.")
                        ToggleSwitch {
                            objectName: "settingsAutoAnalyzeLibrary"
                            Accessible.name: qsTr("Analizar pistas automáticamente")
                            checked: root.store.settings.autoAnalyzeLibrary === true
                            onToggled: function (value) { root.store.setSetting("autoAnalyzeLibrary", value); }
                        }
                    }

                    Flow {
                        width: parent.width
                        spacing: 8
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

                    JobProgress {
                        width: parent.width
                        store: root.store
                        job: root.store.analysisJob
                        fallbackLabel: qsTr("Análisis de audio · Mood y similares")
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
                            text: qsTr("Descargar y analizar")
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
                                running: root.motion && root.visible && root.activeGroup === 2
                                         && root.Window.window?.active === true
                                         && root.store.installingMood && !root.store.moodJob
                                loops: Animation.Infinite
                                NumberAnimation { from: 0; to: parent.width * 0.68; duration: 1100; easing.type: Easing.InOutQuad }
                                NumberAnimation { from: parent.width * 0.68; to: 0; duration: 1100; easing.type: Easing.InOutQuad }
                            }
                        }
                    }
                }
            }
            }

            // ===== 1. Audio y EQ =====
            LazyPanel {
                destination: 1
                sourceComponent: Section {
                    destination: 1

                    SectionHeader { destination: 1; jump: 2 }

                    Card {
                        width: parent.width
                        heading: qsTr("Salida de audio")
                        detail: qsTr("Si falta el dispositivo elegido, se usará la salida predeterminada.")

                        Preference {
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
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }

                    Card {
                        width: parent.width
                        heading: qsTr("ReplayGain")
                        detail: qsTr("Iguala el volumen según las etiquetas de cada pista o álbum.");

                        Flow {
                            width: parent.width
                            spacing: 5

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

                    Card {
                        width: parent.width
                        heading: qsTr("Ecualizador")
                        detail: qsTr("Diez bandas a mano. Abre el editor para los filtros paramétricos y el compresor.")

                        Preference {
                            width: parent.width
                            title: qsTr("Ecualizador maestro")
                            subtitle: qsTr("Los ajustes por canción tienen prioridad.")

                            ToggleSwitch {
                                label: qsTr("Ecualizador maestro")
                                checked: root.eq.enabled === true
                                onToggled: function (value) { root.saveEq("enabled", value); }
                            }
                        }

                        Preference {
                            width: parent.width
                            title: qsTr("Loudness ISO 226")
                            subtitle: qsTr("Compensa la percepción de graves y agudos según el volumen.")

                            ToggleSwitch {
                                label: qsTr("Loudness ISO 226")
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
                                width: Math.min(implicitWidth, parent.width)
                                elide: Text.ElideRight
                                text: (root.eq.autoEq && root.eq.autoEq.name)
                                      ? (qsTr("AutoEQ: ") + root.eq.autoEq.name)
                                      : qsTr("AutoEQ: sin perfil")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                            }
                        }

                        EqPreview {
                            objectName: "settingsProfilePlot"
                            width: parent.width
                            bands: root.eq.bands || []
                            applied: root.eq.enabled === true
                            preset: root.eqPresetLabel(root.eq.preset)
                            motion: root.motion
                            playing: root.store.playing
                            liteMode: root.store.settings?.liteMode === true
                            meters: root.store.meters
                        }
                    }
                }
            }

            // ===== 2. Reproducción =====
            LazyPanel {
                destination: 2
                sourceComponent: Section {
                destination: 2

                SectionTitle { text: qsTr("Reproducción") }

                Card {
                    width: parent.width
                    id: transitions
                    property bool previewOpen: false
                    onVisibleChanged: if (!visible) previewOpen = false
                    heading: qsTr("Transiciones")
                    detail: qsTr("Elige si las pistas se funden o se encadenan sin pausas.")

                    Preference {
                        width: parent.width
                        title: qsTr("Fundido entre pistas")
                        subtitle: fade.valueText

                        Item {
                            width: 162
                            height: 34

                            AudioSettingSlider {
                                id: fade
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

                    Preference {
                        width: parent.width
                        title: qsTr("Reproducción sin pausas")
                        subtitle: qsTr("Une las pistas de un mismo álbum.")

                        ToggleSwitch {
                            label: qsTr("Reproducción sin pausas")
                            checked: root.settings.gaplessPlayback === true
                            onToggled: function (value) { root.save("gaplessPlayback", value); }
                        }
                    }
                    ActionButton {
                        objectName: "settingsTransitionPreview"
                        text: transitions.previewOpen ? qsTr("Ocultar muestra") : qsTr("Ver muestra de la transición")
                        icon: "chevron-down"
                        small: true
                        onClicked: transitions.previewOpen = !transitions.previewOpen
                    }
                    Loader {
                        width: parent.width
                        height: active ? 156 : 0
                        visible: active
                        active: transitions.previewOpen && root.visible && root.activeGroup === 1
                        sourceComponent: OnboardingScene {
                            objectName: "settingsConvergence"
                            chapter: 3
                            strong: root.strong
                            tracks: 0; albums: 0; artists: 0
                            settings: ({ gaplessPlayback: root.settings.gaplessPlayback,
                                         crossfadeSeconds: Math.round(fade.value),
                                         reducedMotion: root.settings.reducedMotion, liteMode: root.settings.liteMode })
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Modo ambiente")
                    detail: qsTr("Baja el volumen temporalmente sin perder tu nivel habitual.")

                    Preference {
                        width: parent.width
                        title: qsTr("Activar modo ambiente")
                        subtitle: qsTr("Mientras esté activo, cambia su nivel aquí. La barra de reproducción solo muestra el volumen.")

                        ToggleSwitch {
                            label: qsTr("Activar modo ambiente")
                            checked: root.settings.ambientMode === true
                            onToggled: function (value) {
                                root.store.setAmbientMode(value);
                                root.store.showToast(value ? qsTr("Modo ambiente activado.")
                                                           : qsTr("Volumen normal restaurado."));
                            }
                        }
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Nivel ambiente")
                        subtitle: ambient.valueText

                        Item {
                            width: 162
                            height: 34

                            AudioSettingSlider {
                                id: ambient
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
                    LevelPair {
                        objectName: "settingsLevelPair"
                        ambientLevel: ambient.value
                    }

                }

                Card {
                    width: parent.width
                    heading: qsTr("Controles de la barra")
                    detail: qsTr("Elige qué aparece abajo. Los atajos siguen funcionando.")

                    Grid {
                        width: parent.width
                        columns: width > 350 ? 2 : 1
                        columnSpacing: 12
                        rowSpacing: 4
                        Repeater {
                            model: root.controls
                            GestureButton {
                                id: controlChoice
                                required property var modelData
                                readonly property bool shown: root.store.hasControl(modelData.id)
                                width: (parent.width - (parent.columns - 1) * parent.columnSpacing) / parent.columns
                                height: 37
                                padding: 0
                                text: modelData.label
                                textCue: false
                                Accessible.name: text
                                Accessible.role: Accessible.CheckBox
                                Accessible.checkable: true
                                Accessible.checked: shown
                                objectName: "settingsControl-" + modelData.id
                                onClicked: root.store.setControlEnabled(modelData.id, !shown)
                                Keys.onShortcutOverride: event => {
                                    if (event.key === Qt.Key_Space && !event.modifiers) event.accepted = true;
                                }
                                background: Rectangle {
                                    radius: 8
                                    color: controlChoice.hovered ? Theme.hover : "transparent"
                                    border.color: controlChoice.visualFocus ? Theme.focusRing : "transparent"
                                }
                                contentItem: Item {
                                    AppIcon {
                                        id: dockGlyph
                                        x: 6
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 16; height: 16
                                        visible: root.glyphFits(dockGlyph)
                                        name: root.controlIcon(controlChoice.modelData.id)
                                        gesture: controlChoice.gesture
                                        color: controlChoice.shown ? root.pigment : Theme.textSecondary
                                    }
                                    Text {
                                        x: 30
                                        width: parent.width - 54
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: controlChoice.text
                                        color: controlChoice.shown ? Theme.text : Theme.textSecondary
                                        font.family: Theme.font
                                        font.pixelSize: 13
                                        elide: Text.ElideRight
                                    }
                                    AppIcon {
                                        id: checkGlyph
                                        anchors.verticalCenter: parent.verticalCenter
                                        anchors.right: parent.right
                                        anchors.rightMargin: 6
                                        width: 14; height: 14
                                        visible: root.glyphFits(checkGlyph)
                                        name: "check"
                                        color: root.pigment
                                        opacity: controlChoice.shown ? 1 : 0
                                        scale: controlChoice.shown ? 1 : .55
                                        Behavior on opacity { NumberAnimation { duration: root.motion ? 130 : 0 } }
                                        Behavior on scale { NumberAnimation { duration: root.motion ? 190 : 0; easing.type: Easing.OutBack } }
                                    }
                                }
                            }
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Ventana")

                    Preference {
                        width: parent.width
                        title: qsTr("Reproductor flotante")
                        subtitle: qsTr("Sigue la pista actual sin abrir la ventana principal.")

                        ToggleSwitch {
                            objectName: "settingsFloatingPlayer"
                            label: qsTr("Reproductor flotante")
                            checked: root.settings.floatingPlayerEnabled === true
                            onToggled: function (value) {
                                root.save("floatingPlayerEnabled", value);
                                root.store.floatingOpen = value;
                            }
                        }
                    }
                }
            }
            }

            // ===== 3. Apariencia =====
            LazyPanel {
                destination: 3
                sourceComponent: Section {
                    destination: 3
                    // Let the jump align the second heading with the viewport,
                    // even when all motion controls are shorter than one screen.
                    endPadding: root.paired ? 40 : Math.max(40, content.height - movement.height + 2)

                    Flow {
                        width: parent.width
                        spacing: root.paired ? root.gutter : 24

                        SettingsColors {
                            id: colorSection
                            objectName: "settingsThemeSection"
                            width: root.columnWidth
                            store: root.store
                            glyphFits: item => root.glyphFits(item)
                            compact: !root.paired
                            stacked: width < 376
                            onMotionRequested: {
                                root.showAppearanceBlock(movement, true);
                                backToTheme.forceActiveFocus(Qt.TabFocusReason);
                            }
                        }

                        Column {
                            id: movement
                            objectName: "settingsMotionSection"
                            width: root.columnWidth
                            spacing: 10
                            property bool previewOpen: false
                            onVisibleChanged: if (!visible) previewOpen = false

                            Item {
                                width: parent.width
                                height: Math.max(32, motionTitle.implicitHeight)
                                SectionTitle {
                                    id: motionTitle
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr("Luz y movimiento")
                                }
                                ActionButton {
                                    id: backToTheme
                                    objectName: "settingsJumpTheme"
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: !root.paired
                                    text: qsTr("Volver a Tema y color")
                                    small: true
                                    onClicked: {
                                        root.showAppearanceBlock(colorSection, true);
                                        colorSection.focusMotionLink();
                                    }
                                }
                            }
                            Row {
                                id: styleRow
                                width: parent.width
                                spacing: 5

                                Repeater {
                                    model: [
                                        { mode: "bokeh", label: qsTr("Sinestesia") },
                                        { mode: "lava", label: qsTr("Lava") },
                                        { mode: "rorschach", label: qsTr("Rorschach") }
                                    ]
                                    BloomCard {
                                        lens: preview.item
                                        width: (styleRow.width - 2 * styleRow.spacing) / 3
                                    }
                                }
                            }

                            Preference {
                                width: parent.width
                                title: qsTr("Intensidad")
                                Row {
                                    spacing: 4
                                    Repeater {
                                        model: [
                                            { id: "off", label: qsTr("Apagado") },
                                            { id: "subtle", label: qsTr("Sutil") },
                                            { id: "intense", label: qsTr("Intenso") }
                                        ]
                                        ActionButton {
                                            objectName: "settingsIntensity-" + modelData.id
                                            text: modelData.label
                                            primary: (root.settings.bloomIntensity || "intense") === modelData.id
                                            Accessible.role: Accessible.RadioButton
                                            Accessible.checkable: true
                                            Accessible.checked: primary
                                            small: true
                                            onClicked: root.save("bloomIntensity", modelData.id)
                                        }
                                    }
                                }
                            }

                            Preference {
                                width: parent.width
                                title: qsTr("Modo Lite")
                                subtitle: qsTr("Reduce la carga gráfica y desactiva los efectos.")
                                ToggleSwitch {
                                    objectName: "settingsLiteMode"
                                    label: qsTr("Modo Lite")
                                    checked: root.settings.liteMode === true
                                    onToggled: value => root.save("liteMode", value)
                                }
                            }

                            Preference {
                                width: parent.width
                                title: qsTr("Movimiento reducido")
                                subtitle: qsTr("Conserva el color sin las animaciones.")
                                ToggleSwitch {
                                    objectName: "settingsReducedMotion"
                                    label: qsTr("Movimiento reducido")
                                    checked: root.settings.reducedMotion === true
                                    onToggled: value => root.save("reducedMotion", value)
                                }
                            }

                            ActionButton {
                                objectName: "settingsShowAppearancePreview"
                                visible: !root.paired
                                small: true
                                text: movement.previewOpen ? qsTr("Ocultar vista previa") : qsTr("Ver vista previa")
                                onClicked: movement.previewOpen = !movement.previewOpen
                            }
                            Loader {
                                id: preview
                                width: parent.width
                                height: item?.implicitHeight || 0
                                visible: status === Loader.Ready
                                active: root.visible && (root.paired || movement.previewOpen)
                                sourceComponent: Lens { width: preview.width }
                                onLoaded: if (!root.paired) Qt.callLater(() => {
                                    if (active && item) root.showAppearanceBlock(item, false);
                                })
                            }
                        }
                    }
                }
            }

            // ===== 4. Letras =====
            LazyPanel {
                destination: 4
                sourceComponent: Section {
                destination: 4

                SectionTitle { text: qsTr("Letras") }

                Card {
                    width: parent.width
                    heading: qsTr("Fuentes")
                    detail: qsTr("Primero se leen los archivos LRC y TTML y la letra incrustada en la pista.")

                    Preference {
                        width: parent.width
                        title: qsTr("Buscar letras en línea")
                        subtitle: qsTr("Consulta LRCLIB si falta una letra sincronizada. No cambia las letras que ofrece cada fuente.")

                        ToggleSwitch {
                            objectName: "settingsLyricsLookup"
                            label: qsTr("Buscar letras en línea")
                            checked: root.settings.downloadLyricsOnline === true
                            enabled: root.store.internetEnabled !== false
                            onToggled: function (value) { root.save("downloadLyricsOnline", value); }
                        }
                    }

                    ActionButton {
                        objectName: "settingsLyricsInternet"
                        visible: !root.store.internetEnabled
                        text: qsTr("Revisar acceso a Internet")
                        icon: "settings"
                        small: true
                        onClicked: root.store.openInternetSettings()
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Guardar junto al audio")
                        subtitle: qsTr("Escribe un .lrc al lado del archivo cuando la carpeta es escribible.")

                        ToggleSwitch {
                            label: qsTr("Guardar junto al audio")
                            checked: root.settings.saveLyricsToLrc === true
                            onToggled: function (value) { root.save("saveLyricsToLrc", value); }
                        }
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Heurística karaoke")
                        subtitle: qsTr("Estima el avance por palabra cuando solo hay tiempos de línea.")

                        ToggleSwitch {
                            label: qsTr("Heurística karaoke")
                            checked: root.settings.karaokeHeuristic !== false
                            onToggled: function (value) { root.save("karaokeHeuristic", value); }
                        }
                    }

                    LyricsSyncPreview {
                        width: parent.width
                        heuristic: root.settings.karaokeHeuristic !== false
                        id: lyricsSample
                        motion: false
                        readonly property bool canPlay: root.motion && visible && root.Window.window?.active === true
                        onCanPlayChanged: if (!canPlay) lyricPhrase.stop()
                        HoverHandler { onHoveredChanged: if (hovered && lyricsSample.canPlay) lyricPhrase.restart() }
                        NumberAnimation {
                            id: lyricPhrase
                            target: lyricsSample
                            property: "beat"
                            from: 0; to: 1; duration: 4200
                        }
                        liteMode: root.settings.liteMode === true
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Sincronización local")
                    detail: {
                        const status = root.store.localAlignStatus || ({});
                        if (status.supported !== true) return qsTr("El motor de letras local solo está disponible en Windows por ahora.");
                        if (root.store.localAlignBusy || root.store.localAlignPreparing) {
                            if (status.state === "extracting") return qsTr("Descomprimiendo el motor…");
                            if (status.state === "downloading") return status.totalBytes > 0
                                    ? qsTr("Descargando el motor… %1 %").arg(Math.round(root.store.localAlignProgress * 100))
                                    : qsTr("Descargando el motor…");
                            return qsTr("Preparando el motor de letras…");
                        }
                        if (root.store.localAlignActionError) return root.store.localAlignActionError;
                        if (status.state === "error") return status.error || qsTr("La instalación del motor falló.");
                        return status.ready === true
                                ? qsTr("Motor instalado y listo.")
                                : qsTr("Elige un motor para descargarlo en este equipo.");
                    }

                    Flow {
                        width: parent.width
                        spacing: 5

                        Repeater {
                            model: [
                                { id: "lite", label: qsTr("Lite") },
                                { id: "basic", label: qsTr("Turbo") },
                                { id: "medium", label: qsTr("Studio") },
                                { id: "auto", label: qsTr("Smart") }
                            ]

                            ActionButton {
                                text: modelData.label
                                objectName: "settingsPlan-" + modelData.id
                                primary: (root.settings.localSyncPlan || "lite") === modelData.id
                                small: true
                                enabled: !(modelData.id === "medium"
                                           && (root.store.localAlignStatus || ({})).mediumSupported !== true)
                                onClicked: root.save("localSyncPlan", modelData.id)
                            }
                        }
                    }

                    Text {
                        objectName: "settingsPlanDetail"
                        width: parent.width
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                        text: {
                            switch (root.settings.localSyncPlan) {
                            case "basic": return qsTr("Turbo transcribe la voz con Whisper y luego ajusta los tiempos.");
                            case "medium": return qsTr("Studio usa Whisper large-v3. Requiere más memoria que Turbo.");
                            case "auto": return qsTr("Smart usa Lite si hay letra y recurre a Whisper si falta.");
                            default: return qsTr("Lite alinea una letra existente con wav2vec2. No transcribe la voz.");
                            }
                        }
                    }

                    SignalRoute {
                        objectName: "settingsLyricRoute"
                        readonly property string plan: root.settings.localSyncPlan || "lite"
                        stages: [
                            { label: qsTr("Audio"), active: true },
                            { label: plan === "lite"
                                     ? qsTr("Letra existente")
                                     : plan === "auto"
                                       ? qsTr("Letra o Whisper") : qsTr("Transcribir"),
                              active: plan !== "lite" },
                            { label: qsTr("Alinear"), active: true },
                            { label: qsTr("Por palabra"), active: true }
                        ]
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Reparar tiempos")
                        subtitle: qsTr("Corrige desfases y huecos de las letras alineadas.")

                        ToggleSwitch {
                            label: qsTr("Reparar tiempos")
                            checked: root.settings.localLyricsRepair !== false
                            onToggled: function (value) { root.save("localLyricsRepair", value); }
                        }
                    }

                    Flow {
                        width: parent.width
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
                        text: !root.store.currentTrack ? qsTr("Elige una pista para ver su sincronización.")
                             : root.store.lyricsAlignmentStatus || root.store.lyricsError
                              || (root.store.lyricsLoading ? qsTr("Cargando letra…")
                                                          : (root.store.hasSyncedLyrics ? qsTr("Letra sincronizada disponible.")
                                                                                        : qsTr("Sin letra sincronizada para la pista actual.")))
                        textFormat: Text.PlainText
                        color: root.store.lyricsAlignmentState === "failed"
                               || (!root.store.lyricsAlignmentStatus && root.store.lyricsError) ? Theme.danger : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }
            }
            }

            // ===== 5. Sincronización =====
            LazyPanel {
                destination: 5
                sourceComponent: Section {
                    destination: 5

                    SectionHeader { destination: 5; jump: 7 }

                    Loader {
                        width: parent.width
                        active: root.store.jamLabAvailable === true
                        visible: active
                        sourceComponent: Card {
                            width: parent.width
                            heading: qsTr("Sala compartida · laboratorio")
                            detail: qsTr("Modera las propuestas antes de añadirlas a tu cola.")
                            JamHostLab { width: parent.width; store: root.store }
                        }
                    }

                    Card {
                        id: connectDeviceCard
                        property bool advancedOpen: false
                        width: parent.width
                        heading: qsTr("Conectar otro dispositivo")
                        detail: root.sync.running
                                ? qsTr("Listo para vincular. Abre Ciacco en tu móvil y escanea el código QR.")
                                : qsTr("Escucha y controla tu biblioteca desde tu móvil o tablet en la misma red Wi-Fi.")

                        Column {
                            width: parent.width
                            spacing: 6
                            Text {
                                width: parent.width
                                text: root.sync.running
                                    ? qsTr("● Conectividad activa · %1 pistas disponibles").arg(root.sync.trackCount || 0)
                                    : qsTr("1. Pulsa «Activar conexión»   ·   2. Muestra el código QR   ·   3. Escanéalo con tu móvil")
                                color: root.sync.running ? Theme.success : Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                font.weight: root.sync.running ? Font.DemiBold : Font.Normal
                                wrapMode: Text.WordWrap
                            }
                        }

                        Flow {
                            width: parent.width
                            spacing: 8

                            ActionButton {
                                objectName: "settingsSyncServer"
                                text: root.sync.running ? qsTr("Desactivar conexión") : qsTr("Activar conexión")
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

                            ActionButton {
                                objectName: "settingsPairingDetails"
                                visible: root.sync.running === true || root.pairingToken.length > 0
                                text: root.pairingVisible ? qsTr("Ocultar QR y código")
                                      : (root.sync.running ? qsTr("Mostrar QR y código") : qsTr("Mostrar código"))
                                small: false
                                onClicked: root.pairingVisible = !root.pairingVisible
                            }

                            ActionButton {
                                text: connectDeviceCard.advancedOpen ? qsTr("Ocultar ajustes de red") : qsTr("Ajustes de red")
                                small: true
                                onClicked: connectDeviceCard.advancedOpen = !connectDeviceCard.advancedOpen
                            }
                        }

                        Column {
                            visible: connectDeviceCard.advancedOpen
                            width: parent.width
                            spacing: 10
                            topPadding: 6

                            Rectangle { width: parent.width; height: 1; color: Theme.glassBorder }

                            Flow {
                                width: parent.width
                                spacing: 8

                                Text {
                                    height: 30
                                    verticalAlignment: Text.AlignVCenter
                                    text: qsTr("Puerto local")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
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
                                        objectName: "settingsSyncPort"
                                        Accessible.name: qsTr("Puerto de sincronización")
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

                            Flow {
                                width: parent.width
                                spacing: 5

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
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 11
                                wrapMode: Text.WordWrap
                            }
                        }
                    }

                    Card {
                        width: parent.width
                        visible: root.pairingVisible || root.sync.running === true || root.pairingToken.length > 0
                        heading: qsTr("Código QR y credenciales")
                        detail: root.sync.running
                              ? qsTr("Escanea el QR con el móvil o copia los datos manualmente. Compártelos solo con tus dispositivos.")
                              : qsTr("Activa la conexión arriba para generar un QR nuevo.")

                        Flow {
                            width: parent.width
                            visible: root.pairingVisible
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
                                width: root.syncQr && parent.width >= 424 ? parent.width - 186 : parent.width

                                Text {
                                    text: qsTr("URL")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 10
                                    font.weight: 600
                                    font.letterSpacing: 0
                                }

                                Text {
                                    width: parent.width
                                    textFormat: Text.PlainText
                                    text: root.pairingVisible ? (root.sync.url || qsTr("Inicia el servidor para obtener la URL.")) : ""
                                    color: Theme.text
                                    font.family: Theme.mono
                                    font.pixelSize: 12
                                    wrapMode: Text.WrapAnywhere
                                }

                                Text {
                                    text: qsTr("Token")
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 10
                                    font.weight: 600
                                    font.letterSpacing: 0
                                }

                                Text {
                                    width: parent.width
                                    objectName: "settingsPairingToken"
                                    textFormat: Text.PlainText
                                    text: root.pairingVisible ? (root.pairingToken || qsTr("Se genera al iniciar el servidor.")) : ""
                                    color: Theme.text
                                    font.family: Theme.mono
                                    font.pixelSize: 12
                                    wrapMode: Text.WrapAnywhere
                                }
                            }
                        }

                        Flow {
                            width: parent.width
                            spacing: 6
                            visible: root.sync.running === true || root.pairingToken.length > 0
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
                                enabled: root.pairingToken.length > 0
                                onClicked: root.copyText(root.pairingToken, qsTr("Token"))
                            }
                        }

                        Row {
                            spacing: 14
                            width: parent.width
                            visible: root.pairingVisible && root.syncWanQr.toString().length > 0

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
                                width: parent.width - 110
                                anchors.verticalCenter: parent.verticalCenter

                                Text {
                                    text: qsTr("Acceso remoto")
                                    color: Theme.text
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    font.weight: 600
                                }

                                Text {
                                    width: parent.width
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
                        detail: root.sync.running ? qsTr("El servidor está activo.") : qsTr("Sin conexión a otros dispositivos.")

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
                            color: Theme.textSecondary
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
            }

            // ===== 6. Integraciones =====
            LazyPanel {
                destination: 6
                sourceComponent: Section {
                destination: 6

                SectionHeader { destination: 6; jump: 8 }

                Card {
                    width: parent.width
                    heading: qsTr("Conexión de Ciacco")
                    detail: qsTr("Tu biblioteca, Studio y los modelos instalados funcionan sin Internet.")

                    Preference {
                        width: parent.width
                        title: qsTr("Acceso a Internet")
                        subtitle: qsTr("Activado por defecto. Si lo desactivas, Ciacco no consulta plugins, letras o artistas ni descarga modelos o actualizaciones. No afecta a tu música local ni a la red local.")

                        ToggleSwitch {
                            objectName: "settingsInternetEnabled"
                            label: qsTr("Acceso a Internet")
                            checked: root.settings.internetEnabled !== false
                            onToggled: value => root.save("internetEnabled", value)
                        }
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Plugins")
                    detail: qsTr("Revisa qué permisos solicita cada plugin antes de instalarlo. Gestiona los repositorios desde Plugins.")

                    Readout {
                        objectName: "settingsSourceCounts"
                        entries: [
                            { value: (root.store.plugins || []).length, caption: qsTr("Instalados") },
                            { value: (root.store.plugins || []).filter(p => p.enabled).length, caption: qsTr("Activos") },
                            { value: (root.settings.pluginRegistries || []).length, caption: qsTr("Repositorios") }
                        ]
                    }
                    SignalRoute {
                        objectName: "settingsLibraryReach"
                        stages: [
                            { label: qsTr("Tu biblioteca"), active: true },
                            { label: (root.store.plugins || []).some(p => p.enabled)
                                     ? qsTr("Plugins activos") : qsTr("Sin plugins activos"),
                              active: (root.store.plugins || []).some(p => p.enabled) }
                        ]
                    }
                    ActionButton {
                        objectName: "settingsOpenSources"
                        text: qsTr("Abrir Plugins")
                        icon: "radio"
                        primary: true
                        onClicked: root.store.go("sources")
                    }
                }

                Card {
                    width: parent.width
                    heading: qsTr("Discord Rich Presence")
                    detail: root.settings.enableDiscordRichPresence === true
                          ? qsTr("Se comparte tu actividad cuando Discord está disponible.")
                          : qsTr("No se comparte tu actividad. Elige qué mostrar antes de activarla.")

                    Preference {
                        width: parent.width
                        title: qsTr("Rich Presence")
                        subtitle: qsTr("Muestra la pista actual en el perfil de Discord.")

                        ToggleSwitch {
                            label: qsTr("Rich Presence")
                            checked: root.settings.enableDiscordRichPresence === true
                            onToggled: function (value) { root.save("enableDiscordRichPresence", value); }
                        }
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Portada")
                        subtitle: qsTr("Envía la carátula como imagen de actividad.")

                        ToggleSwitch {
                            label: qsTr("Portada")
                            checked: root.settings.discordShowCover !== false
                            onToggled: function (value) { root.save("discordShowCover", value); }
                        }
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Detalles técnicos")
                        subtitle: qsTr("Álbum, calidad y tiempos de escucha.")

                        ToggleSwitch {
                            label: qsTr("Detalles técnicos")
                            checked: root.settings.discordShowTechnical !== false
                            onToggled: function (value) { root.save("discordShowTechnical", value); }
                        }
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Botones")
                        subtitle: qsTr("Enlaces de reproducción y biblioteca cuando Discord los admite.")

                        ToggleSwitch {
                            label: qsTr("Botones")
                            checked: root.settings.discordShowButtons !== false
                            onToggled: function (value) { root.save("discordShowButtons", value); }
                        }
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Modo inactivo")
                        subtitle: qsTr("Mantiene la presencia cuando no hay pista sonando.")

                        ToggleSwitch {
                            label: qsTr("Modo inactivo")
                            checked: root.settings.discordIdlePresence === true
                            onToggled: function (value) { root.save("discordIdlePresence", value); }
                        }
                    }

                    Flow {
                        width: parent.width
                        spacing: 5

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
                    detail: qsTr("Consulta biografías, fotos y artistas similares en línea.")

                    Preference {
                        width: parent.width
                        title: qsTr("Descargar información")
                        subtitle: qsTr("Guarda biografías e imágenes en la caché local.")

                        ToggleSwitch {
                            label: qsTr("Descargar información")
                            checked: root.settings.downloadArtistInformation === true
                            onToggled: function (value) { root.save("downloadArtistInformation", value); }
                        }
                    }

                    Preference {
                        width: parent.width
                        title: qsTr("Frecuencia de actualización")
                        subtitle: qsTr("Cuándo buscar datos nuevos en línea.")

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

            }
            }

            // ===== 7. Actualizaciones =====
            LazyPanel {
                destination: 7
                sourceComponent: Section {
                    destination: 7

                    SectionHeader { destination: 7; jump: 5 }

                    Card {
                        width: parent.width
                        heading: qsTr("Canal de GitHub")
                        detail: qsTr("Consulta las versiones publicadas del proyecto. La instalación se hace desde Windows.")

                        Preference {
                            width: parent.width
                            title: qsTr("Buscar automáticamente")
                            subtitle: qsTr("Comprueba al arrancar sin bloquear la interfaz.")

                            ToggleSwitch {
                                label: qsTr("Buscar automáticamente")
                                checked: root.settings.autoCheckUpdates !== false
                                onToggled: function (value) { root.save("autoCheckUpdates", value); }
                            }
                        }

                        Flow {
                            width: parent.width
                            spacing: 8

                            ActionButton {
                                text: qsTr("Buscar actualizaciones")
                                icon: "download"
                                primary: true
                                enabled: root.settings.internetEnabled !== false
                                onClicked: root.store.checkForUpdates()
                            }

                            ActionButton {
                                text: qsTr("Ver versión")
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
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                            maximumLineCount: 6
                            elide: Text.ElideRight
                        }

                        Text {
                            width: parent.width
                            visible: root.update.canAutoInstall === false
                            text: qsTr("Descarga el instalador desde la página de la versión para actualizar Ciacco.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

            // ===== 8. Acerca de =====
            LazyPanel {
                destination: 8
                sourceComponent: Section {
                destination: 8

                SectionHeader { destination: 8; jump: 6 }

                Card {
                    width: parent.width
                    heading: qsTr("Ciacco")
                    detail: qsTr("Tu música, letras sincronizadas y plugins opcionales. Los ajustes de este equipo no se sincronizan con Android.")

                    Grid {
                        columns: 2
                        columnSpacing: 28
                        rowSpacing: 6

                        Text { text: qsTr("Versión"); color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: root.store.appVersion; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }

                        Text { text: qsTr("Core"); color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: root.store.coreVersion; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }

                        Text { text: qsTr("Qt"); color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: core.qtVersion; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }

                        Text { text: qsTr("Plataforma"); color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12 }
                        Text { text: Qt.platform.os; color: Theme.text; font.family: Theme.mono; font.pixelSize: 12 }
                    }

                    Flow {
                        width: parent.width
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

                    Flow {
                        width: parent.width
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
            }


        }
    }

    Flickable {
        id: searchResults
        objectName: "settingsSearchResults"
        anchors.fill: content
        visible: root.finding
        clip: true
        layer.enabled: root.visible && GraphicsInfo.api === GraphicsInfo.Software
                       && Screen.devicePixelRatio <= 1
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: resultList.height + 20
        ScrollBar.vertical: ScrollBar {}
        WheelFlow { view: searchResults; pixelsPerLine: 40 }

        Column {
            id: resultList
            width: Math.min(searchResults.width - 12, 740)
            spacing: 7

            SectionTitle {
                width: parent.width
                text: root.matches.length > 0 ? qsTr("Ir a una sección") : qsTr("No hay resultados")
            }
            Text {
                width: parent.width
                visible: !root.matches.length
                text: qsTr("Prueba con carpeta, ecualizador, permiso o actualización.")
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            Repeater {
                id: resultRows
                model: root.matches
                delegate: Button {
                    id: result
                    required property int index
                    required property var modelData
                    objectName: "settingsSearchResult-" + modelData.tab
                    width: resultList.width
                    height: Math.max(55, resultText.implicitHeight + 19)
                    activeFocusOnTab: true
                    hoverEnabled: true
                    Accessible.name: modelData.title
                    Accessible.description: modelData.group + ". " + modelData.hint
                    onClicked: root.openResult(modelData.tab)
                    Keys.onShortcutOverride: event => {
                        if (event.key === Qt.Key_Escape) event.accepted = true;
                    }
                    Keys.onUpPressed: event => {
                        if (result.index > 0) root.focusResult(result.index - 1);
                        else searchField.forceActiveFocus(Qt.TabFocusReason);
                        event.accepted = true;
                    }
                    Keys.onDownPressed: event => {
                        root.focusResult((result.index + 1) % root.matches.length);
                        event.accepted = true;
                    }
                    Keys.onEscapePressed: {
                        root.clearSearch();
                        searchField.forceActiveFocus(Qt.OtherFocusReason);
                    }
                    background: Rectangle {
                        radius: Theme.radiusMd
                        color: root.searchIndex === result.index || result.hovered ? Theme.glassCardHover : Theme.glassCard
                        border.width: result.visualFocus && root.strong ? 2 : 1
                        border.color: result.visualFocus ? Theme.focusRing : Theme.glassBorder
                    }
                    contentItem: Item {
                        Column {
                            id: resultText
                            x: 10
                            width: parent.width - 44
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 3
                            Text {
                                width: parent.width
                                text: result.modelData.title
                                    + (result.modelData.title === result.modelData.group ? "" : "  ·  " + result.modelData.group)
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 14
                                font.weight: 600
                                wrapMode: Text.Wrap
                            }
                            Text {
                                width: parent.width
                                text: result.modelData.hint
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.Wrap
                            }
                        }
                        AppIcon {
                            anchors.right: parent.right
                            anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            width: 15; height: 15
                            name: "chevron-right"
                            color: root.pigment
                        }
                    }
                }
            }
        }
    }

    // ----- Inline building blocks -----
    component Card: Rectangle {
        id: card
        property string heading: ""
        property string detail: ""
        default property alias content: body.data
        implicitHeight: cardColumn.implicitHeight + 34
        height: implicitHeight
        radius: Theme.radiusLg
        color: Theme.glassCard
        border.width: 1
        border.color: Theme.glassBorder

        Column {
            id: cardColumn
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: 16
            anchors.leftMargin: 18
            anchors.rightMargin: 18
            spacing: 10

            Text {
                visible: card.heading.length > 0
                width: parent.width
                wrapMode: Text.Wrap
                text: card.heading
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 16
                font.weight: Font.Bold
                font.letterSpacing: -0.2
            }

            Text {
                visible: card.detail.length > 0
                width: parent.width - 2
                textFormat: Text.PlainText
                text: card.detail
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
                lineHeight: 1.38
            }

            Column {
                id: body
                width: parent.width
                spacing: 10
            }
        }
    }

}
