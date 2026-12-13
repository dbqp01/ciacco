import QtQuick
import QtQuick.Window

Window {
    id: win

    width: 1536
    height: 864
    visible: true
    color: "#000000"
    title: "Ciacco — Qt 6.12 mock"
    flags: Qt.Window | Qt.FramelessWindowHint

    property string hudText: ""
    property int tickMs: 16
    property alias store: app

    Store { id: app }

    Rectangle {
        anchors.fill: parent
        color: app.theme.bg
    }

    Synesthesia {
        anchors.fill: parent
        store: app
        intensity: 0.50
        synOn: app.section !== "nowplaying"
    }

    Timer {
        objectName: "ticker"
        interval: win.tickMs
        running: app.playing
        repeat: true
        triggeredOnStart: true
        onTriggered: app.tick()
    }

    Rectangle {
        id: dragStrip
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 32
        color: "transparent"
        z: 1

        Rectangle {
            x: 14
            y: 12
            width: 34
            height: 3
            radius: 1.5
            color: app.theme.borderStrong
        }

        MouseArea {
            anchors.fill: parent
            onPressed: win.startSystemMove()
        }
    }

    Row {
        id: windowControls
        anchors.right: parent.right
        anchors.rightMargin: 10
        anchors.top: parent.top
        anchors.topMargin: 5
        spacing: 4
        z: 2

        Rectangle {
            width: 26
            height: 22
            radius: 4
            color: minHover.hovered ? app.theme.hover : "transparent"
            Behavior on color { ColorAnimation { duration: 100 } }

            Text {
                anchors.centerIn: parent
                text: "─"
                color: app.theme.textSecondary
                font.pixelSize: 11
            }

            HoverHandler { id: minHover }

            MouseArea {
                anchors.fill: parent
                onClicked: win.showMinimized()
            }
        }

        Rectangle {
            width: 26
            height: 22
            radius: 4
            color: maxHover.hovered ? app.theme.hover : "transparent"
            Behavior on color { ColorAnimation { duration: 100 } }

            Text {
                anchors.centerIn: parent
                text: "□"
                color: app.theme.textSecondary
                font.pixelSize: 10
            }

            HoverHandler { id: maxHover }

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (win.visibility === Window.Maximized)
                        win.showNormal()
                    else
                        win.showMaximized()
                }
            }
        }

        Rectangle {
            width: 26
            height: 22
            radius: 4
            color: closeHover.hovered ? "#7a1f1f" : "transparent"
            Behavior on color { ColorAnimation { duration: 100 } }

            Text {
                anchors.centerIn: parent
                text: "×"
                color: closeHover.hovered ? "#ffffff" : app.theme.textSecondary
                font.pixelSize: 14
            }

            HoverHandler { id: closeHover }

            MouseArea {
                anchors.fill: parent
                onClicked: Qt.quit()
            }
        }
    }

    Sidebar {
        id: sidebar
        x: 0
        y: 32
        width: 216
        height: win.height - 32 - 88
        store: app
    }

    Loader {
        id: viewLoader
        x: 216
        y: 32
        width: win.width - 216
        height: win.height - 32 - 88
        transform: Translate { id: viewShift }
        source: {
            switch (app.section) {
            case "albums": return "AlbumsView.qml"
            case "artists": return "ArtistsView.qml"
            case "tracks": return "TracksView.qml"
            case "settings": return "SettingsView.qml"
            case "search": return "SearchView.qml"
            default: return "HomeView.qml"
            }
        }
        onLoaded: if (item)
                      item.store = app

        Component.onCompleted: viewIntro.start()
    }

    // View change: quick rise + fade, like the real app's view transitions.
    ParallelAnimation {
        id: viewIntro
        NumberAnimation {
            target: viewLoader; property: "opacity"; from: 0; to: 1
            duration: 200; easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: viewShift; property: "y"; from: 10; to: 0
            duration: 200; easing.type: Easing.OutCubic
        }
    }

    Connections {
        target: app
        function onSectionChanged() { viewIntro.restart() }
    }

    PlaybackBar {
        id: footer
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 88
        store: app
        z: 10
        opacity: app.section === "nowplaying" ? 0 : 1
        visible: opacity > 0
        Behavior on opacity {
            NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
        }
    }

    Loader {
        id: nowPlaying
        anchors.left: sidebar.right
        anchors.right: parent.right
        anchors.top: dragStrip.bottom
        anchors.bottom: parent.bottom
        z: 20
        source: app.section === "nowplaying" ? "NowPlaying.qml" : ""
        onLoaded: if (item)
                      item.store = app
    }


    Rectangle {
        anchors.fill: viewLoader
        color: "#000000"
        opacity: app.queueOpen ? 0.4 : 0
        visible: opacity > 0
        z: 30
        Behavior on opacity {
            NumberAnimation { duration: 160; easing.type: Easing.OutCubic }
        }

        MouseArea {
            anchors.fill: parent
            onClicked: app.queueOpen = false
        }
    }

    QueuePanel {
        x: app.queueOpen ? win.width - 360 : win.width
        y: 32
        width: 360
        height: win.height - 32
        visible: app.queueOpen || x < win.width - 1
        z: 40
        store: app
        Behavior on x {
            NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
        }
    }

    Rectangle {
        id: toast
        anchors.horizontalCenter: parent.horizontalCenter
        y: app.toast.length > 0 ? win.height - 136 : win.height - 126
        width: toastText.implicitWidth + 30
        height: 36
        radius: 8
        color: app.theme.elevated
        border.width: 1
        border.color: app.theme.borderStrong
        opacity: 0
        visible: opacity > 0
        z: 60

        Behavior on y {
            NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
        }

        Text {
            id: toastText
            anchors.centerIn: parent
            text: app.toast
            color: app.theme.text
            font.family: app.theme.font
            font.pixelSize: 12
        }

        Behavior on opacity {
            NumberAnimation { duration: 160 }
        }

        states: State {
            name: "shown"
            when: app.toast.length > 0
            PropertyChanges { target: toast; opacity: 1 }
        }
    }

    Rectangle {
        visible: app.benchMode && win.hudText.length > 0
        anchors.right: parent.right
        anchors.rightMargin: 18
        y: win.height - 88 - 32
        width: hudTextItem.implicitWidth + 16
        height: 24
        radius: 4
        color: "#cc000000"
        z: 50

        Text {
            id: hudTextItem
            anchors.centerIn: parent
            text: win.hudText
            color: "#9fe8ff"
            font.family: "Cascadia Mono"
            font.pixelSize: 10
        }
    }

    Shortcut {
        sequence: "Space"
        onActivated: app.togglePlay()
    }

    Shortcut {
        sequence: "Escape"
        onActivated: {
            if (app.section === "nowplaying")
                app.closeNowPlaying()
            else if (app.queueOpen)
                app.queueOpen = false
        }
    }

    Shortcut {
        sequence: "Ctrl+Right"
        onActivated: app.next()
    }

    Shortcut {
        sequence: "Ctrl+Left"
        onActivated: app.prev()
    }

    FloatingMock {
        store: app
        visible: app.floatingOpen
        x: 1100
        y: 90
    }
}
