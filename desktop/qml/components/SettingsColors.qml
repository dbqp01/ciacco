pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Column {
    id: colors
    required property var store
    required property bool stacked
    property bool compact: false
    property var glyphFits: _ => true
    signal motionRequested()
    function focusMotionLink() { motionLink.forceActiveFocus(Qt.TabFocusReason); }
    readonly property real posterHeight: Window.window && Window.window.height < 690 ? 82 : 115
    readonly property color ink: Theme.accentInk
    readonly property var settings: store.settings || ({})
    readonly property string accent: String(settings.accentColor || "").toLowerCase()
    readonly property string fallback: String(settings.fallbackAccentColor || "").toLowerCase()
    readonly property bool follows: settings.followAlbumCoverColor === true
    readonly property var modes: [
        { label: qsTr("Oscuro"), value: "dark" },
        { label: qsTr("Claro"), value: "light" },
        { label: qsTr("Sistema"), value: "system" }
    ]
    // The chip previews the primary color; selecting it applies the palette accent.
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
    onVisibleChanged: if (!visible) customOpen = false
    spacing: 13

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

    Item {
        width: parent.width
        height: Math.max(32, title.implicitHeight)
        Text {
            id: title
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Tema y color")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: colors.width < 376 ? 20 : 23
            font.weight: 620
            font.letterSpacing: -.32
        }
        ActionButton {
            id: motionLink
            objectName: "settingsJumpMotion"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: colors.compact
            text: qsTr("Ir a Luz y movimiento")
            small: true
            onClicked: colors.motionRequested()
        }
    }

    Column {
        id: rows
        width: parent.width
        spacing: 6

        ToneLine {
            title: qsTr("Tema")
            showCaption: colors.compact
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
            hint: !colors.follows ? qsTr("Usar el color de la portada")
                  : Theme.hasAmbientColor ? qsTr("Acento de la portada actual") : qsTr("Sin portada, se usa el respaldo")
            beside: true
            Switch {
                id: album
                hoverEnabled: true
                ButtonGesture {
                    id: albumScore
                    hovered: album.hovered
                    held: album.down
                }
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
                        readonly property real stretch: 3 * albumScore.approach + 5 * albumScore.press
                        x: 3 + (18 - stretch) * album.visualPosition
                        y: 3
                        width: 20 + stretch
                        height: 20
                        radius: 10
                        color: album.checked ? Theme.accentText : Theme.textSecondary
                        Behavior on x { enabled: !album.down && Theme.motion; NumberAnimation { duration: Theme.durFast } }
                    }
                }
            }
        }
        ToneLine {
            title: qsTr("Color de respaldo")
            hint: qsTr("Para portadas sin un color útil")
            Choices {
                name: "themeFallback"
                label: qsTr("Color de respaldo")
                options: colors.backups
                value: colors.fallback
                onChosen: hex => colors.chooseFallback(hex)
            }
        }

        GestureButton {
            id: more
            textCue: false
            panelOpen: colors.customOpen
            objectName: "themeCustom"
            width: rows.width
            height: 48
            leftPadding: 0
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
                    id: customGlyph
                    visible: colors.glyphFits(customGlyph)
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: 16
                    height: 16
                    name: "chevron-down"
                    gesture: more.gesture
                    rotation: colors.customOpen ? 180 : 0
                    color: Theme.textSecondary
                    Behavior on rotation { NumberAnimation { duration: Theme.motion ? Theme.durFast : 0 } }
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
        Rectangle {
            id: contrastExample
            readonly property color cover: "#48236b"
            readonly property color effective: colors.follows ? cover : (colors.accent || Theme.accent)
            width: parent.width
            height: 40
            radius: 7
            color: Theme.accentWash(Theme.elevated, effective, .46, 1)
            Behavior on color {
                enabled: Theme.motion && contrastExample.visible && contrastExample.Window.window?.active === true
                         && !colors.settings.liteMode && !colors.settings.reducedMotion
                ColorAnimation { duration: 220 }
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                x: 8
                spacing: 8
                Rectangle {
                    width: 28; height: 24; radius: 4
                    color: contrastExample.cover
                    AppIcon {
                        id: exampleGlyph
                        visible: colors.glyphFits(exampleGlyph)
                        anchors.centerIn: parent
                        name: "album"
                        width: 13; height: 13
                        color: "#e8beff"
                    }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: colors.follows ? qsTr("Ejemplo · color de portada") : qsTr("Ejemplo · paleta elegida")
                    color: Theme.foregroundOn(Theme.text, [contrastExample.color, contrastExample.color], 4.7, Theme.text)
                    font.family: Theme.font
                    font.pixelSize: 11
                }
            }
        }

    }

    component ToneLine: Item {
        id: line
        required property string title
        property string hint: ""
        property bool beside: false
        property bool showCaption: true
        default property alias action: slot.data
        readonly property bool wrap: showCaption && colors.stacked && !beside
        readonly property int inset: 0
        width: rows.width
        height: !showCaption ? slot.height : Math.max(52,
            16 + (wrap ? caption.height + 10 + slot.height : Math.max(caption.height, slot.height)))

        Column {
            id: caption
            visible: line.showCaption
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
                color: Theme.textSecondary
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
        Rectangle {
            anchors.bottom: parent.bottom
            width: line.width; height: 1
            visible: line.showCaption
            color: Theme.border
        }
    }

    // Every choice group fits one row. Flow can wrap the third sleeve
    // when a fractional third rounds up by a subpixel at 125% scaling.
    component Choices: Row {
        id: group
        required property string name
        required property string label
        required property var options
        required property string value
        property bool swatches: true
        readonly property int selected: options.findIndex(option => option.value === value)
        // Keep a 24 px hit target and space for the label next to eight colors.
        readonly property bool compactTheme: !swatches && colors.compact
        readonly property int target: colors.stacked ? Math.min(44, Math.max(30, Math.floor((rows.width - 14) / 8))) : 30
        width: compactTheme ? Math.min(rows.width, 348)
                            : colors.stacked || !swatches ? rows.width : options.length * (target + 2) - 2
        spacing: swatches ? 2 : 8
        padding: 0
        Accessible.role: Accessible.Grouping
        Accessible.name: label
        signal chosen(string key)

        Repeater {
            id: buttons
            model: group.options
            Control {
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
                Accessible.onPressAction: choose(index, false)
                height: group.swatches ? group.target : group.compactTheme ? 38 : colors.posterHeight + 43
                width: group.swatches ? group.target
                    : (group.width - (buttons.count - 1) * group.spacing) / buttons.count
                padding: 0
                background: Rectangle {
                    radius: group.swatches ? height / 2 : 10
                    color: group.swatches ? "transparent" : option.selected ? Theme.accentSoft
                         : hover.hovered ? Theme.hover : "transparent"
                    border.width: option.visualFocus ? 2 : 0
                    border.color: Theme.focusRing
                    Behavior on color { ColorAnimation { duration: Theme.durFast } }
                }
                ButtonGesture {
                    id: colorScore
                    hovered: hover.hovered
                    held: tap.pressed
                }
                function choose(to, pointer) {
                    const targetItem = buttons.itemAt(to);
                    if (!targetItem) return;
                    if (to === index) colorScore.activate();
                    targetItem.forceActiveFocus(pointer ? Qt.MouseFocusReason : Qt.TabFocusReason);
                    group.chosen(targetItem.modelData.value);
                }

                Loader {
                    active: group.swatches
                    anchors.centerIn: parent
                    width: colors.stacked ? 27 : 22
                    height: width
                    sourceComponent: Rectangle {
                        radius: width / 2
                        color: option.modelData.chip
                        scale: 1 + .12 * colorScore.approach - .13 * colorScore.press
                        border.color: Theme.borderStrong
                        AppIcon {
                            visible: option.selected
                            anchors.centerIn: parent
                            width: 14; height: 14
                            color: Theme.readableInk(parent.color)
                            name: "check"
                            strokeWidth: 2.5
                            gesture: colorScore
                        }
                    }
                }

                Loader {
                    active: group.compactTheme
                    anchors.fill: parent
                    sourceComponent: Item {
                        Row {
                            anchors.centerIn: parent
                            spacing: 6
                            Rectangle {
                                width: 14; height: 14; radius: 4
                                anchors.verticalCenter: parent.verticalCenter
                                border.color: Theme.textSecondary
                                gradient: Gradient {
                                    orientation: Gradient.Horizontal
                                    GradientStop {
                                        position: .49
                                        color: option.modelData.value === "light" ? "#f6f4ff" : "#211e2d"
                                    }
                                    GradientStop {
                                        position: .5
                                        color: option.modelData.value === "dark" ? "#211e2d" : "#f6f4ff"
                                    }
                                }
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: option.modelData.label
                                color: option.selected ? Theme.text : Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: option.selected ? 650 : 500
                            }
                            AppIcon {
                                id: themeCheck
                                visible: option.selected && option.width >= 89 && colors.glyphFits(themeCheck)
                                anchors.verticalCenter: parent.verticalCenter
                                width: 12; height: 12
                                name: "check"
                                color: colors.ink
                            }
                        }
                    }
                }

                // Compare the same sleeve in the three themes. On hover the
                // record slips out; changing palette recolors the label.
                Loader {
                    active: !group.swatches && !group.compactTheme
                    anchors.fill: parent
                    anchors.margins: 4
                    sourceComponent: Item {
                        Rectangle {
                            id: sleeveTray
                            width: parent.width
                            height: colors.posterHeight
                            radius: 9
                            readonly property bool light: option.modelData.value === "light"
                            readonly property bool dark: option.modelData.value === "dark"
                            readonly property real lift: .07 * colorScore.approach - .04 * colorScore.press
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: sleeveTray.light ? "#fafaff" : "#13121b" }
                                GradientStop { position: .499; color: sleeveTray.light ? "#f5f3fa" : "#201e29" }
                                GradientStop { position: .5; color: sleeveTray.dark ? "#201e29" : "#f5f3fa" }
                                GradientStop { position: 1; color: sleeveTray.dark ? "#12111a" : "#e2e0ea" }
                            }
                            border.color: Theme.glassBorderStrong
                            Item {
                                id: record
                                width: Math.min(sleeveTray.height * .7, sleeveTray.width * .58)
                                height: width
                                anchors.centerIn: parent
                                Rectangle {
                                    height: parent.width * .96
                                    width: height
                                    y: (parent.height - height) / 2
                                    x: parent.width * (.22 + sleeveTray.lift)
                                    radius: width / 2
                                    color: "#100f16"
                                    border.color: "#575361"
                                    Repeater {
                                        model: 5
                                        Rectangle {
                                            required property int index
                                            anchors.centerIn: parent
                                            width: parent.width * (.9 - .112 * index)
                                            height: width
                                            radius: width / 2
                                            color: "transparent"
                                            border.color: "#383645"
                                        }
                                    }
                                    Rectangle {
                                        anchors.centerIn: parent
                                        width: parent.width * .4
                                        height: width
                                        radius: width / 2
                                        color: Theme.accent
                                    }
                                }
                                OnboardingDemoArt {
                                    x: -parent.width * (.2 + sleeveTray.lift)
                                    y: -parent.width * sleeveTray.lift * .6
                                    width: parent.width
                                    height: width
                                    rotation: -4 - colorScore.approach * 4
                                    motion: Theme.motion
                                }
                            }
                        }
                        Row {
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: sleeveTray.height + 9
                            spacing: 5
                            AppIcon {
                                visible: option.selected && option.width >= 90
                                anchors.verticalCenter: parent.verticalCenter
                                width: 13; height: 13
                                name: "check"
                                color: colors.ink
                                gesture: colorScore
                            }
                            Text {
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: option.selected ? 650 : 500
                                text: option.modelData.label
                                color: option.selected || hover.hovered ? Theme.text : Theme.textSecondary
                            }
                        }
                    }
                }
                HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                TapHandler { id: tap; onTapped: option.choose(option.index, true) }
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
                    option.choose(to, false);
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
                font.features: { "tnum": 1 }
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
