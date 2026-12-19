pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Flickable {
    id: root
    objectName: "highlightsView"
    required property var store
    property real windowWidth: width + Theme.sidebarWidth
    property real windowHeight: height + Theme.titlebarHeight + Theme.footerHeight

    contentWidth: width
    contentHeight: column.y + column.height + 40
    boundsBehavior: Flickable.StopAtBounds
    flickableDirection: Flickable.VerticalFlick
    clip: true
    ScrollBar.vertical: ScrollBar {}

    // The Home lists are capped independently. Rank the complete collection
    // by album identity, including albums without a single play yet.
    readonly property var entries: {
        const counts = new Map();
        for (const track of store.tracks) {
            if (!track.albumKey) continue;
            const n = Number(track.playCount) || 0;
            counts.set(track.albumKey, (counts.get(track.albumKey) || 0) + n);
        }
        return store.albums.map((album, order) => ({
            album, order, plays: counts.get(album.albumKey) || 0
        })).sort((a, b) => b.plays - a.plays
                 || (b.album.dateAdded || 0) - (a.album.dateAdded || 0)
                 || a.order - b.order).slice(0, 12);
    }
    readonly property real totalPlays: entries.reduce((sum, entry) => sum + entry.plays, 0)
    readonly property string currentKey: store.currentTrack?.albumKey ?? ""
    readonly property string backdropId: store.currentTrack?.artworkId ?? entries[0]?.album.artworkId ?? ""
    readonly property color secondary: Theme.textSecondary
    readonly property color muted: Theme.muted
    readonly property color accentInk: Theme.accentInk

    function artist(album) {
        if (album?.albumArtists?.length) return album.albumArtists.join(", ");
        if (album?.artists?.length) return album.artists.join(", ");
        return qsTr("Artista desconocido");
    }

    function artwork(id) {
        // Desktop library artwork is a local path; never fetch a remote cover.
        return id && !/^https?:/i.test(id) ? store.fileUrl(id) : "";
    }

    function reveal(button) {
        const top = button.mapToItem(contentItem, 0, 0).y;
        if (top < contentY) contentY = Math.max(0, top - 6);
        else if (top + button.height > contentY + height)
            contentY = Math.min(Math.max(0, contentHeight - height), top + button.height + 6 - height);
    }

    component LabelText: Text {
        font.family: Theme.font
        color: Theme.text
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }

    component Rise: SequentialAnimation {
        id: intro
        property int delay: 0
        property int span: 520
        property real progress: 1
        readonly property real fraction: Theme.motion ? progress : 1
        Component.onCompleted: {
            if (Theme.motion) {
                progress = 0;
                start();
            }
        }
        PauseAnimation { duration: intro.delay }
        NumberAnimation {
            target: intro
            property: "progress"
            to: 1
            duration: intro.span
            easing.type: Easing.OutQuart
        }
    }

    component Sleeve: Rectangle {
        id: sleeve
        required property var album
        readonly property string url: root.artwork(album?.artworkId)
        color: Theme.coverBg
        CoverArt {
            anchors.fill: parent
            source: sleeve.url
            visible: sleeve.url.length > 0
            title: sleeve.album?.title || ""
            radius: sleeve.radius
            masked: true
        }
        AppIcon {
            visible: !sleeve.url
            anchors.centerIn: parent
            name: "album"
            width: Math.min(36, Math.round(sleeve.width * 0.42))
            height: width
            strokeWidth: 1.35
            color: root.muted
        }
    }

    component AlbumButton: GestureButton {
        id: button
        textCue: false
        required property int rank
        objectName: "highlight-" + rank
        readonly property var entry: root.entries[rank - 1]
        readonly property var album: entry?.album
        readonly property string rankText: String(rank).padStart(2, "0")
        readonly property string by: root.artist(album)
        readonly property bool current: !!root.currentKey && root.currentKey === album?.albumKey
        property bool pointerFocus: false
        readonly property bool showKeyFocus: visualFocus && !pointerFocus
        readonly property bool showPlay: hovered || showKeyFocus
        readonly property real plays: entry?.plays || 0
        Accessible.name: qsTr("Reproducir %1 de %2").arg(album?.title || "").arg(by)
        padding: 0
        horizontalPadding: 0
        focusPolicy: Qt.StrongFocus
        hoverEnabled: true
        enabled: !!album
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        PointHandler { onActiveChanged: if (active) button.pointerFocus = true }
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        onClicked: if (album) root.store.playAlbum(album)
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && !button.pointerFocus) event.accepted = true;
        }
        onVisualFocusChanged: if (showKeyFocus) root.reveal(button)
        Rise {
            id: intro
            delay: button.rank <= 3 ? (button.rank - 1) * 28 : 80 + (button.rank - 4) * 14
            span: button.rank <= 3 ? 240 : 200
        }
        opacity: intro.fraction
        transform: Translate { y: 18 * (1 - intro.fraction) }
    }

    // A small local texture under the V4 scrim also works on the software renderer.
    // Pinned to root.contentY with z: -1 and clip: true so the root stays a Flickable.
    Item {
        z: -1
        y: root.contentY
        width: root.width
        height: root.height
        clip: true
        visible: root.visible
        Image {
            anchors.fill: parent
            source: root.artwork(root.backdropId)
            sourceSize: Qt.size(8, 8)
            scale: 1.1875
            asynchronous: true
            smooth: true
            fillMode: Image.Stretch
            retainWhileLoading: true
            opacity: status === Image.Ready ? (Theme.dark ? 0.32 : 0.14) : 0
            Behavior on opacity { NumberAnimation { duration: Theme.motion ? 480 : 0; easing.type: Easing.OutCubic } }
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.00; color: Qt.alpha(Theme.bg, 0.24) }
                GradientStop { position: 0.46; color: Qt.alpha(Theme.bg, 0.62) }
                GradientStop { position: 0.88; color: Theme.bg }
            }
        }
    }

    Column {
        id: column
        x: (root.width - width) / 2
        y: Math.max(0, 40 - Theme.titlebarHeight)
        width: Math.max(0, Math.min(1180, root.width - 2 * Math.max(20, Math.min(48, root.windowWidth * 0.04))))
        spacing: Math.max(22, Math.min(34, root.windowHeight * 0.034))

        Item {
            id: hero
            width: column.width
            height: Math.max(heading.height, total.height) + 17

            Item {
                id: heading
                width: parent.width - (total.visible ? total.width + 24 : 0)
                height: sub.y + sub.height
                opacity: headingRise.fraction
                transform: Translate { y: 18 * (1 - headingRise.fraction) }
                Rise { id: headingRise; span: 200 }
                Row {
                    y: 2
                    spacing: 6
                    AppIcon {
                        width: 13
                        height: 13
                        anchors.verticalCenter: parent.verticalCenter
                        name: "sparkle"
                        color: root.accentInk
                    }
                    LabelText {
                        text: qsTr("La selección").toUpperCase()
                        color: root.accentInk
                        height: 15.2
                        font.pixelSize: 11
                        font.weight: 600
                        font.letterSpacing: 1.68
                    }
                }
                LabelText {
                    id: title
                    y: 25.8
                    width: parent.width
                    height: size * 1.04
                    readonly property real size: Math.max(32, Math.min(46, root.windowWidth * 0.038))
                    text: qsTr("Destacados")
                    font.pixelSize: Math.round(size)
                    font.weight: 700
                    font.letterSpacing: -0.035 * size
                }
                LabelText {
                    id: sub
                    y: title.y + title.height + 6
                    width: parent.width
                    objectName: "highlightsSummary"
                    elide: Text.ElideNone
                    height: 18.85 * Math.max(1, lineCount)
                    color: root.secondary
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                    text: root.totalPlays > 0 ? qsTr("Tus doce álbumes más escuchados, ordenados por lo que suenan.")
                                             : qsTr("Tus doce álbumes, listos para su primera reproducción.")
                }
            }

            Item {
                id: total
                objectName: "highlightsTotal"
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 19
                visible: root.entries.length > 0
                height: number.height + 8.6
                width: number.implicitWidth + 10 + units.width
                opacity: totalRise.fraction
                transform: Translate { y: 18 * (1 - totalRise.fraction) }
                Rise { id: totalRise; delay: 80 }
                LabelText {
                    id: number
                    height: Math.max(36, Math.min(50, root.windowWidth * 0.04))
                    text: root.totalPlays.toLocaleString(Qt.locale(), "f", 0)
                    font.family: Theme.editorial
                    font.features: ({ "tnum": 1 })
                    font.pixelSize: Math.round(height)
                    font.letterSpacing: -0.02 * height
                }
                LabelText {
                    id: units
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 25.65
                    color: root.muted
                    text: (root.totalPlays === 1 ? qsTr("Reproducción\nacumulada") : qsTr("Reproducciones\nacumuladas")).toUpperCase()
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1.14
                    lineHeightMode: Text.FixedHeight
                    lineHeight: 12.825
                }
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
        }

        Item {
            objectName: "highlightsEmpty"
            visible: root.entries.length === 0 && !root.store.scanning
            width: column.width
            height: Math.max(root.windowHeight * 0.44, emptyText.height)
            Column {
                id: emptyText
                anchors.centerIn: parent
                spacing: 10
                AppIcon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 40
                    height: 40
                    name: "sparkle"
                    color: root.muted
                    strokeWidth: 1.2
                }
                LabelText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Todavía no hay nada aquí")
                    font.pixelSize: 22
                    font.weight: 650
                    height: 31.9
                }
                LabelText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Reproduce un álbum y entrará en esta selección.")
                    font.pixelSize: 13
                    height: 18.85
                    color: root.muted
                }
            }
        }

        Row {
            id: prints
            width: column.width
            visible: root.entries.length > 0
            spacing: Math.max(14, Math.min(24, root.windowWidth * 0.02))

            Repeater {
                model: Math.min(root.entries.length, 3)
                AlbumButton {
                    id: tile
                    required property int index
                    rank: index + 1
                    width: (prints.width - 2 * prints.spacing) / 3
                    height: width + 11 + meta.height
                    background: null
                    contentItem: Item {
                        Sleeve {
                            id: cover
                            width: tile.width
                            height: width
                            album: tile.album
                            radius: 10
                            scale: !Theme.motion ? 1 : tile.down ? 0.985 : tile.hovered ? 1.015 : 1
                            transform: Translate {
                                y: Theme.motion && tile.hovered && !tile.down ? -4 : 0
                                Behavior on y { NumberAnimation { duration: Theme.motion ? 260 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
                            }
                            Behavior on scale { NumberAnimation { duration: Theme.motion ? 260 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.35 } }
                            Rectangle {
                                anchors.fill: parent
                                radius: parent.radius
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0.46) }
                                    GradientStop { position: 0.26; color: Qt.rgba(0, 0, 0, 0.12) }
                                    GradientStop { position: 0.46; color: "transparent" }
                                }
                            }
                            Rectangle {
                                anchors.fill: parent
                                anchors.margins: -2
                                color: "transparent"
                                visible: tile.current || tile.showKeyFocus
                                radius: parent.radius + 2
                                border.width: 2
                                border.color: tile.showKeyFocus ? Theme.focusRing : Theme.vividAccent(Theme.accent, Theme.dark)
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: parent.radius
                                color: Qt.rgba(0, 0, 0, 0.34)
                                opacity: tile.showPlay ? 1 : 0
                                Behavior on opacity { NumberAnimation { duration: Theme.motion ? 180 : 0; easing.type: Easing.OutQuart } }
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 46
                                    height: 46
                                    radius: 23
                                    color: Theme.vividAccent(Theme.accent, Theme.dark)
                                    scale: !Theme.motion || tile.hovered ? 1 : 0.88
                                    Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutBack; easing.overshoot: 1.5 } }
                                    AppIcon {
                                        width: 18
                                        height: 18
                                        anchors.centerIn: parent
                                        name: "play"
                                        filled: true
                                        color: Theme.readableInk(Theme.vividAccent(Theme.accent, Theme.dark))
                                        gesture: tile.gesture
                                    }
                                }
                            }
                            LabelText {
                                x: 12
                                y: 6
                                height: Math.max(38, Math.min(60, root.windowWidth * 0.046))
                                text: tile.rankText
                                color: Qt.rgba(1, 1, 1, 0.96)
                                font.family: Theme.editorial
                                font.features: ({ "tnum": 1 })
                                font.italic: true
                                font.pixelSize: Math.round(height)
                                font.letterSpacing: -0.03 * height
                            }
                        }
                        Item {
                            id: meta
                            x: 2
                            y: cover.height + 11
                            width: parent.width - 4
                            height: 65.7
                            LabelText {
                                width: parent.width
                                height: 24.65
                                text: tile.album?.title || ""
                                font.pixelSize: 17
                                font.weight: 650
                                font.letterSpacing: -0.255
                            }
                            LabelText {
                                y: 26.65
                                width: parent.width
                                height: 18.85
                                text: tile.by
                                color: root.secondary
                                font.pixelSize: 13
                            }
                            LabelText {
                                y: 50.5
                                width: parent.width
                                height: 15.2
                                text: (tile.plays === 0 ? qsTr("Aún sin reproducir")
                                      : tile.plays === 1 ? qsTr("1 reproducción")
                                      : qsTr("%1 reproducciones").arg(tile.plays.toLocaleString(Qt.locale(), "f", 0))).toUpperCase()
                                color: tile.current ? root.accentInk : root.muted
                                font.pixelSize: 11
                                font.weight: 600
                                font.letterSpacing: 0.63
                            }
                        }
                    }
                }
            }
        }

        Grid {
            id: rest
            width: column.width
            visible: root.entries.length > 3
            columns: 2
            columnSpacing: Math.max(20, Math.min(40, root.windowWidth * 0.03))
            Repeater {
                model: Math.max(0, root.entries.length - 3)
                AlbumButton {
                    id: row
                    required property int index
                    rank: index + 4
                    width: (rest.width - rest.columnSpacing) / 2
                    height: 61
                    background: Rectangle {
                        color: row.hovered ? Qt.alpha(Theme.text, 0.04) : "transparent"
                        border.color: row.showKeyFocus ? Theme.focusRing : "transparent"
                        Behavior on color { ColorAnimation { duration: Theme.durFast } }
                        Rectangle { width: parent.width; height: 1; color: Theme.border }
                    }
                    contentItem: Item {
                        LabelText {
                            x: 6
                            y: 1
                            width: 28
                            height: 60
                            horizontalAlignment: Text.AlignRight
                            text: row.rankText
                            font.family: Theme.editorial
                            font.features: ({ "tnum": 1 })
                            font.italic: true
                            font.pixelSize: 17
                            color: row.current || row.showPlay ? root.accentInk : root.muted
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                        }
                        Sleeve {
                            x: 46
                            y: 9
                            width: 44
                            height: 44
                            radius: 5
                            album: row.album
                        }
                        Column {
                            x: 102
                            y: 12.375
                            width: Math.max(0, count.x - x - 12)
                            spacing: 1
                            LabelText {
                                width: parent.width
                                height: 19.575
                                text: row.album?.title || ""
                                font.pixelSize: 14
                                font.weight: 600
                                color: row.current ? root.accentInk : Theme.text
                            }
                            LabelText {
                                width: parent.width
                                height: 16.675
                                text: row.by
                                font.pixelSize: 12
                                color: root.muted
                            }
                        }
                        LabelText {
                            id: count
                            anchors.right: parent.right
                            anchors.rightMargin: 46
                            y: 1
                            height: 60
                            text: row.plays > 0 ? qsTr("%1×").arg(String(row.plays)) : "—"
                            color: root.muted
                            font.family: Theme.mono
                            font.features: ({ "tnum": 1 })
                            font.pixelSize: 12
                        }
                        Rectangle {
                            x: parent.width - 34
                            y: 17
                            width: 28
                            height: 28
                            radius: 14
                            color: row.down ? Theme.vividAccent(Theme.accent, Theme.dark) : "transparent"
                            opacity: row.showPlay ? 1 : 0
                            transform: Translate {
                                x: row.showPlay || !Theme.motion ? 0 : -4
                                Behavior on x { NumberAnimation { duration: Theme.motion ? 200 : 0; easing.type: Easing.OutCubic } }
                            }
                            Behavior on opacity { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutQuart } }
                            AppIcon {
                                anchors.centerIn: parent
                                width: 13
                                height: 13
                                name: "play"
                                color: row.down ? Theme.readableInk(Theme.vividAccent(Theme.accent, Theme.dark)) : root.accentInk
                                gesture: row.gesture
                            }
                        }
                    }
                }
            }
        }
    }
}
