import QtQuick

Item {
    id: root

    property Store store
    property string kicker: "CIACCO · BIBLIOTECA"
    property string title: ""
    property string detail: ""

    height: 86

    Text {
        anchors.left: parent.left
        anchors.leftMargin: 24
        anchors.top: parent.top
        anchors.topMargin: 15
        text: root.kicker
        color: store ? store.theme.textSecondary : "#b8b8b8"
        font.family: store ? store.theme.font : "Segoe UI Variable"
        font.pixelSize: 10
        font.weight: 600
        font.letterSpacing: 1.6
    }

    Text {
        anchors.left: parent.left
        anchors.leftMargin: 23
        anchors.right: parent.right
        anchors.rightMargin: 220
        anchors.top: parent.top
        anchors.topMargin: 32
        text: root.title
        color: store ? store.theme.text : "#f3f3f4"
        font.family: store ? store.theme.font : "Segoe UI Variable"
        font.pixelSize: 30
        font.weight: 700
        font.letterSpacing: -0.7
        elide: Text.ElideRight
        maximumLineCount: 1
    }

    Text {
        anchors.right: parent.right
        anchors.rightMargin: 24
        anchors.baseline: parent.top
        anchors.baselineOffset: 58
        text: root.detail
        color: store ? store.theme.muted : "#888888"
        font.family: store ? store.theme.font : "Segoe UI Variable"
        font.pixelSize: 13
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 20
        anchors.rightMargin: 20
        anchors.bottom: parent.bottom
        height: 1
        color: store ? store.theme.border : "#1a1a1a"
    }
}
