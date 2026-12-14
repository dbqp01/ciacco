import QtQuick
import QtQuick.Effects
import QtQuick.Window
import Ciacco.Desktop

Item {
    id: root

    property Item backdropSource: null
    property real backdropX: x
    property real backdropY: y
    property bool blurEnabled: true
    property real blurAmount: 0.78
    property int blurMax: 40
    property real radius: 0
    property color tint: Theme.glassPanel
    property color tintEnd: tint
    property color borderColor: Theme.glassBorder
    property real borderWidth: 1
    property bool topHighlight: true
    property bool leftHighlight: false
    property bool rightBorder: false
    property bool leftBorder: false
    property bool topBorder: false

    readonly property bool useBlur: blurEnabled && Theme.glassBlur && backdropSource !== null
                                    && visible && width > 1 && height > 1
                                    && GraphicsInfo.api !== GraphicsInfo.Software
                                    && GraphicsInfo.api !== GraphicsInfo.Unknown
    readonly property bool followBackdrop: useBlur && !!root.Window.window
                                           && root.Window.window.visible && root.Window.window.active

    Item {
        id: clipHost
        anchors.fill: parent
        clip: true

        ShaderEffectSource {
            id: backdropCapture
            anchors.fill: parent
            visible: root.useBlur
            // Only the backdrop is a source, never this panel. Qt invalidates the
            // texture when that subtree changes; no idle frame clock is needed.
            live: root.followBackdrop
            sourceItem: root.useBlur ? root.backdropSource : null
            sourceRect: Qt.rect(root.backdropX, root.backdropY, root.width, root.height)
            textureSize: Qt.size(Math.max(1, Math.round(root.width * 0.45)),
                                 Math.max(1, Math.round(root.height * 0.45)))
            smooth: true
            layer.enabled: root.useBlur
            layer.effect: MultiEffect {
                blurEnabled: true
                blur: root.blurAmount
                blurMax: root.blurMax
                saturation: Theme.dark ? 0.22 : 0.12
                maskEnabled: root.useBlur && root.radius > 0
                maskSource: glassMask
            }
        }
    }

    // Keeps the blurred backdrop inside rounded panels instead of a square patch.
    Item {
        id: glassMask
        anchors.fill: parent
        visible: false
        layer.enabled: root.useBlur && root.radius > 0
        Rectangle {
            anchors.fill: parent
            radius: root.radius
            color: "black"
        }
    }

    // Keep the last frame when inactive. A newly created inactive panel
    // needs one initial capture, including after returning from lite mode.
    onUseBlurChanged: if (useBlur && !followBackdrop) backdropCapture.scheduleUpdate()

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        gradient: Gradient {
            GradientStop { position: 0.0; color: root.tint }
            GradientStop { position: 1.0; color: root.tintEnd }
        }
        border.width: root.radius > 0 ? root.borderWidth : 0
        border.color: root.borderColor
    }

    // Specular glass sheen along top edge
    Rectangle {
        visible: root.topHighlight
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: root.radius > 0 ? Math.min(root.radius, 12) : 0
        anchors.rightMargin: root.radius > 0 ? Math.min(root.radius, 12) : 0
        height: 1
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 0.25; color: Theme.glassHighlight }
            GradientStop { position: 0.75; color: Theme.glassHighlight }
            GradientStop { position: 1.0; color: "transparent" }
        }
    }

    // Optional left edge highlight for right-anchored drawers
    Rectangle {
        visible: root.leftHighlight
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: 1
        color: Theme.glassHighlightSoft
    }

    // Edge hairlines for flush chrome panels (radius === 0)
    Rectangle {
        visible: root.rightBorder
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: 1
        color: root.borderColor
    }

    Rectangle {
        visible: root.leftBorder
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: 1
        color: root.borderColor
    }

    Rectangle {
        visible: root.topBorder
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 1
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 0.2; color: root.borderColor }
            GradientStop { position: 0.8; color: root.borderColor }
            GradientStop { position: 1.0; color: "transparent" }
        }
    }
}
