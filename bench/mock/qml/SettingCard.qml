import QtQuick

Rectangle {
    id: root

    property Store store
    property string title: ""
    property string subtitle: ""
    default property alias contentData: slot.data

    width: 420
    height: 96
    radius: 12
    color: store ? store.theme.cardBg : "#141414"
    border.width: 1
    border.color: store ? store.theme.border : "#1a1a1a"

    Column {
        anchors.left: parent.left
        anchors.leftMargin: 16
        anchors.right: slot.left
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        spacing: 3

        Text {
            text: root.title
            color: store ? store.theme.text : "#f3f3f4"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 14
            font.weight: 600
        }

        Text {
            width: parent.width
            text: root.subtitle
            color: store ? store.theme.textSecondary : "#b8b8b8"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 12
            wrapMode: Text.WordWrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
    }

    Item {
        id: slot
        anchors.right: parent.right
        anchors.rightMargin: 16
        anchors.verticalCenter: parent.verticalCenter
        width: childrenRect.width
        height: childrenRect.height
    }
}
