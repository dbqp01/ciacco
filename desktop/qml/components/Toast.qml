import QtQuick
import Ciacco.Desktop

Rectangle {
    id: root

    property string message: ""

    implicitWidth: Math.min(messageText.implicitWidth + 36, 620)
    implicitHeight: 40
    width: implicitWidth
    height: implicitHeight
    radius: Theme.radiusMd
    color: Theme.glassPanel
    border.width: 1
    border.color: Theme.glassBorderStrong
    opacity: 0
    visible: opacity > 0

    Behavior on opacity {
        NumberAnimation { duration: Theme.durMed }
    }

    Text {
        id: messageText
        anchors.centerIn: parent
        width: Math.min(implicitWidth, root.width - 32)
        text: root.message
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: 13
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
    }

    function show(text) {
        message = text;
        opacity = 1;
    }

    function hide() {
        opacity = 0;
    }
}
