import QtQuick

// Paints a base fill plus a few elliptical radial color washes once per size
// or palette change. Replaces stacked CSS-style radial-gradient layers that
// QML's linear Gradient cannot express.
Canvas {
    id: wash

    property color baseColor: "transparent"
    property color tintA: "transparent"
    property color tintB: "transparent"
    property color tintC: "transparent"
    // [centerX, centerY, radiusX, radiusY] as fractions of width/height.
    property var spotA: [0.18, 0.25, 0.72, 0.9]
    property var spotB: [0.85, 0.78, 0.66, 0.82]
    property var spotC: [0.76, 0.22, 0.46, 0.56]
    property bool repaintOnResize: true

    antialiasing: true

    onBaseColorChanged: requestPaint()
    onTintAChanged: requestPaint()
    onTintBChanged: requestPaint()
    onTintCChanged: requestPaint()
    onSpotAChanged: requestPaint()
    onSpotBChanged: requestPaint()
    onSpotCChanged: requestPaint()
    onWidthChanged: if (repaintOnResize) requestPaint()
    onHeightChanged: if (repaintOnResize) requestPaint()
    Component.onCompleted: requestPaint()

    function paintSpot(ctx, spot, col) {
        if (!spot || col.a <= 0) return;
        ctx.save();
        ctx.translate(spot[0] * width, spot[1] * height);
        ctx.scale(1, (spot[3] * height) / Math.max(1, spot[2] * width));
        const r = Math.max(1, spot[2] * width);
        const grad = ctx.createRadialGradient(0, 0, 0, 0, 0, r);
        grad.addColorStop(0, Qt.rgba(col.r, col.g, col.b, col.a));
        grad.addColorStop(0.48, Qt.rgba(col.r, col.g, col.b, col.a * 0.46));
        grad.addColorStop(1, Qt.rgba(col.r, col.g, col.b, 0));
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.arc(0, 0, r, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
    }

    onPaint: {
        const ctx = getContext("2d");
        ctx.reset();
        if (width <= 0 || height <= 0) return;
        if (baseColor.a > 0) {
            ctx.fillStyle = baseColor;
            ctx.fillRect(0, 0, width, height);
        }
        paintSpot(ctx, spotA, tintA);
        paintSpot(ctx, spotB, tintB);
        paintSpot(ctx, spotC, tintC);
    }
}
