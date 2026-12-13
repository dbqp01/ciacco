import QtQuick

Item {
    id: root

    property Store store
    property string glyph: ""
    property bool active: false
    property int size: 36
    signal clicked()

    implicitWidth: size
    implicitHeight: size

    scale: press.pressed ? 0.92 : hover.hovered ? 1.05 : 1
    Behavior on scale {
        NumberAnimation { duration: store ? store.theme.durFast : 110; easing.type: Easing.OutCubic }
    }

    Rectangle {
        anchors.fill: parent
        radius: 4
        color: hover.hovered ? (root.store ? root.store.theme.hover : "#0c0c0c") : "transparent"
        Behavior on color {
            ColorAnimation { duration: root.store ? root.store.theme.durFast : 110 }
        }
    }

    Text {
        anchors.centerIn: parent
        text: root.glyph
        color: root.active
               ? (root.store ? root.store.theme.accent : "#ededed")
               : (root.store ? root.store.theme.textSecondary : "#b8b8b8")
        font.family: "Segoe UI Symbol"
        font.pixelSize: 16
        Behavior on color {
            ColorAnimation { duration: root.store ? root.store.theme.durFast : 110 }
        }
    }

    Rectangle {
        width: 12
        height: 2
        radius: 1
        color: root.store ? root.store.theme.accent : "#ededed"
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 1
        opacity: root.active ? 1 : 0
        visible: opacity > 0
        Behavior on opacity {
            NumberAnimation { duration: root.store ? store.theme.durMed : 190 }
        }
    }

    HoverHandler {
        id: hover
    }

    MouseArea {
        id: press
        anchors.fill: parent
        onClicked: root.clicked()
    }
}
