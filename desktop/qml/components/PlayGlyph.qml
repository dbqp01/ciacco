import QtQuick
import Ciacco.Desktop

// Morphing play/pause glyph ported from v4.6.1 PlayGlyph.svelte:
// Both glyphs stay mounted and crossfade + scale instead of blinking.
Item {
    id: root

    property bool playing: false
    property color color: Theme.accentText
    property real size: 18

    width: size
    height: size

    AppIcon {
        anchors.centerIn: parent
        width: root.size
        height: root.size
        name: "play"
        filled: true
        color: root.color
        opacity: root.playing ? 0 : 1
        scale: root.playing ? 0.68 : 1.0

        Behavior on opacity { NumberAnimation { duration: Theme.controlMotion ? 120 : 0; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: Theme.controlMotion ? 200 : 0; easing.type: Easing.OutCubic } }
    }

    AppIcon {
        anchors.centerIn: parent
        width: root.size
        height: root.size
        name: "pause"
        filled: true
        color: root.color
        opacity: root.playing ? 1 : 0
        scale: root.playing ? 1.0 : 0.68

        Behavior on opacity { NumberAnimation { duration: Theme.controlMotion ? 120 : 0; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: Theme.controlMotion ? 200 : 0; easing.type: Easing.OutCubic } }
    }
}
