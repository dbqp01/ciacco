pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// One set of liner notes, whether opened from the stage or below the discography.
// A session-only credit is never joined to the local library, photos or providers.
Column {
    id: root
    required property var store
    required property Flickable viewport
    required property string artist
    required property var info
    property bool nowPlaying: false
    property bool restricted: false
    signal choose(string name)

    // Optional host-owned action, never a plugin Component, URL or callback.
    // The app supplies a fresh snapshot for this credit only after it verifies
    // capability, session and account. "manage" opens a review, not an unsubscribe.
    // Only an updated snapshot from the host can confirm a subscription.
    property var sourceAction: null
    signal membershipRequested(string providerId, string artistId, string intent)
    readonly property var membership: {
        const a = sourceAction;
        if (!nowPlaying || !visible || !allowed || a?.capability !== "artist.subscribe"
            || a.available !== true || a.artist !== artist || !a.trackKey
            || a.trackKey !== store.playbackInteractionKey
            || typeof a.providerId !== "string" || !a.providerId.trim()
            || typeof a.artistId !== "string" || !a.artistId.trim()
            || typeof a.subscribed !== "boolean" || typeof a.busy !== "boolean") return null;
        return a;
    }

    readonly property bool compact: width < 520
    readonly property bool tall: width < 338
    readonly property int face: compact ? 96 : Math.min(148, Math.round(width * .19))
    readonly property color quiet: Theme.accentWash(Theme.text, Theme.bg, .19, 1)
    readonly property color accent: Theme.foregroundOn(Theme.accent, [Theme.elevated, Theme.elevated], 3, Theme.text)
    readonly property bool allowed: !restricted && !!artist && !!store
    readonly property bool loading: allowed && store.artistInfoLoading?.toLowerCase() === artist.toLowerCase()
    property bool manualRefresh: false
    onLoadingChanged: if (!loading) manualRefresh = false
    onArtistChanged: manualRefresh = false
    readonly property var record: allowed && visible ? info : null
    readonly property var local: allowed && visible && nowPlaying
        ? store.artists.find(a => a.name.toLowerCase() === artist.toLowerCase()) : null
    readonly property string counts: local
        ? (local.albumCount === 1 ? qsTr("1 álbum") : qsTr("%1 álbumes").arg(local.albumCount))
            + "   " + (local.trackCount === 1 ? qsTr("1 canción en tu biblioteca")
                                              : qsTr("%1 canciones en tu biblioteca").arg(local.trackCount)) : ""
    readonly property string profile: profileUrl(record?.url)
    readonly property string article: !!profile && profile === "https://musicbrainz.org/artist/" + record?.musicbrainzId
        && /^https:\/\/(es|en)\.wikipedia\.org\/wiki\/[^\s\\]+$/.test(record.biographySource)
        ? record.biographySource : ""
    readonly property string biography: article ? (record.biography || "").trim() : ""
    readonly property string origin: [({Person: qsTr("Artista"), Group: qsTr("Grupo"),
        Orchestra: qsTr("Orquesta"), Choir: qsTr("Coro")})[record?.artistType], record?.origin]
        .filter(Boolean).join("  ·  ")
    readonly property var sleeves: local && !biography ? store.albumsForArtist(artist).slice(0, 3) : []

    topPadding: nowPlaying ? (compact ? 8 : 18) : 0
    bottomPadding: 18
    spacing: compact ? 20 : 32

    function profileUrl(value) {
        const url = String(value || "");
        return /^https:\/\/musicbrainz\.org\/artist\/[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}\/?$/i.test(url)
            ? url : "";
    }

    function reveal(item) {
        if (!item.visualFocus || !visible) return;
        const top = item.mapToItem(viewport, 0, 0).y;
        const bottom = top + item.height;
        const offset = top < 4 ? top - 4 : Math.max(0, bottom + 4 - viewport.height);
        if (offset) viewport.contentY = Math.max(viewport.originY,
            Math.min(viewport.contentY + offset, viewport.originY + viewport.contentHeight - viewport.height));
    }

    component Copy: Text {
        font.family: Theme.font
        font.pixelSize: root.compact ? 14 : 17
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: Theme.text
    }
    component Heading: Copy {
        font.family: Theme.display
        font.pixelSize: root.compact ? 17 : 20
        font.weight: Font.Bold
        font.letterSpacing: -.35
    }
    component Touch: GestureButton {
        textCue: false
        padding: 0; horizontalPadding: 0
        focusPolicy: Qt.StrongFocus
        onVisualFocusChanged: root.reveal(this)
        Accessible.name: text
        function triggerAction() { if (enabled) clicked(); }
        Keys.onReturnPressed: triggerAction()
        Keys.onEnterPressed: triggerAction()
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !event.modifiers) event.accepted = true;
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: 9
            color: "transparent"
            border.color: parent.visualFocus ? Theme.focusRing : "transparent"
        }
    }

    Item {
        id: heading
        width: root.width
        height: photo.visible ? (root.tall ? photo.height + 12 + identity.height
                                           : Math.max(photo.height, identity.height)) : identity.height

        ArtistPortrait {
            id: photo
            objectName: "profilePortrait"
            visible: root.nowPlaying
            width: root.face; height: width
            hero: true; sleeve: true
            localPhoto: root.allowed && visible
            store: root.store; artist: root.artist; accent: root.accent
        }
        Column {
            id: identity
            x: root.nowPlaying && !root.tall ? root.face + (root.compact ? 14 : 23) : 0
            y: !root.nowPlaying ? 0 : root.tall ? root.face + 12 : Math.round((heading.height - height) / 2)
            width: Math.max(1, parent.width - x)
            spacing: root.compact ? 5 : 9

            Copy {
                objectName: "profileName"
                width: identity.width
                visible: root.nowPlaying
                text: root.artist || qsTr("Artista desconocido")
                font.family: Theme.display
                font.weight: Font.Bold
                font.pixelSize: root.compact ? 23 : 32
                font.letterSpacing: -.8
            }
            Copy {
                width: identity.width
                visible: !!text
                color: root.quiet
                text: root.counts || root.origin
            }
            Flow {
                width: identity.width
                spacing: 8
                Touch {
                    id: visit
                    objectName: "profileLink"
                    readonly property bool external: !!root.profile
                    readonly property color surface: hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                    text: external ? qsTr("Perfil del artista") : qsTr("Ver en biblioteca")
                    visible: external || !!root.local
                    enabled: visible
                    width: Math.min(identity.width, label.implicitWidth + glyph.width + (root.compact ? 31 : 42))
                    height: refresh.height
                    onClicked: if (external) shell.openExternal(root.profile); else root.choose(root.artist)
                    ToolTip.visible: hovered && external
                    ToolTip.text: qsTr("Abrir en MusicBrainz")
                    background: Rectangle {
                        radius: height / 2
                        color: visit.surface
                        border.color: visit.visualFocus ? Theme.focusRing : "transparent"
                        border.width: 2
                    }
                    contentItem: Item {
                        scale: 1 - .04 * visit.gesture.press
                        Row {
                            anchors.centerIn: parent
                            spacing: 7
                            Copy {
                                id: label
                                wrapMode: Text.NoWrap
                                text: visit.text
                                color: Theme.readableInk(visit.surface)
                                font.pixelSize: root.compact ? 13 : 15
                                font.weight: Font.DemiBold
                                maximumLineCount: 1; elide: Text.ElideRight
                            }
                            AppIcon {
                                id: glyph
                                anchors.verticalCenter: parent.verticalCenter
                                width: 14; height: width
                                name: visit.external ? "external" : "artists"
                                gesture: visit.gesture; color: label.color
                            }
                        }
                    }
                }
                Touch {
                    id: refresh
                    objectName: root.nowPlaying ? "nowArtistRefresh" : "artistRefresh"
                    text: qsTr("Actualizar")
                    visible: !root.restricted
                    enabled: root.allowed && !root.manualRefresh
                    opacity: enabled ? 1 : .55
                    width: caption.visible ? caption.implicitWidth + 51 : height
                    height: root.compact ? 36 : 42
                    Accessible.name: qsTr("Actualizar información del artista")
                    ToolTip.visible: hovered
                    ToolTip.text: Accessible.name
                    onClicked: {
                        root.store.loadArtistInfo(root.artist, true);
                        root.manualRefresh = root.loading;
                    }
                    background: Rectangle {
                        radius: height / 2
                        color: refresh.hovered ? Theme.glassCardHover : Theme.glassCard
                        border.color: refresh.visualFocus ? Theme.focusRing : Theme.glassBorderStrong
                    }
                    contentItem: Item {
                        Row {
                            anchors.centerIn: parent
                            spacing: 7
                            AppIcon {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 16; height: width
                                name: "refresh"; color: Theme.text; gesture: refresh.gesture
                                RotationAnimator on rotation {
                                    running: root.visible && root.loading && Theme.motion
                                    loops: Animation.Infinite
                                    from: 0; to: 360; duration: 1250
                                }
                            }
                            Copy {
                                id: caption
                                visible: !visit.visible
                                text: root.loading ? qsTr("Buscando…") : refresh.text
                                font.pixelSize: 13
                            }
                        }
                    }
                }
                Touch {
                    id: follow
                    objectName: "profileMembership"
                    visible: !!root.membership
                    enabled: !!root.membership && !root.membership.busy
                    text: root.membership?.busy ? qsTr("Actualizando…")
                        : root.membership?.subscribed ? qsTr("Suscrito") : qsTr("Suscribirme")
                    Accessible.name: qsTr("%1 en %2").arg(text).arg(root.membership?.providerId || "")
                    width: followLabel.implicitWidth + 28
                    height: refresh.height
                    background: Rectangle {
                        radius: height / 2
                        color: follow.hovered ? Theme.glassCardHover : Theme.glassCard
                        border.color: follow.visualFocus ? Theme.focusRing : Theme.glassBorderStrong
                    }
                    contentItem: Copy {
                        id: followLabel
                        text: follow.text
                        wrapMode: Text.NoWrap
                        font.pixelSize: root.compact ? 13 : 15
                        font.weight: Font.DemiBold
                        color: follow.enabled ? Theme.text : root.quiet
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        scale: 1 + .04 * follow.gesture.approach - .06 * follow.gesture.press
                    }
                    onClicked: {
                        const a = root.membership;
                        if (a && !a.busy) root.membershipRequested(a.providerId, a.artistId,
                            a.subscribed ? "manage" : "subscribe");
                    }
                }
            }
        }
    }

    component Credit: Touch {
        id: source
        required property string address
        width: Math.min(root.width, label.implicitWidth)
        height: Math.max(25, label.implicitHeight)
        visible: !!address && !!text
        onClicked: if (address) shell.openExternal(address)
        contentItem: Copy {
            id: label
            text: source.text
            font.pixelSize: 13
            font.underline: source.hovered
            verticalAlignment: Text.AlignVCenter
            color: source.hovered ? Theme.text : root.quiet
        }
    }

    Column {
        width: Math.min(root.width, 660)
        spacing: root.compact ? 6 : 10
        Heading { text: qsTr("Biografía"); visible: !!root.biography }
        Copy {
            objectName: root.nowPlaying ? "nowArtistBiography" : "artistBiography"
            width: parent.width
            lineHeight: 1.43
            color: root.biography ? Theme.text : root.quiet
            text: root.restricted ? qsTr("Para esta fuente, Ciacco no consulta biografías en otros servicios.")
                  : root.biography || (root.loading ? qsTr("Buscando información del artista…")
                    : !root.artist ? qsTr("Esta pista no tiene un artista acreditado.")
                    : root.record ? qsTr("Aún no hay una biografía verificada.")
                    : qsTr("Pulsa Actualizar para buscar una biografía y un retrato."))
        }
        Flow {
            visible: !!root.biography
            width: parent.width; spacing: 12
            Credit { objectName: "artistWiki"; text: "Wikipedia"; address: root.article }
            Credit { text: "CC BY-SA 4.0"; address: "https://creativecommons.org/licenses/by-sa/4.0/" }
        }
    }

    component Gallery: Column {
        id: gallery
        required property string title
        required property var entries
        property bool albums: false
        readonly property int capacity: Math.max(1, Math.min(albums ? 3 : 6, Math.floor((width + 8) / (albums ? 108 : 98))))
        readonly property int columns: entries.length === 6 && capacity < 6 ? Math.min(3, capacity) : capacity
        readonly property int cell: Math.max(1, Math.floor((width + 8) / columns) - 8)
        readonly property int diameter: albums ? Math.min(140, Math.round(cell * .81))
            : Math.min(root.compact ? 100 : 108, Math.round(cell * .9))
        visible: entries.length > 0
        width: Math.min(root.width, albums ? 500 : 800)
        spacing: root.compact ? 12 : 18
        Heading { text: gallery.title }
        Grid {
            columns: gallery.columns
            columnSpacing: 8; rowSpacing: 12
            Repeater {
                model: gallery.entries
                Touch {
                    id: card
                    required property var modelData
                    required property int index
                    readonly property bool deezer: /^https:\/\/www\.deezer\.com\/artist\/[1-9]\d*$/.test(modelData.url)
                    readonly property string url: deezer ? modelData.url : root.profileUrl(modelData.url)
                    readonly property bool local: !gallery.albums && root.store.hasArtist(text)
                    objectName: gallery.objectName + "-" + index
                    width: gallery.cell; height: gallery.diameter + 45
                    text: gallery.albums ? modelData.title || qsTr("Álbum") : modelData.name || ""
                    enabled: gallery.albums || local || !!url
                    onClicked: {
                        if (gallery.albums) root.store.openAlbum(modelData.albumKey);
                        else if (local) root.choose(text);
                        else if (url) shell.openExternal(url);
                    }
                    ToolTip.visible: hovered && (nameLabel.truncated || (!local && !!url))
                    ToolTip.text: local || !url ? text : qsTr("%1 en %2").arg(text).arg(deezer ? "Deezer" : "MusicBrainz")
                    contentItem: Item {
                        Item {
                            width: gallery.diameter; height: width
                            anchors.horizontalCenter: parent.horizontalCenter
                            // A loose groove slips off the disc, then falls back into place.
                            readonly property real lift: card.gesture.approach - .6 * card.gesture.press
                            y: -4 * lift
                            scale: 1 + .035 * lift
                            Rectangle {
                                anchors.fill: parent
                                anchors.margins: -2
                                radius: width / 2
                                visible: !gallery.albums && card.enabled
                                transform: Translate { y: card.gesture.approach * 5 }
                                color: "transparent"
                                border.color: root.accent
                                opacity: card.hovered || card.visualFocus ? .65 : 0
                                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                            }
                            ArtistPortrait {
                                visible: !gallery.albums
                                anchors.fill: parent
                                store: root.store; artist: card.text
                                localPhoto: visible
                                // A distinct tint for uncached guests, without starting a network request.
                                accent: {
                                    let hue = 0;
                                    for (const ch of card.text) hue = (hue * 31 + ch.charCodeAt(0)) % 360;
                                    return Qt.hsla(hue / 360, .68, Theme.dark ? .56 : .43, 1);
                                }
                            }
                            Loader {
                                anchors.fill: parent
                                active: gallery.albums
                                sourceComponent: CoverArt {
                                    title: card.text
                                    source: {
                                        const url = String(root.store.fileUrl(card.modelData.artworkId));
                                        return /^file:\/\/\/(?!\/)/i.test(url) ? url : "";
                                    }
                                    radius: 8; masked: true
                                }
                            }
                        }
                        Copy {
                            id: nameLabel
                            y: gallery.diameter + 9
                            width: parent.width
                            text: card.text
                            font.weight: Font.DemiBold
                            font.pixelSize: root.compact ? 13 : 14
                            horizontalAlignment: Text.AlignHCenter
                            maximumLineCount: 2; elide: Text.ElideRight
                        }
                    }
                }
            }
        }
    }

    Gallery {
        objectName: "profileAlbums"
        title: qsTr("En tu biblioteca")
        albums: true
        entries: root.sleeves
    }
    Gallery {
        objectName: "profileSimilar"
        title: qsTr("Artistas similares")
        entries: root.record?.similarArtists || []
    }
    Gallery {
        objectName: "profileCollaborators"
        title: qsTr("Colaboraciones")
        entries: root.record?.collaborators || []
    }

    Column {
        width: Math.min(root.width, 660)
        spacing: 7
        visible: !!(origin.text || aliases.text || releases.text || credits.available)
        Copy {
            id: origin
            width: parent.width; visible: !!text; color: root.quiet
            text: root.counts ? root.origin : ""
        }
        Copy {
            id: aliases
            width: parent.width; visible: !!text; color: root.quiet
            text: root.record?.aliases?.length ? qsTr("Otros nombres: %1").arg(root.record.aliases.join(", ")) : ""
        }
        Copy {
            id: releases
            width: parent.width; visible: !!text; color: root.quiet
            text: root.record?.releases?.length ? qsTr("Lanzamientos: %1").arg(root.record.releases.join(", ")) : ""
        }
        Flow {
            id: credits
            width: parent.width; spacing: 12
            readonly property bool available: /^https:\/\/commons\.wikimedia\.org\/wiki\/[^\s\\]+$/.test(root.record?.imageSource)
            visible: available
            Credit {
                text: qsTr("Foto: %1").arg(root.record?.imageCredit || "Wikimedia Commons")
                address: root.record?.imageSource || ""
            }
            Credit {
                text: root.record?.imageLicense || ""
                address: /^https:\/\/creativecommons\.org\/(licenses|publicdomain)\/[^\s\\]+$/.test(root.record?.imageLicenseUrl)
                        ? root.record.imageLicenseUrl : ""
            }
        }
    }
}
