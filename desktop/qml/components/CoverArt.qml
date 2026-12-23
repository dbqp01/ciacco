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
    // The collection sleeve draws its own mask. Other users keep the ordinary image/layer.
    property bool directMask: false
    // Opt in only for a focal cover, not every recycled grid or list cell.
    property bool animateReveal: false
    property color fallbackColor: Theme.coverBg
    // Only the decoded sleeve, without initials, hover chrome or playback overlays.
    readonly property Item paletteImage: visible && cover.status === Image.Ready ? cover : null
    readonly property real coverDpr: Math.max(1, Screen.devicePixelRatio || 1)
    // Allow the cover's existing hover/pulse expansion without undersampling.
    readonly property size decodeTarget: Qt.size(Theme.rasterPixels(width, coverDpr, 1.06),
                                                 Theme.rasterPixels(height, coverDpr, 1.06))
    // Skip Qt's decoded-image cache for large one-off covers/heroes (> 192 px)
    // while keeping thumbnails cached for smooth scrolling.
    readonly property bool cacheDecoded: !Qt.application.arguments.includes("--qa-no-image-cache")
                                         && Math.max(decodeTarget.width, decodeTarget.height) <= 192

    implicitWidth: 60
    implicitHeight: 60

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
                    color: Qt.hsla(root.seedHue(root.title), 0.18, Theme.dark ? 0.17 : 0.87, 1.0)
                }
                GradientStop {
                    position: 1.0
                    color: Qt.hsla((root.seedHue(root.title) + 0.08) % 1.0, 0.14, Theme.dark ? 0.10 : 0.78, 1.0)
                }
            }
            visible: cover.status !== Image.Ready
        }

        // Neutral vinyl-disc emblem avoids misleading album initials (e.g. "PV")
        // and keeps software-rendered list/grid scrolling free of Shape artifacts.
        Item {
            id: placeholderMark
            readonly property real d: Math.max(12, Math.min(root.width, root.height) * 0.52)
            readonly property color ink: Theme.dark ? Qt.rgba(1, 1, 1, 0.20) : Qt.rgba(0, 0, 0, 0.16)
            readonly property color innerInk: Theme.dark ? Qt.rgba(1, 1, 1, 0.12) : Qt.rgba(0, 0, 0, 0.10)
            anchors.centerIn: parent
            width: d
            height: d
            visible: cover.status !== Image.Ready
            Accessible.ignored: true

            Rectangle {
                anchors.fill: parent
                radius: width / 2
                color: "transparent"
                border.width: Math.max(1, Math.round(placeholderMark.d * 0.045))
                border.color: placeholderMark.ink
            }

            Rectangle {
                anchors.centerIn: parent
                width: Math.round(placeholderMark.d * 0.66)
                height: width
                radius: width / 2
                color: "transparent"
                visible: placeholderMark.d >= 26
                border.width: 1
                border.color: placeholderMark.innerInk
            }

            Rectangle {
                anchors.centerIn: parent
                width: Math.max(6, Math.round(placeholderMark.d * 0.34))
                height: width
                radius: width / 2
                color: "transparent"
                border.width: Math.max(1, Math.round(placeholderMark.d * 0.04))
                border.color: placeholderMark.ink
            }

            Rectangle {
                anchors.centerIn: parent
                width: Math.max(3, Math.round(placeholderMark.d * 0.10))
                height: width
                radius: width / 2
                color: placeholderMark.ink
            }
        }

        Image {
            id: cover
            objectName: "coverImage"
            onStatusChanged: {
                if (status === Image.Ready && Theme.motion && root.animateReveal && root.visible) reveal.restart();
            }
            anchors.fill: parent
            source: root.width > 0 && root.height > 0 ? root.source : ""
            sourceSize: root.decodeTarget
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: root.cacheDecoded
            visible: status === Image.Ready && !(root.directMask && root.useMask)
            layer.enabled: root.useMask && !root.directMask
            layer.effect: MultiEffect {
                maskEnabled: true
                maskSource: mask
            }
        }

        Item {
            id: mask
            z: -1
            anchors.fill: parent
            visible: root.useMask && !root.directMask
            layer.enabled: root.useMask && !root.directMask

            Rectangle {
                anchors.fill: parent
                radius: root.radius
                color: "black"
            }
        }
    }
}
