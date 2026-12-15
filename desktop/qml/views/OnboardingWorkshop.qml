pragma ComponentBehavior: Bound
import QtQuick
import "." as Guided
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
    required property var score
    required property var route
    required property int firstMarker
    required property real topInset
    required property color chapterInk
    required property var memory
    required property Item fieldHost
    required property var preferences
    required property int folders
    required property bool scanning
    required property string stationState
    required property string modelKey
    required property var phrase
    required property bool canAlign
    required property bool canUseStudio
    required property string saveWarning
    readonly property bool motion: Theme.motion && !strong && !preferences.reducedMotion
        && !preferences.liteMode && visible && !!Window.window?.active && Window.window.visibility !== Window.Minimized
    readonly property color ink: Theme.text
    readonly property color quiet: strong ? ink : Theme.textSecondary
    readonly property color accent: strong ? ink : guided ? chapterInk : Theme.light ? "#633ca5" : "#d6bcff"
    objectName: "onboardingWorkshop"
    signal dismissed()
    signal coverRequested()
    signal reviewRequested()
    signal folderRequested()
    signal preferencePicked(string key, var value)
    signal modelPicked(string key)
    signal catalogRequested()
    property bool hasCatalog: false
    property real entryShift: 0
    property int direction: 1

    readonly property string track: "La luz aprende a cantar"
    readonly property string artist: "Lía Nácar"
    readonly property string album: "El cielo al revés"
    readonly property bool guided: startPage === "guide"
    readonly property var pages: [
        { key: "library", title: qsTr("Biblioteca"), view: library },
        { key: "audio", title: qsTr("Audio"), view: audio },
        { key: "looks", title: qsTr("Apariencia"), view: looks },
        { key: "words", title: qsTr("Letras e IA"), view: words },
        { key: "sources", title: qsTr("Plugins"), view: sources },
        { key: "links", title: qsTr("Integraciones"), view: integrations }
    ]
    readonly property string firstPage: startPage === "models" ? "words" : startPage
    property int section: Math.max(0, pages.findIndex(p => p.key === firstPage))
    readonly property string chapter: pages[section].key
    readonly property var panel: demo.item
    readonly property var entry: panel?.entries[panel.topic]
    readonly property var guidedCopy: ({
        shelf: qsTr("Elige una carpeta. Ciacco lee tu música sin mover tus archivos."),
        join: qsTr("Ve cómo se superponen dos pistas."),
        themes: qsTr("Cambia la luz, no la canción."),
        style: qsTr("La misma señal dibuja tres formas distintas."),
        timed: qsTr("Compara una línea entera con una letra marcada palabra por palabra."),
        align: qsTr("Si ya tienes la letra, Ciacco puede añadir los tiempos."),
        write: qsTr("Si no hay letra, un modelo puede escribir un borrador a partir de la voz."),
        edit: qsTr("Mueve una marca y mira cómo cambia el momento en que entra la palabra."),
        overview: qsTr("La misma canción puede salir de la ventana sin salir de Ciacco."),
        radio: qsTr("Los complementos añaden fuentes sin cambiar tu biblioteca.")
    })
    readonly property int marker: panel ? score.findIndex(p => p.page === section && p.topic === panel.topic) : firstMarker
    readonly property int position: Math.max(0, route.indexOf(marker))
    readonly property bool end: !guided || position === route.length - 1
    readonly property real roomWidth: width - 2 * gutter

    // A single panel is mounted at a time. Retain its small, inert selections
    // when going back, never a pointer to a player, account or file.
    function remember() {
        if (!guided || !panel) return;
        const saved = memory[chapter] || {};
        saved.topic = panel.topic;
        saved[panel.topic] = { choice: panel.choice, extra: panel.snapshot ? panel.snapshot() : null };
        memory[chapter] = saved;
        memory.marker = marker;
        if (section >= 4) memory.connectionPage = section;
    }
    function recall(topic) {
        if (!panel) return;
        const saved = guided ? memory[chapter] : null;
        const index = topic >= 0 ? topic : saved?.topic || 0;
        const previous = saved?.[index];
        panel.choice = 0;
        panel.topic = index;
        if (previous) {
            panel.choice = previous.choice;
            if (previous.extra && panel.restore) panel.restore(previous.extra);
        }
    }
    function change(page, topic, direct, travel) {
        if (page < 0 || page >= pages.length) return;
        const switching = page !== section;
        const from = Math.min(section, 4);
        const to = Math.min(page, 4);
        direction = travel || (from !== to ? (to > from ? 1 : -1)
            : page !== section ? (page > section ? 1 : -1)
            : topic >= (panel?.topic || 0) ? 1 : -1);
        remember();
        explanation.forceActiveFocus(Qt.OtherFocusReason);
        explanation.cancelFlick();
        explanation.contentY = 0;
        section = page;
        recall(switching && !direct ? -1 : topic);
        if (motion) arrive.restart();
    }
    function jump(index, travel) {
        const point = score[index];
        if (!point || index <= 0 || index >= score.length - 1) return;
        change(point.page, point.topic, true, travel);
    }
    readonly property int activeChapter: Math.min(section, 4)
    function advance() {
        if (!guided) dismissed();
        else if (end) reviewRequested();
        else jump(route[position + 1], 1);
    }
    function retreat() {
        if (!guided) dismissed();
        else if (position > 0) jump(route[position - 1], -1);
        else coverRequested();
    }
    Component.onCompleted: {
        if (guided) {
            const point = score[firstMarker];
            section = point.page;
            recall(point.topic);
        } else recall(startPage === "models" ? 2 : -1);
        explanation.forceActiveFocus(Qt.OtherFocusReason);
    }
    Keys.onPressed: event => {
        if (event.isAutoRepeat || event.modifiers !== Qt.NoModifier) return;
        if (event.key === Qt.Key_Left) { retreat(); event.accepted = true; }
        if (event.key === Qt.Key_Right) { advance(); event.accepted = true; }
    }
    onMotionChanged: if (!motion && arrive) { arrive.stop(); demo.opacity = 1; entryShift = 0; }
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
        visible: !lab.guided
        x: lab.gutter
        y: Theme.titlebarHeight + (lab.compact ? 7 : 18)
        spacing: lab.compact ? 4 : 10
        Repeater {
            model: lab.guided ? [] : lab.pages
            Pick {
                required property var modelData
                required property int index
                objectName: "workshopSection-" + modelData.key
                text: modelData.title
                Accessible.description: qsTr("Paso %1 de %2").arg(index + 1).arg(lab.pages.length)
                active: lab.section === index
                tab: true
                quiet: true
                onClicked: if (!active) lab.change(index, 0)
            }
        }
    }
    OnboardingWorkshopButton {
        objectName: "workshopClose"
        visible: !lab.guided
        anchors.verticalCenter: bar.verticalCenter
        anchors.right: parent.right
        anchors.rightMargin: lab.gutter
        glyph: "close"
        quiet: true
        motion: lab.motion
        text: qsTr("Volver a ajustes")
        onClicked: lab.dismissed()
    }

    Item {
        id: body
        x: lab.gutter
        y: lab.guided ? lab.topInset : bar.y + bar.height + 10
        width: lab.roomWidth
        height: actions.y - y - 12
        transform: Translate { x: lab.entryShift }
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
                spacing: lab.compact && lab.guided ? 11 : lab.compact ? 15 : 22
                Flow {
                    width: parent.width
                    visible: !lab.guided && (lab.panel?.entries.length || 0) > 1
                    spacing: 4
                    Repeater {
                        model: lab.guided ? [] : (lab.panel?.entries || []).map((e, i) => ({key:e.key, name:e.name, topic:i, page:lab.section}))
                        Pick {
                            required property var modelData
                            objectName: "workshopTopic-" + (modelData.key || modelData.id)
                            text: modelData.name
                            active: lab.section === modelData.page && lab.panel?.topic === modelData.topic
                            compact: true
                            quiet: !active
                            onClicked: if (!active) lab.change(modelData.page, modelData.topic, true)
                        }
                    }
                }
                Copy {
                    visible: lab.guided
                    font.pixelSize: lab.compact ? 13 : 14
                    font.weight: 610
                    font.letterSpacing: .7
                    color: lab.accent
                    text: String(lab.position + 1).padStart(2, "0") + "   /   "
                        + (lab.activeChapter === 4 ? qsTr("Conexiones") : lab.pages[lab.section].title).toUpperCase()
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
                Copy { text: (lab.guided ? lab.guidedCopy[lab.entry?.key] : "") || lab.entry?.body || "" }
                Pick {
                    objectName: "workshopOpenCatalog"
                    visible: lab.hasCatalog && lab.entry?.key === "radio"
                    text: qsTr("Gestionar plugins y repositorios")
                    glyph: "plus"
                    onClicked: lab.catalogRequested()
                }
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
                    visible: text.length > 0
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
            NumberAnimation { target: lab; property: "entryShift"; from: 48 * lab.direction; to: 0; duration: 300; easing.type: Easing.OutCubic }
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
            visible: lab.guided
            motion: lab.motion
            glyph: "arrow-left"
            quiet: true
            text: qsTr("Atrás")
            onClicked: lab.retreat()
        }
        Row {
            anchors.centerIn: parent
            spacing: 14
            visible: lab.guided
            Text {
                anchors.verticalCenter: parent.verticalCenter
                font.family: Theme.font
                font.pixelSize: 12
                text: lab.saveWarning || qsTr("Ejemplo sin sonido")
                color: lab.saveWarning ? Theme.danger : lab.quiet
                width: lab.saveWarning ? 182 : implicitWidth
                wrapMode: Text.Wrap
            }
        }
        Row {
            anchors.centerIn: parent
            visible: !lab.guided
            spacing: 12
            OnboardingDemoArt {
                width: 36
                height: width
                motion: lab.motion
                anchors.verticalCenter: parent.verticalCenter
            }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                width: Math.min(lab.roomWidth * .43, Math.max(now.implicitWidth, note.implicitWidth))
                Copy {
                    id: now
                    font.pixelSize: 13
                    font.weight: 570
                    color: lab.ink
                    text: lab.track + "  ·  " + lab.artist
                }
                Copy {
                    id: note
                    font.pixelSize: 12
                    color: lab.saveWarning ? Theme.danger : lab.quiet
                    text: lab.saveWarning || qsTr("Pista de ejemplo  ·  Sin sonido")
                }
            }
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
            text: !lab.guided ? qsTr("Listo") : lab.end ? qsTr("Revisar mis ajustes")
                : qsTr("Siguiente")
            onClicked: lab.advance()
        }
    }
    Component { id: integrations; Guided.OnboardingWorkshopLinks { ui: lab } }
    Component { id: words; OnboardingWorkshopWords { ui: lab } }
    Component { id: library; OnboardingWorkshopCollection { ui: lab; radio: false } }
    Component { id: sources; OnboardingWorkshopCollection { ui: lab; radio: true } }
    Component { id: audio; OnboardingWorkshopSound { ui: lab } }
    Component { id: looks; Guided.OnboardingWorkshopLooks { ui: lab } }
}
