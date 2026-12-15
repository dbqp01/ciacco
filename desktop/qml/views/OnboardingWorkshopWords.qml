pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Reuse the exact first-run lyric. All marks are a drawn example, not a
// transcription benchmark. Sizes below are model weights, never VRAM or ETA.
Item {
    id: words
    required property var ui
    property int topic: 0
    property int choice: 0
    readonly property var entries: [
        { key: "timed", name: qsTr("Con tiempos"), title: qsTr("La letra ya trae el ritmo."),
          body: qsTr("Ciacco lee letras de archivos .lrc y .ttml. Si faltan y tienes la búsqueda en línea activa, puede consultar LRCLIB. Compara las marcas sin usar IA."),
          choices: [qsTr("Por línea"), qsTr("Por palabra"), qsTr("Estimado")] },
        { key: "align", name: qsTr("Solo texto"), title: qsTr("¿Dónde entra la voz?"),
          body: qsTr("Lite parte de una letra escrita. Compara el texto con la voz y coloca las palabras en el tiempo, sin inventar versos."),
          choices: [qsTr("Texto original"), qsTr("Alinear con Lite")] },
        { key: "write", name: qsTr("Solo audio"), title: qsTr("No hay letra todavía."),
          body: qsTr("Separa la voz, genera un borrador con Whisper y ajusta las palabras al audio. Escucha después el resultado y corrige lo que no encaje."),
          choices: ["Turbo", "Studio", "Smart"] },
        { key: "edit", name: qsTr("Corregir"), title: qsTr("Esa palabra llega tarde."),
          body: qsTr("En el editor Studio puedes mover una palabra sin transcribir todo de nuevo. Haz coincidir la marca de «luz» con la voz."),
          choices: [qsTr("Tarde"), qsTr("A tiempo"), qsTr("Pronto")] }
    ]
    readonly property var tools: topic === 1 || topic === 2 ? choose : null
    readonly property bool writing: topic === 2
    readonly property bool editing: topic === 3
    readonly property string key: writing ? ["basic", "medium", "auto"][choice] : "lite"
    readonly property string label: writing ? entries[2].choices[choice] : "Lite"
    readonly property bool eligible: ui.canAlign && (key !== "medium" || ui.canUseStudio)
    readonly property string hint: {
        if (editing) return qsTr("Esta prueba no escribe un .lrc. El editor Studio y el modelo Studio son herramientas distintas.")
        if (!topic) return [qsTr("Una marca para el verso. Toda la línea se ilumina a la vez."),
            qsTr("La fuente indica dónde empieza cada palabra. Los intervalos pueden ser muy distintos."),
            qsTr("Sin marcas reales, el karaoke puede aproximar posiciones. No son tiempos medidos.")][choice]
        if (!writing) return qsTr("Alineador en español. Necesita una letra de referencia y puede fallar en otros idiomas.")
        return [qsTr("Turbo usa por defecto Whisper large-v3-turbo cuantizado. Es la alternativa más ligera de las dos que transcriben."),
                ui.canUseStudio ? qsTr("Studio usa Whisper large-v3. Requiere NVIDIA con CUDA y al menos 5 GiB de memoria de vídeo.")
                    : qsTr("Este equipo no habilita Studio. Se requiere NVIDIA con CUDA y al menos 5 GiB de memoria de vídeo."),
                qsTr("Smart decide la ruta. Con texto, busca un motor preparado o recurre a Lite. Sin texto, intenta Studio y después Turbo.")][choice]
    }

    readonly property var marks: ui.phrase.words
    readonly property int lengthMs: marks[marks.length - 1].endMs - ui.phrase.timeMs
    readonly property bool whole: topic === 0 && choice === 0
    readonly property bool estimated: topic === 0 && choice === 2
    readonly property bool raw: topic === 1 && choice === 0
    readonly property bool motion: ui.motion && visible
    property real elapsed: 820
    property int offset: 300
    function snapshot() { return { offset, elapsed }; }
    function restore(saved) {
        run.stop();
        offset = saved.offset;
        elapsed = saved.elapsed;
    }
    function start(index) {
        return estimated ? lengthMs * index / marks.length : marks[index].timeMs - ui.phrase.timeMs;
    }
    function finish(index) {
        return index + 1 === marks.length ? lengthMs : start(index + 1);
    }
    function audition() {
        run.stop();
        elapsed = 820;
        if (motion && !editing && !raw) run.restart();
    }
    readonly property bool optionMatches: !editing || offset === [300, 0, -200][choice]
    function repeatChoice() {
        if (editing) offset = [300, 0, -200][choice];
        audition();
    }
    onChoiceChanged: repeatChoice()
    onTopicChanged: { offset = 300; audition(); }
    onMotionChanged: if (!motion && run) run.stop()
    NumberAnimation {
        id: run
        target: words
        property: "elapsed"
        from: 0; to: words.lengthMs; duration: words.lengthMs
    }

    component Line: Text {
        width: parent.width
        color: words.ui.ink
        font.family: Theme.font
        font.pixelSize: 15
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }
    component Note: Line {
        font.pixelSize: 13
        color: words.ui.quiet
    }
    Component {
        id: choose
        Column {
            spacing: 6
            OnboardingWorkshopButton {
                objectName: "workshopChooseModel"
                active: true
                motion: words.motion
                enabled: words.eligible && words.ui.modelKey !== words.key
                text: !words.eligible ? qsTr("No disponible aquí")
                    : words.ui.modelKey === words.key ? qsTr("%1 seleccionado").arg(words.label)
                    : qsTr("Elegir %1").arg(words.label)
                glyph: words.ui.modelKey === words.key ? "check" : "sparkle"
                onClicked: words.ui.modelPicked(words.key)
            }
            Note {
                horizontalAlignment: Text.AlignLeft
                text: qsTr("Solo guarda tu elección. No descarga el motor.")
            }
        }
    }

    Column {
        id: picture
        width: parent.width
        anchors.verticalCenter: parent.verticalCenter
        spacing: words.ui.compact ? 14 : 21
        Note {
            font.letterSpacing: .9
            text: words.editing ? qsTr("VOZ  /  LUZ") : words.writing ? qsTr("VOZ   →   BORRADOR   →   TIEMPOS")
                : words.raw ? qsTr("TEXTO SIN MARCAS") : words.whole ? qsTr("UNA LÍNEA") : words.estimated
                ? qsTr("APROXIMACIÓN") : qsTr("UN TIEMPO POR PALABRA")
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 6
            Repeater {
                model: words.marks
                Text {
                    required property var modelData
                    required property int index
                    objectName: "workshopWord-" + index
                    readonly property bool lit: words.editing ? index === 1 : words.whole ||
                        (!words.raw && words.elapsed >= words.start(index) && words.elapsed < words.finish(index))
                    text: modelData.text
                    color: lit ? words.ui.accent : words.ui.quiet
                    font.family: Theme.editorial
                    font.italic: true
                    font.pixelSize: Math.min(39, words.width / 12.7)
                    opacity: words.writing && words.elapsed < words.start(index) && words.motion && run.running ? .21 : 1
                    Behavior on color { ColorAnimation { duration: words.motion ? 115 : 0 } }
                    Behavior on opacity { NumberAnimation { duration: words.motion ? 130 : 0 } }
                }
            }
        }
        Item {
            id: waveform
            width: parent.width - 16
            anchors.horizontalCenter: parent.horizontalCenter
            height: words.ui.compact ? 78 : 102
            readonly property real center: width * .5
            Row {
                anchors.fill: parent
                spacing: 2
                Repeater {
                    model: 73
                    Rectangle {
                        required property int index
                        readonly property real step: (index + .5) / 73
                        readonly property real peak: words.editing ? Math.exp(-Math.pow((step - .5) * 11, 2))
                          : Math.abs(Math.cos(step * 16)) * (.3 + Math.abs(Math.sin(step * 6)))
                        width: (waveform.width - 144) / 73
                        height: (waveform.height - 20) * (.09 + peak * (.42 + .46 * Math.abs(Math.cos(index * 8.27))))
                        radius: width / 2
                        anchors.verticalCenter: parent.verticalCenter
                        color: words.editing ? (Math.abs(step - .5) < .08 ? words.ui.accent : words.ui.quiet)
                            : !words.raw && step < words.elapsed / words.lengthMs ? words.ui.accent : words.ui.quiet
                        opacity: words.raw ? .37 : .93
                    }
                }
            }
            Repeater {
                model: words.editing ? 0 : words.marks.length
                Rectangle {
                    required property int index
                    visible: !words.raw && (!words.whole || index === 0)
                    width: 2; height: 8; radius: 1
                    x: words.start(index) * waveform.width / words.lengthMs
                    color: words.ui.ink
                    Behavior on x { NumberAnimation { duration: words.motion ? 325 : 0; easing.type: Easing.OutCubic } }
                }
            }
            Rectangle {
                visible: !words.raw
                x: words.editing ? waveform.center + words.offset * waveform.width / 1300
                    : words.elapsed * waveform.width / words.lengthMs
                color: words.ui.ink
                height: parent.height
                width: 2; radius: 1
                Behavior on x { enabled: words.editing && words.motion; NumberAnimation { duration: 145; easing.type: Easing.OutCubic } }
                Rectangle { anchors.horizontalCenter: parent.horizontalCenter; width: 9; height: width; radius: 2; rotation: 45; color: parent.color }
            }
        }
        ValueSlider {
            objectName: "workshopWordMark"
            visible: !words.raw
            width: parent.width - 22
            anchors.horizontalCenter: parent.horizontalCenter
            minimum: words.editing ? -600 : 0
            maximum: words.editing ? 600 : words.lengthMs
            stepSize: words.editing ? 10 : 30
            value: words.editing ? words.offset : words.elapsed
            label: words.editing ? qsTr("Desfase de «luz»") : qsTr("Tiempo del ejemplo")
            valueText: words.editing ? (words.offset > 0 ? "+" : "") + words.offset + " ms" : (words.elapsed / 1000).toFixed(2) + " s"
            onMoved: ms => {
                run.stop();
                if (words.editing) words.offset = Math.round(ms);
                else words.elapsed = ms;
            }
        }
        Line {
            visible: words.editing
            text: words.offset === 0 ? qsTr("La marca coincide con la voz")
                : words.offset < 0 ? qsTr("La palabra aparece %1 ms antes").arg(-words.offset)
                : qsTr("La palabra aparece %1 ms tarde").arg(words.offset)
            color: words.ui.accent
        }
        OnboardingWorkshopButton {
            anchors.horizontalCenter: parent.horizontalCenter
            objectName: "workshopReplayWords"
            visible: !words.editing && !words.raw && !words.whole
            text: words.motion ? qsTr("Repetir muestra") : qsTr("Siguiente palabra")
            motion: words.motion
            glyph: words.motion ? "play" : "next"
            onClicked: {
                if (words.motion) words.audition();
                else {
                    let next = 0;
                    for (let i = 1; i < words.marks.length; ++i) {
                        if (words.start(i) > words.elapsed) { next = words.start(i); break; }
                    }
                    words.elapsed = next;
                }
            }
        }
        // ciacco-core/integrations/local_align.rs: default weights in decimal MB.
        // Lite: 355.0; + vocal separator 66.8; + Whisper Turbo 874.2 or Studio 3095.0.
        Column {
            visible: words.writing || words.topic === 1
            width: parent.width
            spacing: 9
            readonly property real mb: words.writing ? [1296, 3517, 0][words.choice] : 355
            Line {
                text: !parent.mb ? qsTr("Smart  ·  Elige según la letra y el equipo")
                    : words.label + "   ·   " + (parent.mb < 1000 ? parent.mb + " MB" : "≈ " + (parent.mb / 1000).toFixed(2) + " GB")
                font.weight: 595
            }
            Rectangle {
                visible: parent.mb > 0
                width: parent.width; height: 7; radius: 4
                color: Theme.glassBorderStrong
                Rectangle {
                    width: parent.width * parent.parent.mb / 3517
                    height: parent.height; radius: 4
                    color: words.ui.accent
                    Behavior on width { NumberAnimation { duration: words.motion ? 360 : 0; easing.type: Easing.OutCubic } }
                }
            }
            Note {
                text: parent.mb ? qsTr("Pesos de los modelos por defecto, sin el motor. El tiempo depende de tu equipo y de la canción.")
                    : qsTr("Smart no es otro modelo. El espacio y el tiempo dependen de la ruta que use.")
            }
        }
        Note {
            visible: !words.writing && words.topic !== 1
            text: qsTr("Ejemplo silencioso  ·  No modifica archivos")
        }
    }
}
