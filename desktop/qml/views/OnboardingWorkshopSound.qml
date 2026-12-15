pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// Audio stays untouched while illustrating the signal path. Only a separate
// explicit button can persist ReplayGain or a transition via Journey.
Item {
    id: sound
    required property var ui
    property int topic: 0
    property int choice: 0
    readonly property var entries: [
        { key: "route", name: qsTr("Salida"), title: qsTr("¿Por dónde suena?"),
          body: qsTr("Ciacco puede seguir la salida de Windows o usar una concreta. Prueba una ruta sin cambiar el dispositivo real."),
          choices: [qsTr("Sistema"), qsTr("Auriculares"), qsTr("Altavoces")] },
        { key: "equalizer", name: qsTr("Ecualizador"), title: qsTr("Acerca la voz."),
          body: qsTr("Compara tres curvas de diez bandas. La izquierda da peso a los graves y el centro acerca la voz. Mueve la banda de 1 kHz."),
          choices: [qsTr("Plano"), qsTr("Graves"), qsTr("Voz")] },
        { key: "gain", name: qsTr("Volumen"), title: qsTr("¿Todas igual de fuertes?"),
          body: qsTr("ReplayGain usa etiquetas de volumen. Por pista suaviza los saltos de una lista. Por álbum conserva los contrastes del disco."),
          choices: [qsTr("Original"), qsTr("Pista"), qsTr("Álbum")] },
        { key: "join", name: qsTr("Transición"), title: qsTr("Cómo termina una canción."),
          body: qsTr("Para un directo, une pistas del mismo álbum sin pausa. Para una lista, solapa la salida de una pista y la entrada de otra."),
          choices: [qsTr("Separadas"), qsTr("Sin pausas"), qsTr("Fundido")] },
        { key: "detail", name: qsTr("A fondo"), title: qsTr("Esculpe el sonido."),
          body: qsTr("AutoEQ aplica un perfil de auriculares. El paramétrico moldea una zona y el compresor controla los picos por bandas."),
          choices: ["AutoEQ", qsTr("Paramétrico"), qsTr("Multibanda")] }
    ]
    readonly property bool motion: ui.motion && visible
    readonly property var tools: topic === 2 || topic === 3 ? choose : null
    readonly property var gainModes: ["off", "track", "album"]
    readonly property bool blend: topic === 3 && choice === 2
    readonly property string pref: topic === 2 ? "replayGainMode" : blend ? "crossfadeSeconds" : "gaplessPlayback"
    readonly property var proposal: topic === 2 ? gainModes[choice] : blend ? seconds : choice === 1
    readonly property bool inUse: ui.preferences[pref] === proposal
    readonly property string hint: {
        if (!topic) return !choice ? qsTr("Si la salida predeterminada cambia, seguirá a Windows.")
            : qsTr("Es un dispositivo de ejemplo. Puedes fijar el tuyo en Ajustes → Audio.")
        if (topic === 1) return qsTr("Esta curva es de prueba. Tu ecualizador real se conserva.")
        if (topic === 2) return qsTr("El ejemplo compara tres pistas de un álbum. Sin etiquetas, el resultado puede variar.")
        if (topic === 3) return blend ? qsTr("Solo se guarda la duración del fundido. Cero segundos lo desactiva.")
            : qsTr("Solo cambia el ajuste «Sin pausas». Tu fundido actual es de %1 s.").arg(ui.preferences.crossfadeSeconds)
        return [qsTr("Cada modelo de auricular necesita su propio perfil. Esta es una curva ilustrativa."),
            qsTr("Q determina cuánto se extiende la corrección alrededor de la frecuencia elegida."),
            qsTr("Los picos sobre el umbral se reducen. El ejemplo dibuja una sola banda.")][choice]
    }
    // Flat, Graves and Voz match the native curves in EqualizerView.qml.
    readonly property var frequencies: ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"]
    readonly property var curves: [[0,0,0,0,0,0,0,0,0,0], [5,4,2.5,1,0,-1,-1.5,-1,0,0], [-1.5,-1,0,1.5,2.5,2.5,1.5,.5,-.5,-1]]
    property real mid: 0
    property real quality: 1
    property int seconds: 3
    property real cursor: .56
    readonly property bool optionMatches: topic !== 1 || mid === curves[choice][5]
    function snapshot() { return { mid, quality, seconds }; }
    function restore(values) {
        mid = values.mid;
        quality = values.quality;
        seconds = values.seconds;
    }
    function repeatChoice() {
        mid = curves[choice][5];
        quality = 1;
        preview.stop();
        cursor = .56;
        if (motion && (topic === 0 || topic === 3)) preview.restart();
    }
    onChoiceChanged: repeatChoice()
    onTopicChanged: repeatChoice()
    onMotionChanged: if (!motion && preview) { preview.stop(); cursor = .56; }
    NumberAnimation {
        id: preview
        target: sound; property: "cursor"
        from: 0; to: 1
        duration: sound.topic === 0 ? 1100 : 2350
    }
    component Label: Text {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: sound.ui.quiet
        font.family: Theme.font
        font.pixelSize: 14
    }
    component Heading: Label {
        font.weight: 615
        font.pixelSize: sound.ui.compact ? 21 : 25
        color: sound.ui.ink
    }
    component Frequencies: Row {
        width: parent.width
        Repeater {
            model: [qsTr("Graves"), qsTr("Medios"), qsTr("Agudos")]
            Label {
                required property string modelData
                width: parent.width / 3
                text: modelData
            }
        }
    }
    component Ease: NumberAnimation {
        duration: sound.motion ? 380 : 0
        easing.type: Easing.OutCubic
    }
    Component {
        id: choose
        Row {
            OnboardingWorkshopButton {
                objectName: "workshopChooseSound"
                motion: sound.motion
                enabled: !sound.inUse
                active: true
                glyph: sound.inUse ? "check" : "eq"
                text: sound.inUse ? qsTr("Ya está configurado")
                    : sound.topic === 2 ? (sound.choice ? qsTr("Usar ReplayGain por %1").arg(sound.entries[2].choices[sound.choice].toLowerCase()) : qsTr("Desactivar ReplayGain"))
                    : sound.blend ? sound.seconds ? qsTr("Usar fundido de %1 s").arg(sound.seconds) : qsTr("Desactivar fundido")
                    : sound.choice === 1 ? qsTr("Activar «Sin pausas»") : qsTr("Desactivar «Sin pausas»")
                onClicked: sound.ui.preferencePicked(sound.pref, sound.proposal)
            }
        }
    }

    Loader {
        width: parent.width
        anchors.verticalCenter: parent.verticalCenter
        sourceComponent: [output, bands, volume, transition, details][sound.topic]
    }
    Component {
        id: output
        Column {
            objectName: "workshopOutput"
            spacing: 17
            OnboardingDemoArt {
                anchors.horizontalCenter: parent.horizontalCenter
                width: sound.ui.compact ? 115 : 152; height: width
                motion: sound.motion
            }
            Heading { text: sound.ui.track }
            Label { text: "FLAC   ·   96 kHz" }
            Item {
                width: parent.width; height: 53
                Row {
                    anchors.centerIn: parent
                    spacing: 3
                    Repeater {
                        model: 49
                        Rectangle {
                            required property int index
                            width: sound.width / 79
                            anchors.verticalCenter: parent.verticalCenter
                            radius: 3
                            height: 6 + 36 * Math.abs(Math.cos(index * 3.7) * Math.sin(index * .15))
                            color: index / 48 <= sound.cursor ? sound.ui.accent : sound.ui.quiet
                            opacity: .55 + .45 * Math.exp(-Math.pow((index / 48 - sound.cursor) * 9, 2))
                        }
                    }
                }
            }
            Row {
                id: sinks
                width: parent.width; height: 84
                Repeater {
                    model: sound.entries[0].choices
                    Column {
                        required property string modelData
                        required property int index
                        id: exitOption
                        width: sinks.width / 3
                        spacing: 10
                        opacity: index === sound.choice ? 1 : sound.ui.strong ? .76 : .5
                        Behavior on opacity { Ease {} }
                        AppIcon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 32; height: width
                            name: ["floating", "music", "volume"][exitOption.index]
                            color: exitOption.index === sound.choice ? sound.ui.accent : sound.ui.quiet
                            scale: exitOption.index === sound.choice ? 1.18 : .82
                            Behavior on scale { Ease { easing.type: Easing.OutBack } }
                        }
                        Label { text: parent.modelData; color: parent.index === sound.choice ? sound.ui.ink : sound.ui.quiet }
                        Rectangle { anchors.horizontalCenter: parent.horizontalCenter; height: 3; radius: 2; color: sound.ui.accent; width: parent.index === sound.choice ? 38 : 0; Behavior on width { Ease {} } }
                    }
                }
            }
        }
    }
    Component {
        id: bands
        Column {
            objectName: "workshopBands"
            spacing: 18
            Heading { text: sound.optionMatches ? sound.entries[1].choices[sound.choice] : qsTr("Tu variante") }
            Row {
                width: parent.width
                height: sound.ui.compact ? 180 : 228
                Repeater {
                    model: sound.frequencies
                    Column {
                        required property string modelData
                        required property int index
                        id: band
                        width: parent.width / 10
                        spacing: 8
                        readonly property real db: index === 5 ? sound.mid : sound.curves[sound.choice][index]
                        Item {
                            width: parent.width; height: band.parent.height - 34
                            Rectangle { anchors.centerIn: parent; height: parent.height; width: 3; radius: 2; color: Theme.glassBorderStrong }
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 5; radius: 2
                                height: Math.max(2, Math.abs(band.db) * parent.height / 14)
                                y: parent.height / 2 - (band.db >= 0 ? height : 0)
                                color: sound.ui.accent
                                Behavior on height { Ease {} }
                            }
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 17; height: 8; radius: 4; color: band.index === 5 ? sound.ui.accent : sound.ui.ink
                                y: parent.height * (.5 - band.db / 14) - height / 2
                                Behavior on y { Ease {} }
                            }
                        }
                        Label { text: band.modelData; font.pixelSize: 12; color: band.index === 5 ? sound.ui.ink : sound.ui.quiet }
                    }
                }
            }
            ValueSlider {
                objectName: "workshopMid"
                width: parent.width - 24
                anchors.horizontalCenter: parent.horizontalCenter
                minimum: -6; maximum: 6; stepSize: .5
                label: qsTr("Medios  ·  1 kHz")
                value: sound.mid
                valueText: (value > 0 ? "+" : "") + value.toFixed(1) + " dB"
                onMoved: db => sound.mid = db
            }
            Frequencies {}
        }
    }
    Component {
        id: volume
        Column {
            objectName: "workshopGain"
            spacing: 21
            Heading { text: [qsTr("Volumen original"), qsTr("Nivel por pista"), qsTr("Nivel por álbum")][sound.choice] }
            Repeater {
                model: [sound.ui.track, "Tras la última luz", "El color del eco"]
                Row {
                    required property string modelData
                    required property int index
                    id: song
                    width: parent.width
                    spacing: 13
                    OnboardingDemoArt { width: 54; height: width; motion: sound.motion }
                    Column {
                        width: parent.width - 72
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        Label { text: song.modelData; horizontalAlignment: Text.AlignLeft; color: sound.ui.ink; font.weight: 540 }
                        Rectangle {
                            width: parent.width; height: 8; radius: 4; color: Theme.glassBorderStrong
                            Rectangle {
                                width: parent.width * [[.65,.98,.75],[.64,.64,.64],[.48,.81,.58]][sound.choice][song.index]
                                height: parent.height; radius: 4; color: sound.ui.accent
                                Behavior on width { Ease {} }
                            }
                        }
                    }
                }
            }
            Label { text: qsTr("Nivel relativo  ·  Ejemplo con etiquetas ReplayGain") }
        }
    }
    Component {
        id: transition
        Column {
            objectName: "workshopTransition"
            spacing: 18
            Heading { text: sound.blend ? qsTr("%1 s de fundido").arg(sound.seconds) : sound.entries[3].choices[sound.choice] }
            Item {
                id: joiner
                width: parent.width
                height: sound.ui.compact ? 172 : 216
                property real overlap: sound.blend ? sound.seconds * .039 : sound.choice === 1 ? 0 : -.09
                Behavior on overlap { Ease {} }
                Repeater {
                    model: 2
                    Item {
                        required property int index
                        id: clipPart
                        width: parent.width * (.5 + joiner.overlap / 2)
                        x: index ? parent.width - width : 0
                        y: index ? parent.height / 2 + 4 : 0
                        height: parent.height / 2 - 4
                        Rectangle {
                            anchors.fill: parent
                            radius: 9
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: Qt.alpha(sound.ui.accent, clipPart.index && joiner.overlap > 0 ? .04 : .43) }
                                GradientStop { position: 1; color: Qt.alpha(sound.ui.accent, !clipPart.index && joiner.overlap > 0 ? .04 : .43) }
                            }
                            Label {
                                width: parent.width - 18
                                anchors.centerIn: parent
                                text: clipPart.index ? "Tras la última luz" : sound.ui.track
                                font.weight: 560; color: sound.ui.ink
                            }
                        }
                    }
                }
                Rectangle {
                    width: 2; height: parent.height; color: sound.ui.ink
                    x: (parent.width - width) * sound.cursor
                }
            }
            ValueSlider {
                objectName: "workshopFade"
                visible: sound.blend
                width: parent.width
                minimum: 0; maximum: 10; stepSize: 1
                label: qsTr("Duración de ejemplo")
                value: sound.seconds
                valueText: value + " s"
                onMoved: seconds => sound.seconds = seconds
            }
            Label { text: sound.blend ? qsTr("La zona compartida es el tiempo que coinciden.") : qsTr("Transición ilustrativa entre dos pistas del álbum.") }
        }
    }
    Component {
        id: details
        Column {
            objectName: "workshopDeepAudio"
            spacing: 22
            Heading { text: [qsTr("Perfil de ejemplo"), qsTr("Ancho de banda"), qsTr("Antes y después")][sound.choice] }
            Row {
                width: parent.width
                height: sound.ui.compact ? 170 : 208
                spacing: 2
                Repeater {
                    model: 55
                    Item {
                        required property int index
                        id: sample
                        width: (parent.width - 108) / 55
                        height: parent.height
                        readonly property real peak: .12 + .8 * Math.abs(Math.cos(index * .7) * Math.cos(index * .11))
                        Rectangle {
                            visible: sound.choice === 2
                            width: parent.width
                            height: parent.height * sample.peak
                            anchors.bottom: parent.bottom
                            radius: width / 2; color: Qt.alpha(sound.ui.quiet, .43)
                        }
                        Rectangle {
                            width: parent.width
                            radius: width / 2
                            height: parent.height * (sound.choice === 2 ? Math.min(sample.peak, .53 + .22 * sample.peak) : .055)
                            y: sound.choice === 2 ? parent.height - height
                                : parent.height * (sound.choice === 0
                                    ? .47 + .16 * Math.sin(sample.index * .17) - .15 * Math.cos(sample.index * .3)
                                    : .78 - .62 * Math.exp(-Math.pow((sample.index - 27) * sound.quality * .073, 2)))
                            color: sound.ui.accent
                            Behavior on y { Ease { duration: sound.motion ? 170 : 0 } }
                            Behavior on height { Ease {} }
                        }
                    }
                }
            }
            ValueSlider {
                visible: sound.choice === 1
                width: parent.width
                minimum: .5; maximum: 4; stepSize: .1
                label: qsTr("Ancho de la corrección")
                value: sound.quality
                valueText: "Q  " + value.toFixed(1)
                onMoved: q => sound.quality = q
            }
            Frequencies { visible: sound.choice === 0 }
            Label {
                visible: sound.choice !== 0
                text: sound.choice === 1 ? qsTr("Desliza para enfocar una zona más estrecha.") : qsTr("Trazo tenue: señal original")
            }
        }
    }
}
