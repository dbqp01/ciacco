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
    property bool allowNameKeyedPluginPhoto: true
    // Opt in only when the library already presents this artist's verified
    // biography or source description. Keep attribution and other liner notes.
    property bool biographyShownAbove: false
    property string verifiedProviderPhoto: ""
    property bool restricted: false
    property var credits: []
    signal inspectCredit(string name)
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
    readonly property int face: compact ? 98 : Math.min(156, Math.round(width * .225))
    // Treat the album wash as a range, not as a black surface. A dark
    // purple accent may be a fine backdrop but would disappear as type.
    readonly property color wash: nowPlaying && Theme.hasAmbientColor
        ? Theme.compositeOn(Theme.npScrimMid, Theme.ambientColor) : Theme.elevated
    readonly property var surfaces: Theme.uniteSurfaces([Theme.elevated, Theme.elevated], [wash, wash])
    readonly property color quiet: Theme.foregroundOn(Theme.accentWash(Theme.text, Theme.bg,
        nowPlaying ? .11 : .19, 1), surfaces, 4.5, Theme.text)
    readonly property color accent: Theme.foregroundOn(Theme.accent, surfaces, 3, Theme.text)
    readonly property bool allowed: !restricted && !!artist && !!store
    readonly property bool offline: store.internetEnabled === false
    readonly property string artistKey: artist.trim().toLowerCase()
    readonly property bool loading: allowed && store.artistInfoLoading?.toLowerCase() === artistKey
    readonly property bool unavailable: allowed && store.artistInfoUnavailable === artistKey
    property bool manualRefresh: false
    onLoadingChanged: if (!loading) manualRefresh = false
    onArtistChanged: manualRefresh = false
    readonly property var record: allowed && visible
        && (!info?.name || info.name.toLowerCase() === artist.toLowerCase()) ? info : null
    readonly property var local: allowed && visible
        ? store.artists?.find(a => a.name.toLowerCase() === artist.toLowerCase()) : null
    readonly property string counts: nowPlaying && local
        ? (local.albumCount === 1 ? qsTr("1 álbum") : qsTr("%1 álbumes").arg(local.albumCount))
            + "   " + (local.trackCount === 1 ? qsTr("1 canción en tu biblioteca")
                                              : qsTr("%1 canciones en tu biblioteca").arg(local.trackCount)) : ""
    readonly property string profile: {
        const url = profileUrl(record?.url);
        return !record?.musicbrainzId || url === "https://musicbrainz.org/artist/" + record.musicbrainzId
            ? url : "";
    }
    readonly property string article: !!profile && profile === "https://musicbrainz.org/artist/" + record?.musicbrainzId
        && /^https:\/\/(es|en)\.wikipedia\.org\/wiki\/[^\s\\]+$/.test(record.biographySource)
        ? record.biographySource : ""
    readonly property string biography: article ? (record.biography || "").trim() : ""
    readonly property string origin: profile ? [({Person: qsTr("Artista"), Group: qsTr("Grupo"),
        Orchestra: qsTr("Orquesta"), Choir: qsTr("Coro")})[record?.artistType], place(record?.origin)]
        .filter(Boolean).join("  ·  ") : ""
    readonly property var discography: local ? store.albumsForArtist(artist) : []
    readonly property var coverAlbum: nowPlaying ? discography.find(a =>
        !!a.albumKey && ((typeof a.artworkId === "string" && !!a.artworkId)
            || (typeof a.artworkUrl === "string" && !!a.artworkUrl))) : null
    readonly property var sleeves: {
        if (!nowPlaying || !discography.length) return [];
        // Newest first, keeping guest appearances separate from own albums.
        const own = [], guest = [];
        const key = artist.toLowerCase();
        for (const album of discography) {
            if (!album.albumKey) continue;
            const featured = album.albumArtists?.length
                && !album.albumArtists.some(name => name.toLowerCase() === key);
            (featured ? guest : own).push(album);
        }
        const byYear = (a, b) => (b.year || 0) - (a.year || 0);
        return own.sort(byYear).concat(guest.sort(byYear));
    }
    readonly property var otherReleases: {
        if (!profile || !record?.releases?.length) return [];
        const seen = new Set(discography.map(a => (a.title || "").trim().toLowerCase()));
        return record.releases.filter(name => {
            const key = name.trim().toLowerCase();
            if (!key || seen.has(key)) return false;
            seen.add(key);
            return true;
        });
    }
    // A shared track credit is evidence of an appearance, not a recommendation.
    // Never infer collaborators from the title, the album or a queue description.
    readonly property var shared: {
        if (!local) return [];
        const key = artist.toLowerCase();
        const counts = new Map();
        for (const track of store.tracks || []) {
            if (track.sessionOnly || !(track.artists?.length > 1)
                || !track.artists.some(name => name.toLowerCase() === key)) continue;
            const unique = new Set(track.artists.map(name => name.toLowerCase()));
            for (const other of unique) {
                if (other && other !== key) counts.set(other, (counts.get(other) || 0) + 1);
            }
        }
        if (!counts.size) return [];
        const results = [];
        for (const entry of store.artists) {
            const count = counts.get(entry.name.toLowerCase());
            if (count) results.push({ name: entry.name, count });
        }
        return results.sort((a, b) => b.count - a.count).slice(0, 6);
    }

    topPadding: nowPlaying ? (compact ? 8 : 18) : 0
    bottomPadding: 18
    spacing: compact ? 15 : 24

    function place(value) {
        // MusicBrainz begin-area may be a town rather than a country. Only
        // translate complete labels; don't rewrite names like New Mexico.
        switch (value) {
        case "Spain": return qsTr("España");
        case "Peru": return qsTr("Perú");
        case "Mexico": return qsTr("México");
        case "Brazil": return qsTr("Brasil");
        case "Dominican Republic": return qsTr("República Dominicana");
        case "United States": return qsTr("Estados Unidos");
        case "United Kingdom": return qsTr("Reino Unido");
        case "Germany": return qsTr("Alemania");
        case "France": return qsTr("Francia");
        case "Italy": return qsTr("Italia");
        case "Canada": return qsTr("Canadá");
        case "Netherlands": return qsTr("Países Bajos");
        case "Ireland": return qsTr("Irlanda");
        case "Sweden": return qsTr("Suecia");
        case "Japan": return qsTr("Japón");
        case "South Korea": return qsTr("Corea del Sur");
        default: return value || "";
        }
    }

    function profileUrl(value) {
        const url = String(value || "");
        return /^https:\/\/musicbrainz\.org\/artist\/[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}\/?$/i.test(url)
            ? url : "";
    }

    function focusSource() {
        (visit.visible ? visit : refresh).forceActiveFocus(Qt.TabFocusReason);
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
        id: touchBtn
        property bool pointerFocus: false
        textCue: false
        padding: 0; horizontalPadding: 0
        focusPolicy: Qt.StrongFocus
        onPressed: pointerFocus = true
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        onVisualFocusChanged: root.reveal(this)
        Accessible.name: text
        function triggerAction() { if (enabled) clicked(); }
        Keys.onReturnPressed: { pointerFocus = false; triggerAction(); }
        Keys.onEnterPressed: { pointerFocus = false; triggerAction(); }
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Space && !touchBtn.pointerFocus && !event.modifiers) event.accepted = true;
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: 9
            color: "transparent"
            border.color: (!touchBtn.pointerFocus && touchBtn.visualFocus) ? Theme.focusRing : "transparent"
        }
    }

    Flow {
        id: switcher
        objectName: "profileCredits"
        width: root.width
        visible: root.nowPlaying && root.allowed && root.credits.length > 1
        spacing: 12
        Copy {
            text: qsTr("En esta canción")
            color: root.quiet
            font.pixelSize: root.compact ? 13 : 15
            height: 32; verticalAlignment: Text.AlignVCenter
        }
        Repeater {
            model: switcher.visible ? root.credits : []
            Touch {
                id: choice
                required property string modelData
                required property int index
                readonly property bool current: text === root.artist
                objectName: "profileCredit-" + index
                text: modelData
                width: Math.min(root.width, Math.max(42, creditName.implicitWidth + 18))
                height: 32
                Accessible.selected: current
                Accessible.name: qsTr("Ver ficha de %1").arg(text)
                onClicked: if (!current) root.inspectCredit(text)
                ToolTip.visible: hovered && creditName.truncated
                ToolTip.text: text
                contentItem: Item {
                    Copy {
                        id: creditName
                        anchors.centerIn: parent
                        width: Math.max(1, parent.width - 6)
                        wrapMode: Text.NoWrap
                        font.pixelSize: root.compact ? 14 : 16
                        font.weight: Font.DemiBold
                        color: choice.current || choice.hovered ? Theme.text : root.quiet
                        horizontalAlignment: Text.AlignHCenter
                        maximumLineCount: 1; elide: Text.ElideRight
                        text: choice.text
                        scale: 1 + .05 * choice.gesture.approach - .06 * choice.gesture.press
                    }
                    Rectangle {
                        width: parent.width - 12; height: 2; radius: 1
                        anchors.bottom: parent.bottom
                        anchors.horizontalCenter: parent.horizontalCenter
                        color: root.accent
                        opacity: choice.current ? 1 : choice.hovered ? .65 : 0
                        scale: choice.current ? 1 : choice.hovered ? .62 : .2
                        Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                        Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                    }
                }
            }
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
            allowNameKeyedPluginPhoto: root.allowNameKeyedPluginPhoto
            verifiedProviderPhoto: root.verifiedProviderPhoto
            libraryArtwork: root.coverAlbum?.artworkId || ""
            libraryArtworkUrl: root.coverAlbum?.artworkUrl || ""
            lift: coverLink.gesture.approach - .5 * coverLink.gesture.press
            store: root.store; artist: root.artist; accent: root.accent
        }
        Touch {
            id: coverLink
            objectName: "profileCoverLink"
            anchors.fill: photo
            visible: photo.visible && photo.hasSleeve && !!root.coverAlbum
            enabled: visible
            text: qsTr("Abrir álbum: %1").arg(root.coverAlbum?.title || "")
            ToolTip.visible: hovered; ToolTip.text: text
            contentItem: Item {}
            onClicked: if (root.coverAlbum) root.store.openAlbum(root.coverAlbum.albumKey)
        }
        Column {
            id: identity
            x: root.nowPlaying && !root.tall ? root.face + (root.compact ? 14 : 23) : 0
            y: !root.nowPlaying ? 0 : root.tall ? root.face + 12 : Math.round((heading.height - height) / 2)
            width: Math.max(1, parent.width - x)
            spacing: root.compact ? 5 : 9

            Copy {
                objectName: "profileOrigin"
                width: identity.width
                visible: !!text
                text: root.origin
                color: root.quiet
                font.pixelSize: root.compact ? 12 : 14
                font.weight: Font.DemiBold
                font.letterSpacing: .7
            }
            Copy {
                objectName: "profileName"
                width: identity.width
                visible: root.nowPlaying
                text: root.artist || qsTr("Artista desconocido")
                font.family: Theme.display
                font.weight: Font.Bold
                font.pixelSize: root.compact ? 25 : 35
                font.letterSpacing: -.8
            }
            Copy {
                width: identity.width
                visible: !!text
                color: root.quiet
                text: root.counts
            }
            Flow {
                width: identity.width
                spacing: 8
                Touch {
                    id: visit
                    objectName: "profileLink"
                    readonly property bool external: !!root.profile && !(root.local && root.nowPlaying)
                    readonly property color surface: hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                    text: external ? qsTr("MusicBrainz") : qsTr("Ver en biblioteca")
                    visible: external || (!!root.local && root.nowPlaying)
                    enabled: visible
                    width: Math.min(identity.width, label.implicitWidth + glyph.width + (root.compact ? 31 : 42))
                    height: refresh.height
                    onClicked: if (external) shell.openExternal(root.profile); else root.choose(root.artist)
                    ToolTip.visible: hovered && external
                    ToolTip.text: qsTr("Abrir en MusicBrainz")
                    background: Rectangle {
                        radius: height / 2
                        color: visit.surface
                        border.color: (!visit.pointerFocus && visit.visualFocus) ? Theme.focusRing : "transparent"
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
                    text: root.offline ? qsTr("Ir a Ajustes") : qsTr("Actualizar")
                    visible: !root.restricted
                    enabled: root.allowed && !root.manualRefresh
                    opacity: enabled ? 1 : .55
                    width: caption.visible ? caption.implicitWidth + 51 : height
                    height: root.compact ? 36 : 42
                    Accessible.name: root.offline ? qsTr("Abrir Ajustes de acceso a Internet")
                                                  : qsTr("Actualizar información del artista")
                    ToolTip.visible: hovered
                    ToolTip.text: Accessible.name
                    onClicked: {
                        if (root.offline) {
                            root.store.openInternetSettings();
                            return;
                        }
                        root.store.loadArtistInfo(root.artist, true);
                        root.manualRefresh = root.loading;
                    }
                    background: Rectangle {
                        radius: height / 2
                        color: refresh.hovered ? Theme.glassCardHover : Theme.glassCard
                        border.color: (!refresh.pointerFocus && refresh.visualFocus) ? Theme.focusRing : Theme.glassBorderStrong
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
                        border.color: (!follow.pointerFocus && follow.visualFocus) ? Theme.focusRing : Theme.glassBorderStrong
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
        width: Math.min(root.width, creditLabel.implicitWidth + 36)
        height: Math.max(28, creditLabel.implicitHeight + 10)
        visible: !!address && !!text
        onClicked: if (address) shell.openExternal(address)
        background: Rectangle {
            radius: height / 2
            color: source.hovered ? Theme.glassCardHover : Theme.glassCard
            border.width: (!source.pointerFocus && source.visualFocus) ? 2 : 1
            border.color: (!source.pointerFocus && source.visualFocus) ? Theme.focusRing : Theme.glassBorder
        }
        contentItem: Item {
            Copy {
                id: creditLabel
                x: 11
                text: source.text
                font.pixelSize: 12
                font.weight: Font.Medium
                anchors.verticalCenter: parent.verticalCenter
                width: Math.max(1, parent.width - 34)
                color: source.hovered ? Theme.text : root.quiet
            }
            AppIcon {
                anchors.right: parent.right
                anchors.rightMargin: 9
                anchors.verticalCenter: parent.verticalCenter
                width: 11; height: width
                name: "external"; gesture: source.gesture
                color: creditLabel.color
            }
        }
    }

    Column {
        width: Math.min(root.width, 680)
        spacing: root.compact ? 8 : 12
        Heading { text: qsTr("Biografía"); visible: !!root.biography && !root.biographyShownAbove }
        Flow {
            visible: !root.biographyShownAbove || !!authority.address
            width: parent.width
            spacing: root.compact ? 8 : 14
            Copy {
                objectName: root.nowPlaying ? "nowArtistBiography" : "artistBiography"
                visible: !root.biographyShownAbove
                width: root.biography ? parent.width : Math.min(parent.width, implicitWidth)
                font.pixelSize: root.biography ? (root.compact ? 14 : 16) : 13
                lineHeight: root.biography ? 1.56 : 1.25
                height: Math.max(25, implicitHeight)
                verticalAlignment: Text.AlignVCenter
                color: root.biography ? Theme.text : root.quiet
                text: root.restricted ? qsTr("Para este plugin, Ciacco no consulta biografías en otros servicios.")
                      : root.biography || (root.loading ? qsTr("Buscando información del artista…")
                        : !root.artist ? qsTr("Esta pista no tiene un artista acreditado.")
                        : root.record || root.unavailable ? qsTr("Sin biografía verificada")
                        : root.offline ? qsTr("Ficha local. Ciacco está sin acceso a Internet.")
                        : root.local ? qsTr("Ficha local · Sin biografía verificada")
                        : qsTr("Pulsa Actualizar para buscar una biografía y un retrato."))
            }
            Credit {
                id: authority
                objectName: "profileAuthority"
                text: qsTr("Abrir MusicBrainz")
                address: !root.biography && !visit.external ? root.profile : ""
            }
        }
        Flow {
            visible: !!root.biography
            width: parent.width; spacing: 8
            Credit { objectName: "artistWiki"; text: "Wikipedia"; address: root.article }
            Credit { text: "CC BY-SA 4.0"; address: "https://creativecommons.org/licenses/by-sa/4.0/" }
            Credit { text: "MusicBrainz"; address: !visit.external ? root.profile : "" }
        }
    }

    component Gallery: Column {
        id: gallery
        required property string title
        required property var entries
        property bool albums: false
        property bool localCredits: false
        property int page: 0
        readonly property int capacity: Math.max(1, Math.min(albums ? 4 : 6, Math.floor((width + 8) / (albums ? 126 : 98))))
        readonly property int columns: !albums && entries.length === 6 && capacity < 6 ? Math.min(3, capacity) : capacity
        readonly property int cell: Math.max(1, Math.floor((width + 8) / columns) - 8)
        readonly property int diameter: albums ? Math.min(165, Math.round(cell * .91))
            : Math.min(root.compact ? 100 : 108, Math.round(cell * .9))
        readonly property int pages: albums ? Math.ceil(entries.length / columns) : 1
        onColumnsChanged: page = 0
        onEntriesChanged: if (page >= pages) page = 0
        Connections {
            target: root
            function onArtistChanged() { gallery.page = 0; }
        }
        visible: entries.length > 0
        width: Math.min(root.width, 800)
        spacing: root.compact ? 10 : 13
        Item {
            width: parent.width
            height: Math.max(titleLabel.implicitHeight, arrows.visible ? 32 : 0)
            Heading {
                id: titleLabel
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - (arrows.visible ? arrows.width + 10 : 0)
                text: gallery.title
            }
            Row {
                id: arrows
                visible: gallery.pages > 1
                anchors.right: parent.right
                spacing: 4
                IconButton {
                    objectName: gallery.objectName + "Previous"
                    tooltip: qsTr("Álbumes anteriores")
                    icon: "chevron-left"; buttonSize: 32; iconSize: 15
                    baseColor: root.quiet
                    enabled: gallery.page > 0
                    onClicked: if (enabled) gallery.page--
                    onVisualFocusChanged: root.reveal(this)
                }
                Copy {
                    anchors.verticalCenter: parent.verticalCenter
                    text: (gallery.page + 1) + " / " + gallery.pages
                    font.pixelSize: 13; color: root.quiet
                }
                IconButton {
                    objectName: gallery.objectName + "Next"
                    tooltip: qsTr("Álbumes siguientes")
                    icon: "chevron-right"; buttonSize: 32; iconSize: 15
                    baseColor: root.quiet
                    enabled: gallery.page + 1 < gallery.pages
                    onClicked: if (enabled) gallery.page++
                    onVisualFocusChanged: root.reveal(this)
                }
            }
        }
        Grid {
            columns: gallery.columns
            columnSpacing: 8; rowSpacing: 12
            Repeater {
                model: gallery.albums ? gallery.entries.slice(gallery.page * gallery.columns,
                        (gallery.page + 1) * gallery.columns) : gallery.entries
                Touch {
                    id: card
                    required property var modelData
                    required property int index
                    readonly property bool deezer: /^https:\/\/www\.deezer\.com\/artist\/[1-9]\d*$/.test(modelData.url)
                    readonly property string url: deezer ? modelData.url : root.profileUrl(modelData.url)
                    // Never join an external ID to a portrait by name alone.
                    readonly property bool confirmed: !!url && !deezer
                        && url === root.profileUrl(root.store.artistInfoFor(text)?.url)
                    readonly property bool local: !gallery.albums && (!modelData.url || confirmed)
                        && root.store.hasArtist(text)
                    readonly property string detail: gallery.albums
                        ? (modelData.year > 0 ? String(modelData.year) : "")
                        : !gallery.localCredits ? "" : modelData.count === 1 ? qsTr("1 canción")
                            : qsTr("%1 canciones").arg(modelData.count)
                    objectName: gallery.objectName + "-" + index
                    width: gallery.cell
                    height: gallery.diameter + (detail ? 65 : 48) - (gallery.albums && root.compact ? 12 : 0)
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
                                localPhoto: visible && (card.local || card.confirmed)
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
                                    source: typeof root.store.coverUrlForTrack === "function"
                                        ? root.store.coverUrlForTrack(card.modelData)
                                        : photo.fileSource(card.modelData.artworkId)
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
                            maximumLineCount: gallery.albums && root.compact ? 1 : 2
                            elide: Text.ElideRight
                        }
                        Copy {
                            width: parent.width
                            visible: !!text
                            y: nameLabel.y + nameLabel.height + 2
                            text: card.detail
                            color: root.quiet
                            font.pixelSize: 13
                            horizontalAlignment: Text.AlignHCenter
                        }
                    }
                }
            }
        }
    }

    Gallery {
        objectName: "profileSimilar"
        title: qsTr("Artistas similares")
        entries: root.record?.similarArtists || []
    }
    Gallery {
        objectName: "profileAlbums"
        title: qsTr("En tu biblioteca")
        albums: true
        entries: root.sleeves
    }
    Gallery {
        objectName: "profileShared"
        title: qsTr("Canciones compartidas")
        localCredits: true
        entries: root.shared
    }
    Gallery {
        objectName: "profileCollaborators"
        title: qsTr("Colaboraciones")
        entries: root.record?.collaborators || []
    }

    Column {
        width: Math.min(root.width, 720)
        spacing: 12
        visible: !!(aliases.text || root.otherReleases.length || attribution.available)
        Heading {
            visible: root.otherReleases.length > 0
            text: qsTr("Otros álbumes en MusicBrainz")
            width: parent.width
        }
        Flow {
            id: otherReleasesFlow
            visible: root.otherReleases.length > 0
            width: parent.width
            spacing: 8
            Repeater {
                model: root.otherReleases
                Rectangle {
                    id: releaseChip
                    required property string modelData
                    width: Math.min(otherReleasesFlow.width, releaseTag.implicitWidth + 22)
                    height: releaseTag.implicitHeight + 12
                    radius: Theme.radiusSm
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder
                    Copy {
                        id: releaseTag
                        anchors.centerIn: parent
                        width: Math.min(implicitWidth, Math.max(1, otherReleasesFlow.width - 22))
                        text: releaseChip.modelData
                        font.pixelSize: root.compact ? 13 : 14
                        font.weight: Font.Medium
                        maximumLineCount: 1
                        elide: Text.ElideRight
                    }
                }
            }
        }
        Copy {
            id: aliases
            width: parent.width; visible: !!text; color: root.quiet
            font.pixelSize: 13
            text: root.profile && root.record?.aliases?.length ? qsTr("Otros nombres: %1").arg(root.record.aliases.join(", ")) : ""
        }
        Flow {
            id: attribution
            width: parent.width; spacing: 8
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
