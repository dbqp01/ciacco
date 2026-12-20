pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Effects
import Ciacco.Desktop

Item {
    id: root

    property url source: ""
    property string title: ""
    property real radius: Theme.coverRadius
    property bool masked: false
    // Opt in only for a focal cover, not every recycled grid or list cell.
    property bool animateReveal: false
    property color fallbackColor: Theme.coverBg
    // Only the decoded sleeve, without initials, hover chrome or playback overlays.
    readonly property Item paletteImage: visible && cover.status === Image.Ready ? cover : null
    readonly property real coverDpr: Math.max(1, Screen.devicePixelRatio || 1)
    // Allow the cover's existing hover/pulse expansion without undersampling.
    readonly property size decodeTarget: Qt.size(Theme.rasterPixels(width, coverDpr, 1.06),
                                                 Theme.rasterPixels(height, coverDpr, 1.06))
    // QA-only probe: skip Qt's decoded-image cache to measure what it pins.
    readonly property bool cacheDecoded: !Qt.application.arguments.includes("--qa-no-image-cache")

    implicitWidth: 60
    implicitHeight: 60

    readonly property string initials: {
        const text = (title || "").trim();
        if (text.length === 0) {
            return "–";
        }
        const words = text.split(/\s+/).filter(function (word) { return word.length > 0; });
        if (words.length > 1) {
            return (String(words[0]).charAt(0) + String(words[1]).charAt(0)).toUpperCase();
        }
        return text.substring(0, 2).toUpperCase();
    }

    function seedHue(text) {
        let hash = 0;
        const value = text || "ciacco";
        for (let i = 0; i < value.length; ++i) {
            hash = (hash * 31 + value.charCodeAt(i)) % 997;
        }
        return hash / 997;
    }

    // Shader masks drop the loaded image on the Qt Quick software backend.
    // Skip the two-FBO MultiEffect mask on small list/row thumbnails (< 96 px);
    // GraphicsInfo updates when the item is attached to a rendering window.
    readonly property bool useMask: root.masked && Theme.glassBlur
                                    && Math.max(root.width, root.height) >= 96
                                    && GraphicsInfo.api !== GraphicsInfo.Software
                                    && cover.status === Image.Ready

    Rectangle {
        id: frame
        transform: Scale {
            origin.x: frame.width / 2
            origin.y: frame.height / 2
            xScale: reveal.running ? frame.zoom : 1
            yScale: xScale
        }
        property real zoom: 1
        NumberAnimation {
            id: reveal
            target: frame; property: "zoom"; from: 0.94; to: 1
            duration: Theme.durSlow; easing.type: Easing.OutCubic
        }
        anchors.fill: parent
        radius: root.radius
        color: root.fallbackColor
        clip: true
        border.width: 1
        border.color: Theme.border

        Rectangle {
            anchors.fill: parent
            radius: root.radius
            gradient: Gradient {
                GradientStop {
                    position: 0.0
                    color: Qt.hsla(root.seedHue(root.title), 0.24, Theme.dark ? 0.18 : 0.84, 1.0)
                }
                GradientStop {
                    position: 1.0
                    color: Qt.hsla((root.seedHue(root.title) + 0.08) % 1.0, 0.20, Theme.dark ? 0.10 : 0.74, 1.0)
                }
            }
            visible: cover.status !== Image.Ready
        }

        Text {
            anchors.centerIn: parent
            text: root.initials
            visible: cover.status !== Image.Ready
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: Math.round(Math.max(12, Math.min(root.height * 0.3, 64)))
            font.weight: 600
            font.letterSpacing: 0
        }

        Image {
            id: cover
            onStatusChanged: {
                if (status === Image.Ready && Theme.motion && root.animateReveal && root.visible) reveal.restart();
            }
            anchors.fill: parent
            source: root.width > 0 && root.height > 0 ? root.source : ""
            sourceSize: root.decodeTarget
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: root.cacheDecoded
            visible: status === Image.Ready
            layer.enabled: root.useMask
            layer.effect: MultiEffect {
                maskEnabled: true
                maskSource: mask
            }
        }

        Item {
            id: mask
            z: -1
            anchors.fill: parent
            visible: root.useMask
            layer.enabled: root.useMask

            Rectangle {
                anchors.fill: parent
                radius: root.radius
                color: "black"
            }
        }
    }
}
