import QtQuick

// Image supplies its decoded texture directly, without an intermediate layer.
// Recreate PreserveAspectCrop here: a texture provider does not apply Image.fillMode.
ShaderEffect {
    required property Image source
    property real radius: 0
    readonly property size itemSize: Qt.size(width, height)
    // Match the centered pixel crop used by the ordinary Image renderer, including
    // its rounding of odd remainders. The size request is not the decoded aspect.
    readonly property rect cropRect: {
        if (!source || !source.implicitWidth || !source.implicitHeight || !width || !height)
            return Qt.rect(0, 0, 1, 1);
        const w = source.implicitWidth, h = source.implicitHeight;
        if (width / w < height / h) {
            const cw = Math.min(w, Math.max(1, Math.floor(width * h / height)));
            return Qt.rect(Math.min(w - cw, Math.ceil((w - cw) / 2)) / w, 0, cw / w, 1);
        }
        const ch = Math.min(h, Math.max(1, Math.floor(height * w / width)));
        return Qt.rect(0, Math.min(h - ch, Math.ceil((h - ch) / 2)) / h, 1, ch / h);
    }
    visible: !!source && source.status === Image.Ready
    fragmentShader: "qrc:/qt/qml/Ciacco/Desktop/qml/components/cropped_cover.frag.qsb"
}
