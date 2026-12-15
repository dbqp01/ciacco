pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// A silent, finite score. No player, profile data, sampler or service is attached.
// Static contours are painted on resize/palette change; the compositor moves
// them. Only the chapter you can see has a visualizer or a lyric viewport.
Item {
    id: scene

    required property int chapter
    required property var settings
    required property bool strong
    required property int tracks
    required property int albums
    required property int artists
    property Item fieldHost: scene
    objectName: "onboardingScene"

    readonly property bool lyric: chapter === 4 || chapter === 5
    readonly property bool record: chapter === 0 || chapter === 1
    readonly property bool reduced: !Theme.motion || strong || settings.liteMode === true
                                    || settings.reducedMotion === true
    readonly property bool foreground: visible && !!Window.window && Window.window.active
                                       && Window.window.visibility !== Window.Minimized
    readonly property bool canMove: foreground && !reduced
    readonly property color ink: Theme.text
    readonly property color quiet: strong ? Theme.text : Theme.textSecondary
    readonly property color lilac: Theme.light ? "#633ca5" : "#d6bcff"
    readonly property color ember: Theme.light ? "#963d34" : "#ffb38c"
    readonly property color lagoon: Theme.light ? "#066858" : "#83ebd9"
    readonly property color note: chapter === 1
        ? Theme.foregroundOn(Theme.accent, [Theme.bg, Theme.bg], strong ? 7 : 4.7, Theme.text)
        : lilac

    // Original lines, deliberately timed (not estimates for the user's music).
    function verse(at, words, ends) {
        return { timeMs: at, text: words.join(" "), words: words.map((word, i) => ({
            timeMs: i ? ends[i - 1] : at, endMs: ends[i], text: word
        })) };
    }
    readonly property var sample: ({
        source: "lrc", isSynced: true, hasWordTiming: true,
        lines: [
            verse(0, ["La", "aguja", "cae."], [350, 1060, 1710]),
            verse(1850, ["Se", "abre", "el", "aire."], [2050, 2550, 2810, 3610]),
            verse(3800, ["La", "luz", "aprende", "a", "cantar."], [4070, 4780, 5710, 5930, 6910]),
            verse(7120, ["Y", "por", "un", "segundo,"], [7390, 7660, 7990, 8820]),
            verse(9000, ["veo", "tu", "voz."], [9500, 9850, 10950])
        ]
    })
    readonly property int end: lyric ? 11200 : 3400
    property real time: 0
    readonly property bool playing: clock.running
    readonly property real part: Math.min(1, time / end)
    readonly property var words: sample.lines[2].words
    readonly property int syllable: {
        const ms = time + 3800;
        for (let i = words.length - 1; i >= 0; --i)
            if (ms >= words[i].timeMs) return i;
        return 0;
    }
    readonly property real beat: playing ? Math.pow(0.5 + 0.5 * Math.cos(part * Math.PI * 12), 2) : 0

    function reset() {
        clock.stop();
        time = chapter === 4 || chapter === 5 ? 4820 : 0;
    }
    function playFrom(ms) {
        clock.stop();
        time = Math.max(0, Math.min(end, ms));
        if (!canMove || time === end) return;
        clock.from = time;
        clock.to = end;
        clock.duration = end - time;
        clock.start();
    }
    function toggle() {
        if (!foreground) return;
        if (reduced) {
            // An actual alternative to animation: advance one word/line by hand.
            if (lyric) {
                const following = sample.lines.find(line => line.timeMs > time);
                time = following ? following.timeMs : 0;
            } else {
                time = words[(syllable + 1) % words.length].timeMs - 3800;
            }
        } else if (playing) clock.stop();
        else playFrom(time >= end ? 0 : time);
    }

    onCanMoveChanged: if (!canMove && clock) clock.stop()
    onChapterChanged: if (clock) reset()
    Component.onCompleted: reset()
    NumberAnimation { id: clock; target: scene; property: "time" }

    // Etched grooves in two independent plates. The score moves the plates
    // and the aperture rather than re-tessellating the curves on every beat.
    component Plate: Canvas {
        id: plate
        property bool reverse: false
        property color tone: scene.note
        property string style: scene.chapter === 1 ? scene.settings.bloomStyle || "bokeh" : "vinyl"
        property bool light: Theme.light
        property bool strongInk: scene.strong
        onLightChanged: requestPaint()
        onStrongInkChanged: requestPaint()
        onStyleChanged: requestPaint()
        onToneChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            const d = Math.min(width, height);
            if (d < 1) return;
            ctx.translate(width / 2, height / 2);
            ctx.scale(d / 500, d / 500);
            const fill = ctx.createLinearGradient(-192, -135, 179, 158);
            if (strongInk) {
                fill.addColorStop(0, scene.ink);
                fill.addColorStop(1, scene.ink);
            } else {
                fill.addColorStop(0, reverse ? scene.lagoon : scene.ember);
                fill.addColorStop(.26, reverse ? scene.lilac : tone);
                fill.addColorStop(.54, reverse ? tone : light ? "#9651df" : "#9767fa");
                fill.addColorStop(.77, reverse ? scene.ember : light ? "#1748a4" : "#5886ff");
                fill.addColorStop(1, reverse ? scene.lilac : scene.lagoon);
            }
            ctx.strokeStyle = fill;
            const rings = strongInk ? 23 : reverse ? 36 : 62;
            const turn = Math.PI * 2;
            for (let r = 0; r < rings; r++) {
                const p = r / (rings - 1);
                const radius = 49 + 158 * p;
                const flex = Math.pow(Math.sin(p * Math.PI), .74);
                const wave = reverse ? -2.16 : 2.74;
                ctx.beginPath();
                for (let i = 0; i <= 160; i++) {
                    const a = i * turn / 160;
                    // These illustrations preview the character of each style,
                    // not a measured spectrum. The actual field plays on demand.
                    const t = style === "rorschach" ? Math.acos(Math.sin(a)) : a;
                    const drift = 22 * Math.sin(3*t + p * 4.5 + wave)
                            + 14 * Math.sin(5*t - 2.2*p + .9)
                            + 8 * Math.cos(8*t + 5*p);
                    const amount = style === "lava" ? 1.35 : style === "rorschach" ? 1.62 : 1;
                    const rad = radius + amount * flex * drift
                              + 5.4 * p * Math.sin(t*7 + wave + p*8);
                    const x = rad * Math.cos(a);
                    const y = rad * Math.sin(a);
                    if (i) ctx.lineTo(x, y); else ctx.moveTo(x, y);
                }
                ctx.closePath();
                ctx.globalAlpha = strongInk ? .82 : reverse ? .2 + .27 * flex : .53 + .42 * flex;
                ctx.lineWidth = strongInk ? 1.6 : reverse ? 1.16 : .9 + .64 * flex;
                ctx.stroke();
            }
            if (reverse) return;
            // Incomplete calibration arc; its break echoes the two C's of Ciacco.
            ctx.globalAlpha = .48;
            ctx.beginPath();
            ctx.lineWidth = .85;
            ctx.arc(0, 0, 229, .33, 5.88);
            ctx.stroke();
            ctx.globalAlpha = .8;
            for (let i = 0; i < 76; i++) {
                const a = .35 + i * .0735;
                const outer = (i % 5 === 0) ? 239 : 234;
                ctx.beginPath();
                ctx.moveTo(231 * Math.cos(a), 231 * Math.sin(a));
                ctx.lineTo(outer * Math.cos(a), outer * Math.sin(a));
                ctx.stroke();
            }
            ctx.globalAlpha = 1;
            ctx.fillStyle = fill;
            ctx.beginPath();
            ctx.moveTo(228, -13); ctx.lineTo(232, -4); ctx.lineTo(240, 0);
            ctx.lineTo(232, 4); ctx.lineTo(228, 13); ctx.lineTo(224, 4);
            ctx.lineTo(216, 0); ctx.lineTo(224, -4); ctx.closePath(); ctx.fill();
        }
    }

    component Caption: Text {
        horizontalAlignment: Text.AlignHCenter
        font.family: Theme.font
        font.pixelSize: 13
        color: scene.quiet
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
    }

    Loader {
        id: viewport
        anchors.fill: parent
        sourceComponent: scene.record ? vinyl : scene.lyric ? poetry
                         : scene.chapter === 2 ? catalog : scene.chapter === 3 ? waveform
                         : scene.chapter === 6 ? radio : null
    }

    Component {
        id: vinyl
        Item {
            id: recordStage
            readonly property bool quiet: scene.chapter === 1 && (scene.reduced || scene.settings.bloomIntensity === "off")
            readonly property real diameter: Math.min(width, height - 65, 565)
            readonly property bool activeField: scene.chapter === 1 && scene.playing && !quiet

            Loader {
                // Paint the single rehearsal field behind the whole tour, not
                // into a clipped tile around the disc. It still lives only
                // while this chapter's silent score is running.
                parent: scene.fieldHost
                anchors.fill: parent
                active: recordStage.activeField
                sourceComponent: Component {
                    EffectCanvas {
                        intensity: 0.8
                        opacity: (Theme.light ? .21 : .32) * Math.min(1, scene.part * 9, (1 - scene.part) * 7)
                        // Use the production renderer but a synthetic meter, never core.
                        store: QtObject {
                            readonly property bool nowPlayingOpen: true
                            readonly property bool studioOpen: false
                            readonly property bool onboardingOpen: false
                            readonly property bool effectsVisible: true
                            readonly property bool playing: true
                            readonly property int currentId: 0
                            readonly property int currentQueueIndex: 0
                            readonly property string playbackInteractionKey: "demo"
                            readonly property var settings: scene.settings
                            readonly property var currentTrack: null
                            readonly property var meters: ({
                                low: .23 * scene.beat, mid: .1 + .1 * (1 - scene.beat),
                                high: .2 * scene.part, level: .1, kick: .5 * scene.beat,
                                pan: Math.sin(scene.part * 6), centroid: .6
                            })
                            function sampleVisualMeters(id) { return meters; }
                        }
                        meterSource: store
                    }
                }
            }

            Button {
                id: groove
                objectName: "onboardingPulse"
                anchors.horizontalCenter: parent.horizontalCenter
                y: (parent.height - height - 65) / 2
                width: recordStage.diameter
                height: width
                padding: 0
                hoverEnabled: true
                focusPolicy: Qt.StrongFocus
                text: scene.reduced ? qsTr("Avanzar una palabra") : scene.playing
                    ? qsTr("Pausar muestra visual") : qsTr("Ver muestra sin sonido")
                Accessible.name: text
                Accessible.description: scene.sample.lines[2].text
                onClicked: scene.toggle()
                Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
                Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                background: Rectangle {
                    radius: width / 2
                    color: "transparent"
                    border.width: groove.visualFocus ? 2 : 0
                    border.color: Theme.focusRing
                }
                contentItem: Item {
                    id: matrix
                    property real lean: !scene.canMove || recordStage.quiet ? 0 : groove.down ? -1 : groove.hovered ? 1 : 0
                    Behavior on lean { NumberAnimation { duration: scene.canMove ? 320 : 0; easing.type: Easing.OutCubic } }
                    readonly property real pressure: recordStage.quiet ? 0
                        : scene.beat * (scene.chapter === 1 && scene.settings.bloomIntensity === "subtle" ? .32 : 1)
                    readonly property real rotationAmount: recordStage.quiet ? 0 : scene.part
                    scale: 1 + lean * .022 + .018 * pressure
                    Plate {
                        anchors.fill: parent
                        reverse: true
                        visible: !scene.strong
                        rotation: -7 * matrix.lean - 102 * matrix.rotationAmount
                        scale: 1 - .07 * matrix.pressure
                    }
                    Plate {
                        anchors.fill: parent
                        rotation: 4 * matrix.lean + 32 * matrix.rotationAmount
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: parent.width * .18
                        height: width
                        radius: width / 2
                        border.width: 1
                        border.color: scene.strong ? Theme.text : Qt.alpha(scene.note, .55)
                        color: groove.hovered ? scene.note : Theme.bg
                        Behavior on color { ColorAnimation { duration: scene.canMove ? 165 : 0 } }
                        PlayGlyph {
                            anchors.centerIn: parent
                            visible: !scene.reduced
                            playing: scene.playing
                            size: Math.max(19, parent.width * .34)
                            color: groove.hovered ? Theme.readableInk(scene.note) : Theme.text
                            hovered: groove.hovered
                            pressed: groove.down
                        }
                        AppIcon {
                            anchors.centerIn: parent
                            visible: scene.reduced
                            name: "next"
                            color: groove.hovered ? Theme.readableInk(scene.note) : Theme.text
                        }
                    }
                }
            }
            Row {
                id: line
                y: groove.y + groove.height + 3
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 6
                Repeater {
                    model: scene.words
                    Text {
                        id: word
                        required property var modelData
                        required property int index
                        readonly property bool current: index === scene.syllable
                        text: modelData.text
                        color: current ? scene.note : index < scene.syllable ? scene.ink : scene.quiet
                        font.family: Theme.editorial
                        font.italic: true
                        font.pixelSize: recordStage.width < 500 ? 23 : 27
                        scale: current && scene.canMove ? 1.053 : 1
                        transform: Translate {
                            y: word.current && scene.canMove ? -2.5 : 0
                            Behavior on y { NumberAnimation { duration: scene.canMove ? 185 : 0; easing.type: Easing.OutCubic } }
                        }
                        Behavior on scale { NumberAnimation { duration: scene.canMove ? 160 : 0 } }
                        Behavior on color { ColorAnimation { duration: scene.canMove ? 120 : 0 } }
                    }
                }
            }
            Caption {
                anchors.top: line.bottom
                anchors.topMargin: 7
                width: parent.width
                text: scene.reduced ? qsTr("Pulsa para avanzar palabra a palabra")
                    : recordStage.quiet ? qsTr("Fondo apagado · Solo letra")
                    : scene.playing ? qsTr("Pulsa para pausar · Sin sonido")
                    : qsTr("Pulsa el disco · Sin sonido")
            }
        }
    }
    Component {
        id: catalog
        Item {
            id: shelf
            readonly property real size: Math.min(width * .66, height * .64, 330)
            readonly property bool filled: scene.tracks > 0

            Rectangle {
                id: vinylEdge
                x: jacket.x + jacket.width * (shelf.filled ? .46 : .28)
                y: jacket.y + 4
                width: jacket.width - 8
                height: width
                radius: width / 2
                color: "#0e0c14"
                border.width: 1
                border.color: Qt.alpha(scene.lilac, .5)
                Behavior on x { NumberAnimation { duration: scene.canMove ? 470 : 0; easing.type: Easing.OutCubic } }
                Repeater {
                    model: 18
                    Rectangle {
                        required property int index
                        anchors.centerIn: parent
                        width: parent.width * (.96 - .032 * index)
                        height: width
                        radius: width / 2
                        color: "transparent"
                        border.color: Qt.alpha("#dfd6fc", index % 5 === 0 ? .27 : .11)
                    }
                }
                Rectangle {
                    anchors.centerIn: parent
                    width: parent.width * .32
                    height: width
                    radius: width / 2
                    color: "#d7baf5"
                }
            }
            Rectangle {
                id: jacket
                x: parent.width / 2 - width * .67
                y: (parent.height - height - 61) / 2
                width: shelf.size
                height: width
                radius: 6
                clip: true
                color: Theme.dark ? "#211335" : "#e7dcfd"
                border.color: Qt.alpha(scene.lilac, .4)
                Plate {
                    width: parent.width * 1.45
                    height: width
                    x: -width * .36
                    y: height * .09
                    rotation: shelf.filled ? 28 : -8
                    Behavior on rotation { NumberAnimation { duration: scene.canMove ? 560 : 0; easing.type: Easing.OutCubic } }
                }
                BrandMark {
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 13
                    size: 28
                    Component.onCompleted: Qt.callLater(syncMotion)
                }
            }
            Column {
                anchors.top: jacket.bottom
                anchors.topMargin: 21
                width: parent.width
                spacing: 5
                Caption {
                    width: parent.width
                    text: shelf.filled ? (scene.tracks === 1 ? qsTr("Una canción") : qsTr("%1 canciones").arg(scene.tracks))
                                       : qsTr("Tu primer disco")
                    font.family: Theme.display
                    font.pixelSize: 23
                    font.weight: 650
                    color: scene.ink
                }
                Caption {
                    width: parent.width
                    text: shelf.filled ? (scene.albums === 1 ? qsTr("1 álbum") : qsTr("%1 álbumes").arg(scene.albums))
                             + "  ·  " + (scene.artists === 1 ? qsTr("1 artista") : qsTr("%1 artistas").arg(scene.artists))
                        : qsTr("El recuento aparecerá al indexar la carpeta.")
                }
            }
        }
    }

    Component {
        id: waveform
        Item {
            Column {
            width: parent.width
            id: mix
            anchors.verticalCenter: parent.verticalCenter
            spacing: 14
            readonly property int overlap: scene.settings.crossfadeSeconds || 0
            readonly property bool gapless: scene.settings.gaplessPlayback === true
            Caption {
                width: parent.width
                text: mix.overlap > 0 ? qsTr("%1 s de fundido").arg(mix.overlap)
                                      : mix.gapless ? qsTr("Sin pausa") : qsTr("Pistas separadas")
                color: scene.ink
                font.pixelSize: 27
                font.family: Theme.editorial
                font.italic: true
            }
            Item {
                id: wave
                width: parent.width
                height: 163
                property real span: mix.overlap > 0 ? .08 + mix.overlap * .043 : mix.gapless ? 0 : -.075
                Behavior on span { NumberAnimation { duration: scene.canMove ? 315 : 0; easing.type: Easing.OutCubic } }
                Repeater {
                    model: 2
                    Item {
                        id: channel
                        required property int index
                        width: wave.width * (.5 + wave.span * .5)
                        height: parent.height
                        x: index === 1 ? wave.width - width + 2 : 0
                        readonly property color pigment: index === 0 ? scene.lilac : scene.lagoon
                        Repeater {
                            model: 49
                            Rectangle {
                                required property int index
                                readonly property real phase: channel.index === 0 ? index / 48 : 1 - index / 48
                                readonly property real gain: wave.span > 0 ? Math.min(1, (1 - phase) * (.5 + wave.span * .5) / wave.span) : 1
                                x: index * parent.width / 49
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.max(2, parent.width / 49 - 2)
                                height: 4 + gain * (84 + 38 * Math.sin(phase*16) + 25 * Math.cos(phase*49 + channel.index))
                                radius: width / 2
                                color: channel.pigment
                                opacity: .6 + gain * .38
                            }
                        }
                    }
                }
            }
            Caption {
                width: parent.width
                text: qsTr("Final de una pista  /  Inicio de la siguiente")
            }
        }
    }

    }

    Component {
        id: poetry
        Item {
            SyncedLyrics {
                id: preview
                objectName: "onboardingVerse"
                anchors.fill: parent
                anchors.bottomMargin: 88
                lyrics: scene.sample
                positionMs: scene.time
                trackKey: "onboarding-silent-v1"
                motion: scene.canMove
                listeningLayout: true
                heuristic: false
                showSourceBadge: false
                // The score supplies the entire clock; the player is never touched.
                playing: false
                onSeekRequested: ms => scene.playFrom(ms)
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 33
                spacing: 9
                IconButton {
                    objectName: "onboardingLyricsPlay"
                    anchors.verticalCenter: parent.verticalCenter
                    icon: scene.reduced ? "next" : scene.playing ? "pause" : "play"
                    tooltip: scene.reduced ? qsTr("Siguiente verso")
                        : scene.playing ? qsTr("Pausar la muestra") : qsTr("Ver letra de ejemplo")
                    baseColor: scene.ink
                    buttonSize: 40
                    onClicked: scene.toggle()
                }
                ValueSlider {
                    id: timeline
                    objectName: "onboardingSeek"
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(scene.width - 133, 290)
                    compact: true
                    maximum: scene.end
                    stepSize: 100
                    value: scene.time
                    valueText: qsTr("%1 s").arg((scene.time / 1000).toFixed(1))
                    label: qsTr("Tiempo de la muestra")
                    onMoved: ms => { clock.stop(); scene.time = ms; }
                }
                Caption {
                    anchors.verticalCenter: parent.verticalCenter
                    text: timeline.valueText
                    width: 57
                    font.family: Theme.mono
                    color: scene.ink
                }
            }
            Caption {
                width: parent.width
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 6
                text: qsTr("Toca un verso para saltar a él · Sin sonido")
            }
        }
    }

    Component {
        id: radio
        Item {
        Column {
            width: parent.width
            anchors.verticalCenter: parent.verticalCenter
            spacing: 13
            Item {
                width: parent.width
                height: Math.min(scene.height * .52, width * .67)
                Repeater {
                    model: 9
                    Rectangle {
                        required property int index
                        anchors.centerIn: parent
                        width: parent.height * (1 - .096 * index)
                        height: width
                        color: "transparent"
                        radius: width / 2
                        border.color: Qt.alpha(scene.lilac, .14 + index * .088)
                        border.width: 1
                    }
                }
                AppIcon {
                    anchors.centerIn: parent
                    width: Math.min(41, parent.height * .18)
                    height: width
                    name: "radio"
                    color: scene.ink
                }
            }
            Caption {
                width: parent.width
                color: scene.ink
                text: qsTr("Internet Radio")
                font.family: Theme.display
                font.pixelSize: 24
                font.weight: 630
            }
            Caption {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(320, parent.width)
                text: qsTr("Busca emisoras en Radio Browser. Al escuchar una, te conectas a la emisora.")
                lineHeight: 1.26
            }
        }
        }
    }
}
