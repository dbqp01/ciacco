pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store
    required property var compactTitle
    required property var artistLabel
    signal showArtists()
    readonly property var artists: store.homeArtists.slice(0, 4)
    readonly property var current: store.currentTrack
    readonly property var upcoming: {
        const next = store.currentQueueIndex + 1;
        return next > 0 ? store.queue.slice(next, next + 3) : [];
    }

    // Opening the dashboard must not search online or start alignment.
    // A response for the previous track must never label the new one.
    readonly property var lyrics: current && current.id > 0
        ? (store.lyricsTrackId === current.id ? store.lyricsData : store.lyricsCache[current.id]) : null
    readonly property bool timed: !!lyrics?.isSynced && !!lyrics?.lines?.length
    readonly property int halfSecond: timed ? Math.floor(store.positionMs / 500) * 500 : 0
    readonly property int active: {
        if (!timed) return 0;
        const lines = lyrics.lines;
        let lo = 0, hi = lines.length;
        while (lo < hi) {
            const mid = (lo + hi) >> 1;
            if (lines[mid].timeMs <= halfSecond) lo = mid + 1;
            else hi = mid;
        }
        return Math.max(0, lo - 1);
    }
    readonly property int start: timed ? Math.max(0, Math.min(active - 1, lyrics.lines.length - 5)) : 0
    readonly property var preview: timed
        ? lyrics.lines.slice(start, start + 5).map(line => line.text || "♪")
        : (lyrics?.text || "").split(/\r?\n/).map(line => line.trim()).filter(Boolean).slice(0, 5)
    readonly property int groupCount: Number(artists.length > 0) + Number(preview.length > 0) + Number(upcoming.length > 0)
    visible: groupCount > 0
    height: column.implicitHeight

    component GroupTitle: Item {
        id: group
        required property string heading
        required property string action
        required property string key
        signal activated()
        width: parent.width
        height: 32
        Text {
            text: group.heading
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: 18
            font.weight: 650
            anchors.verticalCenter: parent.verticalCenter
        }
        GestureButton {
            id: all
            objectName: group.key
            property bool pointerFocus: false
            readonly property bool keyboardCue: visualFocus && !pointerFocus
            PointHandler { onActiveChanged: if (active) all.pointerFocus = true }
            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
            Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
            Keys.onShortcutOverride: event => {
                if (event.key === Qt.Key_Space && !all.pointerFocus) event.accepted = true;
            }
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 26
            padding: 0
            text: group.action
            hoverEnabled: true
            Keys.onReturnPressed: clicked()
            background: Item {}
            contentItem: Text {
                text: all.text
                color: all.hovered || all.keyboardCue ? Theme.text : Theme.muted
                font.family: Theme.font
                font.underline: all.keyboardCue
                font.pixelSize: 12
                font.weight: 500
                verticalAlignment: Text.AlignVCenter
            }
            onClicked: group.activated()
        }
    }

    component ContextRow: GestureButton {
        id: entry
        textCue: !artist
        required property int index
        required property var modelData
        property bool artist: false
        readonly property string title: artist ? modelData.name : root.compactTitle(modelData)
        readonly property var personInfo: artist ? root.store.artistInfoFor(modelData.name) : null
        readonly property string imageSource: personInfo?.imagePath
            ? root.store.fileUrl(personInfo.imagePath)
            : (typeof root.store.coverUrlForTrack === "function"
                ? root.store.coverUrlForTrack(modelData) : "")
        width: parent.width
        height: 48
        hoverEnabled: true
        padding: 0
        text: title
        property bool pointerFocus: false
        readonly property bool keyboardCue: visualFocus && !pointerFocus
        PointHandler { onActiveChanged: if (active) entry.pointerFocus = true }
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !entry.pointerFocus) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        background: Rectangle {
            radius: Theme.radiusSm
            color: entry.hovered ? Theme.hover : "transparent"
            border.width: entry.keyboardCue ? 2 : 0
            border.color: entry.keyboardCue ? Theme.focusRing : "transparent"
        }
        contentItem: Item {
            Item {
                id: portrait
                x: 8
                width: 36
                height: 36
                anchors.verticalCenter: parent.verticalCenter
                CoverArt {
                    anchors.fill: parent
                    visible: !!entry.imageSource || !entry.artist
                    source: entry.imageSource
                    title: entry.title
                    masked: true
                    radius: entry.artist ? 10 : 5
                    scale: Theme.motion && entry.hovered ? 1.05 : 1
                    Behavior on scale {
                        NumberAnimation {
                            duration: Theme.durMed
                            easing.type: Easing.OutBack
                            easing.overshoot: 1.35
                        }
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    visible: !entry.imageSource && entry.artist
                    radius: 10
                    color: Theme.accentSoft
                    Text {
                        anchors.centerIn: parent
                        text: entry.title.slice(0, 1).toUpperCase()
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 13
                        font.weight: 700
                    }
                }
            }
            Column {
                anchors.left: portrait.right
                anchors.leftMargin: 10
                anchors.right: parent.right
                anchors.rightMargin: entry.artist ? 32 : 8
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1
                Text {
                    width: parent.width
                    text: entry.title
                    font.pixelSize: 13
                    font.weight: 600
                    font.family: Theme.font
                    color: Theme.text
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                }
                Text {
                    width: parent.width
                    text: entry.artist ? entry.modelData.trackCount + (entry.modelData.trackCount === 1 ? qsTr(" canción") : qsTr(" canciones"))
                                       : entry.modelData.artist || root.artistLabel(entry.modelData, true)
                    font.pixelSize: 11
                    font.family: Theme.font
                    font.features: entry.artist ? ({ "tnum": 1 }) : ({})
                    color: Theme.muted
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                }
            }
            AppIcon {
                anchors.right: parent.right
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                visible: entry.artist
                name: "chevron-right"
                gesture: entry.gesture
                width: 14
                height: 14
                opacity: entry.hovered ? 1 : 0.6
                color: Theme.muted
                transform: Translate {
                    x: Theme.motion && entry.hovered ? 2 : 0
                    Behavior on x { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
                }
            }
        }
    }

    // Groups share only their own band; they never reserve the side of
    // the entire page, and one real group can use the available width.
    Grid {
        id: column
        width: root.width
        columns: Math.max(1, Math.min(root.groupCount, Math.floor((width + 24) / 308)))
        columnSpacing: 24
        rowSpacing: 16
        readonly property real groupWidth: Math.max(0, (width - (columns - 1) * columnSpacing) / columns)
        Column {
            width: column.groupWidth
            visible: root.artists.length > 0
            spacing: 10
            GroupTitle {
                heading: qsTr("Tus artistas")
                action: qsTr("Ver todos")
                key: "homeAllArtists"
                onActivated: root.showArtists()
            }
            Grid {
                id: artistGrid
                width: parent.width
                columns: Math.max(1, Math.min(root.artists.length, Math.floor((width + 10) / 208)))
                columnSpacing: 10
                rowSpacing: 4
                Repeater {
                    model: root.artists
                    ContextRow {
                        width: (artistGrid.width - (artistGrid.columns - 1) * artistGrid.columnSpacing) / artistGrid.columns
                        objectName: "homeArtist" + index
                        artist: true
                        onClicked: root.store.openArtist(modelData.name)
                    }
                }
            }
        }
        GestureButton {
            id: card
            textCue: false
            objectName: "homeLyrics"
            property bool pointerFocus: false
            readonly property bool keyboardCue: visualFocus && !pointerFocus
            PointHandler { onActiveChanged: if (active) card.pointerFocus = true }
            onActiveFocusChanged: if (!activeFocus) pointerFocus = false
            Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
            Keys.onShortcutOverride: event => {
                if (event.key === Qt.Key_Space && !card.pointerFocus) event.accepted = true;
            }
            width: column.groupWidth
            height: details.implicitHeight + 30
            visible: root.preview.length > 0
            text: qsTr("Abrir letra en reproducción actual")
            padding: 15
            hoverEnabled: true
            Keys.onReturnPressed: clicked()
            onClicked: root.store.openNowPlayingLyrics()
            background: Rectangle {
                radius: Theme.radiusSm
                color: card.hovered ? Theme.hover : Theme.glassCard
                border.width: card.keyboardCue ? 2 : 1
                border.color: card.keyboardCue ? Theme.focusRing : Theme.glassBorder
            }
            contentItem: Column {
                id: details
                spacing: 12
                Row {
                    width: parent.width
                    spacing: 8
                    AppIcon {
                        name: "lyrics"
                        gesture: card.gesture
                        width: 16
                        height: 16
                        color: Theme.textSecondary
                    }
                    Text {
                        text: qsTr("Seguir la letra")
                        font.family: Theme.font
                        font.pixelSize: 14
                        font.weight: 600
                        color: Theme.text
                    }
                }
                Column {
                    width: parent.width
                    spacing: 5
                    Repeater {
                        model: root.preview
                        Text {
                            required property int index
                            required property string modelData
                            objectName: "homeVerse" + index
                            width: parent.width
                            text: modelData
                            textFormat: Text.PlainText
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: 600
                            color: Theme.text
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 18.5
                            wrapMode: Text.Wrap
                            opacity: index + root.start === root.active ? 1 : 0.68
                            Behavior on opacity { NumberAnimation { duration: Theme.motion ? Theme.durMed : 0 } }
                        }
                    }
                }
            }
        }
        Column {
            visible: root.upcoming.length > 0
            width: column.groupWidth
            spacing: 10
            GroupTitle {
                heading: qsTr("A continuación")
                action: qsTr("Ver todo")
                key: "homeAllQueue"
                onActivated: root.store.queueOpen = true
            }
            Column {
                width: parent.width
                spacing: 4
                Repeater {
                    model: root.upcoming
                    ContextRow {
                        objectName: "homeQueued" + index
                        onClicked: root.store.playQueueIndex(root.store.currentQueueIndex + 1 + index)
                    }
                }
            }
        }
    }
}
