pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
import Ciacco.Desktop

Item {
    id: root

    property url source: ""
    property url originalSource: ""
    property int originalSizeHint: 0
    readonly property size decodedOriginal: original.status === Image.Ready ? original.nativeSize : Qt.size(0, 0)
    readonly property bool showingOriginal: original.status === Image.Ready
    property string title: ""
    property real radius: Theme.coverRadius
    property bool masked: false
    // Opt in only for a focal cover, not every recycled grid or list cell.
    property bool animateReveal: false
    property color fallbackColor: Theme.coverBg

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
    // GraphicsInfo updates when the item is attached to a rendering window.
    readonly property bool useMask: root.masked && Theme.glassBlur
                                    && GraphicsInfo.api !== GraphicsInfo.Software
                                    && (cover.status === Image.Ready || original.status === Image.Ready)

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
            visible: cover.status !== Image.Ready && !root.showingOriginal
        }

        Text {
            anchors.centerIn: parent
            text: root.initials
            visible: cover.status !== Image.Ready && !root.showingOriginal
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
            source: root.source
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: true
            visible: status === Image.Ready && !root.showingOriginal
            layer.enabled: visible && root.useMask
            layer.effect: MultiEffect {
                maskEnabled: true
                maskSource: mask
            }
        }

        // The original loader stays inactive for every library thumbnail: no
        // request or decode at all unless the focal listening stage opts in.
        Loader {
            active: String(root.originalSource).length > 0 && root.originalSizeHint > 0
            anchors.fill: parent
            sourceComponent: Image {
                id: high
                source: root.originalSource
                sourceSize: Qt.size(root.originalSizeHint, root.originalSizeHint)
                asynchronous: true
                cache: false
                retainWhileLoading: false
                fillMode: Image.PreserveAspectCrop
                visible: status === Image.Ready
                layer.enabled: visible && root.useMask
                layer.effect: MultiEffect { maskEnabled: true; maskSource: mask }
            }
            id: originalLoader
        }
        QtObject {
            id: original
            readonly property int status: originalLoader.item?.status ?? Image.Null
            readonly property size nativeSize: originalLoader.item
                ? Qt.size(originalLoader.item.implicitWidth, originalLoader.item.implicitHeight) : Qt.size(0, 0)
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
