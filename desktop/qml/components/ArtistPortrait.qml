pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Shapes
import Ciacco.Desktop

Item {
    id: portrait

    required property var store
    required property string artist
    required property color accent
    property bool hero: false
    property bool sleeve: false
    property bool localPhoto: true
    // Set only by a view holding the exact, corroborated provider profile.
    property string verifiedProviderPhoto: ""
    // The sleeve is a separate illustration, never a substitute imagePath.
    // It can represent a credited guest, not just the owner of a record.
    property string libraryArtwork: ""
    property string libraryArtworkUrl: ""
    // Retain only the already loaded sleeve of a virtualized browser row.
    property bool retainSleeve: false
    readonly property string sleeveSource: localPhoto && artist
        ? (libraryArtworkUrl || fileSource(libraryArtwork)) : ""
    property real lift: 0
    readonly property real corner: Math.round(width * .12)
    readonly property string initial: (artist.trim().charAt(0) || "#").toUpperCase()
    // Artist.artworkId can be a track's album cover. A portrait comes only
    // from the artist cache; opening the index never starts a network lookup.
    function fileSource(path) {
        if (!path) return "";
        const url = String(store.fileUrl(path));
        if (!/^file:\/\/\/(?!\/)/i.test(url)) return "";
        // Native cache paths can contain a literal # or % in the profile name.
        return String(path).startsWith("file:") ? url : encodeURI(url).replace(/#/g, "%23").replace(/\?/g, "%3F");
    }
    readonly property string cachedPhoto: {
        const data = localPhoto && artist && store ? store.artistInfoFor(artist) : null;
        if (!data?.name || data.name.trim().toLowerCase() !== artist.trim().toLowerCase()) return "";
        return fileSource(data?.imagePath);
    }
    readonly property string photo: cachedPhoto
        || (localPhoto && store?.internetEnabled !== false && /^https?:\/\//i.test(verifiedProviderPhoto)
            ? verifiedProviderPhoto : "")
    readonly property bool hasPhoto: picture.item?.ready === true
    readonly property bool hasSleeve: record.item?.loaded === true
    Accessible.description: hasSleeve ? qsTr("Portada de una canción acreditada, no un retrato") : ""
    ToolTip.visible: hasSleeve && width < 72 && sleeveHover.hovered
    ToolTip.text: Accessible.description
    HoverHandler { id: sleeveHover }
    implicitWidth: 42
    implicitHeight: width

    Shape {
        visible: !portrait.hasSleeve && !portrait.hasPhoto
        id: disk
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            fillGradient: LinearGradient {
                x1: disk.width * 0.047; y1: -disk.height * 0.04
                x2: disk.width * 0.953; y2: disk.height * 1.04
                GradientStop {
                    position: 0
                    color: Qt.tint(Theme.ambientColor,
                                   Qt.rgba(portrait.accent.r, portrait.accent.g, portrait.accent.b,
                                           portrait.hero ? 0.34 : 0.24))
                }
                GradientStop { position: 1; color: Theme.ambient2Color }
            }
            PathAngleArc {
                centerX: disk.width / 2; centerY: disk.height / 2
                radiusX: centerX; radiusY: centerY; sweepAngle: 360
            }
        }
    }
    Text {
        objectName: "artistPortraitInitial"
        anchors.centerIn: parent
        visible: portrait.artist.length > 0 && !portrait.hasPhoto && !portrait.hasSleeve
        text: portrait.initial
        textFormat: Text.PlainText
        font.family: "Segoe UI"
        font.pixelSize: portrait.sleeve ? Math.round(portrait.width * .48) : portrait.hero ? 72 : Math.max(17, Math.round(portrait.width * .34))
        font.weight: Font.Bold
        color: Theme.text
    }
    AppIcon {
        anchors.centerIn: parent
        visible: !portrait.artist
        width: portrait.hero ? 56 : 20; height: width
        name: "artists"; strokeWidth: 1.3
    }

    // Give an unphotographed artist a record of their own. Even a single
    // sleeve stays recognisable as an album, including on the software backend.
    Loader {
        id: record
        anchors.fill: parent
        // The artist name and fallback are already interactive; incubate only
        // this decorative sleeve instead of blocking the entire route for it.
        asynchronous: !portrait.hero
        property string loadedSource: ""
        active: !!portrait.sleeveSource && !portrait.hasPhoto
            && (portrait.visible || (portrait.retainSleeve && loadedSource === portrait.sleeveSource))
        onActiveChanged: if (!active) loadedSource = ""
        visible: portrait.hasSleeve
        sourceComponent: Item {
            id: art
            readonly property bool loaded: jacket.status === Image.Ready
            readonly property bool decorative: portrait.width >= 72
            readonly property color pigment: Theme.accentWash(portrait.accent, Theme.text, .25, 1)
            readonly property int key: {
                let value = 0;
                for (const ch of portrait.artist) value = (value * 31 + ch.charCodeAt(0)) % 359;
                return value;
            }
            Rectangle {
                id: vinyl
                visible: art.decorative
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: art.loaded ? parent.width * .74 : parent.width
                height: width; radius: width / 2
                color: "#101014"
                border.color: Theme.accentWash(color, art.pigment, .54, 1)
                rotation: art.key + portrait.lift * 22
                Repeater {
                    model: art.decorative ? 5 : 0
                    Rectangle {
                        required property int index
                        anchors.centerIn: parent
                        width: vinyl.width * (.9 - index * .105)
                        height: width; radius: width / 2
                        color: "transparent"; border.color: art.pigment
                        opacity: index % 2 ? .14 : .32
                    }
                }
                Rectangle {
                    anchors.centerIn: parent
                    width: parent.width * .35; height: width; radius: width / 2
                    color: art.pigment
                    Rectangle {
                        anchors.centerIn: parent
                        width: parent.width * .22; height: width; radius: width / 2
                        color: vinyl.color
                    }
                }
                // Off-axis reflections make the disc turn during a single gesture.
                Repeater {
                    model: art.decorative ? 2 : 0
                    Rectangle {
                        required property int index
                        x: (parent.width - width) / 2
                        y: parent.width * (index ? .71 : .06)
                        width: Math.max(2, parent.width * .025)
                        height: parent.width * .23; radius: width / 2
                        color: "#44ffffff"
                    }
                }
            }
            Image {
                id: jacket
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width * (art.decorative ? .78 : 1); height: width
                asynchronous: true
                fillMode: Image.PreserveAspectCrop
                sourceSize: Qt.size(Theme.rasterPixels(width, Screen.devicePixelRatio, 1.06),
                                    Theme.rasterPixels(height, Screen.devicePixelRatio, 1.06))
                source: portrait.sleeveSource
                onStatusChanged: if (status === Image.Ready) record.loadedSource = portrait.sleeveSource
                visible: art.loaded
                rotation: art.decorative ? -4 - 4 * portrait.lift : 0
                transform: Translate { x: art.decorative ? -3 * portrait.lift : 0 }
                Rectangle {
                    visible: art.decorative
                    anchors.bottom: parent.bottom; width: parent.width
                    height: caption.height + 5
                    color: "#db0c0c10"
                    Text {
                        id: caption
                        anchors.centerIn: parent
                        text: qsTr("Portada").toUpperCase()
                        color: "white"; font.family: Theme.font
                        font.pixelSize: jacket.width < 90 ? 9 : 10
                        font.weight: Font.DemiBold; font.letterSpacing: .9
                    }
                }
            }
        }
    }

    // Only allocate a surface for actual photos. Draw once on load/resize,
    // including on the software renderer where a shader mask is unavailable.
    Loader {
        id: picture
        anchors.fill: parent
        asynchronous: !portrait.hero
        active: !!portrait.photo
        opacity: portrait.hasPhoto ? 1 : 0
        sourceComponent: Canvas {
            id: canvas
            readonly property string path: portrait.photo
            property string requested: ""
            property string paintedUrl: ""
            property size decoded
            readonly property bool ready: paintedUrl === path && !!path
            antialiasing: true
            onPathChanged: {
                if (requested) unloadImage(requested);
                requested = path;
                paintedUrl = "";
                requestPaint();
                if (path) {
                    const size = portrait.hero ? 400 : (portrait.width <= 42 ? 84 : 336);
                    loadImage(path, Qt.size(size, size));
                }
            }
            onImageLoaded: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
                if (!path || !isImageLoaded(path)) return;
                if (paintedUrl !== path) {
                    const pixels = ctx.createImageData(path);
                    decoded = Qt.size(pixels.width, pixels.height);
                }
                const w = decoded.width, h = decoded.height;
                const edge = Math.min(w, h);
                if (edge <= 0) return;
                ctx.beginPath();
                if (portrait.sleeve)
                    ctx.roundedRect(0, 0, width, height, portrait.corner, portrait.corner);
                else
                    ctx.arc(width / 2, height / 2, width / 2, 0, 2 * Math.PI);
                ctx.clip();
                ctx.drawImage(path, (w - edge) / 2, (h - edge) / 2, edge, edge, 0, 0, width, height);
                if (paintedUrl !== path && Theme.motion && portrait.visible) reveal.restart();
                paintedUrl = path;
            }
            NumberAnimation on opacity {
                id: reveal
                running: false
                from: 0; to: 1; duration: 220
                easing.type: Easing.OutQuart
            }
        }
    }
}
