import QtQuick
import QtQuick.Window

Window {
    id: win

    visible: true
    width: Screen.width
    height: Screen.height
    color: "#000000"
    title: "Ciacco"

    Store { id: app }

    readonly property real topInset: SafeArea.margins.top
    readonly property real bottomInset: SafeArea.margins.bottom
    property int fps: 0
    property bool hudOn: true

    Timer {
        objectName: "ticker"
        interval: 16
        running: app.playing
        repeat: true
        triggeredOnStart: true
        onTriggered: app.tick()
    }

    Rectangle {
        anchors.fill: parent
        color: app.theme.bg
    }

    Rectangle {
        width: parent.width
        height: 320
        gradient: Gradient {
            GradientStop { position: 0; color: app.theme.accentSoft }
            GradientStop { position: 1; color: "transparent" }
        }
    }

    Loader {
        id: viewLoader
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: win.topInset
        anchors.bottom: chrome.visible ? chrome.top : parent.bottom
        sourceComponent: app.section === "nowplaying" ? npComp
                       : app.section === "albums" ? albumsComp
                       : homeComp
        onLoaded: {
            if (item) {
                item.store = app
                if (item.bottomInset !== undefined)
                    item.bottomInset = win.bottomInset
            }
        }
    }

    Component { id: homeComp; MobileHome { } }
    Component { id: albumsComp; MobileAlbums { } }
    Component { id: npComp; MobileNowPlaying { } }

    Item {
        id: chrome
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: mini.height + nav.height
        visible: app.section !== "nowplaying"

        Rectangle {
            id: mini
            width: parent.width
            height: 60
            color: app.theme.elevated

            Rectangle {
                width: parent.width
                height: 2
                color: app.theme.border
            }

            Rectangle {
                width: parent.width * app.progress
                height: 2
                color: app.theme.text
            }

            MouseArea {
                anchors.fill: parent
                onClicked: app.openNowPlaying()
            }

            Rectangle {
                id: miniCover
                x: 14
                anchors.verticalCenter: parent.verticalCenter
                width: 40
                height: 40
                radius: 5
                color: app.theme.coverBg
                clip: true

                Image {
                    anchors.fill: parent
                    source: app.currentTrack ? app.currentTrack.cover : ""
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
            }

            Column {
                anchors.left: miniCover.right
                anchors.leftMargin: 12
                anchors.right: miniPlay.left
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1

                Text {
                    width: parent.width
                    text: app.currentTrack ? app.currentTrack.title : ""
                    color: app.theme.text
                    elide: Text.ElideRight
                    font.family: app.theme.font
                    font.pixelSize: 14
                    font.weight: 600
                }

                Text {
                    width: parent.width
                    text: app.currentTrack ? app.currentTrack.artist : ""
                    color: app.theme.textSecondary
                    elide: Text.ElideRight
                    font.family: app.theme.font
                    font.pixelSize: 11
                }
            }

            Item {
                id: miniPlay
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                width: 44
                height: 44

                TransportIcon {
                    anchors.centerIn: parent
                    width: 20
                    height: 20
                    kind: app.playing ? "pause" : "play"
                    color: app.theme.text
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: app.togglePlay()
                }
            }
        }

        Rectangle {
            id: nav
            y: mini.height
            width: parent.width
            height: 56 + win.bottomInset
            color: app.theme.side

            Row {
                width: parent.width
                height: 56

                NavButton {
                    width: parent.width / 3
                    height: parent.height
                    store: app
                    glyph: "⌂"
                    label: "Inicio"
                    active: app.section === "home"
                    onClicked: app.go("home")
                }

                NavButton {
                    width: parent.width / 3
                    height: parent.height
                    store: app
                    glyph: "▦"
                    label: "Álbumes"
                    active: app.section === "albums"
                    onClicked: app.go("albums")
                }

                NavButton {
                    width: parent.width / 3
                    height: parent.height
                    store: app
                    glyph: "♪"
                    label: "Sonando"
                    active: false
                    onClicked: app.openNowPlaying()
                }
            }
        }
    }

    // Bench HUD: counts presented frames without asking for new ones, so an
    // idle screen keeps rendering nothing. Tap it to remove the 1 Hz update.
    property int frameCount: 0
    onFrameSwapped: frameCount++

    Timer {
        interval: 1000
        repeat: true
        running: win.hudOn
        onTriggered: {
            win.fps = win.frameCount
            win.frameCount = 0
        }
    }

    Item {
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: win.topInset
        anchors.rightMargin: app.section === "nowplaying" ? 58 : 0
        width: 48
        height: 40
        z: 50

        Text {
            anchors.centerIn: parent
            visible: win.hudOn
            text: win.fps + " fps"
            color: "#9fe8ff"
            opacity: 0.8
            font.family: "monospace"
            font.pixelSize: 9
        }

        MouseArea {
            anchors.fill: parent
            onClicked: win.hudOn = !win.hudOn
        }
    }
}
