import QtQuick
import QtQuick.Window
import QtQuick.Effects
import Ciacco.Desktop

Window {
    id: root
    objectName: "floatingPlayer"

    required property var store

    width: 380
    height: baseHeight + (showLyric ? 34 : 0)
    visible: store.settings.floatingPlayerEnabled === true
    color: "transparent"
    title: qsTr("Ciacco")
    // As an owned tool window Windows restacks the main app with it.
    // Only the explicit expand control may activate the main app.
    transientParent: null
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
    minimumWidth: 320
    minimumHeight: 104

    readonly property var track: store.currentTrack
    property bool showLyric: false
    property int baseHeight: 112
    readonly property bool useGlass: !store.settings.liteMode
        && GraphicsInfo.api !== GraphicsInfo.Software && GraphicsInfo.api !== GraphicsInfo.Unknown
    readonly property bool audioLive: store.playing && visible && Theme.motion && !store.settings.liteMode
    readonly property real audioEnergy: audioLive
        ? Math.max(0, Math.min(1, (store.meters?.low ?? store.meters?.level ?? 0) * 2.2))
        : 0
    readonly property color playerAccent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property string lyric: {
        if (!showLyric || !track || store.lyricsTrackId !== track.id) return "";
        const lines = store.lyricLines;
        if (!store.hasSyncedLyrics || !lines?.length) return "";
        let start = 0, end = lines.length;
        while (start < end) {
            const mid = (start + end) >> 1;
            if (lines[mid].timeMs <= store.positionMs) start = mid + 1;
            else end = mid;
        }
        return start > 0 ? lines[start - 1].text : "";
    }
    onShowLyricChanged: if (showLyric && track) store.ensureLyrics(false)
    onTrackChanged: if (showLyric && track) Qt.callLater(() => {
        if (root.showLyric && root.track) root.store.ensureLyrics(false);
    })

    function closeFloating() {
        store.setSetting("floatingPlayerEnabled", false);
        store.floatingOpen = false;
    }

    Component.onCompleted: {
        const bounds = shell.loadBounds("floatingPlayer");
        if (bounds && bounds.width > 0 && bounds.height > 0) {
            x = bounds.x;
            y = bounds.y;
            width = Math.max(320, bounds.width);
            baseHeight = Math.max(104, bounds.height);
        }
    }

    Timer {
        id: boundsTimer
        interval: 400
        onTriggered: shell.saveBounds("floatingPlayer", root.x, root.y, root.width, root.baseHeight)
    }

    onXChanged: boundsTimer.restart()
    onYChanged: boundsTimer.restart()
    onWidthChanged: boundsTimer.restart()
    onHeightChanged: boundsTimer.restart()

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusLg
        color: Theme.elevated
        clip: true
        layer.enabled: root.useGlass
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: miniMask
            maskThresholdMin: 0.5
            maskSpreadAtMin: 0.7
        }

        Image {
            anchors.centerIn: parent
            width: 96; height: 48
            scale: Math.max(root.width / width, root.height / height) * 1.08
            source: root.useGlass ? cover.source : ""
            sourceSize: Qt.size(96, 48)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            opacity: status === Image.Ready ? (Theme.dark ? 0.43 : 0.33) : 0
            layer.enabled: root.useGlass && status === Image.Ready
            layer.effect: MultiEffect { blurEnabled: true; blur: 0.9; blurMax: 32 }
        }
        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusLg
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.rgba(Theme.elevated.r, Theme.elevated.g, Theme.elevated.b, Theme.dark ? 0.22 : 0.44) }
                GradientStop { position: 1; color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, Theme.dark ? 0.66 : 0.72) }
            }
            border.width: 1
            border.color: Theme.glassBorderStrong
        }

        // Subtle audio-reactive perimeter rim: opacity only, 0 fps idle.
        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusLg
            color: "transparent"
            border.width: 1
            border.color: root.playerAccent
            visible: root.audioLive
            opacity: root.audioLive ? (0.14 + root.audioEnergy * 0.42) : 0
            Behavior on opacity {
                enabled: root.audioLive
                NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
            }
        }

        Rectangle {
            id: dragBar
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 22
            color: "transparent"

            MouseArea {
                anchors.fill: parent
                onPressed: root.startSystemMove()
                cursorShape: Qt.OpenHandCursor
            }

            Text {
                x: 12
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Ciacco")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 11
                font.weight: 600
                font.letterSpacing: 0
            }

            IconButton {
                anchors.right: parent.right
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                icon: "close"
                tooltip: qsTr("Cerrar reproductor flotante")
                buttonSize: 20
                iconSize: 10
                onClicked: root.closeFloating()
            }
        }

        // Subtle audio-reactive cover accent halo: transform/opacity only, 0 fps idle.
        Rectangle {
            anchors.centerIn: cover
            width: cover.width + 20
            height: cover.height + 20
            radius: Theme.radiusMd + 4
            color: root.playerAccent
            visible: root.audioLive
            opacity: root.audioLive ? (0.08 + root.audioEnergy * 0.22) : 0
            scale: root.audioLive ? (0.94 + root.audioEnergy * 0.14) : 0.94
            Behavior on opacity {
                enabled: root.audioLive
                NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
            }
            Behavior on scale {
                enabled: root.audioLive
                NumberAnimation { duration: 140; easing.type: Easing.OutCubic }
            }
        }

        CoverArt {
            id: cover
            scale: coverHover.hovered ? 1.045 : (root.store.playing ? 1 : 0.93)
            Behavior on scale {
                NumberAnimation {
                    duration: Theme.durMed
                    easing.type: Easing.OutBack
                    easing.overshoot: 1.35
                }
            }
            x: 12
            anchors.top: dragBar.bottom
            width: 72
            height: 72
            radius: Theme.radiusSm
            title: root.track ? root.track.title : ""
            source: root.track && typeof root.store.coverUrlForTrack === "function"
                ? root.store.coverUrlForTrack(root.track)
                : (root.track?.artworkId ? root.store.fileUrl(root.track.artworkId) : "")
            HoverHandler { id: coverHover }
        }

        Column {
            anchors.left: cover.right
            anchors.leftMargin: 10
            anchors.right: controls.left
            anchors.rightMargin: 8
            anchors.top: dragBar.bottom
            anchors.topMargin: 4
            spacing: 2

            Text {
                width: parent.width
                text: root.track ? root.track.title : qsTr("Nada en reproducción")
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: 600
                elide: Text.ElideRight
            }

            Text {
                width: parent.width
                text: root.track ? (root.track.artists || []).join(", ") : ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
            }

            SeekBar {
                width: parent.width
                height: 12
                value: root.store.progressFraction
                onSeeked: function (fraction) { root.store.seekFraction(fraction); }
            }

            Text {
                width: parent.width
                visible: !root.showLyric || opacity > 0.01
                opacity: root.showLyric ? 0 : 1
                transform: Translate {
                    y: root.showLyric ? -4 : 0
                    Behavior on y {
                        NumberAnimation {
                            duration: root.showLyric ? Theme.durFast : Theme.durMed
                            easing.type: root.showLyric ? Easing.InCubic : Easing.OutCubic
                        }
                    }
                }
                Behavior on opacity {
                    NumberAnimation {
                        duration: root.showLyric ? Theme.durFast : Theme.durMed
                        easing.type: root.showLyric ? Easing.InCubic : Easing.OutCubic
                    }
                }
                text: root.store.formatTime(root.store.positionMs)
                      + qsTr(" / ") + root.store.formatTime(root.store.durationMs)
                color: Theme.muted
                font.family: Theme.mono
                font.pixelSize: 10
            }
        }

        Row {
            id: controls
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.top: dragBar.bottom
            anchors.topMargin: 8
            spacing: 2

            IconButton {
                icon: "prev"
                tooltip: qsTr("Anterior")
                buttonSize: 26
                iconSize: 14
                anchors.verticalCenter: parent.verticalCenter
                onClicked: root.store.previous()
            }

            GestureButton {
                id: play
                width: 34; height: 34
                anchors.verticalCenter: parent.verticalCenter
                textCue: false
                padding: 0
                Accessible.name: root.store.playing ? qsTr("Pausar") : qsTr("Reproducir")
                background: Rectangle {
                    radius: Theme.radiusSm
                    color: root.playerAccent
                    border.width: play.visualFocus ? 2 : 0
                    border.color: Theme.focusRing
                }
                contentItem: Item {
                    PlayGlyph {
                        anchors.centerIn: parent
                        size: 14
                        hovered: play.hovered
                        pressed: play.down
                        playing: root.store.playing
                        color: Theme.readableInk(root.playerAccent)
                    }
                }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                Keys.onReturnPressed: clicked()
                Keys.onEnterPressed: clicked()
                onClicked: root.store.togglePlay()
            }

            IconButton {
                icon: "next"
                tooltip: qsTr("Siguiente")
                buttonSize: 26
                iconSize: 14
                anchors.verticalCenter: parent.verticalCenter
                onClicked: root.store.next()
            }

            IconButton {
                icon: "lyrics"
                tooltip: root.showLyric ? qsTr("Ocultar letra flotante") : qsTr("Mostrar letra flotante")
                buttonSize: 26
                iconSize: 13
                anchors.verticalCenter: parent.verticalCenter
                onClicked: root.showLyric = !root.showLyric
            }

            IconButton {
                icon: "expand"
                tooltip: qsTr("Abrir la app")
                buttonSize: 26
                iconSize: 13
                anchors.verticalCenter: parent.verticalCenter
                onClicked: {
                    shell.showWindow();
                }
            }
        }
        Text {
            id: lyricText
            visible: root.showLyric || opacity > 0.01
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 12
            opacity: root.showLyric ? 1 : 0
            transform: Translate {
                y: root.showLyric ? 0 : 8
                Behavior on y {
                    NumberAnimation {
                        duration: root.showLyric ? Theme.durMed : Theme.durFast
                        easing.type: root.showLyric ? Easing.OutCubic : Easing.InCubic
                    }
                }
            }
            Behavior on opacity {
                NumberAnimation {
                    duration: root.showLyric ? Theme.durMed : Theme.durFast
                    easing.type: root.showLyric ? Easing.OutCubic : Easing.InCubic
                }
            }
            color: Theme.text
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            font.family: Theme.font
            font.pixelSize: 14
            font.weight: 600
            text: root.lyric || (root.store.lyricsLoading ? qsTr("Buscando letra…")
                                                         : qsTr("Sin verso sincronizado"))
        }
    }

    Rectangle {
        id: miniMask
        width: root.width
        height: root.height
        radius: Theme.radiusLg
        visible: false
        layer.enabled: root.useGlass
    }
}
