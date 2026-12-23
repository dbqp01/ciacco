import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    property var store
    property var album
    property real cardWidth: 150
    property bool rounded: false
    property bool openOnClick: false
    property int badgeIndex: 0
    // Only the collection browser uses the 4.6 sleeve treatment.
    property bool albumBrowser: false
    property string credit: album ? (album.artists || []).join(", ") : ""
    readonly property bool blankSleeve: albumBrowser && !album?.artworkId && !album?.artworkUrl
    readonly property string coverSource: {
        if (!album) return "";
        if (store && typeof store.coverUrlForTrack === "function")
            return store.coverUrlForTrack(album);
        return store && album.artworkId ? store.fileUrl(album.artworkId)
            : (album.artworkUrl || "");
    }

    signal activated()

    property bool pointerFocus: false
    readonly property bool showKeyFocus: activeFocus && !pointerFocus
    readonly property string sourceBadge: album?.local === false ? (album?.source?.name || album?._providerLabel || "") : ""
    width: cardWidth
    height: cardWidth + (albumBrowser ? 54 : 58)
    activeFocusOnTab: true
    onActiveFocusChanged: if (!activeFocus) pointerFocus = false
    // A pooled card keeps its transient focus unless the list retires it.
    function clearPooledFocus() {
        focus = false;
        pointerFocus = false;
        playButton.focus = false;
    }
    ButtonGesture {
        id: sleeve
        hovered: hover.hovered
        held: pointer.pressed
    }
    Accessible.role: Accessible.Button
    Accessible.name: album ? (album.title + " — " + credit) : ""
    Accessible.onPressAction: activate()

    function playAlbum() {
        if (store && album) {
            if (album.local === false && album.source?.id
                    && typeof store.openPluginHomeDetail === "function") {
                store.openPluginHomeDetail(album.source.id, album);
                return;
            }
            store.playAlbum(album);
        }
    }

    function activate() {
        sleeve.activate();
        if (openOnClick) {
            root.activated();
        } else {
            playAlbum();
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -8
        radius: Theme.radiusLg
        color: hover.hovered ? Theme.glassCardHover : "transparent"
        border.width: 1
        border.color: hover.hovered ? Theme.glassBorder : "transparent"

        Behavior on color {
            ColorAnimation { duration: Theme.durFast }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.durFast }
        }
    }

    CoverArt {
        id: cover
        objectName: "albumCoverSurface"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: width
        title: album ? album.title : ""
        source: root.coverSource
        visible: !root.blankSleeve
        radius: Theme.coverRadius
        masked: root.rounded
        directMask: root.albumBrowser
        scale: 1 + .018 * sleeve.approach - .035 * sleeve.press
        transform: Translate {
            y: Theme.motion && hover.hovered ? -4 : 0
            Behavior on y { NumberAnimation { duration: Theme.motion ? 240 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
        }

        // Only a collection card instantiates the one-pass sampler. It inherits
        // the sleeve's complete hover transform and sits below the rim and badges.
        Loader {
            anchors.fill: parent
            active: cover.directMask && cover.useMask
            sourceComponent: CroppedCoverTexture { source: cover.paletteImage as Image; radius: cover.radius }
        }

        // Subtle rim so dark sleeves on dark backgrounds and light sleeves on light backgrounds stay crisp.
        Rectangle {
            anchors.fill: parent
            radius: Theme.coverRadius
            color: "transparent"
            border.width: 1
            border.color: Theme.glassBorder
        }

        // Optional editorial italic numeral badge (01, 02, ...)
        Rectangle {
            visible: root.badgeIndex > 0
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.margins: 8
            width: 24
            height: 20
            radius: 6
            color: Qt.rgba(0, 0, 0, 0.56)
            border.width: 1
            border.color: Qt.rgba(1, 1, 1, 0.14)

            Text {
                anchors.centerIn: parent
                text: String(root.badgeIndex).padStart(2, "0")
                color: Qt.rgba(1, 1, 1, 0.96)
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 11
            }
        }
    }

    Rectangle {
        anchors.fill: cover
        visible: root.blankSleeve
        radius: Theme.coverRadius
        color: Theme.coverBg
        border.width: 1
        border.color: Theme.glassBorder
        transform: Translate {
            y: Theme.motion && hover.hovered ? -4 : 0
            Behavior on y { NumberAnimation { duration: Theme.motion ? 240 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
        }
        // The software Shape renderer paints the scaled glyph past the grid
        // clip, so use CoverArt's Shape-free placeholder there instead.
        CoverArt {
            anchors.fill: parent
            visible: GraphicsInfo.api === GraphicsInfo.Software
            source: ""
            title: root.album ? (root.album.title || "") : ""
            radius: Theme.coverRadius
        }
        AppIcon {
            anchors.centerIn: parent
            visible: GraphicsInfo.api !== GraphicsInfo.Software
            name: "album"
            gesture: sleeve
            width: 32
            height: 32
            strokeWidth: 1.35
            color: Theme.muted
        }
    }

    // Quiet origin pill for unified remote plugin albums, including offline/blank sleeves.
    Rectangle {
        objectName: "albumSourceBadge"
        visible: root.sourceBadge.length > 0 && root.badgeIndex === 0
        anchors.left: cover.left
        anchors.top: cover.top
        anchors.margins: 8
        width: Math.min(Math.max(0, cover.width - 16), sourceBadgeText.implicitWidth + 12)
        height: 19
        radius: 6
        color: Qt.rgba(0, 0, 0, 0.58)
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.14)
        transform: Translate {
            y: Theme.motion && hover.hovered ? -4 : 0
            Behavior on y { NumberAnimation { duration: Theme.motion ? 240 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
        }
        Text {
            id: sourceBadgeText
            anchors.centerIn: parent
            width: Math.min(implicitWidth, Math.max(0, parent.width - 10))
            text: root.sourceBadge
            textFormat: Text.PlainText
            color: "#f4f4f6"
            font.family: Theme.font
            font.pixelSize: 10
            font.weight: 600
            elide: Text.ElideRight
        }
    }

    Rectangle {
        id: playingBadge
        objectName: "albumPlaying"
        visible: root.albumBrowser && !!root.album && root.store?.currentTrack?.albumKey === root.album.albumKey
        readonly property bool barLive: visible && root.visible && !!root.store?.playing
                                        && Theme.motion && !(root.store?.settings?.liteMode ?? false)
        x: 8; y: 8
        width: 32; height: 22
        radius: 5
        color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.8)
        border.color: Theme.borderStrong
        Row {
            anchors.centerIn: parent
            height: 12
            spacing: 2
            Repeater {
                model: playingBadge.visible ? 3 : 0
                Rectangle {
                    id: eqBar
                    required property int index
                    anchors.bottom: parent.bottom
                    width: 3
                    height: 12
                    radius: 1.5
                    color: playingBadge.barLive ? Theme.vividAccent(Theme.accent, Theme.dark) : Theme.muted
                    readonly property real band: {
                        if (!playingBadge.barLive) return 0.25;
                        const m = root.store?.meters;
                        if (!m) return 0.25;
                        const raw = index === 0 ? m.low : index === 1 ? m.mid : m.high;
                        return Number.isFinite(raw) ? Math.max(0.22, Math.min(1.0, raw)) : 0.25;
                    }
                    transform: Scale {
                        origin.x: eqBar.width / 2
                        origin.y: eqBar.height
                        yScale: eqBar.band
                        Behavior on yScale {
                            enabled: playingBadge.barLive
                            NumberAnimation { duration: Theme.durPress; easing.type: Easing.OutQuad }
                        }
                    }
                }
            }
        }
    }

    Text {
        id: titleText
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: cover.bottom
        anchors.topMargin: 10
        text: root.albumBrowser ? (album?.title || qsTr("Álbum desconocido")) : (album ? album.title : "")
        textFormat: root.albumBrowser ? Text.PlainText : Text.AutoText
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: 14
        font.weight: 650
        elide: Text.ElideRight
    }

    Text {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: titleText.bottom
        anchors.topMargin: 3
        text: root.credit
        textFormat: root.albumBrowser ? Text.PlainText : Text.AutoText
        color: Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 12
        elide: Text.ElideRight
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -6
        radius: Theme.radiusMd
        color: "transparent"
        border.width: 1
        border.color: Theme.accentRing
        visible: root.showKeyFocus
    }

    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }

    MouseArea {
        id: pointer
        anchors.fill: parent
        onPressed: root.pointerFocus = true
        onClicked: {
            root.pointerFocus = true;
            root.activate();
        }
        // A play-only card already played on the first click.
        onDoubleClicked: if (root.openOnClick) root.playAlbum()
    }

    // Keep Play above the card's hit area. Selecting a sleeve must not
    // restart playback; playing from the button must not change selection.
    GestureButton {
        id: playButton
        textCue: false
        objectName: "albumPlay"
        anchors.right: cover.right
        anchors.bottom: cover.bottom
        anchors.margins: 8
        width: 38
        height: 38
        padding: 11
        horizontalPadding: 11
        focusPolicy: Qt.StrongFocus
        hoverEnabled: true
        enabled: !!root.album && !!root.store
        property bool pointerFocus: false
        readonly property bool showKeyFocus: visualFocus && !pointerFocus
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        PointHandler { onActiveChanged: if (active) playButton.pointerFocus = true }
        Keys.onPressed: event => { pointerFocus = false; event.accepted = false; }
        Accessible.name: qsTr("Reproducir %1").arg(root.album?.title || qsTr("Álbum desconocido"))
        readonly property bool revealed: hover.hovered || hovered || root.showKeyFocus || showKeyFocus
        readonly property color fillAccent: Theme.vividAccent(Theme.accent, Theme.dark)
        opacity: revealed ? 1 : 0
        // Animate paint only; the play target stays 38 px even on the first frame.
        property real visualScale: !Theme.motion ? 1 : down ? 0.92 : hovered ? 1.08 : revealed ? 1 : 0.84
        transform: Translate {
            y: !Theme.motion ? 0 : playButton.revealed ? (hover.hovered ? -3 : 0) : 6
            Behavior on y { NumberAnimation { duration: Theme.motion ? 240 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.5 } }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.motion ? 160 : 0 } }
        Behavior on visualScale { NumberAnimation { duration: Theme.motion ? 240 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.5 } }
        background: Rectangle {
            scale: playButton.visualScale
            radius: width / 2
            color: playButton.fillAccent
            border.width: playButton.showKeyFocus ? 2 : 1
            border.color: playButton.showKeyFocus ? Theme.readableInk(playButton.fillAccent) : Theme.glassHighlightSoft
        }
        contentItem: AppIcon {
            scale: playButton.visualScale
            name: "play"
            gesture: playButton.gesture
            filled: true
            color: Theme.readableInk(playButton.fillAccent)
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        onClicked: root.playAlbum()
    }

    Keys.onShortcutOverride: function (event) {
        if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier && !root.pointerFocus) event.accepted = true;
    }
    Keys.onPressed: function (event) {
        root.pointerFocus = false;
        if (root.activeFocus && (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) {
            root.activate();
            event.accepted = true;
        }
    }
}
