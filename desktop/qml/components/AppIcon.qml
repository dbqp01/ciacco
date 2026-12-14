import QtQuick
import QtQuick.Shapes
import Ciacco.Desktop
import "IconArtwork.js" as Artwork

Item {
    id: root

    property string name: "music"
    property string family: Theme.iconFamily
    property color color: Theme.text
    property real strokeWidth: 1.8
    property bool filled: false

    implicitWidth: 20
    implicitHeight: 20

    // The original line family keeps its exact geometry and filled controls.
    // Solid uses pierced silhouettes, Duo a single contour with a tinted inlay.
    readonly property bool isSolidFamily: family === "solid"
    readonly property bool isDuoFamily: family === "duo"
    readonly property bool selectedMark: filled && (name === "heart" || name === "star")
    readonly property string pathData: iconPath(name)

    Shape {
        width: 24
        height: 24
        anchors.centerIn: parent
        scale: root.width / 24
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: root.isSolidFamily ? "transparent" : root.color
            fillColor: root.isSolidFamily || root.selectedMark ? root.color
                     : root.isDuoFamily ? Qt.rgba(root.color.r, root.color.g, root.color.b, root.color.a * 0.36)
                     : root.filled ? root.color : "transparent"
            strokeWidth: root.isSolidFamily ? -1 : root.isDuoFamily ? root.strokeWidth * 0.9
                       : root.filled ? 0 : root.strokeWidth
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            PathSvg { path: root.pathData }
        }
    }

    function iconPath(icon) {
        if (isSolidFamily) return Artwork.solid(icon, filled)
        if (isDuoFamily) return Artwork.duo(icon)
        switch (icon) {
        case "home":
            return "M4 11.2 12 4l8 7.2M6.5 9.6V20h11V9.6"
        case "library":
            return "M4 5h5v14H4zM11 5h5v14h-5zM18 5l2.8 13.7-2 .4L16 5.3z"
        case "artists":
            return "M9 10a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3.5 20c.6-3.3 2.7-5 5.5-5s4.9 1.7 5.5 5M17 5a2 2 0 1 0 0 4M16 12c2.5 0 4.2 1.4 4.7 4"
        case "genres":
            return "M4 5h7l9 9-6 6-9-9zM8 8h.01"
        case "arrow-left":
            return "M20 12H4m7-7-7 7 7 7"
        case "palette":
            return "M22 12c0 4-2.5 5-5.5 5h-2a1.5 1.5 0 0 0-1.2 2.4c1 1.4-.3 2.6-1.4 2.6A10 10 0 1 1 22 12ZM6 12h.12M9 7.5h.12M14 6.5h.12M18 10h.12"
        case "sliders-horizontal":
            return "M3 5h3m4 0h11M3 12h11m4 0h3M3 19h5m4 0h9M6 5a2 2 0 1 0 4 0 2 2 0 0 0-4 0M14 12a2 2 0 1 0 4 0 2 2 0 0 0-4 0M8 19a2 2 0 1 0 4 0 2 2 0 0 0-4 0"
        case "wifi":
            return "M2 8a16 16 0 0 1 20 0M5 12a11 11 0 0 1 14 0M8.5 15.5a5.7 5.7 0 0 1 7 0M12 19.5h.01"
        case "settings":
            return "M4 7h5M13 7h7M4 12h10M18 12h2M4 17h3M11 17h9"
        case "search":
            return "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16.5 16.5 21 21"
        case "play":
            return "M7.5 4.8c0-.9 1-1.45 1.8-.98l11.2 6.8c.75.46.75 1.54 0 2l-11.2 6.8c-.8.47-1.8-.08-1.8-.98V4.8z"
        case "pause":
            return "M6 4.5A1.5 1.5 0 0 1 7.5 3h2A1.5 1.5 0 0 1 11 4.5v15A1.5 1.5 0 0 1 9.5 21h-2A1.5 1.5 0 0 1 6 19.5v-15zM13 4.5A1.5 1.5 0 0 1 14.5 3h2A1.5 1.5 0 0 1 18 4.5v15a1.5 1.5 0 0 1-1.5 1.5h-2A1.5 1.5 0 0 1 13 19.5v-15z"
        case "next":
            return "M5.4 4.8c-.8-.55-1.9.02-1.9 1v12.4c0 .98 1.1 1.55 1.9 1l9.2-6.2a1.2 1.2 0 0 0 0-2l-9.2-6.2zM17 5.2A1.2 1.2 0 0 1 18.2 4h.6A1.2 1.2 0 0 1 20 5.2v13.6a1.2 1.2 0 0 1-1.2 1.2h-.6a1.2 1.2 0 0 1-1.2-1.2V5.2z"
        case "prev":
            return "M18.6 4.8c.8-.55 1.9.02 1.9 1v12.4c0 .98-1.1 1.55-1.9 1l-9.2-6.2a1.2 1.2 0 0 1 0-2l9.2-6.2zM4 5.2A1.2 1.2 0 0 1 5.2 4h.6A1.2 1.2 0 0 1 7 5.2v13.6A1.2 1.2 0 0 1 5.8 20h-.6A1.2 1.2 0 0 1 4 18.8V5.2z"
        case "shuffle":
            return "M2 18h1.4c1.3 0 2.5-.6 3.3-1.7l6.1-8.6c.7-1.1 2-1.7 3.3-1.7H22M18 2l4 4-4 4M2 6h1.9c1.5 0 2.9.9 3.6 2.2M22 18h-5.9c-1.3 0-2.6-.7-3.3-1.8l-.5-.8M18 14l4 4-4 4"
        case "repeat":
            return "M17 2l4 4-4 4M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4M21 13v1a4 4 0 0 1-4 4H3"
        case "repeat-one":
            return "M17 2l4 4-4 4M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4M21 13v1a4 4 0 0 1-4 4H3M11 10h1v4"
        case "queue":
            return "M10 6h11M10 12h11M10 18h11M4 6h1.5M4 12h1.5M4 18h1.5"
        case "volume":
            return "M4 10v4h4l5 4V6L8 10zM16 9a4 4 0 0 1 0 6M18.5 6.5a7 7 0 0 1 0 11"
        case "volume-low":
            return "M4 10v4h4l5 4V6L8 10zM16 9.5a3.5 3.5 0 0 1 0 5"
        case "volume-mute":
            return "M4 10v4h4l5 4V6L8 10zM16 10l5 5M21 10l-5 5"
        case "eq":
            return "M21 6h-7M10 6H3M21 12h-9M8 12H3M21 18h-5M12 18H3M14 4v4M8 10v4M16 16v4"
        case "moon":
            return "M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z"
        case "sun":
            return "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"
        case "expand":
            return "M8 3H3v5M16 3h5v5M8 21H3v-5M16 21h5v-5"
        case "floating":
            return "M4 5h16v10H4zM9 19h6M12 15v4"
        case "close":
            return "M6 6l12 12M18 6 6 18"
        case "minimize":
            return "M5 12h14"
        case "maximize":
            return "M5 5h14v14H5z"
        case "restore":
            return "M8 8h11v11H8zM5 16V5h11"
        case "folder":
            return "M3 6h7l2 2h9v11H3z"
        case "refresh":
            return "M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"
        case "scan":
            return "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M7 12h10"
        case "lyrics":
            return "M5 5h14v10H9l-4 4zM8 9h8M8 12h5"
        case "sparkle":
            return "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"
        case "heart":
            return "M12 20s-7-4.4-7-9.1A4 4 0 0 1 12 8a4 4 0 0 1 7 2.9C19 15.6 12 20 12 20z"
        case "star":
            return "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z"
        case "more":
            return "M6 12h.01M12 12h.01M18 12h.01"
        case "chevron-left":
            return "M15 5 8 12l7 7"
        case "chevron-right":
            return "M9 5 16 12 9 19"
        case "chevron-down":
            return "M5 9l7 7 7-7"
        case "plus":
            return "M12 5v14M5 12h14"
        case "trash":
            return "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"
        case "edit":
            return "M4 20h4L20 8l-4-4L4 16zM14 6l4 4"
        case "check":
            return "M4 12l5 5L20 6"
        case "external":
            return "M14 4h6v6M20 4l-9 9M18 14v5H5V6h5"
        case "music":
            return "M9 18V5l10-2v13M9 18a3 3 0 1 1-3-3 3 3 0 0 1 3 3zM19 16a3 3 0 1 1-3-3 3 3 0 0 1 3 3z"
        case "album":
            return "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 12h.01"
        case "timer":
            return "M10 2h4M12 14l3-3M12 6a8 8 0 1 0 0 16 8 8 0 0 0 0-16z"
        case "clock":
        case "sleep":
            return "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 8v4l3 2"
        case "info":
            return "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5M12 8h.01"
        case "warning":
            return "M12 4 21 20H3zM12 10v4M12 17h.01"
        case "upload":
            return "M12 16V3M6 9l6-6 6 6M4 20h16"
        case "download":
            return "M12 3v12M7 10l5 5 5-5M4 20h16"
        case "sync":
            return "M4 12a8 8 0 0 1 13.7-5.7L20 8M20 4v4h-4M20 12a8 8 0 0 1-13.7 5.7L4 16M4 20v-4h4"
        case "discord":
            return "M4 5h16v11H9l-5 4zM8 10h.01M16 10h.01M8 13c1.2 1 2.5 1.4 4 1.4s2.8-.4 4-1.4"
        case "list":
            return "M4 6h16M4 12h16M4 18h16"
        case "grid":
            return "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z"
        case "radio":
            return "M4.9 19.1C1 15.2 1 8.8 4.9 4.9M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5M19.1 4.9C23 8.8 23 15.1 19.1 19M12 12h.01"
        case "mood":
            return "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8.5 10h.01M15.5 10h.01M8 15c1.1 1.2 2.4 1.8 4 1.8s2.9-.6 4-1.8"
        default:
            return "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z"
        }
    }
}
