import QtQuick

Item {
    id: root

    property Store store
    property bool checked: false
    signal toggled()

    implicitWidth: 38
    implicitHeight: 22

    Rectangle {
        anchors.fill: parent
        radius: 11
        color: root.checked ? (root.store ? root.store.theme.accent : "#ededed") : (root.store ? root.store.theme.active : "#333333")
        border.width: 1
        border.color: root.store ? root.store.theme.border : "transparent"
    }

    Rectangle {
        width: 16
        height: 16
        radius: 8
        anchors.verticalCenter: parent.verticalCenter
        x: root.checked ? parent.width - width - 3 : 3
        color: root.checked ? (root.store ? root.store.theme.accentText : "#111114") : (root.store ? root.store.theme.textSecondary : "#b8b8b8")
    }

    MouseArea {
        anchors.fill: parent
        onClicked: root.toggled()
    }
}
