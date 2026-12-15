pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Optional visual rehearsal. The panels get display preferences and synthetic
// data, not a Store handle. The exit restores the exact step that opened it.
Item {
    id: lab
    required property bool compact
    required property bool strong
    required property real gutter
    required property string startPage
    required property string modelKey
    required property var phrase
    required property bool canAlign
    required property bool canUseStudio
    required property string saveWarning
    readonly property bool motion: Theme.motion && !strong && visible && !!Window.window?.active
    readonly property color ink: Theme.text
    readonly property color quiet: strong ? ink : Theme.textSecondary
    readonly property color accent: strong ? ink : Theme.light ? "#633ca5" : "#d6bcff"
    objectName: "onboardingWorkshop"
    signal dismissed()
    signal modelPicked(string key)

    readonly property var pages: [
        { key: "links", title: qsTr("Integraciones"), view: integrations },
        { key: "words", title: qsTr("Letras e IA"), view: words }
    ]
    property int section: Math.max(0, pages.findIndex(p => p.key === (startPage === "models" ? "words" : startPage)))
    readonly property var panel: demo.item
    readonly property var entry: panel?.entries[panel.topic]
    readonly property bool end: section === pages.length - 1 && panel?.topic === panel?.entries.length - 1
    readonly property real roomWidth: width - 2 * gutter

    function change(page, topic) {
        explanation.forceActiveFocus(Qt.OtherFocusReason);
        explanation.cancelFlick();
        explanation.contentY = 0;
        section = page;
        if (!panel) return;
        panel.topic = topic;
        panel.choice = 0;
        if (motion) arrive.restart();
    }
    function advance() {
        if (end) { dismissed(); return; }
        if (panel.topic + 1 === panel.entries.length) change(section + 1, 0);
        else change(section, panel.topic + 1);
    }
    function retreat() {
        if (panel.topic > 0) change(section, panel.topic - 1);
        else if (section > 0) {
            change(section - 1, 0);
            panel.topic = panel.entries.length - 1;
        } else dismissed();
    }
    Component.onCompleted: {
        if (startPage === "models" && panel) panel.topic = 2;
        explanation.forceActiveFocus(Qt.OtherFocusReason);
    }
    Keys.onPressed: event => {
        if (event.isAutoRepeat || event.modifiers !== Qt.NoModifier) return;
        if (event.key === Qt.Key_Left) { retreat(); event.accepted = true; }
        if (event.key === Qt.Key_Right) { advance(); event.accepted = true; }
    }
    onMotionChanged: if (!motion && arrive) { arrive.stop(); demo.opacity = 1; demo.y = 0; }
    Connections {
        target: lab.Window.window
        function onActiveFocusItemChanged() {
            const item = lab.Window.window?.activeFocusItem;
            for (let p = item; p; p = p.parent) {
                if (p !== explanation.contentItem) continue;
                const offset = item.mapToItem(explanation, 0, 0).y;
                if (offset < 4) explanation.contentY = Math.max(0, explanation.contentY + offset - 4);
                if (offset + item.height > explanation.height - 4)
                    explanation.contentY = Math.min(Math.max(0, explanation.contentHeight - explanation.height),
                        explanation.contentY + offset + item.height - explanation.height + 4);
                return;
            }
        }
    }

    component Copy: Text {
        width: parent.width
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.family: Theme.font
        font.pixelSize: lab.compact ? 15 : 17
        lineHeight: 1.24
        color: lab.quiet
    }
    component Pick: OnboardingWorkshopButton {
        motion: lab.motion
        accent: lab.accent
        Accessible.role: Accessible.RadioButton
        Accessible.checkable: true
        Accessible.checked: active
        compact: lab.compact
    }

    Row {
        id: bar
        x: lab.gutter
        y: Theme.titlebarHeight + (lab.compact ? 7 : 18)
        spacing: lab.compact ? 4 : 10
        Repeater {
            model: lab.pages
            Pick {
                required property var modelData
                required property int index
                objectName: "workshopSection-" + modelData.key
                text: modelData.title
                active: lab.section === index
                tab: true
                quiet: true
                onClicked: if (!active) lab.change(index, 0)
            }
        }
    }
    OnboardingWorkshopButton {
        objectName: "workshopClose"
        anchors.verticalCenter: bar.verticalCenter
        anchors.right: parent.right
        anchors.rightMargin: lab.gutter
        glyph: "close"
        quiet: true
        motion: lab.motion
        text: qsTr("Salir de la prueba")
        onClicked: lab.dismissed()
    }

    Item {
        id: body
        x: lab.gutter
        y: bar.y + bar.height + 10
        width: lab.roomWidth
        height: actions.y - y - 14
        readonly property real gap: lab.compact ? 34 : 58
        Flickable {
            id: explanation
            objectName: "workshopLesson"
            width: Math.floor((body.width - body.gap) * .47)
            height: parent.height
            contentWidth: width
            contentHeight: Math.max(height, textStack.implicitHeight + 12)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            WheelFlow { view: explanation }
            Column {
                id: textStack
                x: 3
                width: parent.width - 15
                y: Math.max(5, (explanation.height - height) / 2)
                spacing: lab.compact ? 15 : 22
                Flow {
                    width: parent.width
                    spacing: 4
                    Repeater {
                        model: lab.panel?.entries || []
                        Pick {
                            required property var modelData
                            required property int index
                            objectName: "workshopTopic-" + modelData.key
                            text: modelData.name
                            active: lab.panel?.topic === index
                            compact: true
                            quiet: !active
                            onClicked: if (!active) lab.change(lab.section, index)
                        }
                    }
                }
                Copy {
                    color: lab.ink
                    font.family: Theme.display
                    font.pixelSize: lab.compact ? 33 : 42
                    font.letterSpacing: -.95
                    font.weight: 635
                    lineHeight: 1.02
                    text: lab.entry?.title || ""
                }
                Copy { text: lab.entry?.body || "" }
                Flow {
                    width: parent.width
                    spacing: 7
                    Repeater {
                        model: lab.entry?.choices || []
                        Pick {
                            required property var modelData
                            required property int index
                            objectName: "workshopOption-" + index
                            text: modelData
                            active: lab.panel?.choice === index && lab.panel?.optionMatches !== false
                            onClicked: {
                                if (lab.panel.choice === index && lab.panel.repeatChoice)
                                    lab.panel.repeatChoice();
                                else lab.panel.choice = index;
                            }
                        }
                    }
                }
                Loader {
                    width: parent.width
                    sourceComponent: lab.panel?.tools || null
                    visible: !!item
                }
                Copy {
                    text: lab.panel?.hint || ""
                    font.pixelSize: lab.compact ? 13 : 14
                }
            }
        }
        Loader {
            id: demo
            objectName: "workshopDemo"
            x: explanation.width + body.gap
            width: body.width - x
            height: parent.height
            sourceComponent: lab.pages[lab.section].view
        }
        ParallelAnimation {
            id: arrive
            NumberAnimation { target: demo; property: "opacity"; from: .48; to: 1; duration: 210; easing.type: Easing.OutCubic }
            NumberAnimation { target: demo; property: "y"; from: 12; to: 0; duration: 310; easing.type: Easing.OutCubic }
        }
    }
    Item {
        id: actions
        x: lab.gutter
        width: lab.roomWidth
        y: lab.height - height - (lab.compact ? 20 : 32)
        height: 44
        OnboardingWorkshopButton {
            id: previous
            objectName: "workshopBack"
            anchors.verticalCenter: parent.verticalCenter
            motion: lab.motion
            glyph: "arrow-left"
            quiet: true
            text: lab.section || lab.panel?.topic ? qsTr("Anterior") : qsTr("Volver")
            onClicked: lab.retreat()
        }
        Copy {
            anchors.left: previous.right
            anchors.right: next.left
            anchors.margins: 15
            anchors.verticalCenter: parent.verticalCenter
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 13
            text: lab.saveWarning || qsTr("Muestra local  ·  No se publica nada")
            color: lab.saveWarning ? Theme.danger : lab.quiet
        }
        OnboardingWorkshopButton {
            id: next
            objectName: "workshopNext"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            motion: lab.motion
            active: true
            compact: false
            glyph: lab.end ? "check" : "chevron-right"
            text: lab.end ? qsTr("Terminar pruebas") : qsTr("Siguiente prueba")
            onClicked: lab.advance()
        }
    }
    Component { id: integrations; OnboardingWorkshopLinks { ui: lab } }
    Component { id: words; OnboardingWorkshopWords { ui: lab } }
}
