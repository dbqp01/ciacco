import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs as Dialogs
import QtQuick.Window
import Ciacco.Desktop

Item {
    id: root

    required property var store
    property bool sheet: false
    property bool searchOpen: false
    property bool advancedOpen: false

    readonly property color muted: Theme.muted
    readonly property color vividAccent: Theme.vividAccent(Theme.accent, Theme.dark)

    readonly property bool compact: !sheet && ((root.Window.window?.height ?? 864) <= 680)
    implicitWidth: 640
    implicitHeight: Math.ceil(controls.implicitHeight + (sheet ? 35 : (compact ? 22 : 39)))
    Accessible.role: Accessible.Dialog
    Accessible.name: qsTr("Ecualizador")

    Rectangle {
        anchors.fill: parent
        radius: root.sheet ? 16 : 12
        bottomLeftRadius: root.sheet ? 0 : radius
        bottomRightRadius: root.sheet ? 0 : radius
        color: Theme.bg
        border.color: Theme.glassBorder

        Rectangle {
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: parent.radius
            anchors.rightMargin: parent.radius
            height: 1
            color: Theme.glassHighlightSoft
        }

        // Empty space belongs to the dialog, not to the dismissing backdrop.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onWheel: event => event.accepted = true
        }
    }

    // Keep file previews separate from asynchronous online search results.
    // Replacing a profile, closing the dialog or starting another selection
    // invalidates the old Apply action, even if the next read fails.
    property var filePreview: null
    property string fileError: ""
    readonly property string fileBasis: JSON.stringify([eq.preset, eq.autoEq, eq.autoEqEnabled])
    onFileBasisChanged: {
        if (filePreview && filePreview.basis !== fileBasis) {
            filePreview = null;
            fileError = qsTr("El perfil cambió. Vuelve a seleccionar el archivo.");
        }
    }

    function dismissFilePreview() {
        filePreview = null;
        fileError = "";
    }

    function previewFile(url) {
        dismissFilePreview();
        if (!visible) return false;
        searchOpen = false;
        const result = store.previewAutoEqFile(url);
        if (!result?.profile) {
            fileError = result?.error || qsTr("No se pudo leer el perfil AutoEQ.");
            return false;
        }
        filePreview = { profile: result.profile, basis: fileBasis };
        return true;
    }

    function applyFilePreview(selection) {
        if (!selection || selection !== filePreview || selection.basis !== fileBasis
                || !visible || importPicker.visible) return false;
        const next = cloneEq(currentEq);
        next.autoEq = cloneEq(selection.profile);
        next.autoEqEnabled = true;
        dismissFilePreview();
        if (!store.saveEqualizer(next)) {
            if (selection.basis === fileBasis) filePreview = selection;
            fileError = qsTr("No se pudo aplicar el perfil. Inténtalo de nuevo.");
            return false;
        }
        discardEdits();
        if (!eq.autoEqEnabled || eq.autoEq?.name !== next.autoEq.name
                || eq.enabled !== next.enabled || eq.autoEq.filters?.length !== next.autoEq.filters.length
                || Math.abs(eq.autoEq.preampDb - next.autoEq.preampDb) > 0.000001) {
            fileError = qsTr("No se pudo confirmar el perfil aplicado.");
            return false;
        }
        store.showToast(eq.enabled ? qsTr("Perfil AutoEQ aplicado.")
                                   : qsTr("Perfil AutoEQ guardado. El ecualizador sigue desactivado."));
        return true;
    }

    Dialogs.FileDialog {
        id: importPicker
        objectName: "eqAutoPicker"
        parentWindow: root.Window.window
        title: qsTr("Importar archivo AutoEQ")
        fileMode: Dialogs.FileDialog.OpenFile
        nameFilters: [qsTr("Perfiles AutoEQ (*.txt *.TXT)")]
        acceptLabel: qsTr("Abrir")
        rejectLabel: qsTr("Cancelar")
        property string basisOnOpen
        onAccepted: {
            if (basisOnOpen !== root.fileBasis) {
                root.fileError = qsTr("El perfil cambió. Vuelve a seleccionar el archivo.");
            } else if (root.previewFile(selectedFile)) {
                apply.forceActiveFocus(Qt.TabFocusReason);
            }
        }
        onRejected: root.dismissFilePreview()
    }

    function formatDb(value) {
        return (value > 0 ? "+" : "") + value.toFixed(value % 1 ? 1 : 0) + " dB";
    }

    component EqSwitch: AbstractButton {
        id: control
        hoverEnabled: true
        ButtonGesture {
            id: lever
            hovered: control.hovered
            held: control.down
        }
        Connections {
            target: control
            function onClicked() { lever.activate(); }
        }
        required property bool isOn
        implicitWidth: caption.implicitWidth + 8 + track.width
        implicitHeight: root.sheet ? 44 : 28
        padding: 0
        Accessible.role: Accessible.CheckBox
        Accessible.checkable: true
        Accessible.checked: isOn
        Accessible.onToggleAction: if (enabled) clicked()
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()

        contentItem: Row {
            spacing: 8
            Text {
                id: caption
                anchors.verticalCenter: parent.verticalCenter
                text: control.text
                color: Theme.textSecondary
                font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold
            }
            Rectangle {
                id: track
                anchors.verticalCenter: parent.verticalCenter
                width: root.sheet ? 44 : 36
                height: root.sheet ? 26 : 20
                radius: height / 2
                color: control.isOn ? root.vividAccent : Theme.searchBg
                border.color: control.isOn ? root.vividAccent : Theme.borderStrong
                opacity: control.enabled ? 1 : 0.4
                Behavior on color {
                    ColorAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutQuart }
                }
                Rectangle {
                    id: switchThumb
                    height: parent.height - 6
                    width: height
                    radius: height / 2
                    x: 3
                    y: 3
                    color: control.isOn ? Theme.readableInk(root.vividAccent) : Theme.textSecondary
                    transform: [
                        Scale {
                            origin.x: switchThumb.width / 2
                            origin.y: switchThumb.height / 2
                            xScale: 1 + 0.14 * lever.approach + 0.22 * lever.press
                            yScale: 1 - 0.06 * lever.press
                        },
                        Translate {
                            x: control.isOn ? (track.width - switchThumb.width - 6) : 0
                            Behavior on x {
                                NumberAnimation {
                                    duration: Theme.motion ? 240 : 0
                                    easing.type: Easing.OutBack
                                    easing.overshoot: 1.35
                                }
                            }
                        }
                    ]
                }
            }
        }
        background: Rectangle {
            radius: 4; color: "transparent"
            border.color: control.visualFocus ? Theme.focusRing : "transparent"
        }
    }

    component ToneRow: Item {
        id: tone
        required property string title
        required property string detail
        property real bodyHeight: root.sheet ? 44 : 24
        default property alias widgets: body.data
        width: parent.width
        height: root.sheet ? note.y + note.height + 4 + bodyHeight : Math.max(note.y + note.height, bodyHeight)

        Text {
            id: label
            text: tone.title
            font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold
            color: Theme.textSecondary
        }
        Text {
            id: note
            x: root.sheet ? label.width + 8 : 0
            y: root.sheet ? 1 : 17
            width: root.sheet ? parent.width - x : 130
            height: lineCount * 15
            horizontalAlignment: root.sheet ? Text.AlignRight : Text.AlignLeft
            wrapMode: Text.WordWrap
            text: tone.detail
            font.family: Theme.font; font.pixelSize: 11; font.features: { "tnum": 1 }
            color: root.muted
        }
        Item {
            id: body
            x: root.sheet ? 0 : 142
            y: root.sheet ? note.y + note.height + 4 : Math.round((tone.height - height) / 2)
            width: parent.width - x
            height: tone.bodyHeight
        }
    }

    readonly property var frequencies: ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"]
    // Keep persisted keys distinct from translated labels. "Voz" and
    // "Graves" are native curves, not aliases for Vocal or Bass Boost.
    readonly property var presets: [
        { key: "Flat", label: qsTr("Plano"), values: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
        { key: "Bass Boost", label: qsTr("Más graves"), values: [6, 5, 4, 2, 0.5, 0, 0, 0.5, 1, 1.5] },
        { key: "Rock", label: qsTr("Rock"), values: [4.5, 3.5, 2, 0.5, -1, -0.5, 1.5, 3, 4, 4.5] },
        { key: "Pop", label: qsTr("Pop"), values: [-1, 1.5, 3.5, 4, 2.5, 0, -1, -1, 1, 2] },
        { key: "Electronic", label: qsTr("Electrónica"), values: [5, 4, 1.5, 0, -1.5, 1, 2.5, 3.5, 4.5, 5] },
        { key: "Acoustic", label: qsTr("Acústica"), values: [2.5, 2, 1, 1, 2, 1.5, 2.5, 3, 2.5, 1.5] },
        { key: "Vocal", label: qsTr("Voces"), values: [-2, -1.5, 0, 2.5, 4.5, 4.5, 3, 1.5, 0, -1] },
        { key: "Jazz", label: qsTr("Jazz"), values: [3, 2, 1, 2, -1, -1, 0, 1.5, 2.5, 3] },
        // Additional desktop profiles retain their original curves and keys.
        { key: "Cálido", label: qsTr("Cálido"), values: [4, 3, 1.5, 0.5, 0, -0.5, -1, -1, 0, 0.5] },
        { key: "Voz", label: qsTr("Voz"), values: [-1.5, -1, 0, 1.5, 2.5, 2.5, 1.5, 0.5, -0.5, -1] },
        { key: "Graves", label: qsTr("Graves"), values: [5, 4, 2.5, 1, 0, -1, -1.5, -1, 0, 0] },
        { key: "Agudos", label: qsTr("Agudos"), values: [-1, -1, -0.5, 0, 0.5, 1, 2, 3, 3.5, 3] }
    ]
    // A saved user curve may have the same name as a preset. Merely
    // showing it must not replace the gains or select a different curve.
    readonly property int presetIndex: presets.findIndex(p => p.key === currentEq.preset
        && p.values.length === bands.length && p.values.every((gain, i) => gain === bands[i]))
    readonly property string presetLabel: {
        if (presetIndex >= 0) return presets[presetIndex].label;
        const key = currentEq.preset;
        return !key || key === "Custom" || key === "Personalizada" ? qsTr("Personalizado") : key;
    }
    readonly property var eq: store.settings.equalizer || ({
        enabled: false, preset: "Flat", bands: Array(10).fill(0),
        parametricBands: [], multiband: {}, bassGainDb: 0, bassFrequencyHz: 105,
        balance: 0, loudness: true, autoEq: null, autoEqEnabled: false
    })
    // A new profile can arrive while a slider's save is pending. A preamp
    // or tone change alone is not a new profile; its value must survive.
    readonly property string profileIdentity: JSON.stringify([
        eq.preset, eq.autoEq?.name, eq.autoEq?.path, eq.autoEq?.filters
    ])
    onProfileIdentityChanged: {
        if (draftEq !== null) discardEdits();
    }
    property var draftEq: null
    readonly property var currentEq: draftEq === null ? eq : mergeEdits(eq, draftEq)
    readonly property var bands: currentEq.bands || [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    readonly property var multiband: currentEq.multiband || ({})
    readonly property var parametricBands: currentEq.parametricBands || []
    property bool hasTrackOverride: false

    function refreshTrackOverride() {
        hasTrackOverride = store.currentId >= 0 && store.trackEqOverride(store.currentId) !== null;
    }

    function saveTrackOverride() {
        if (store.currentId < 0) {
            return;
        }
        eqTimer.stop();
        if (store.saveTrackEqOverride(store.currentId, currentEq)) {
            hasTrackOverride = true;
        }
    }

    function removeTrackOverride() {
        if (store.currentId < 0) {
            return;
        }
        if (store.deleteTrackEqOverride(store.currentId)) {
            hasTrackOverride = false;
        }
    }

    function cloneEq(source) {
        return JSON.parse(JSON.stringify(source || {}));
    }

    // Only the controls edited in this gesture belong to the draft. A band
    // index and a multiband field are both leaves, not entire stored maps.
    function mergeEdits(base, edits) {
        // A QVariantList from C++ has slice() but is not a JS Array.
        const result = typeof base?.slice === "function" ? base.slice() : Object.assign({}, base);
        for (const key of Object.keys(edits)) {
            const value = edits[key];
            result[key] = value !== null && typeof value === "object"
                        ? mergeEdits(result[key], value) : value;
        }
        return result;
    }

    function editEq(edits) {
        draftEq = mergeEdits(draftEq, edits);
        eqTimer.restart();
    }

    function discardEdits() {
        eqTimer.stop();
        draftEq = null;
    }

    function flushEq() {
        if (draftEq === null) return;
        const pending = currentEq;
        if (store.saveEqualizer(pending)) {
            discardEdits();
        }
    }

    function saveNow(mutator) {
        const next = cloneEq(currentEq);
        discardEdits();
        mutator(next);
        store.saveEqualizer(next);
    }

    function setBand(index, gain) {
        editEq({ bands: { [index]: gain }, preset: "Custom", enabled: true });
    }

    function applyPreset(index) {
        const choice = presets[index];
        if (!choice) return;
        saveNow(function (next) {
            next.bands = choice.values.slice();
            next.preset = choice.key;
            next.enabled = true;
        });
    }

    function resetBands() {
        discardEdits();
        saveNow(function (next) {
            next.bands = presets[0].values.slice();
            next.preset = "Flat";
        });
    }

    function setEqValue(key, value) {
        saveNow(function (next) { next[key] = value; });
    }

    function setBass(value) {
        editEq({ bassGainDb: value });
    }

    function setBalance(value) {
        editEq({ balance: value });
    }

    function updateParametric(index, key, value) {
        saveNow(function (next) {
            const list = (next.parametricBands || []).slice();
            const band = Object.assign({}, list[index]);
            band[key] = value;
            list[index] = band;
            next.parametricBands = list;
        });
    }

    function addParametric() {
        saveNow(function (next) {
            const list = (next.parametricBands || []).slice();
            if (list.length >= 32) {
                return;
            }
            list.push({ kind: "peak", frequency: 1000, gainDb: 0, q: 1 });
            next.parametricBands = list;
        });
    }

    function removeParametric(index) {
        saveNow(function (next) {
            const list = (next.parametricBands || []).slice();
            list.splice(index, 1);
            next.parametricBands = list;
        });
    }

    function updateMultiband(key, value) {
        editEq({ multiband: { [key]: value } });
    }

    function updateMultibandBand(band, key, value) {
        editEq({ multiband: { [band]: { [key]: value } } });
    }

    // A formatted value is not an edit: focusing and leaving "850 Hz"
    // must not quantize a stored 850.375 Hz or resurrect a replaced profile.
    component EqNumberField: TextField {
        id: input
        required property real modelValue
        required property real minimum
        required property real maximum
        property int decimals: 0
        property string prefix: ""
        property string suffix: ""
        readonly property string formatted: prefix + modelValue.toFixed(decimals) + suffix
        readonly property string profileKey: root.profileIdentity
        property string editKey: ""
        signal committed(real value)

        text: formatted
        color: Theme.text
        selectionColor: Theme.accent
        selectedTextColor: Theme.accentText
        font.family: Theme.mono
        font.pixelSize: height < 28 ? 10 : 11
        font.features: { "tnum": 1 }
        background: Rectangle {
            radius: Theme.radiusSm
            color: Theme.searchBg
            border.color: input.activeFocus ? Theme.focusRing : Theme.border
        }

        function revert() {
            editKey = "";
            text = Qt.binding(() => input.formatted);
        }

        onTextEdited: editKey = text === formatted ? "" : profileKey
        onProfileKeyChanged: if (editKey) revert()
        onModelValueChanged: if (editKey) revert()
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Escape && editKey && !inputMethodComposing)
                event.accepted = true;
        }
        Keys.onEscapePressed: event => {
            event.accepted = !!editKey && !inputMethodComposing;
            if (event.accepted) revert();
        }
        onEditingFinished: {
            if (!editKey || inputMethodComposing) return;
            let raw = text.trim().replace(",", ".");
            const unit = suffix.trim();
            if (prefix && raw.startsWith(prefix)) raw = raw.slice(prefix.length).trim();
            if (unit && raw.endsWith(unit)) raw = raw.slice(0, -unit.length).trim();
            const value = /^[+-]?(?:\d+(?:\.\d+)?|\.\d+)$/.test(raw) ? Number(raw) : NaN;
            const valid = editKey === root.profileIdentity && value >= minimum && value <= maximum;
            revert();
            if (valid && value !== modelValue) committed(value);
        }
    }

    Connections {
        target: root.store
        function onSettingsChanged() {
            if (!eqTimer.running) {
                root.draftEq = null;
            }
        }
        function onCurrentIdChanged() {
            root.refreshTrackOverride();
        }
    }

    Component.onCompleted: refreshTrackOverride()

    Timer {
        id: eqTimer
        interval: 160
        repeat: false
        onTriggered: root.flushEq()
    }

    Component.onDestruction: flushEq()

    onVisibleChanged: {
        if (!visible) {
            flushEq();
            if (importPicker.visible) importPicker.close();
            dismissFilePreview();
            searchOpen = false;
            advancedOpen = false;
            scroll.contentY = 0;
            bandStage.contentX = 0;
        }
    }

    Flickable {
        id: scroll
        objectName: "eqScroll"
        anchors.fill: parent
        anchors.topMargin: 1
        anchors.bottomMargin: 1
        contentWidth: width
        contentHeight: root.implicitHeight - 2
        clip: true
        // The software shape renderer can paint transformed icons past a
        // scrolling clip at 1x. A software layer at 2x misplaces the viewport.
        layer.enabled: root.visible && GraphicsInfo.api === GraphicsInfo.Software
                       && contentHeight > height && Screen.devicePixelRatio <= 1
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: controls
            x: root.sheet ? 14 : 21
            y: root.sheet ? 15 : (root.compact ? 10 : 18)
            width: scroll.width - 2 * x
            spacing: root.compact ? 8 : 16

            Item {
                objectName: "eqHeader"
                width: parent.width
                height: root.sheet ? 44 : 28

                Text {
                    anchors.left: parent.left
                    anchors.right: headerActions.left
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Ecualizador")
                    elide: Text.ElideRight
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    font.letterSpacing: -0.17
                }

                Row {
                    id: headerActions
                    anchors.right: parent.right
                    spacing: 12

                    EqSwitch {
                        objectName: "eqPower"
                        isOn: root.currentEq.enabled === true
                        text: isOn ? qsTr("Activado") : qsTr("Desactivado")
                        Accessible.name: qsTr("Activar ecualizador")
                        onClicked: root.setEqValue("enabled", !isOn)
                    }
                    IconButton {
                        objectName: "eqClose"
                        icon: "close"
                        tooltip: qsTr("Cerrar ecualizador")
                        buttonSize: root.sheet ? 44 : 28
                        iconSize: 14
                        onClicked: root.store.eqOpen = false
                    }
                }
            }

            Item {
                id: autoSection
                objectName: "eqAuto"
                width: parent.width
                height: autoActions.y + autoActions.height + (root.compact ? 8 : 13)
                        + (root.searchOpen ? searchBox.implicitHeight + 8 : 0)
                        + (previewRow.visible ? previewRow.implicitHeight + 8 : 0)
                readonly property var profile: root.currentEq.autoEq
                readonly property bool stacked: root.sheet && width < 490

                Item {
                    id: autoIdentity
                    width: autoSection.stacked ? parent.width : autoActions.x - 10
                    height: autoSection.stacked ? 20 : autoActions.height
                    Text {
                        id: autoCaption
                        anchors.verticalCenter: parent.verticalCenter
                        text: "AUTOEQ"
                        color: root.muted
                        font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold
                        font.letterSpacing: 0.75
                    }
                    Text {
                        id: profileName
                        objectName: "eqProfileName"
                        anchors.left: autoCaption.right
                        anchors.leftMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(0, Math.min(implicitWidth, parent.width - x - (preamp.visible ? preamp.width + 8 : 0)))
                        text: autoSection.profile?.name ?? qsTr("Sin perfil")
                        color: autoSection.profile ? Theme.text : Theme.textSecondary
                        font.family: Theme.font; font.pixelSize: 13
                        font.weight: autoSection.profile ? Font.DemiBold : Font.Normal
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        maximumLineCount: 1
                        readonly property int filterCount: autoSection.profile?.filters?.length ?? 0
                        Accessible.description: filterCount === 1 ? qsTr("1 filtro") : qsTr("%1 filtros").arg(filterCount)
                        HoverHandler { id: profileHover }
                        ToolTip {
                            visible: !!autoSection.profile && profileHover.hovered
                            delay: 480
                            contentItem: Text {
                                text: profileName.text + " · " + profileName.Accessible.description
                                textFormat: Text.PlainText
                                font.family: Theme.font; font.pixelSize: 12
                                color: Theme.text
                                elide: Text.ElideRight
                                maximumLineCount: 1
                            }
                            width: Math.min(root.width - 24, contentItem.implicitWidth + 20)
                            background: Rectangle {
                                radius: 6; color: Theme.elevated; border.color: Theme.glassBorderStrong
                            }
                        }
                    }
                    Text {
                        id: preamp
                        visible: !!autoSection.profile && parent.width > 205
                        anchors.left: profileName.right
                        anchors.leftMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("%1 preamp").arg(root.formatDb(autoSection.profile?.preampDb ?? 0))
                        color: root.muted
                        font.family: Theme.mono; font.pixelSize: 11; font.features: { "tnum": 1 }
                    }
                }

                Row {
                    id: autoActions
                    anchors.right: parent.right
                    y: autoSection.stacked ? autoIdentity.height + 6 : 0
                    spacing: 4

                    IconButton {
                        objectName: "eqAutoSearch"
                        panelOpen: root.searchOpen
                        icon: "search"
                        active: root.searchOpen
                        tooltip: qsTr("Buscar perfiles AutoEQ")
                        Accessible.expanded: root.searchOpen
                        buttonSize: root.sheet ? 44 : 28
                        iconSize: 15
                        onClicked: {
                            root.dismissFilePreview();
                            root.searchOpen = !root.searchOpen;
                            if (root.searchOpen) autoEqQuery.forceActiveFocus(Qt.ShortcutFocusReason);
                        }
                    }

                    IconButton {
                        objectName: "eqAutoImport"
                        panelOpen: importPicker.visible
                        icon: "upload"
                        tooltip: qsTr("Importar archivo AutoEQ")
                        buttonSize: root.sheet ? 44 : 28
                        iconSize: 15
                        onClicked: {
                            root.dismissFilePreview();
                            root.searchOpen = false;
                            importPicker.basisOnOpen = root.fileBasis;
                            importPicker.open();
                        }
                    }

                    IconButton {
                        objectName: "eqAutoRemove"
                        visible: !!autoSection.profile
                        icon: "trash"
                        tooltip: qsTr("Quitar perfil AutoEQ")
                        buttonSize: root.sheet ? 44 : 28
                        iconSize: 15
                        onClicked: root.saveNow(next => {
                            next.autoEq = null;
                            next.autoEqEnabled = false;
                        })
                    }

                    Item { width: 2; height: 1 }
                    EqSwitch {
                        objectName: "eqAutoPower"
                        enabled: !!autoSection.profile
                        isOn: root.currentEq.autoEqEnabled === true
                        text: isOn ? qsTr("Activo") : qsTr("Inactivo")
                        Accessible.name: qsTr("Activar AutoEQ")
                        onClicked: root.setEqValue("autoEqEnabled", !isOn)
                    }
                }

                Row {
                    id: previewRow
                    objectName: "eqFilePreview"
                    visible: !!root.filePreview || root.fileError.length > 0
                    width: parent.width
                    y: autoActions.y + autoActions.height + 8
                    spacing: 6

                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - dismiss.width - 6 - (apply.visible ? apply.width + 6 : 0)
                        spacing: 3
                        Text {
                            objectName: "eqFileName"
                            width: parent.width
                            visible: !!root.filePreview
                            text: root.filePreview?.profile.name ?? ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            maximumLineCount: 1
                            font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold
                            color: Theme.text
                        }
                        Text {
                            objectName: "eqFileDetails"
                            width: parent.width
                            visible: !!root.filePreview
                            text: {
                                const profile = root.filePreview?.profile;
                                if (!profile) return "";
                                const count = profile.filters.length;
                                return qsTr("%1 dB preamp · ").arg(profile.preampDb)
                                        + (count === 1 ? qsTr("1 filtro") : qsTr("%1 filtros").arg(count));
                            }
                            textFormat: Text.PlainText
                            wrapMode: Text.WordWrap
                            font.family: Theme.font; font.pixelSize: 11; font.features: { "tnum": 1 }
                            color: Theme.textSecondary
                        }
                        Text {
                            objectName: "eqFileError"
                            width: parent.width
                            visible: root.fileError.length > 0
                            text: root.fileError
                            textFormat: Text.PlainText
                            wrapMode: Text.WordWrap
                            font.family: Theme.font; font.pixelSize: 12
                            color: Theme.danger
                        }
                    }

                    ActionButton {
                        id: apply
                        objectName: "eqFileApply"
                        anchors.verticalCenter: parent.verticalCenter
                        visible: !!root.filePreview
                        text: qsTr("Aplicar perfil")
                        Accessible.description: qsTr("Activa AutoEQ sin cambiar el encendido del ecualizador")
                        primary: true; small: true
                        onClicked: root.applyFilePreview(root.filePreview)
                    }

                    IconButton {
                        id: dismiss
                        objectName: "eqFileCancel"
                        anchors.verticalCenter: parent.verticalCenter
                        icon: "close"
                        tooltip: qsTr("Descartar vista previa")
                        buttonSize: root.sheet ? 44 : 28
                        iconSize: 14
                        onClicked: root.dismissFilePreview()
                    }
                }

                Column {
                    id: searchBox
                    visible: root.searchOpen
                    width: parent.width
                    y: autoActions.y + autoActions.height + 8
                    spacing: 8

                    Row {
                        width: parent.width
                        spacing: 8
                        TextField {
                            id: autoEqQuery
                            objectName: "eqAutoQuery"
                            width: parent.width - searchButton.width - 8
                            height: 30
                            placeholderText: qsTr("Buscar modelo de auriculares…")
                            Accessible.name: qsTr("Buscar modelos AutoEQ")
                            color: Theme.text
                            placeholderTextColor: Theme.muted
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.font
                            font.pixelSize: 12
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.color: autoEqQuery.activeFocus ? Theme.focusRing : Theme.border
                            }
                            onAccepted: if (searchButton.enabled) root.store.searchAutoEq(text)
                        }
                        ActionButton {
                            id: searchButton
                            objectName: "eqAutoSubmit"
                            text: root.store.autoEqSearching ? qsTr("Buscando…") : qsTr("Buscar")
                            icon: "search"; small: true
                            enabled: !root.store.autoEqSearching && autoEqQuery.text.trim().length > 0
                            onClicked: root.store.searchAutoEq(autoEqQuery.text)
                        }
                    }

                    Repeater {
                        model: root.searchOpen ? root.store.autoEqModels.slice(0, 8) : []
                        ItemDelegate {
                            id: modelRow
                            ButtonGesture { anchors.fill: parent; cue: true; hovered: modelRow.hovered; held: modelRow.down }
                            required property var modelData
                            width: parent.width
                            height: 30
                            text: modelData.name
                            hoverEnabled: true
                            contentItem: Text {
                                text: modelRow.text
                                textFormat: Text.PlainText
                                color: Theme.text
                                font.family: Theme.font; font.pixelSize: 12
                                elide: Text.ElideRight
                                verticalAlignment: Text.AlignVCenter
                            }
                            background: Rectangle {
                                radius: Theme.radiusSm
                                border.color: modelRow.visualFocus ? Theme.focusRing : "transparent"
                                color: modelRow.hovered ? Theme.hover : "transparent"
                            }
                            onClicked: root.store.loadAutoEqProfile(modelData.path)
                        }
                    }

                    Row {
                        width: parent.width
                        spacing: 8
                        visible: !!root.store.autoEqProfile
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - applyProfile.width - 8
                            text: qsTr("Cargado: %1").arg(root.store.autoEqProfile?.name || "")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Theme.textSecondary
                            font.family: Theme.font; font.pixelSize: 11
                        }
                        ActionButton {
                            id: applyProfile
                            text: qsTr("Aplicar")
                            icon: "check"; small: true; primary: true
                            onClicked: root.store.applyAutoEqProfile(root.store.autoEqProfile)
                        }
                    }
                }

                Rectangle {
                    width: parent.width; height: 1; color: Theme.glassBorder
                    anchors.bottom: parent.bottom
                }
            }

            Item {
                objectName: "eqToolbar"
                width: parent.width
                height: root.sheet ? 44 : 30

                Text {
                    id: presetTitle
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Ajuste")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                }

                ComboBox {
                    id: preset
                    objectName: "eqPreset"
                    anchors.left: presetTitle.right
                    anchors.leftMargin: 8
                    height: parent.height
                    width: Math.min(204, parent.width - reset.width - x - 10, Math.max(128, presetCaption.implicitWidth + 40))
                    model: root.presets
                    textRole: "label"
                    valueRole: "key"
                    currentIndex: root.presetIndex
                    displayText: root.presetLabel
                    Accessible.name: qsTr("Ajuste del ecualizador")
                    wheelEnabled: false
                    onActivated: index => {
                        root.applyPreset(index);
                        if (Theme.motion) presetSelectPop.restart();
                    }
                    property real selectScale: 1.0
                    transform: Scale {
                        origin.x: preset.width / 2
                        origin.y: preset.height / 2
                        xScale: preset.selectScale
                        yScale: preset.selectScale
                    }
                    SequentialAnimation {
                        id: presetSelectPop
                        NumberAnimation { target: preset; property: "selectScale"; to: 0.96; duration: 70; easing.type: Easing.OutCubic }
                        NumberAnimation { target: preset; property: "selectScale"; to: 1.0; duration: 200; easing.type: Easing.OutBack; easing.overshoot: 1.4 }
                    }
                    Keys.onShortcutOverride: event => {
                        if (event.key === Qt.Key_Escape && popup.visible) event.accepted = true;
                    }
                    Keys.onEscapePressed: {
                        if (popup.visible) popup.close();
                        else root.store.eqOpen = false;
                    }
                    leftPadding: 10; rightPadding: 30
                    contentItem: Text {
                        id: presetCaption
                        text: preset.displayText
                        textFormat: Text.PlainText
                        color: root.presetIndex >= 0 ? Theme.accentInk : Theme.text
                        elide: Text.ElideRight
                        verticalAlignment: Text.AlignVCenter
                        font.family: Theme.font; font.pixelSize: 12
                        font.weight: root.presetIndex >= 0 ? Font.DemiBold : Font.Normal
                    }
                    indicator: AppIcon {
                    gesture: ButtonGesture { hovered: preset.hovered; held: preset.pressed; panelOpen: preset.popup.opened }
                        name: "chevron-down"
                        anchors.right: parent.right; anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        width: 13; height: 13; color: Theme.textSecondary
                    }
                    background: Rectangle {
                        radius: 6
                        color: preset.hovered ? Theme.active : Theme.hover
                        border.color: preset.visualFocus ? Theme.focusRing : Theme.glassBorder
                    }
                    delegate: ItemDelegate {
                        id: choice
                        ButtonGesture {
                            id: presetScore
                            anchors.fill: parent
                            cue: true
                            hovered: choice.hovered || choice.highlighted
                            held: choice.down
                        }
                        required property int index
                        required property var model
                        objectName: "eqPresetOption-" + index
                        text: model.label
                        width: ListView.view?.width || 0
                        height: 30
                        leftPadding: 10; rightPadding: 30
                        highlighted: preset.highlightedIndex === index
                        hoverEnabled: true
                        Accessible.selected: root.presetIndex === index
                        contentItem: Text {
                            text: choice.text
                            color: choice.Accessible.selected ? Theme.accentInk : Theme.text
                            font.family: Theme.font; font.pixelSize: 12
                            font.weight: choice.Accessible.selected ? Font.DemiBold : Font.Normal
                            verticalAlignment: Text.AlignVCenter
                            transform: Translate {
                                x: choice.highlighted || choice.hovered ? 2 : 0
                                Behavior on x {
                                    NumberAnimation { duration: Theme.motion ? 130 : 0; easing.type: Easing.OutCubic }
                                }
                            }
                        }
                        AppIcon {
                            id: presetCheck
                            name: "check"
                            gesture: presetScore
                            anchors.right: parent.right; anchors.rightMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            width: 13; height: 13; color: Theme.accentInk
                            visible: choice.Accessible.selected
                            transform: Scale {
                                origin.x: presetCheck.width / 2
                                origin.y: presetCheck.height / 2
                                xScale: choice.Accessible.selected ? 1.0 : 0.6
                                yScale: xScale
                                Behavior on xScale {
                                    NumberAnimation { duration: Theme.motion ? 190 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 }
                                }
                            }
                        }
                        background: Rectangle {
                            radius: 5
                            color: choice.highlighted || choice.hovered ? Theme.accentSoft : "transparent"
                        }
                    }
                    popup: Popup {
                        y: preset.height + 4
                        width: Math.max(164, preset.width)
                        margins: 8
                        padding: 5
                        contentItem: ListView {
                            implicitHeight: contentHeight
                            model: preset.delegateModel
                            currentIndex: preset.highlightedIndex
                            highlightMoveDuration: 0
                            boundsBehavior: Flickable.StopAtBounds
                            clip: true
                            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                        }
                        background: Item {
                            SoftShadow {
                                anchors.fill: parent
                                radius: 8
                                fillColor: Theme.elevated
                                blur: 0.55
                                verticalOffset: 6
                                blurMax: 16
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: 8
                                color: Theme.glassPanel
                                border.color: Theme.glassBorderStrong
                            }
                        }
                    }
                }

                GestureButton {
                    id: reset
                    textCue: false
                    objectName: "eqResetBands"
                    anchors.right: parent.right
                    width: resetLabel.implicitWidth + 40
                    height: parent.height
                    text: qsTr("Restablecer")
                    Accessible.description: qsTr("Poner todas las bandas en 0 dB")
                    leftPadding: 11; rightPadding: 11; verticalPadding: 0
                    hoverEnabled: true
                    contentItem: Row {
                        spacing: 5
                        AppIcon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: "refresh"; width: 13; height: 13; color: resetLabel.color
                            gesture: reset.gesture
                        }
                        Text {
                            id: resetLabel
                            anchors.verticalCenter: parent.verticalCenter
                            text: reset.text
                            font.family: Theme.font; font.pixelSize: 13
                            color: reset.hovered ? Theme.text : Theme.textSecondary
                        }
                    }
                    background: Rectangle {
                        radius: 4
                        color: reset.hovered ? Theme.hover : "transparent"
                        border.color: reset.visualFocus ? Theme.focusRing : "transparent"
                    }
                    onClicked: root.resetBands()
                }
            }

            Flickable {
                id: bandStage
                objectName: "eqBands"
                width: parent.width
                height: root.sheet ? 231 : (root.compact ? 182 : 193)
                contentWidth: root.sheet ? Math.max(width, 526) : width
                contentHeight: height
                flickableDirection: Flickable.HorizontalFlick
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentWidth > width
                clip: true
                opacity: root.currentEq.enabled ? 1 : 0.48
                Behavior on opacity {
                    NumberAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutQuart }
                }

                Rectangle { width: parent.width; height: 1; color: Theme.glassBorder }
                Repeater {
                    model: root.sheet ? [] : ["+12 dB", "0 dB", "-12 dB"]
                    Text {
                        required property int index
                        required property string modelData
                        width: 35
                        y: (root.compact ? 24 : 33) + index * 60
                        text: modelData
                        horizontalAlignment: Text.AlignRight
                        color: root.muted
                        font.family: Theme.mono; font.pixelSize: 10; font.features: { "tnum": 1 }
                    }
                }
                Row {
                    id: bandGrid
                    x: root.sheet ? 10 : 47
                    y: root.sheet ? 15 : (root.compact ? 4 : 13)
                    spacing: root.sheet ? 6 : 4
                    Repeater {
                        model: root.frequencies.length
                        EqBandSlider {
                            required property int index
                            objectName: "eqBand-" + index
                            gainDb: root.bands[index] ?? 0
                            label: root.frequencies[index] + "Hz"
                            largeTargets: root.sheet
                            width: root.sheet ? 44 : (bandStage.width - bandGrid.x - 9 * bandGrid.spacing) / 10
                            onMoved: value => root.setBand(index, value)
                        }
                    }
                }
                ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded }
            }

            Item {
                width: parent.width
                height: toneControls.implicitHeight + 5

                Rectangle { width: parent.width; height: 1; color: Theme.glassBorder }
                Column {
                    id: toneControls
                    width: parent.width
                    y: root.compact ? 4 : 5
                    spacing: root.compact ? 6 : 10

                    ToneRow {
                        title: qsTr("Bass Tuner")
                        detail: root.formatDb(bass.value) + " · " + frequency.valueText
                        bodyHeight: root.sheet ? 58 : 40
                        Column {
                            width: (parent.width - 14) / 2
                            height: parent.height
                            spacing: 2
                            Text {
                                text: qsTr("Ganancia")
                                color: root.muted
                                font.family: Theme.font
                                font.pixelSize: 10
                            }
                            ValueSlider {
                                id: bass
                                objectName: "eqBassGain"
                                width: parent.width
                                height: root.sheet ? 42 : 24
                                compact: true
                                minimum: -12; maximum: 12; stepSize: 1
                                value: root.currentEq.bassGainDb ?? 0
                                label: qsTr("Ganancia del Bass Tuner")
                                valueText: root.formatDb(value)
                                onMoved: value => root.setBass(value)
                            }
                        }
                        Column {
                            anchors.right: parent.right
                            width: (parent.width - 14) / 2
                            height: parent.height
                            spacing: 2
                            Text {
                                text: qsTr("Frecuencia")
                                color: root.muted
                                font.family: Theme.font
                                font.pixelSize: 10
                            }
                            ValueSlider {
                                id: frequency
                                objectName: "eqBassFrequency"
                                width: parent.width
                                height: root.sheet ? 42 : 24
                                compact: true
                                minimum: 40; maximum: 250; stepSize: 5
                                value: root.currentEq.bassFrequencyHz ?? 105
                                label: qsTr("Frecuencia del Bass Tuner")
                                valueText: Math.round(value) + " Hz"
                                onMoved: value => root.editEq({ bassFrequencyHz: value })
                            }
                        }
                    }

                    ToneRow {
                        title: qsTr("Balance")
                        detail: balance.valueText
                        ValueSlider {
                            id: balance
                            objectName: "eqBalance"
                            anchors.fill: parent
                            compact: true
                            minimum: -1; maximum: 1; stepSize: 0.05
                            value: root.currentEq.balance ?? 0
                            label: qsTr("Balance izquierda derecha")
                            valueText: Math.abs(value) < 0.01 ? qsTr("Centro")
                                : Math.round(Math.abs(value) * 100) + (value < 0 ? "% L" : "% R")
                            onMoved: value => root.setBalance(value)
                        }
                    }

                    ToneRow {
                        title: qsTr("Sonoridad")
                        detail: qsTr("Graves y agudos a bajo volumen")
                        EqSwitch {
                            objectName: "eqLoudness"
                            anchors.verticalCenter: parent.verticalCenter
                            isOn: root.currentEq.loudness === true
                            text: isOn ? qsTr("Activa") : qsTr("Inactiva")
                            Accessible.name: qsTr("Compensación de sonoridad")
                            onClicked: root.setEqValue("loudness", !isOn)
                        }
                        GestureButton {
                            id: expand
                            textCue: false
                            panelOpen: root.advancedOpen
                            objectName: "eqAdvance"
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            height: root.sheet ? 44 : 28
                            width: advancedLabel.implicitWidth + 6
                            padding: 0
                            text: qsTr("Avanzado")
                            Accessible.expanded: root.advancedOpen
                            Accessible.description: qsTr("Ajuste por canción, multibanda y paramétrico")
                            hoverEnabled: true
                            contentItem: Text {
                                id: advancedLabel
                                leftPadding: 6
                                rightPadding: 20
                                text: expand.text
                                color: expand.hovered ? Theme.text : Theme.textSecondary
                                verticalAlignment: Text.AlignVCenter
                                font.family: Theme.font; font.pixelSize: 12
                            }
                            AppIcon {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.right: parent.right; anchors.rightMargin: 6
                                width: 12; height: 12
                                name: "chevron-down"
                                color: advancedLabel.color
                                gesture: expand.gesture
                                rotation: root.advancedOpen ? 180 : 0
                                Behavior on rotation { NumberAnimation { duration: Theme.motion ? Theme.durFast : 0 } }
                            }
                            background: Rectangle {
                                radius: 4
                                color: expand.hovered ? Theme.hover : "transparent"
                                border.color: expand.visualFocus ? Theme.focusRing : "transparent"
                            }
                            onClicked: {
                                root.advancedOpen = !root.advancedOpen;
                                controls.forceLayout();
                                const y = expand.mapToItem(scroll.contentItem, 0, 0).y;
                                scroll.contentY = Math.max(0, Math.min(y - 8, scroll.contentHeight - scroll.height));
                            }
                        }
                    }
                }
            }

            Text {
                visible: root.advancedOpen
                width: parent.width
                text: qsTr("Se aplica en el motor de audio en tiempo real. Editar aquí guarda el perfil predeterminado; tu biblioteca no se modifica.")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            // Per-track override (keyed by the audio hash in the core DB)
            Column {
                visible: root.advancedOpen
                width: parent.width
                spacing: 8

                SectionLabel { caption: qsTr("Ajuste para esta canción") }

                Text {
                    width: parent.width
                    textFormat: Text.PlainText
                    text: root.store.currentTrack
                          ? qsTr("Se aplica solo al reproducir «") + root.store.currentTrack.title + "»."
                          : qsTr("Reproduce una canción para guardar un ajuste solo para ella.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Flow {
                    width: parent.width
                    spacing: 8

                    ActionButton {
                        objectName: "eqTrackSave"
                        text: qsTr("Guardar para esta canción")
                        icon: "check"
                        small: true
                        enabled: root.store.currentId >= 0
                        onClicked: root.saveTrackOverride()
                    }

                    ActionButton {
                        objectName: "eqTrackClear"
                        text: qsTr("Quitar ajuste")
                        icon: "trash"
                        small: true
                        destructive: true
                        visible: root.hasTrackOverride
                        onClicked: root.removeTrackOverride()
                    }

                    Text {
                        height: 28
                        verticalAlignment: Text.AlignVCenter
                        text: root.hasTrackOverride ? qsTr("Ajuste propio activo") : qsTr("Sin ajuste propio")
                        color: root.hasTrackOverride ? Theme.success : Theme.faint
                        font.family: Theme.font
                        font.pixelSize: 11
                    }
                }
            }

            Rectangle { visible: root.advancedOpen; width: parent.width; height: 1; color: Theme.border }

            // Multiband compressor
            Column {
                visible: root.advancedOpen
                width: parent.width
                spacing: 10

                Row {
                    width: parent.width

                    SectionLabel { caption: qsTr("Multibanda") }

                    Item { width: parent.width - 170; height: 1 }

                    EqSwitch {
                        objectName: "eqMultiband"
                        isOn: root.multiband.enabled === true
                        Accessible.name: qsTr("Compresor multibanda")
                        onClicked: root.updateMultiband("enabled", !isOn)
                    }
                }

                Row {
                    width: parent.width
                    spacing: 12

                    Column {
                        width: (parent.width - 12) / 2
                        spacing: 4

                        Text {
                            text: qsTr("Cruce grave/medio")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                        }

                        EqNumberField {
                            objectName: "eqLowFrequency"
                            Accessible.name: qsTr("Cruce grave/medio")
                            width: parent.width
                            height: 28
                            minimum: 40; maximum: 1200
                            modelValue: root.multiband.lowCrossoverHz ?? 220
                            suffix: " Hz"
                            onCommitted: value => root.updateMultiband("lowCrossoverHz", value)
                        }
                    }

                    Column {
                        width: (parent.width - 12) / 2
                        spacing: 4

                        Text {
                            text: qsTr("Cruce medio/agudo")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                        }

                        EqNumberField {
                            objectName: "eqHighFrequency"
                            Accessible.name: qsTr("Cruce medio/agudo")
                            width: parent.width
                            height: 28
                            minimum: 800; maximum: 12000
                            modelValue: root.multiband.highCrossoverHz ?? 2800
                            suffix: " Hz"
                            onCommitted: value => root.updateMultiband("highCrossoverHz", value)
                        }
                    }
                }

                Repeater {
                    model: [
                        { key: "low", label: qsTr("Graves") },
                        { key: "mid", label: qsTr("Medios") },
                        { key: "high", label: qsTr("Agudos") }
                    ]

                    Row {
                        required property var modelData
                        readonly property var bandConfig: root.multiband[modelData.key] || ({})
                        width: controls.width
                        spacing: 8

                        Text {
                            width: 58
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.label
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                        }

                        EqNumberField {
                            objectName: "eqThreshold" + "-" + modelData.key
                            Accessible.name: qsTr("Umbral") + " · " + modelData.label
                            width: (parent.width - 58 - 24) / 3
                            height: 28
                            minimum: -60; maximum: 0
                            modelValue: bandConfig.thresholdDb ?? -18
                            decimals: 1
                            suffix: " dB"
                            onCommitted: value => root.updateMultibandBand(modelData.key, "thresholdDb", value)
                        }

                        EqNumberField {
                            objectName: "eqRatio" + "-" + modelData.key
                            Accessible.name: qsTr("Relación") + " · " + modelData.label
                            width: (parent.width - 58 - 24) / 3
                            height: 28
                            minimum: 1; maximum: 20
                            modelValue: bandConfig.ratio ?? 2
                            decimals: 1
                            suffix: ":1"
                            onCommitted: value => root.updateMultibandBand(modelData.key, "ratio", value)
                        }

                        EqNumberField {
                            objectName: "eqMakeup" + "-" + modelData.key
                            Accessible.name: qsTr("Compensación") + " · " + modelData.label
                            width: (parent.width - 58 - 24) / 3
                            height: 28
                            minimum: 0; maximum: 24
                            modelValue: bandConfig.makeupDb ?? 0
                            decimals: 1
                            suffix: " dB"
                            onCommitted: value => root.updateMultibandBand(modelData.key, "makeupDb", value)
                        }
                    }
                }
            }

            Rectangle { visible: root.advancedOpen; width: parent.width; height: 1; color: Theme.border }

            // Parametric bands
            Column {
                visible: root.advancedOpen
                width: parent.width
                spacing: 8

                Row {
                    width: parent.width

                    SectionLabel { caption: qsTr("Paramétrico") }

                    Item { width: parent.width - 220; height: 1 }

                    Text {
                        text: root.parametricBands.length + " / 32"
                        color: Theme.muted
                        font.family: Theme.mono
                        font.pixelSize: 10
                        font.features: { "tnum": 1 }
                    }

                    Item { width: 8; height: 1 }

                    ActionButton {
                        objectName: "eqAddParametric"
                        text: qsTr("Añadir")
                        icon: "plus"
                        small: true
                        enabled: root.parametricBands.length < 32
                        onClicked: root.addParametric()
                    }
                }

                Repeater {
                    model: root.parametricBands

                    Row {
                        id: paramRow
                        required property var modelData
                        required property int index
                        width: controls.width
                        spacing: 6

                        ActionButton {
                            id: kindButton
                            panelOpen: kindMenu.opened
                            width: 86
                            text: {
                                switch (paramRow.modelData.kind) {
                                case "lowShelf": return qsTr("Grave LSC");
                                case "highShelf": return qsTr("Agudo HSC");
                                case "lowPass": return qsTr("Paso bajo");
                                case "highPass": return qsTr("Paso alto");
                                default: return qsTr("Campana");
                                }
                            }
                            small: true
                            onClicked: kindMenu.popup(kindButton, 0, kindButton.height + 4)

                            Menu {
                                id: kindMenu
                                width: 160

                                GestureMenuItem {
                                    text: qsTr("Campana")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "peak")
                                }
                                GestureMenuItem {
                                    text: qsTr("Grave LSC")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "lowShelf")
                                }
                                GestureMenuItem {
                                    text: qsTr("Agudo HSC")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "highShelf")
                                }
                                GestureMenuItem {
                                    text: qsTr("Paso bajo")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "lowPass")
                                }
                                GestureMenuItem {
                                    text: qsTr("Paso alto")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "highPass")
                                }
                            }
                        }

                        EqNumberField {
                            objectName: "eqParamFrequency" + "-" + paramRow.index
                            Accessible.name: qsTr("Frecuencia") + " " + (paramRow.index + 1)
                            width: (paramRow.width - 86 - 30 - 24) / 3
                            height: 26
                            minimum: 20; maximum: 20000
                            modelValue: paramRow.modelData.frequency ?? 1000
                            suffix: " Hz"
                            onCommitted: value => root.updateParametric(paramRow.index, "frequency", value)
                        }

                        EqNumberField {
                            objectName: "eqParamGain" + "-" + paramRow.index
                            Accessible.name: qsTr("Ganancia") + " " + (paramRow.index + 1)
                            width: (paramRow.width - 86 - 30 - 24) / 3
                            height: 26
                            minimum: -24; maximum: 24
                            modelValue: paramRow.modelData.gainDb ?? 0
                            decimals: 1
                            suffix: " dB"
                            onCommitted: value => root.updateParametric(paramRow.index, "gainDb", value)
                        }

                        EqNumberField {
                            objectName: "eqParamQ" + "-" + paramRow.index
                            Accessible.name: qsTr("Factor Q") + " " + (paramRow.index + 1)
                            width: (paramRow.width - 86 - 30 - 24) / 3
                            height: 26
                            minimum: 0.1; maximum: 18
                            modelValue: paramRow.modelData.q ?? 1
                            decimals: 2
                            prefix: "Q "
                            onCommitted: value => root.updateParametric(paramRow.index, "q", value)
                        }

                        IconButton {
                            icon: "trash"
                            tooltip: qsTr("Quitar banda")
                            buttonSize: 24
                            iconSize: 11
                            onClicked: root.removeParametric(paramRow.index)
                        }
                    }
                }

                Text {
                    width: parent.width
                    visible: root.parametricBands.length === 0
                    text: qsTr("Sin bandas paramétricas. Añade una para esculpir una frecuencia concreta.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
        }
    }
}
