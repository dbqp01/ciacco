pragma ComponentBehavior: Bound
import QtQuick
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
    readonly property real corner: Math.round(width * .12)
    readonly property string initial: (artist.trim().charAt(0) || "#").toUpperCase()
    // Artist.artworkId can be a track's album cover. A portrait comes only
    // from the artist cache; opening the index never starts a network lookup.
    readonly property string photo: {
        const path = localPhoto && artist && store ? store.artistInfoFor(artist)?.imagePath : "";
        if (!path) return "";
        const url = String(store.fileUrl(path));
        if (!/^file:\/\/\/(?!\/)/i.test(url)) return "";
        // Native cache paths can contain a literal # or % in the profile name.
        return String(path).startsWith("file:") ? url : encodeURI(url).replace(/#/g, "%23").replace(/\?/g, "%3F");
    }
    readonly property bool hasPhoto: picture.item?.ready === true
    implicitWidth: 42
    implicitHeight: width

    Rectangle {
        anchors.fill: parent
        visible: portrait.sleeve && !portrait.hasPhoto
        radius: portrait.corner
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.accentWash(Theme.elevated, portrait.accent, .31, 1) }
            GradientStop { position: 1; color: Theme.elevated }
        }
    }
    Shape {
        visible: !portrait.sleeve && !portrait.hasPhoto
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
        anchors.centerIn: parent
        visible: portrait.artist.length > 0 && !portrait.hasPhoto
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

    // Only allocate a surface for actual photos. Draw once on load/resize,
    // including on the software renderer where a shader mask is unavailable.
    Loader {
        id: picture
        anchors.fill: parent
        active: !!portrait.photo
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
                if (paintedUrl !== path && Theme.motion && visible) reveal.restart();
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
