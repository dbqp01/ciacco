import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property string title: ""
    property string subtitle: ""
    default property alias content: slot.data

    implicitHeight: Math.max(46, Math.max(titleText.implicitHeight + (subtitleText.visible ? subtitleText.implicitHeight + 2 : 0), slot.height) + 18)
    height: implicitHeight

    Text {
        id: titleText
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.topMargin: 9
        anchors.right: slot.left
        anchors.rightMargin: 24
        text: root.title
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: 14
        font.weight: 500
        elide: Text.ElideRight
    }

    Text {
        id: subtitleText
        anchors.left: titleText.left
        anchors.right: titleText.right
        anchors.top: titleText.bottom
        anchors.topMargin: 2
        text: root.subtitle
        visible: text.length > 0
        color: Theme.muted
        font.family: Theme.font
        font.pixelSize: 12
        wrapMode: Text.WordWrap
    }

    Item {
        id: slot
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: childrenRect.width
        height: childrenRect.height
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 1
        color: Theme.border
    }
}
