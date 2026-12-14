import QtQuick
import QtQuick.Effects
import Ciacco.Desktop

// Soft elevation shadow. Declare it before an opaque surface with the same
// geometry: MultiEffect also paints its source, so the fill sits under the
// surface while only the shadow spills out. Skipped on the software backend
// (MultiEffect is shader-based) and in lite mode.
Item {
    id: root

    property real radius: Theme.radiusLg
    property color color: Theme.shadowColor
    property color fillColor: Theme.dark ? "#101012" : "#ffffff"
    property real blur: 0.72
    property int verticalOffset: 14
    property int blurMax: 48
    property bool active: true

    readonly property bool casting: active && Theme.glassBlur && visible
                                    && width > 1 && height > 1
                                    && GraphicsInfo.api !== GraphicsInfo.Software
                                    && GraphicsInfo.api !== GraphicsInfo.Unknown

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.fillColor
        layer.enabled: root.casting
        layer.effect: MultiEffect {
            shadowEnabled: true
            shadowColor: root.color
            shadowBlur: root.blur
            shadowVerticalOffset: root.verticalOffset
            blurMax: root.blurMax
            autoPaddingEnabled: true
        }
    }
}
