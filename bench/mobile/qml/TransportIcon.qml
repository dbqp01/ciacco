import QtQuick

// Drawn transport glyphs: the emulator's font fallback turns most media
// codepoints into tofu or color emoji, so the shapes are canvas paths.
Canvas {
    id: root

    property string kind: "play"
    property color color: "#f3f3f4"

    implicitWidth: 24
    implicitHeight: 24
    antialiasing: true

    onKindChanged: requestPaint()
    onColorChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    onPaint: {
        var ctx = getContext("2d")
        ctx.clearRect(0, 0, width, height)
        var w = width
        var h = height
        var s = Math.min(w, h)
        var cx = w / 2
        var cy = h / 2
        ctx.fillStyle = color
        ctx.strokeStyle = color
        ctx.lineWidth = Math.max(1.5, s * 0.09)
        ctx.lineCap = "round"
        ctx.lineJoin = "round"

        if (kind === "play") {
            ctx.beginPath()
            ctx.moveTo(cx - s * 0.2, cy - s * 0.27)
            ctx.lineTo(cx + s * 0.3, cy)
            ctx.lineTo(cx - s * 0.2, cy + s * 0.27)
            ctx.closePath()
            ctx.fill()
        } else if (kind === "pause") {
            ctx.fillRect(cx - s * 0.2, cy - s * 0.26, s * 0.12, s * 0.52)
            ctx.fillRect(cx + s * 0.08, cy - s * 0.26, s * 0.12, s * 0.52)
        } else if (kind === "prev" || kind === "next") {
            var dir = kind === "prev" ? -1 : 1
            ctx.fillRect(cx + dir * s * 0.32 - s * 0.035, cy - s * 0.24, s * 0.07, s * 0.48)
            ctx.beginPath()
            ctx.moveTo(cx - dir * s * 0.24, cy - s * 0.26)
            ctx.lineTo(cx + dir * s * 0.18, cy)
            ctx.lineTo(cx - dir * s * 0.24, cy + s * 0.26)
            ctx.closePath()
            ctx.fill()
        } else if (kind === "loop") {
            ctx.beginPath()
            ctx.arc(cx, cy, s * 0.27, -Math.PI * 0.35, Math.PI * 1.35)
            ctx.stroke()
            var ax = cx + s * 0.27 * Math.cos(-Math.PI * 0.35)
            var ay = cy + s * 0.27 * Math.sin(-Math.PI * 0.35)
            ctx.beginPath()
            ctx.moveTo(ax - s * 0.1, ay - s * 0.02)
            ctx.lineTo(ax + s * 0.07, ay - s * 0.1)
            ctx.lineTo(ax + s * 0.1, ay + s * 0.09)
            ctx.closePath()
            ctx.fill()
        } else if (kind === "down") {
            ctx.beginPath()
            ctx.moveTo(cx - s * 0.2, cy - s * 0.1)
            ctx.lineTo(cx, cy + s * 0.12)
            ctx.lineTo(cx + s * 0.2, cy - s * 0.1)
            ctx.stroke()
        }
    }
}
