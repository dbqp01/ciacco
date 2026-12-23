pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Effects
import Ciacco.Desktop

Item {
    id: portrait

    required property var store
    required property string artist
    required property color accent
    property bool hero: false
    property bool sleeve: false
    property bool localPhoto: true
    property bool allowNameKeyedPluginPhoto: true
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
    readonly property string pluginPhoto: allowNameKeyedPluginPhoto && localPhoto && artist && store && store.internetEnabled !== false
        && typeof store.pluginArtistPhotoFor === "function"
        ? store.pluginArtistPhotoFor(artist) : ""
    readonly property string photo: cachedPhoto
        || (localPhoto && store?.internetEnabled !== false
            ? (/^https?:\/\//i.test(verifiedProviderPhoto) ? verifiedProviderPhoto : pluginPhoto)
            : "")
    readonly property bool useGpuMask: GraphicsInfo.api !== GraphicsInfo.Software
        && GraphicsInfo.api !== GraphicsInfo.Unknown
    readonly property real portraitDpr: Math.max(1, Screen.devicePixelRatio || 1)
    readonly property size gpuDecodeSize: Qt.size(
        Theme.rasterPixels(Math.max(1, width), portraitDpr, 1.0),
        Theme.rasterPixels(Math.max(1, height), portraitDpr, 1.0))
    // A hero's background can sample this decoded texture without loading its URL again.
    readonly property Image heroTexture: hero && useGpuMask
        ? (photo ? gpuPicture.item?.decodedImage ?? null : gpuRecord.item?.decodedImage ?? null) : null
    readonly property bool hasPhoto: useGpuMask
        ? (gpuPicture.item?.ready === true)
        : (picture.item?.ready === true)
    readonly property bool hasSleeve: useGpuMask
        ? (gpuRecord.item?.loaded === true)
        : (record.item?.loaded === true)
    readonly property bool fullyOpaque: (hasPhoto && ((useGpuMask ? gpuPicture.item?.opacity : picture.item?.opacity) ?? 0) >= 0.99)
        || (hasSleeve && ((useGpuMask ? gpuRecord.item?.opacity : record.item?.opacity) ?? 0) >= 0.99)
    Accessible.description: hasSleeve ? qsTr("Portada de una canción acreditada, no un retrato") : ""
    ToolTip.visible: hasSleeve && width < 72 && sleeveHover.hovered
    ToolTip.text: Accessible.description
    HoverHandler { id: sleeveHover }
    implicitWidth: 42
    implicitHeight: width

    function seedHue(text) {
        let hash = 0;
        const value = (text || "ciacco").toLowerCase();
        for (let i = 0; i < value.length; ++i)
            hash = (hash * 31 + value.charCodeAt(i)) % 360;
        return hash / 360;
    }

    Rectangle {
        visible: !portrait.fullyOpaque
        id: disk
        anchors.fill: parent
        radius: width / 2
        readonly property real hue: portrait.seedHue(portrait.artist)
        gradient: Gradient {
            GradientStop {
                position: 0.0
                color: Qt.hsla(disk.hue, Theme.dark ? 0.44 : 0.38,
                               Theme.dark ? (portrait.hero ? 0.30 : 0.25) : 0.84, 1.0)
            }
            GradientStop {
                position: 1.0
                color: Qt.hsla((disk.hue + 0.08) % 1.0, Theme.dark ? 0.36 : 0.30,
                               Theme.dark ? (portrait.hero ? 0.16 : 0.14) : 0.73, 1.0)
            }
        }
        border.width: 1
        border.color: Theme.dark ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(0, 0, 0, 0.08)
    }
    Text {
        objectName: "artistPortraitInitial"
        anchors.centerIn: parent
        visible: portrait.artist.length > 0 && !portrait.hasPhoto && !portrait.hasSleeve
        text: portrait.initial
        textFormat: Text.PlainText
        font.family: Theme.display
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

    // Shared circular/rounded mask source for hardware-accelerated portraits.
    // Avoids Canvas HiDPI createImageData/drawImage coordinate zoom on Windows.
    Rectangle {
        id: shapeMask
        width: Math.max(1, portrait.width)
        height: Math.max(1, portrait.height)
        radius: portrait.sleeve ? portrait.corner : width / 2
        color: "#000000"
        visible: false
        layer.enabled: portrait.useGpuMask && (!!portrait.photo || !!portrait.sleeveSource)
        layer.smooth: true
    }

    // GPU circular portrait for library artwork (no DPR zoom, crisp edges).
    Loader {
        id: gpuRecord
        anchors.fill: parent
        asynchronous: !portrait.hero
        active: portrait.useGpuMask && !!portrait.sleeveSource && !portrait.hasPhoto
            && (portrait.visible || (portrait.retainSleeve && loadedSource === portrait.sleeveSource))
        property string loadedSource: ""
        onActiveChanged: if (!active) loadedSource = ""
        opacity: portrait.hasSleeve ? 1 : 0
        sourceComponent: Item {
            id: gpuSleeveWrap
            readonly property alias decodedImage: gpuSleeveImg
            readonly property bool loaded: gpuSleeveImg.status === Image.Ready
            opacity: loaded ? 1 : 0
            Behavior on opacity {
                enabled: Theme.motion && portrait.visible
                NumberAnimation { duration: 220; easing.type: Easing.OutQuart }
            }
            Image {
                id: gpuSleeveImg
                anchors.fill: parent
                source: portrait.sleeveSource
                sourceSize: portrait.gpuDecodeSize
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                smooth: true
                visible: false
                onStatusChanged: if (status === Image.Ready) gpuRecord.loadedSource = portrait.sleeveSource
            }
            MultiEffect {
                anchors.fill: parent
                source: gpuSleeveImg
                maskEnabled: true
                maskSource: shapeMask
                maskThresholdMin: 0.5
                maskSpreadAtMin: 1.0
                visible: gpuSleeveWrap.loaded
            }
        }
    }

    // GPU circular portrait for verified/cached/plugin artist photos.
    // Always uses full-bleed PreserveAspectCrop so wide panoramic banners
    // never collapse into a horizontal strip between blurred letterbox bars.
    Loader {
        id: gpuPicture
        anchors.fill: parent
        asynchronous: !portrait.hero
        active: portrait.useGpuMask && !!portrait.photo
        opacity: portrait.hasPhoto ? 1 : 0
        sourceComponent: Item {
            id: gpuPhotoWrap
            readonly property alias decodedImage: gpuPhotoImg
            readonly property bool ready: gpuPhotoImg.status === Image.Ready
            readonly property real naturalRatio: gpuPhotoImg.implicitHeight > 0
                ? gpuPhotoImg.implicitWidth / gpuPhotoImg.implicitHeight : 1.0
            readonly property bool isTallPortrait: ready && naturalRatio < 0.78
            opacity: ready ? 1 : 0
            Behavior on opacity {
                enabled: Theme.motion && portrait.visible
                NumberAnimation { duration: 220; easing.type: Easing.OutQuart }
            }
            Image {
                id: gpuPhotoImg
                anchors.fill: parent
                source: portrait.photo
                sourceSize: portrait.gpuDecodeSize
                fillMode: Image.PreserveAspectCrop
                verticalAlignment: gpuPhotoWrap.isTallPortrait ? Image.AlignTop : Image.AlignVCenter
                asynchronous: true
                smooth: true
                visible: false
            }
            MultiEffect {
                anchors.fill: parent
                source: gpuPhotoImg
                maskEnabled: true
                maskSource: shapeMask
                maskThresholdMin: 0.5
                maskSpreadAtMin: 1.0
                visible: gpuPhotoWrap.ready
            }
        }
    }

    // Software-backend fallback: render library artwork in the same circular
    // portrait framing when shader masks are unavailable.
    Loader {
        id: record
        anchors.fill: parent
        asynchronous: !portrait.hero
        property string loadedSource: ""
        active: !portrait.useGpuMask && !!portrait.sleeveSource && !portrait.hasPhoto
            && (portrait.visible || (portrait.retainSleeve && loadedSource === portrait.sleeveSource))
        onActiveChanged: if (!active) loadedSource = ""
        opacity: portrait.hasSleeve ? 1 : 0
        sourceComponent: Canvas {
            id: sleeveCanvas
            readonly property string path: portrait.sleeveSource
            property string requested: ""
            property string paintedUrl: ""
            property size decoded
            readonly property bool loaded: paintedUrl === path && !!path
            antialiasing: true
            function syncPath() {
                if (requested === path) return;
                if (requested) unloadImage(requested);
                requested = path;
                paintedUrl = "";
                requestPaint();
                if (path) {
                    const size = portrait.hero ? 400 : (portrait.width <= 42 ? 84 : 336);
                    loadImage(path, Qt.size(size, size));
                }
            }
            onPathChanged: syncPath()
            Component.onCompleted: syncPath()
            Component.onDestruction: if (requested) unloadImage(requested)
            onImageLoaded: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
                ctx.setTransform(1, 0, 0, 1, 0, 0);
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
                if (paintedUrl !== path && Theme.motion && portrait.visible) sleeveReveal.restart();
                paintedUrl = path;
                record.loadedSource = path;
            }
            NumberAnimation on opacity {
                id: sleeveReveal
                running: false
                from: 0; to: 1; duration: 220
                easing.type: Easing.OutQuart
            }
        }
    }

    // Software-backend fallback for actual photos.
    Loader {
        id: picture
        anchors.fill: parent
        asynchronous: !portrait.hero
        active: !portrait.useGpuMask && !!portrait.photo
        opacity: portrait.hasPhoto ? 1 : 0
        sourceComponent: Canvas {
            id: canvas
            readonly property string path: portrait.photo
            property string requested: ""
            property string paintedUrl: ""
            property size decoded
            readonly property bool ready: paintedUrl === path && !!path
            antialiasing: true
            function syncPath() {
                if (requested === path) return;
                if (requested) unloadImage(requested);
                requested = path;
                paintedUrl = "";
                requestPaint();
                if (path) {
                    const size = portrait.hero ? 400 : (portrait.width <= 42 ? 84 : 336);
                    loadImage(path, Qt.size(size, size));
                }
            }
            onPathChanged: syncPath()
            Component.onCompleted: syncPath()
            Component.onDestruction: if (requested) unloadImage(requested)
            onImageLoaded: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
                ctx.setTransform(1, 0, 0, 1, 0, 0);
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

    Rectangle {
        anchors.fill: parent
        visible: portrait.hasPhoto || portrait.hasSleeve
        radius: portrait.sleeve ? portrait.corner : width / 2
        color: "transparent"
        border.width: 1
        border.color: Theme.dark ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(0, 0, 0, 0.08)
        Accessible.ignored: true
    }
}
