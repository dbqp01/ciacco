import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property string icon: "music"
    property string title: ""
    property string body: ""
    property string actionText: ""
    property string actionObjectName: ""
    property var discoveryStore: null
    readonly property bool offersDiscovery: discovery.available

    signal action()

    implicitHeight: content.implicitHeight

    Column {
        id: content
        anchors.centerIn: parent
        width: Math.min(root.width > 0 ? root.width : 360, 360)
        spacing: 10

        AppIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 30
            height: 30
            name: root.icon
            color: Theme.faint
        }

        Text {
            width: parent.width
            text: root.title
            horizontalAlignment: Text.AlignHCenter
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 24
            font.weight: 600
            wrapMode: Text.WordWrap
        }

        Text {
            width: parent.width
            text: root.body
            visible: text.length > 0
            horizontalAlignment: Text.AlignHCenter
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            lineHeight: 1.25
            wrapMode: Text.WordWrap
        }

        CollectionDiscoveryButton {
            id: discovery
            anchors.horizontalCenter: parent.horizontalCenter
            store: root.discoveryStore
        }

        ActionButton {
            objectName: root.actionObjectName
            anchors.horizontalCenter: parent.horizontalCenter
            visible: root.actionText.length > 0
            primary: !root.offersDiscovery
            text: root.actionText
            onClicked: root.action()
        }
    }
}
