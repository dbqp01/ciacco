pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Column {
    id: colors
    required property var store
    required property bool stacked
    readonly property var settings: store.settings || ({})
    readonly property string accent: String(settings.accentColor || "").toLowerCase()
    readonly property string fallback: String(settings.fallbackAccentColor || "").toLowerCase()
    readonly property bool follows: settings.followAlbumCoverColor === true
    readonly property var modes: [
        { label: qsTr("Oscuro"), value: "dark" },
        { label: qsTr("Claro"), value: "light" },
        { label: qsTr("Sistema"), value: "system" }
    ]
    // v4 color.ts: the chip is the palette's primary, not necessarily its accent.
    readonly property var palettes: [
        { label: "Ciacco", chip: "#f2f2f2", value: "#ededed" },
        { label: "Zune", chip: "#f78f1e", value: "#f0266f" },
        { label: "Naughty", chip: "#f5004a", value: "#f5004a" },
        { label: "Nord", chip: "#5e81ac", value: "#88c0d0" },
        { label: "Palenight", chip: "#c792ea", value: "#a682ff" },
        { label: "Sunset", chip: "#ff7b54", value: "#f26a4b" },
        { label: "Emerald", chip: "#10b981", value: "#10b981" },
        { label: "Rosé Pine", chip: "#ebbcba", value: "#e0869a" }
    ]
    readonly property var backups: ["#ededed", "#6260e3", "#f0266f", "#f5004a",
                                    "#f78f1e", "#10b981", "#3fdcdd", "#88c0d0"]
        .map(hex => ({ label: hex, value: hex, chip: hex }))
    property bool customOpen: false
    spacing: 8

    function chooseAccent(hex) {
        if (!follows && hex === accent) return true;
        // Commit the pair once, from the current snapshot, not a pre-edit copy.
        const next = store.clone(settings);
        next.accentColor = hex;
        next.followAlbumCoverColor = false;
        return store.saveSettings(next);
    }

    function chooseFallback(hex) {
        return hex === fallback || store.setSetting("fallbackAccentColor", hex);
    }

    Text {
        x: colors.stacked ? 0 : 16
        height: 20
        verticalAlignment: Text.AlignVCenter
        text: qsTr("Tema y color")
        color: colors.stacked ? Theme.textSecondary : Theme.muted
        font.family: Theme.font
        font.pixelSize: 14
        font.weight: colors.stacked ? 600 : 400
    }

    Rectangle {
        width: colors.width
        height: rows.height + (colors.stacked ? 0 : 2)
        radius: 12
        color: colors.stacked ? "transparent" : Theme.glassCard
        border.width: colors.stacked ? 0 : 1
        border.color: Theme.glassBorder

        Column {
            id: rows
            x: colors.stacked ? 0 : 1
            y: x
            width: parent.width - 2 * x

            ToneLine {
                title: qsTr("Tema")
                Choices {
                    name: "themeMode"
                    label: qsTr("Tema")
                    options: colors.modes
                    value: colors.settings.theme || "dark"
                    swatches: false
                    onChosen: key => {
                        if (key !== value) colors.store.setSetting("theme", key);
                    }
                }
            }
            ToneLine {
                title: qsTr("Paleta")
                hint: palette.selected < 0 ? qsTr("Personalizada") : colors.palettes[palette.selected].label
                Choices {
                    id: palette
                    name: "themePalette"
                    label: qsTr("Paleta")
                    options: colors.palettes
                    value: colors.accent
                    onChosen: hex => colors.chooseAccent(hex)
                }
            }
            ToneLine {
                title: qsTr("Color del álbum")
                hint: qsTr("El acento sigue la portada que suena")
                beside: true
                Switch {
                    id: album
                    objectName: "themeFollowAlbum"
                    Accessible.name: qsTr("Color del álbum")
                    Accessible.role: Accessible.CheckBox
                    Keys.onShortcutOverride: event => {
                        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
                    }
                    width: 44
                    height: 26
                    padding: 0
                    checked: colors.follows
                    onToggled: {
                        if (!colors.store.setSetting("followAlbumCoverColor", checked))
                            checked = Qt.binding(() => colors.follows);
                    }
                    indicator: Rectangle {
                        anchors.fill: parent
                        radius: height / 2
                        color: album.checked ? Theme.accent : Theme.active
                        border.width: album.visualFocus ? 2 : 1
                        border.color: album.visualFocus ? Theme.focusRing : Theme.border
                        Rectangle {
                            x: 3 + 18 * album.visualPosition
                            y: 3
                            width: 20
                            height: 20
                            radius: 10
                            color: album.checked ? Theme.accentText : Theme.textSecondary
                            Behavior on x { enabled: !album.down; NumberAnimation { duration: Theme.durFast } }
                        }
                    }
                }
            }
            ToneLine {
                title: qsTr("Color de respaldo")
                hint: qsTr("Se usa al seguir la carátula si esta no da un color")
                Choices {
                    name: "themeFallback"
                    label: qsTr("Color de respaldo")
                    options: colors.backups
                    value: colors.fallback
                    onChosen: hex => colors.chooseFallback(hex)
                }
            }

            Button {
                id: more
                objectName: "themeCustom"
                width: rows.width
                height: 48
                leftPadding: colors.stacked ? 0 : 16
                rightPadding: leftPadding
                text: qsTr("Colores personalizados")
                Accessible.expanded: colors.customOpen
                onClicked: colors.customOpen = !colors.customOpen
                background: Rectangle {
                    color: more.hovered ? Theme.hover : "transparent"
                    border.width: more.visualFocus ? 2 : 0
                    border.color: Theme.focusRing
                    radius: 8
                }
                contentItem: Item {
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: more.text
                        font.family: Theme.font
                        font.pixelSize: 15
                        color: Theme.text
                    }
                    AppIcon {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: 16
                        height: 16
                        name: "chevron-down"
                        rotation: colors.customOpen ? 180 : 0
                        color: Theme.textSecondary
                        Behavior on rotation { NumberAnimation { duration: Theme.durFast } }
                    }
                }
            }
            Loader {
                active: colors.customOpen
                width: rows.width
                sourceComponent: Column {
                    width: rows.width
                    HexLine { title: qsTr("Acento"); backup: false }
                    HexLine { title: qsTr("Respaldo"); backup: true }
                }
            }
        }
    }

    component ToneLine: Item {
        id: line
        required property string title
        property string hint: ""
        property bool beside: false
        default property alias action: slot.data
        readonly property bool wrap: colors.stacked && !beside
        readonly property int inset: colors.stacked ? 0 : 16
        width: rows.width
        height: Math.max(48, 16 + (wrap ? caption.height + 10 + slot.height : Math.max(caption.height, slot.height)))

        Column {
            id: caption
            x: line.inset
            y: line.wrap ? 8 : (line.height - height) / 2
            width: line.wrap ? line.width : slot.x - x - 16
            spacing: 2
            Text {
                width: parent.width
                height: Math.max(22, implicitHeight)
                verticalAlignment: Text.AlignVCenter
                text: line.title
                font.family: Theme.font
                font.pixelSize: 15
                color: Theme.text
                wrapMode: Text.WordWrap
            }
            Text {
                width: parent.width
                height: Math.max(17, implicitHeight)
                text: line.hint
                visible: !!text
                font.family: Theme.font
                font.pixelSize: 12
                color: Theme.muted
                wrapMode: Text.WordWrap
            }
        }
        Item {
            id: slot
            x: line.width - line.inset - width
            y: line.wrap ? caption.y + caption.height + 10 : (line.height - height) / 2
            width: line.wrap ? line.width : childrenRect.width
            height: childrenRect.height
        }
        Rectangle { anchors.bottom: parent.bottom; width: line.width; height: 1; color: Theme.border }
    }

    component Choices: Flow {
        id: group
        required property string name
        required property string label
        required property var options
        required property string value
        property bool swatches: true
        readonly property int selected: options.findIndex(option => option.value === value)
        readonly property int target: colors.stacked ? 44 : 30
        readonly property real segmentWidth: options.reduce((n, option) => n + Math.ceil(metrics.advanceWidth(option.label)) + 24, 0)
        width: colors.stacked ? rows.width : swatches ? options.length * (target + 2) - 2 : segmentWidth + 4
        spacing: swatches ? 2 : colors.stacked ? 8 : 0
        padding: swatches || colors.stacked ? 0 : 2
        Accessible.role: Accessible.Grouping
        Accessible.name: label
        signal chosen(string key)

        FontMetrics { id: metrics; font.family: Theme.font; font.pixelSize: 14 }
        Repeater {
            id: buttons
            model: group.options
            Rectangle {
                id: option
                required property int index
                required property var modelData
                readonly property bool selected: index === group.selected
                objectName: group.name + "-" + index
                activeFocusOnTab: index === Math.max(0, group.selected)
                Accessible.name: modelData.label
                Accessible.role: Accessible.RadioButton
                Accessible.checkable: true
                Accessible.checked: selected
                Accessible.onPressAction: choose(index)
                radius: group.swatches || colors.stacked ? height / 2 : 2
                height: group.swatches ? group.target : colors.stacked ? 44 : 28
                width: group.swatches ? group.target : colors.stacked
                    ? (group.width - (buttons.count - 1) * group.spacing) / buttons.count
                    : Math.ceil(metrics.advanceWidth(modelData.label)) + 24
                color: group.swatches ? "transparent" : selected ? (colors.stacked ? Theme.accent : Theme.active)
                       : hover.hovered ? Theme.hover : "transparent"
                border.width: group.swatches && selected ? 2 : (!group.swatches && colors.stacked ? 1 : 0)
                border.color: group.swatches ? Theme.text : Theme.borderStrong
                scale: group.swatches && tap.pressed ? 0.9 : 1
                Behavior on scale { NumberAnimation { duration: Theme.motion ? 140 : 0; easing.type: Easing.OutQuart } }

                function choose(to) {
                    const targetItem = buttons.itemAt(to);
                    if (!targetItem) return;
                    targetItem.forceActiveFocus(Qt.TabFocusReason);
                    group.chosen(targetItem.modelData.value);
                }
                Rectangle {
                    visible: group.swatches
                    anchors.centerIn: parent
                    width: colors.stacked ? 26 : 20
                    height: width
                    radius: width / 2
                    color: option.modelData.chip || "transparent"
                    border.color: Theme.borderStrong
                }
                Text {
                    anchors.centerIn: parent
                    visible: !group.swatches
                    font: metrics.font
                    text: option.modelData.label
                    color: !option.selected ? Theme.textSecondary : colors.stacked ? Theme.accentText : Theme.text
                }
                Rectangle {
                    visible: option.activeFocus
                    anchors.fill: parent
                    anchors.margins: -2
                    color: "transparent"
                    radius: parent.radius + 2
                    border.color: Theme.focusRing
                }
                HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                TapHandler { id: tap; onTapped: option.choose(option.index) }
                ToolTip.visible: group.swatches && hover.hovered
                ToolTip.delay: 450
                ToolTip.text: modelData.label
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
                }
                Keys.onPressed: event => {
                    if (event.modifiers !== Qt.NoModifier) return;
                    const count = buttons.count;
                    let to = index;
                    switch (event.key) {
                    case Qt.Key_Left: case Qt.Key_Up: to = (index + count - 1) % count; break;
                    case Qt.Key_Right: case Qt.Key_Down: to = (index + 1) % count; break;
                    case Qt.Key_Home: to = 0; break;
                    case Qt.Key_End: to = count - 1; break;
                    case Qt.Key_Enter: case Qt.Key_Return: case Qt.Key_Space: break;
                    default: return;
                    }
                    event.accepted = true;
                    option.choose(to);
                }
            }
        }
    }

    component HexLine: ToneLine {
        id: hexLine
        required property bool backup
        Row {
            spacing: 8
            TextField {
                id: field
                objectName: hexLine.backup ? "fallbackHex" : "accentHex"
                readonly property string saved: hexLine.backup ? colors.fallback : colors.accent
                width: 112
                height: 32
                text: saved
                color: Theme.text
                font.family: Theme.mono
                font.pixelSize: 12
                Accessible.name: hexLine.title + " (#RRGGBB)"
                selectByMouse: true
                background: Rectangle {
                    radius: 4
                    color: Theme.searchBg
                    border.color: field.activeFocus ? Theme.focusRing : Theme.borderStrong
                }
                function commit() {
                    const hex = text.trim().toLowerCase();
                    if (!/^#[0-9a-f]{6}$/.test(hex)) {
                        colors.store.showToast(qsTr("Usa un color con formato #RRGGBB."));
                        return;
                    }
                    if (hexLine.backup ? colors.chooseFallback(hex) : colors.chooseAccent(hex))
                        text = saved;
                }
                onSavedChanged: text = saved
                onAccepted: commit()
                Keys.onEscapePressed: text = saved
            }
            ActionButton {
                objectName: hexLine.backup ? "applyFallbackHex" : "applyAccentHex"
                small: true
                text: hexLine.backup ? qsTr("Aplicar respaldo") : qsTr("Aplicar acento")
                onClicked: field.commit()
            }
        }
    }
}
