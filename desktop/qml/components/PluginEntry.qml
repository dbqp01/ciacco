pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// One interaction target for an entire row. The explicit control keeps the
// same keyboard / accessibility semantics as the player's play button.
Item {
    id: entry

    required property var store
    required property var media
    required property string kind
    required property var capabilities
    required property bool busy
    required property bool tile
    required property int number
    property bool current: false
    property bool albumTrack: false
    property bool replaceQueueOnPlay: false
    property string providerLabel: ""
    property string sourceId: ""
    readonly property string downloadState: track && sourceId && typeof store.pluginTrackDownloadState === "function"
        ? store.pluginTrackDownloadState(sourceId, media.remoteId) : ""
    property string badge: ""
    readonly property alias action: primary
    signal activated(var item, string mediaKind, Item origin)
    signal download(var item)
    signal receivedFocus()

    readonly property bool track: kind === "track"
    readonly property bool artist: kind === "artist"
    readonly property bool numbered: number > 0
    readonly property bool canOpen: !!media.remoteId && (track
        ? capabilities.includes("stream")
        : ["artist", "album", "playlist"].includes(kind) && capabilities.includes("search"))
    readonly property bool highlighted: (hover.hovered && (primary.enabled || save.visible))
        || primary.showGlyphKeyFocus || save.showGlyphKeyFocus
    readonly property string title: media.title || media.name || qsTr("Sin título")
    readonly property string caption: {
        const names = (media.artists || []).join(", ");
        const label = artist ? (media.subscriberCount ? qsTr("%1 suscriptores").arg(media.subscriberCount) : qsTr("Artista"))
            : kind === "playlist" ? (media.trackCount ? qsTr("Lista · %1 pistas").arg(media.trackCount) : qsTr("Lista"))
            : kind === "album" ? [names || qsTr("Álbum"), media.year || ""].filter(Boolean).join(" · ")
            : [names, numbered ? "" : media.album].filter(Boolean).join(" · ");
        return [label, providerLabel].filter(Boolean).join(" · ");
    }
    readonly property string duration: track && media.durationMs > 0
        ? store.formatTime(media.durationMs) : ""
    readonly property bool showArt: !numbered || !albumTrack && !!media.artworkUrl && width >= 430

    height: tile ? 72 : 58
    HoverHandler { id: hover }
    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusMd
        color: entry.current ? Theme.navActive : entry.highlighted ? (entry.tile ? Theme.glassCardHover : Theme.hover)
            : entry.tile ? Theme.glassCard : "transparent"
        border.width: entry.tile ? 1 : 0
        border.color: entry.highlighted ? Theme.glassBorderStrong : Theme.glassBorder
        Behavior on color { ColorAnimation { duration: Theme.durFast } }
        Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
    }

    MouseArea {
        anchors.fill: parent
        enabled: primary.enabled && primary.visible
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            primary.forceActiveFocus(Qt.MouseFocusReason);
            primary.triggerAction();
        }
    }

    Item {
        id: art
        readonly property int inset: entry.tile ? 9 : 5
        visible: entry.showArt
        width: visible ? (entry.tile ? 52 : 42) : 0
        height: width
        x: entry.numbered ? 44 : inset
        anchors.verticalCenter: parent.verticalCenter
        // A small stack, never a second image request. It opens as the
        // pointer touches the playlist, then closes on release.
        Rectangle {
            visible: entry.kind === "playlist"
            anchors.fill: parent
            anchors.margins: 2
            radius: Theme.radiusSm
            color: Theme.borderStrong
            rotation: Theme.motion && entry.highlighted ? 10 : 5
            Behavior on rotation { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
        }
        CoverArt {
            anchors.fill: parent
            masked: true
            radius: entry.artist ? height / 2 : Theme.radiusSm
            title: entry.title
            source: entry.store.internetEnabled === false ? "" : entry.media.artworkUrl || ""
            scale: !Theme.motion ? 1 : primary.gesture.press > 0 ? 0.96 : entry.highlighted ? 1.035 : 1
            rotation: Theme.motion && entry.highlighted && entry.kind === "playlist" ? -3 : 0
            Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
            Behavior on rotation { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic } }
        }
        Rectangle {
            anchors.fill: parent
            visible: !entry.numbered && entry.track && primary.enabled
            opacity: entry.highlighted ? 1 : 0
            color: Qt.rgba(0, 0, 0, 0.58)
            radius: Theme.radiusSm
            Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
        }
    }

    Text {
        width: 40
        anchors.verticalCenter: parent.verticalCenter
        horizontalAlignment: Text.AlignHCenter
        visible: entry.numbered && !(primary.enabled && entry.highlighted)
        text: entry.current ? "" : String(entry.number)
        color: Theme.textSecondary
        font.family: Theme.mono
        font.pixelSize: 12
        AppIcon {
            visible: entry.current
            anchors.centerIn: parent
            width: 16
            height: 16
            name: entry.store.playing ? "eq" : "pause"
            color: Theme.text
        }
    }

    Column {
        x: entry.showArt ? art.x + art.width + 13 : 46
        width: Math.max(0, endInfo.x - x - 9)
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        Text {
            width: parent.width
            text: entry.title
            textFormat: Text.PlainText
            font.family: Theme.font
            font.pixelSize: entry.tile ? 15 : 14
            font.weight: entry.current || entry.tile ? 650 : 550
            color: Theme.text
            elide: Text.ElideRight
        }
        Text {
            width: parent.width
            visible: !!entry.caption
            text: entry.caption
            textFormat: Text.PlainText
            font.family: Theme.font
            font.pixelSize: 12
            color: Theme.textSecondary
            elide: Text.ElideRight
        }
    }

    Row {
        id: endInfo
        anchors.right: parent.right
        anchors.rightMargin: entry.track ? 10 : primary.visible ? 38 : 12
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8
        Rectangle {
            visible: !!entry.badge && (!entry.tile || entry.width >= 300)
            anchors.verticalCenter: parent.verticalCenter
            width: badgeText.implicitWidth + 14
            height: 20
            radius: 10
            color: Theme.navActive
            border.width: 1
            border.color: Theme.navActiveBorder
            Text {
                id: badgeText
                anchors.centerIn: parent
                text: entry.badge
                textFormat: Text.PlainText
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 10
                font.weight: 600
            }
        }
        Text {
            visible: !!entry.duration && (!entry.tile || entry.width >= 265)
            anchors.verticalCenter: parent.verticalCenter
            text: entry.duration
            color: Theme.textSecondary
            font.family: Theme.mono
            font.pixelSize: 12
        }
        Text {
            visible: save.visible && entry.width >= 465 && !!text
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 11
            text: entry.downloadState === "pending" ? qsTr("Descargando…")
                : entry.downloadState === "saved" ? qsTr("Guardada") : ""
        }
        PluginTrackReactionControl {
            objectName: entry.objectName + "-reaction"
            visible: !entry.tile && entry.track && available
            anchors.verticalCenter: parent.verticalCenter
            store: entry.store
            pluginId: entry.sourceId
            remoteId: entry.media.remoteId || ""
            media: entry.media
            onReceivedFocus: entry.receivedFocus()
        }
        PlaylistSaveControl {
            id: saveToList
            objectName: entry.objectName + "-savePlaylist"
            visible: !entry.tile && entry.track && !!entry.media.remoteId
                && entry.store.canSaveRemotePlaylistTrack(entry.sourceId)
            anchors.verticalCenter: parent.verticalCenter
            store: entry.store
            pluginId: entry.sourceId
            media: entry.media
        }
        IconButton {
            id: save
            enabled: entry.downloadState !== "pending"
            visible: !entry.tile && entry.track && !!entry.media.remoteId && entry.capabilities.includes("download")
            objectName: entry.objectName + "-download"
            icon: entry.downloadState === "saved" ? "check" : entry.downloadState === "pending" ? "clock" : "download"
            buttonSize: 30
            iconSize: 16
            anchors.verticalCenter: parent.verticalCenter
            tooltip: entry.downloadState === "saved" ? qsTr("Guardada · Mostrar %1 en carpeta").arg(entry.title)
                : entry.downloadState === "failed" ? qsTr("Reintentar descarga de %1").arg(entry.title)
                : entry.downloadState === "pending" ? qsTr("Descargando %1").arg(entry.title)
                : qsTr("Descargar %1").arg(entry.title)
            onShowGlyphKeyFocusChanged: if (showGlyphKeyFocus) entry.receivedFocus()
            onClicked: entry.download(entry.media)
        }
    }
    IconButton {
        id: primary
        objectName: entry.objectName + "-action"
        visible: entry.canOpen
        enabled: visible && (!entry.track || !entry.busy)
        x: entry.numbered ? (40 - width) / 2 : entry.track ? art.x + (art.width - width) / 2 : parent.width - width - 6
        anchors.verticalCenter: parent.verticalCenter
        buttonSize: 32
        circular: true
        icon: entry.track ? "play" : "chevron-right"
        filledIcon: entry.track
        iconSize: entry.track ? 15 : 14
        baseColor: !entry.numbered && entry.track ? Qt.rgba(1, 1, 1, 1) : Theme.text
        opacity: !enabled ? 0 : entry.highlighted ? 1 : entry.track ? 0 : 0.44
        tooltip: !entry.track ? qsTr("Abrir %1").arg(entry.title)
            : entry.replaceQueueOnPlay && (entry.store.queue?.length || 0) > 0
                ? qsTr("Reproducir y reemplazar cola: %1").arg(entry.title)
                : qsTr("Reproducir ahora: %1").arg(entry.title)
        onShowGlyphKeyFocusChanged: if (showGlyphKeyFocus) entry.receivedFocus()
        onClicked: entry.activated(entry.media, entry.kind, primary)
        Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
    }
}
