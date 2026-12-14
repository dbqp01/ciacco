import QtQuick
import Ciacco.Desktop

Item {
    id: root

    property var store: null
    property var job: null
    property string fallbackLabel: ""
    property bool cancellable: true

    readonly property real percent: store && job ? store.jobPercent(job) : 0
    readonly property bool active: store && job ? store.isActive(job) : false

    visible: job !== null && job !== undefined
    height: visible ? 26 : 0

    Row {
        anchors.left: parent.left
        anchors.right: cancelButton.left
        anchors.rightMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8

        Text {
            id: jobLabel
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, Math.max(0, parent.width * 0.45))
            text: root.fallbackLabel + (root.job && root.job.message ? "   /   " + root.job.message : "")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 11
            elide: Text.ElideRight
        }

        Rectangle {
            width: Math.max(0, parent.width - jobLabel.width - percentLabel.implicitWidth - 20)
            height: 4
            radius: 2
            color: Theme.active
            visible: width > 20

            Rectangle {
                width: parent.width * Math.max(0, Math.min(1, root.percent / 100))
                height: parent.height
                radius: 2
                color: Theme.accent
            }
        }

        Text {
            id: percentLabel
            anchors.verticalCenter: parent.verticalCenter
            text: Math.round(root.percent) + "%"
            color: Theme.textSecondary
            font.family: Theme.mono
            font.pixelSize: 11
        }
    }

    ActionButton {
        id: cancelButton
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        text: qsTr("Cancelar")
        small: true
        visible: root.cancellable
        enabled: root.active
        onClicked: if (root.store) { root.store.cancelJob(root.job); }
    }
}
