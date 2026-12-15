pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop
import "../effects/Synesthesia.js" as Syn

// Themes are scoped to the miniature. Effects use the same finite signal and
// renderer as the welcome disc, on one full-window field behind the controls.
Item {
    id: looks
    required property var ui
    property int topic: 0
    property int choice: 0
    readonly property var entries: [
        { key: "themes", name: qsTr("Tema"), title: qsTr("La misma canción, otra luz."),
          body: qsTr("Mira la portada con un fondo oscuro o claro. Si eliges Sistema, el reproductor seguirá el tema de Windows."),
          choices: [qsTr("Oscuro"), qsTr("Claro"), qsTr("Sistema")] },
        { key: "style", name: qsTr("Sinestesia"), title: qsTr("¿Qué forma tiene el bajo?"),
          body: qsTr("Compara el mismo pasaje. Empieza con un pulso grave, crecen los medios y se abre el estéreo. Fíjate en el fondo."),
          choices: [qsTr("Sinestesia"), qsTr("Lava"), qsTr("Rorschach")] },
        { key: "strength", name: qsTr("Intensidad"), title: qsTr("Deja el fondo en reposo."),
          body: qsTr("Elige cuánto se mueve la luz detrás de la letra. Puedes apagarla sin cambiar el sonido ni perder los tiempos."),
          choices: [qsTr("Sutil"), qsTr("Intensa"), qsTr("Apagada")] }
    ]
    readonly property var values: [["dark","light","system"], ["bokeh","lava","rorschach"], ["subtle","intense","off"]]
    readonly property string pref: ["theme", "bloomStyle", "bloomIntensity"][topic]
    readonly property string proposal: values[topic][choice]
    readonly property bool inUse: ui.preferences[pref] === proposal
    readonly property bool light: topic !== 0 ? Theme.light : proposal === "light"
        || (proposal === "system" && Qt.styleHints.colorScheme !== Qt.ColorScheme.Dark)
    readonly property color ink: light ? "#151024" : "#fbf8ff"
    readonly property color accent: light ? "#683aab" : "#e5c2fe"
    readonly property bool motion: ui.motion && visible
    readonly property var tools: choose
    readonly property bool showingField: topic > 0 && amount !== "off"
    readonly property string amount: topic === 2 ? proposal : "intense"
    readonly property string style: topic === 1 ? proposal : ui.preferences.bloomStyle
    // Static color key, not a substitute renderer. Remains legible when a
    // real shader sample is paused, reduced, or not yet started.
    readonly property var styleInk: style === "lava" ? ["#8f3d72", "#713b95", "#472f86"]
        : style === "rorschach" ? ["#4f458e", "#203450", "#51478d"]
        : ["#7551a3", "#363c85", "#293555"]
    readonly property string hint: {
        if (!topic) return qsTr("Solo cambia la miniatura hasta que pulses «Usar».")
        if (!motion) return qsTr("Con movimiento reducido, alto contraste o modo Lite, la luz queda quieta. Avanza el ejemplo a mano.")
        if (topic === 2) return amount === "off" ? qsTr("La letra conserva el foco aunque el fondo se apague.")
            : qsTr("La muestra usa tu estilo guardado. El nivel se guarda por separado.")
        return [qsTr("La luz se abre alrededor del pulso."), qsTr("Las masas de luz se mezclan."),
                qsTr("El pulso se refleja a ambos lados.")][choice] + "  " + qsTr("Muestra a intensidad alta.")
    }
    property real part: .16
    readonly property int beat: Math.min(2, Math.floor(part * 3))
    readonly property var signalSample: Syn.demoMeters(part)
    readonly property bool playing: clock.running
    property bool showing: false
    property string renderedStyle: "bokeh"
    property string renderedAmount: "intense"
    function stopSample() {
        schedule.stop();
        clock.stop();
        showing = false;
    }
    function startSample() {
        renderedStyle = style;
        renderedAmount = amount;
        showing = showingField;
        clock.restart();
    }
    function repeatChoice() {
        part = .16;
        if (motion && showingField) startSample();
        else stopSample();
    }
    function play() {
        if (playing) stopSample();
        else if (!motion) part = [.16, .52, .83][(beat + 1) % 3];
        else startSample();
    }
    // Topic and choice can change together. Coalesce the two signals so a
    // rapid switch cannot destroy a field with a pending Qt canvas update.
    onMotionChanged: if (!motion && clock) stopSample()
    onTopicChanged: schedule.restart()
    onChoiceChanged: schedule.restart()
    Timer { id: schedule; interval: 30; onTriggered: looks.repeatChoice() }
    NumberAnimation {
        id: clock
        target: looks; property: "part"
        from: 0; to: 1; duration: 3400
        onFinished: looks.showing = false
    }
    Loader {
        parent: looks.ui.fieldHost
        anchors.fill: parent
        active: looks.motion && looks.showing
        sourceComponent: Component {
            OnboardingDemoField {
                part: looks.part
                preferences: ({ bloomStyle: looks.renderedStyle, bloomIntensity: looks.renderedAmount,
                    followAlbumCoverColor: false, reducedMotion: false, liteMode: false })
            }
        }
    }
    Component {
        id: choose
        Row {
            OnboardingWorkshopButton {
                objectName: "workshopChooseLook"
                enabled: !looks.inUse
                active: true
                motion: looks.motion
                text: looks.inUse ? qsTr("Usando %1").arg(looks.entries[looks.topic].choices[looks.choice])
                    : looks.amount === "off" ? qsTr("Apagar el fondo") : qsTr("Usar %1").arg(looks.entries[looks.topic].choices[looks.choice])
                glyph: looks.inUse ? "check" : "palette"
                onClicked: looks.ui.preferencePicked(looks.pref, looks.proposal)
            }
        }
    }
    component Line: Text {
        width: parent.width
        font.family: Theme.font
        font.pixelSize: 14
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: looks.ink
    }
    component Dye: ColorAnimation { duration: looks.motion ? 325 : 0 }
    Column {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        spacing: looks.ui.compact ? 14 : 22
        Rectangle {
            id: player
            objectName: "workshopThemePreview"
            width: parent.width
            height: looks.ui.compact ? 218 : 268
            radius: 24
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop {
                    position: 0
                    color: !looks.showingField || looks.ui.strong ? (looks.light ? "#decff2" : "#312041")
                        : Qt.tint(looks.light ? "#eee4fa" : "#201934", Qt.alpha(looks.styleInk[0], looks.light ? .21 : looks.amount === "intense" ? .62 : .32))
                    Behavior on color { Dye {} }
                }
                GradientStop {
                    position: .5
                    color: !looks.showingField || looks.ui.strong ? (looks.light ? "#eee5f9" : "#21172b")
                        : Qt.tint(looks.light ? "#f7f0fc" : "#170f26", Qt.alpha(looks.styleInk[1], looks.light ? .13 : looks.amount === "intense" ? .43 : .22))
                    Behavior on color { Dye {} }
                }
                GradientStop {
                    position: 1
                    color: !looks.showingField || looks.ui.strong ? (looks.light ? "#fbf9ff" : "#120e18")
                        : Qt.tint(looks.light ? "#fcfaff" : "#17142b", Qt.alpha(looks.styleInk[2], looks.light ? .20 : looks.amount === "intense" ? .58 : .27))
                    Behavior on color { Dye {} }
                }
            }
            border.width: looks.ui.strong ? 2 : 1
            border.color: looks.ui.strong ? looks.ui.ink : Qt.alpha(looks.ui.ink, .16)
            Row {
                anchors.centerIn: parent
                width: parent.width - 40
                spacing: 18
                OnboardingDemoArt {
                    id: sleeve
                    width: Math.min(parent.width * .34, player.height - 64)
                    height: width
                    anchors.verticalCenter: parent.verticalCenter
                    motion: looks.motion
                    scale: looks.playing ? 1.025 : 1
                    Behavior on scale { NumberAnimation { duration: looks.motion ? 350 : 0; easing.type: Easing.OutQuart } }
                }
                Column {
                    width: parent.width - sleeve.width - parent.spacing
                    spacing: 6
                    anchors.verticalCenter: parent.verticalCenter
                    Line {
                        horizontalAlignment: Text.AlignLeft
                        font.pixelSize: looks.ui.compact ? 19 : 23
                        font.weight: 650
                        text: looks.ui.track
                    }
                    Line { horizontalAlignment: Text.AlignLeft; text: looks.ui.artist; opacity: .88 }
                    Rectangle {
                        width: parent.width - 4
                        height: 3; radius: 2
                        color: Qt.alpha(looks.ink, .17)
                        Rectangle { width: looks.part * parent.width; height: 3; radius: 2; color: looks.accent }
                    }
                    Row {
                        spacing: 8
                        OnboardingWorkshopButton {
                            objectName: "workshopLightPlay"
                            text: !looks.motion ? qsTr("Avanzar") : looks.playing ? qsTr("Pausar") : qsTr("Ver pulso")
                            motion: looks.motion
                            glyph: !looks.motion ? "next" : looks.playing ? "pause" : "play"
                            active: true
                            onClicked: looks.play()
                            Accessible.name: text + qsTr(" de la muestra silenciosa")
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            color: looks.ink
                            font.family: Theme.mono
                            font.pixelSize: 12
                            text: looks.playing ? "3.4 s" : qsTr("En pausa")
                        }
                    }
                }
            }
        }
        Row {
            width: parent.width
            Repeater {
                model: [qsTr("Pulso"), qsTr("Medios"), qsTr("Estéreo")]
                Column {
                    id: band
                    required property int index
                    required property string modelData
                    width: parent.width / 3
                    spacing: 9
                    Rectangle {
                        width: parent.width - 12
                        anchors.horizontalCenter: parent.horizontalCenter
                        height: 5; radius: 3; color: Theme.glassBorderStrong
                        Rectangle {
                            width: parent.width * Math.min(1, [looks.signalSample.low * 7.3,
                                looks.signalSample.mid * 10, looks.signalSample.sideLevel * 11][band.index])
                            height: parent.height; radius: 3
                            color: looks.ui.accent
                        }
                    }
                    Line {
                        color: looks.beat === band.index ? looks.ui.ink : looks.ui.quiet
                        font.weight: looks.beat === band.index ? 610 : 440
                        text: band.modelData
                    }
                }
            }
        }
        Line {
            font.family: Theme.editorial
            font.italic: true
            font.pixelSize: looks.ui.compact ? 25 : 32
            color: looks.ui.accent
            text: looks.ui.phrase.text
        }
    }
}
