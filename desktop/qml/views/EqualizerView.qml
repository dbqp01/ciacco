import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store
    property Item backdropSource: null

    width: 472

    GlassSurface {
        anchors.fill: parent
        backdropSource: root.backdropSource
        backdropX: parent ? parent.x : root.x
        backdropY: parent ? parent.y : root.y
        tint: Theme.glassDrawer
        borderColor: Theme.glassBorderStrong
        leftBorder: true
        leftHighlight: true
        topHighlight: true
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
    readonly property var eq: store.settings.equalizer || ({})
    property var draftEq: null
    readonly property var currentEq: draftEq !== null ? draftEq
                                                       : (store.settings.equalizer || ({ enabled: false, preset: "Flat",
                                                                                         bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                                                                                         parametricBands: [],
                                                                                         multiband: {}, bassGainDb: 0,
                                                                                         bassFrequencyHz: 105, balance: 0,
                                                                                         loudness: true, autoEq: null,
                                                                                         autoEqEnabled: false }))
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

    function editEq(mutator) {
        const next = cloneEq(currentEq);
        mutator(next);
        draftEq = next;
        eqTimer.restart();
    }

    function flushEq() {
        if (draftEq === null) {
            return;
        }
        const pending = draftEq;
        draftEq = null;
        store.saveEqualizer(pending);
    }

    function saveNow(mutator) {
        eqTimer.stop();
        const next = cloneEq(currentEq);
        mutator(next);
        draftEq = null;
        store.saveEqualizer(next);
    }

    function setBand(index, gain) {
        editEq(function (next) {
            if (!next.bands) {
                next.bands = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            }
            next.bands[index] = gain;
            next.preset = "Custom";
            next.enabled = true;
        });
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
        saveNow(function (next) {
            next.bands = presets[0].values.slice();
            next.preset = "Flat";
        });
    }

    function setEqValue(key, value) {
        saveNow(function (next) { next[key] = value; });
    }

    function setBass(value) {
        editEq(function (next) { next.bassGainDb = value; });
    }

    function setBalance(value) {
        editEq(function (next) { next.balance = value; });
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
        editEq(function (next) {
            if (!next.multiband) {
                next.multiband = {};
            }
            next.multiband[key] = value;
        });
    }

    function updateMultibandBand(band, key, value) {
        editEq(function (next) {
            if (!next.multiband) {
                next.multiband = {};
            }
            if (!next.multiband[band]) {
                next.multiband[band] = {};
            }
            next.multiband[band][key] = value;
        });
    }

    function toNumber(text, fallback, minimum, maximum) {
        const match = String(text).replace(",", ".").match(/-?\d+(?:\.\d+)?/);
        const value = match ? parseFloat(match[0]) : NaN;
        if (isNaN(value)) {
            return fallback;
        }
        return Math.max(minimum, Math.min(maximum, value));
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

    onVisibleChanged: {
        if (!visible) {
            flushEq();
        }
    }

    Item {
        id: header
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 64

        Text {
            x: 19
            y: 15
            text: qsTr("Ecualizador")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 24
            font.weight: 600
        }

        Row {
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2

            ToggleSwitch {
                checked: root.currentEq.enabled === true
                label: qsTr("Activar ecualizador")
                anchors.verticalCenter: parent.verticalCenter
                onToggled: function (value) {
                    root.setEqValue("enabled", value);
                }
            }

            IconButton {
                icon: "close"
                tooltip: qsTr("Cerrar ecualizador")
                buttonSize: 28
                iconSize: 13
                onClicked: {
                    root.flushEq();
                    root.store.eqOpen = false;
                }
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

    Flickable {
        objectName: "eqScroll"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: controls.height + 40
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: controls
            x: 20
            y: 18
            width: parent.width - 40
            spacing: 20

            Text {
                width: parent.width
                text: qsTr("Se aplica en el motor de audio en tiempo real. Editar aquí guarda el perfil predeterminado; tu biblioteca no se modifica.")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            // Per-track override (keyed by the audio hash in the core DB)
            Column {
                width: parent.width
                spacing: 8

                SectionLabel { caption: qsTr("Ajuste para esta canción") }

                Text {
                    width: parent.width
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
                        text: qsTr("Guardar para esta canción")
                        icon: "check"
                        small: true
                        enabled: root.store.currentId >= 0
                        onClicked: root.saveTrackOverride()
                    }

                    ActionButton {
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

            Rectangle { width: parent.width; height: 1; color: Theme.border }

            Item {
                width: parent.width
                height: 30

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
                    width: Math.min(204, Math.max(128, presetCaption.implicitWidth + 40))
                    model: root.presets
                    textRole: "label"
                    valueRole: "key"
                    currentIndex: root.presetIndex
                    displayText: root.presetLabel
                    Accessible.name: qsTr("Ajuste del ecualizador")
                    wheelEnabled: false
                    onActivated: index => root.applyPreset(index)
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
                        color: Theme.text
                        elide: Text.ElideRight
                        verticalAlignment: Text.AlignVCenter
                        font.family: Theme.font; font.pixelSize: 12
                    }
                    indicator: AppIcon {
                        name: "chevron-down"
                        anchors.right: parent.right; anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        width: 13; height: 13; color: Theme.textSecondary
                    }
                    background: Rectangle {
                        radius: 4
                        color: preset.hovered ? Theme.active : Theme.hover
                        border.color: preset.visualFocus ? Theme.focusRing : "transparent"
                    }
                    delegate: ItemDelegate {
                        id: choice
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
                            color: Theme.text
                            font.family: Theme.font; font.pixelSize: 12
                            font.weight: choice.Accessible.selected ? Font.DemiBold : Font.Normal
                            verticalAlignment: Text.AlignVCenter
                        }
                        AppIcon {
                            name: "check"
                            anchors.right: parent.right; anchors.rightMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            width: 13; height: 13; color: Theme.text
                            visible: choice.Accessible.selected
                        }
                        background: Rectangle {
                            radius: 4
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
                        background: Rectangle {
                            radius: 8
                            color: Theme.elevated
                            border.color: Theme.border
                        }
                    }
                }

                ActionButton {
                    objectName: "eqResetBands"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Restablecer")
                    Accessible.description: qsTr("Poner todas las bandas en 0 dB")
                    icon: "refresh"
                    small: true
                    onClicked: root.resetBands()
                }
            }

            // Bands
            Column {
                width: parent.width
                spacing: 10

                Item {
                    width: parent.width
                    height: 18

                    SectionLabel {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        caption: qsTr("10 BANDAS")
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("−12 / +12 dB")
                        color: Theme.faint
                        font.family: Theme.mono
                        font.pixelSize: 10
                    }
                }

                Item {
                    width: parent.width
                    height: 174

                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 5

                        Repeater {
                            model: 10

                            EqBandSlider {
                                required property int index
                                objectName: "eqBand-" + index
                                gainDb: root.bands[index] !== undefined ? root.bands[index] : 0
                                label: root.frequencies[index]
                                onMoved: function (value) { root.setBand(index, value); }
                            }
                        }
                    }
                }

                Text {
                    width: parent.width
                    text: root.currentEq.enabled
                          ? qsTr("Activo: el motor aplica esta curva a la reproducción actual.")
                          : qsTr("Desactivado: los valores se guardan pero no se aplican.")
                    color: root.currentEq.enabled ? Theme.textSecondary : Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }

            Rectangle { width: parent.width; height: 1; color: Theme.border }

            // Bass / balance / loudness
            Column {
                width: parent.width
                spacing: 12

                SectionLabel { caption: qsTr("Tono") }

                ValueSlider {
                    objectName: "eqBassGain"
                    width: parent.width
                    minimum: -12
                    maximum: 12
                    stepSize: 1
                    value: root.currentEq.bassGainDb || 0
                    label: qsTr("Graves")
                    valueText: (root.currentEq.bassGainDb > 0 ? "+" : "")
                               + (root.currentEq.bassGainDb !== undefined ? root.currentEq.bassGainDb.toFixed(1) : "0.0") + " dB"
                    onMoved: function (value) { root.setBass(value); }
                }

                ValueSlider {
                    objectName: "eqBassFrequency"
                    width: parent.width
                    minimum: 40
                    maximum: 250
                    stepSize: 5
                    value: root.currentEq.bassFrequencyHz ?? 105
                    label: qsTr("Frecuencia del Bass Tuner")
                    valueText: Math.round(value) + " Hz"
                    onMoved: value => root.editEq(next => next.bassFrequencyHz = value)
                }

                ValueSlider {
                    objectName: "eqBalance"
                    width: parent.width
                    minimum: -1
                    maximum: 1
                    stepSize: 0.05
                    value: root.currentEq.balance || 0
                    label: qsTr("Balance")
                    valueText: Math.abs(root.currentEq.balance || 0) < 0.02
                               ? qsTr("Centro")
                               : (root.currentEq.balance < 0
                                  ? qsTr("Izquierda ") + Math.round(Math.abs(root.currentEq.balance) * 100) + "%"
                                  : qsTr("Derecha ") + Math.round(root.currentEq.balance * 100) + "%")
                    onMoved: function (value) { root.setBalance(value); }
                }

                SettingRow {
                    width: parent.width
                    title: qsTr("Sonoridad")
                    subtitle: qsTr("Compensa el oído a volúmenes bajos.")

                    ToggleSwitch {
                        checked: root.currentEq.loudness === true
                        label: qsTr("Sonoridad")
                        onToggled: function (value) { root.setEqValue("loudness", value); }
                    }
                }
            }

            Rectangle { width: parent.width; height: 1; color: Theme.border }

            // AutoEQ
            Column {
                width: parent.width
                spacing: 10

                SectionLabel { caption: qsTr("AUTO EQ") }

                Row {
                    width: parent.width
                    spacing: 8

                    TextField {
                        id: autoEqQuery
                        width: parent.width - searchButton.width - 8
                        height: 30
                        placeholderText: qsTr("Buscar modelo de auriculares…")
                        color: Theme.text
                        placeholderTextColor: Theme.muted
                        selectionColor: Theme.accent
                        selectedTextColor: Theme.accentText
                        font.family: Theme.font
                        font.pixelSize: 12
                        background: Rectangle {
                            radius: Theme.radiusSm
                            color: Theme.searchBg
                            border.width: 1
                            border.color: autoEqQuery.activeFocus ? Theme.accentRing : Theme.border
                        }
                        onAccepted: root.store.searchAutoEq(text)
                    }

                    ActionButton {
                        id: searchButton
                        text: root.store.autoEqSearching ? qsTr("Buscando…") : qsTr("Buscar")
                        icon: "search"
                        small: true
                        enabled: !root.store.autoEqSearching && autoEqQuery.text.trim().length > 0
                        onClicked: root.store.searchAutoEq(autoEqQuery.text)
                    }
                }

                Column {
                    width: parent.width
                    spacing: 2
                    visible: root.store.autoEqModels.length > 0

                    Repeater {
                        model: root.store.autoEqModels.slice(0, 8)

                        Rectangle {
                            id: modelRow
                            required property var modelData
                            width: parent.width
                            height: 30
                            radius: Theme.radiusSm
                            color: modelPointer.containsMouse ? Theme.hover : "transparent"

                            Text {
                                x: 8
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 24
                                text: modelRow.modelData.name
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }

                            MouseArea {
                                id: modelPointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.store.loadAutoEqProfile(modelRow.modelData.path)
                            }
                        }
                    }
                }

                Rectangle {
                    width: parent.width
                    height: 78
                    radius: Theme.radiusSm
                    color: Theme.cardBg
                    border.width: 1
                    border.color: Theme.border
                    visible: root.currentEq.autoEq !== null && root.currentEq.autoEq !== undefined

                    Column {
                        x: 12
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 3

                        Text {
                            text: root.currentEq.autoEq ? root.currentEq.autoEq.name : ""
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: 600
                        }

                        Text {
                            text: {
                                if (!root.currentEq.autoEq) {
                                    return "";
                                }
                                const filters = root.currentEq.autoEq.filters || [];
                                return qsTr("Preamp ") + (root.currentEq.autoEq.preampDb || 0).toFixed(1)
                                        + qsTr(" dB  /  ") + filters.length
                                        + (filters.length === 1 ? qsTr(" filtro") : qsTr(" filtros"));
                            }
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                        }

                        Row {
                            spacing: 8

                            ToggleSwitch {
                                checked: root.currentEq.autoEqEnabled === true
                                label: qsTr("Usar AutoEQ")
                                onToggled: function (value) { root.setEqValue("autoEqEnabled", value); }
                            }

                            ActionButton {
                                text: qsTr("Quitar")
                                small: true
                                destructive: true
                                onClicked: root.saveNow(function (next) {
                                    next.autoEq = null;
                                    next.autoEqEnabled = false;
                                })
                            }
                        }
                    }
                }

                Text {
                    width: parent.width
                    visible: root.currentEq.autoEq === null || root.currentEq.autoEq === undefined
                    text: qsTr("Busca el perfil de tus auriculares y aplícalo aquí. El archivo original no se modifica.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Row {
                    spacing: 8
                    visible: root.store.autoEqProfile !== null

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Cargado: ") + (root.store.autoEqProfile ? root.store.autoEqProfile.name : "")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 11
                    }

                    ActionButton {
                        text: qsTr("Aplicar")
                        icon: "check"
                        small: true
                        primary: true
                        onClicked: root.store.applyAutoEqProfile(root.store.autoEqProfile)
                    }
                }
            }

            Rectangle { width: parent.width; height: 1; color: Theme.border }

            // Multiband compressor
            Column {
                width: parent.width
                spacing: 10

                Row {
                    width: parent.width

                    SectionLabel { caption: qsTr("Multibanda") }

                    Item { width: parent.width - 170; height: 1 }

                    ToggleSwitch {
                        checked: root.multiband.enabled === true
                        label: qsTr("Compresor multibanda")
                        onToggled: function (value) {
                            root.updateMultiband("enabled", value);
                        }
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

                        TextField {
                            width: parent.width
                            height: 28
                            text: (root.multiband.lowCrossoverHz || 220).toFixed(0) + " Hz"
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 11
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateMultiband("lowCrossoverHz",
                                                                    root.toNumber(text, 220, 40, 1200))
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

                        TextField {
                            width: parent.width
                            height: 28
                            text: (root.multiband.highCrossoverHz || 2800).toFixed(0) + " Hz"
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 11
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateMultiband("highCrossoverHz",
                                                                    root.toNumber(text, 2800, 800, 12000))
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
                        width: controls.width - 40
                        spacing: 8

                        Text {
                            width: 58
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.label
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                        }

                        TextField {
                            width: (parent.width - 58 - 24) / 3
                            height: 28
                            text: (bandConfig.thresholdDb !== undefined ? bandConfig.thresholdDb : -18).toFixed(1) + " dB"
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 11
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateMultibandBand(modelData.key, "thresholdDb",
                                                                        root.toNumber(text, -18, -60, 0))
                        }

                        TextField {
                            width: (parent.width - 58 - 24) / 3
                            height: 28
                            text: (bandConfig.ratio !== undefined ? bandConfig.ratio : 2).toFixed(1) + ":1"
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 11
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateMultibandBand(modelData.key, "ratio",
                                                                        root.toNumber(text, 2, 1, 20))
                        }

                        TextField {
                            width: (parent.width - 58 - 24) / 3
                            height: 28
                            text: (bandConfig.makeupDb !== undefined ? bandConfig.makeupDb : 0).toFixed(1) + " dB"
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 11
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateMultibandBand(modelData.key, "makeupDb",
                                                                        root.toNumber(text, 0, 0, 24))
                        }
                    }
                }
            }

            Rectangle { width: parent.width; height: 1; color: Theme.border }

            // Parametric bands
            Column {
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
                    }

                    Item { width: 8; height: 1 }

                    ActionButton {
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
                        width: controls.width - 40
                        spacing: 6

                        ActionButton {
                            id: kindButton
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

                                MenuItem {
                                    text: qsTr("Campana")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "peak")
                                }
                                MenuItem {
                                    text: qsTr("Grave LSC")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "lowShelf")
                                }
                                MenuItem {
                                    text: qsTr("Agudo HSC")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "highShelf")
                                }
                                MenuItem {
                                    text: qsTr("Paso bajo")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "lowPass")
                                }
                                MenuItem {
                                    text: qsTr("Paso alto")
                                    onTriggered: root.updateParametric(paramRow.index, "kind", "highPass")
                                }
                            }
                        }

                        TextField {
                            width: (paramRow.width - 86 - 30 - 24) / 3
                            height: 26
                            text: Math.round(paramRow.modelData.frequency) + " Hz"
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 10
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateParametric(paramRow.index, "frequency",
                                                                    root.toNumber(text, 1000, 20, 20000))
                        }

                        TextField {
                            width: (paramRow.width - 86 - 30 - 24) / 3
                            height: 26
                            text: (paramRow.modelData.gainDb !== undefined ? paramRow.modelData.gainDb : 0).toFixed(1) + " dB"
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 10
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateParametric(paramRow.index, "gainDb",
                                                                    root.toNumber(text, 0, -24, 24))
                        }

                        TextField {
                            width: (paramRow.width - 86 - 30 - 24) / 3
                            height: 26
                            text: "Q " + (paramRow.modelData.q !== undefined ? paramRow.modelData.q : 1).toFixed(2)
                            color: Theme.text
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.accentText
                            font.family: Theme.mono
                            font.pixelSize: 10
                            background: Rectangle {
                                radius: Theme.radiusSm
                                color: Theme.searchBg
                                border.width: 1
                                border.color: Theme.border
                            }
                            onEditingFinished: root.updateParametric(paramRow.index, "q",
                                                                    root.toNumber(text, 1, 0.1, 18))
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
