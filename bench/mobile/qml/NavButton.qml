import QtQuick

Item {
    id: root

    property Store store
    property string glyph: ""
    property string label: ""
    property bool active: false

    signal clicked()

    Rectangle {
        width: 18
        height: 2
        radius: 1
        anchors.horizontalCenter: parent.horizontalCenter
        color: root.store ? root.store.theme.text : "#f3f3f4"
        opacity: root.active ? 1 : 0
        visible: opacity > 0
    }

    Text {
        id: icon
        anchors.horizontalCenter: parent.horizontalCenter
        y: 9
        text: root.glyph
        color: root.store
               ? (root.active ? root.store.theme.text : root.store.theme.muted)
               : "#b8b8b8"
        font.pixelSize: 18
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: icon.bottom
        text: root.label
        color: root.store
               ? (root.active ? root.store.theme.text : root.store.theme.muted)
               : "#b8b8b8"
        font.family: root.store ? root.store.theme.font : "Roboto"
        font.pixelSize: 10
        font.weight: root.active ? 600 : 400
    }

    MouseArea {
        anchors.fill: parent
        onClicked: root.clicked()
    }
}
