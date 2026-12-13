import QtQuick

Item {
    id: root

    property Store store
    property string glyph: ""
    property string kind: ""
    property bool active: false
    property int size: 44

    signal clicked()

    implicitWidth: size
    implicitHeight: size

    Rectangle {
        anchors.fill: parent
        radius: width / 2
        color: press.pressed ? (root.store ? root.store.theme.active : "#1a1a1a") : "transparent"
    }

    Text {
        anchors.centerIn: parent
        visible: root.kind === ""
        text: root.glyph
        color: root.store
               ? (root.active ? root.store.theme.text : root.store.theme.textSecondary)
               : "#b8b8b8"
        font.pixelSize: Math.round(root.size * 0.42)
    }

    TransportIcon {
        anchors.centerIn: parent
        visible: root.kind !== ""
        width: Math.round(root.size * 0.5)
        height: width
        kind: root.kind
        color: root.store
               ? (root.active ? root.store.theme.text : root.store.theme.textSecondary)
               : "#b8b8b8"
    }

    MouseArea {
        id: press
        anchors.fill: parent
        onClicked: root.clicked()
    }
}
