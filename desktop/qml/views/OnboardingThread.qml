pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// The same marks conduct the whole visit. A groove unfolds into bands, then
// into a field of light, word groups and finally a radio signal. Their position
// in the score doubles as progress. No looping animation or clock in idle.
Item {
    id: thread
    required property int chapter
    required property int marker
    required property int count
    required property bool motion
    required property color ink
    objectName: "onboardingThread"
    Accessible.role: Accessible.ProgressBar
    Accessible.name: qsTr("Paso %1 de %2").arg(marker).arg(count)
    readonly property real unit: (width - 12) / (2 * count - 1)
    readonly property bool groove: chapter === 0
    readonly property bool sound: chapter === 1
    readonly property bool light: chapter === 2
    readonly property bool lyric: chapter === 3
    readonly property bool broadcast: chapter === 4
    property real sweep: 1
    onMarkerChanged: if (motion && sweepIn && visible) sweepIn.restart()
    onMotionChanged: if (!motion && sweepIn) { sweepIn.stop(); sweep = 1; }
    NumberAnimation { id: sweepIn; target: thread; property: "sweep"; from: -.18; to: 1.2; duration: 820; easing.type: Easing.OutCubic }
    component Glide: NumberAnimation {
        duration: thread.motion ? 530 : 0
        easing.type: Easing.InOutCubic
    }
    Repeater {
        model: thread.count * 2
        Rectangle {
            id: pin
            required property int index
            readonly property real u: index / (2 * thread.count - 1)
            readonly property real theta: u * 2 * Math.PI
            readonly property real amount: Math.abs(u - .5) * 2
            readonly property real note: Math.abs(Math.sin(index * .79 + thread.marker * .34) * Math.sin(index * .23))
            readonly property real ripple: thread.motion ? Math.max(0, 1 - 9 * Math.abs(thread.sweep - u)) : 0
            readonly property int stop: 1 + Math.floor(index / 2)
            readonly property bool accent: stop === thread.marker
            width: thread.lyric ? 4.2 : 3
            height: thread.groove ? 7 + note * 5 : thread.sound ? 4 + note * 23
                : thread.light ? 3 + 9 * (1 - amount)
                : thread.lyric ? 3 + 6 * Math.abs(Math.sin(index / 7 * Math.PI))
                : thread.broadcast ? 3 + 21 * Math.exp(-Math.pow(amount * 3.6, 2)) : 3 + 10 * note
            radius: width / 2
            x: (thread.groove ? thread.width / 2 + Math.sin(theta) * 14
                 : thread.broadcast ? thread.width / 2 + (u - .5) * 142
                 : 6 + index * thread.unit) - width / 2
            y: (thread.height - height) / 2 + (thread.groove ? -Math.cos(theta) * 14
                : thread.light ? (index % 2 ? -1 : 1) * 12 * Math.sin(theta * 1.5) * (1 - .45 * amount)
                : thread.lyric ? 4 * Math.sin(Math.floor(index / 8) * 1.51 + thread.marker * .4)
                : thread.broadcast ? Math.sin(theta * 3) * 9 * (1 - amount)
                : thread.sound ? 0 : Math.cos(theta * 1.9) * 8)
            rotation: thread.groove ? u * 360 : thread.light ? Math.sin(theta * 2) * 36 : 0
            color: accent ? Theme.text : thread.ink
            opacity: thread.lyric && index % 8 === 7 ? 0 : Math.min(1, (accent ? 1 : stop < thread.marker ? .82 : .4) + .43 * ripple)
            scale: 1 + .19 * ripple
            Behavior on x { Glide {} }
            Behavior on y { Glide {} }
            Behavior on rotation { Glide {} }
            Behavior on height { Glide { duration: thread.motion ? 310 : 0 } }
        }
    }
}
