import QtQuick

Item {
    id: root

    property Store store
    property string label: ""
    property string glyph: ""
    property bool active: false
    property bool available: true
    signal activated()

    height: 38
    implicitHeight: 38

    scale: press.pressed ? 0.98 : 1
    Behavior on scale {
        NumberAnimation { duration: root.store ? root.store.theme.durFast : 110; easing.type: Easing.OutCubic }
    }

    Rectangle {
        anchors.fill: parent
        radius: 8
        color: root.active
               ? (root.store ? root.store.theme.navActive : "#262626")
               : (hover.hovered ? (root.store ? root.store.theme.hover : "#0c0c0c") : "transparent")
        Behavior on color {
            ColorAnimation { duration: root.store ? root.store.theme.durMed : 190 }
        }
    }

    Rectangle {
        width: 2.5
        height: 20
        radius: 1.25
        x: 4
        anchors.verticalCenter: parent.verticalCenter
        color: root.store ? root.store.theme.accent : "#ededed"
        opacity: root.active ? 1 : 0
        visible: opacity > 0
        Behavior on opacity {
            NumberAnimation { duration: root.store ? root.store.theme.durMed : 190 }
        }
    }

    Text {
        x: 12
        anchors.verticalCenter: parent.verticalCenter
        text: root.glyph
        color: root.store ? (root.active ? root.store.theme.text : root.store.theme.textSecondary) : "#b8b8b8"
        opacity: root.available ? 1 : 0.4
        font.family: "Segoe UI Symbol"
        font.pixelSize: 16
        // per-icon personality, like the real rail
        scale: hover.hovered ? 1.12 : 1
        rotation: hover.hovered ? -6 : 0
        Behavior on scale {
            NumberAnimation { duration: 340; easing.type: Easing.OutBack }
        }
        Behavior on rotation {
            NumberAnimation { duration: 340; easing.type: Easing.OutBack }
        }
    }

    Text {
        x: 40
        anchors.verticalCenter: parent.verticalCenter
        text: root.label
        color: root.store ? (root.active ? root.store.theme.text : root.store.theme.textSecondary) : "#b8b8b8"
        opacity: root.available ? 1 : 0.4
        font.family: root.store ? root.store.theme.font : "Segoe UI Variable"
        font.pixelSize: 14
        font.weight: root.active ? 600 : 500
    }

    HoverHandler {
        id: hover
    }

    MouseArea {
        id: press
        anchors.fill: parent
        enabled: root.available
        onClicked: root.activated()
    }
}
