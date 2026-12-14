import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 96
    height: 96

    CoverArt {
        id: cover
        anchors.fill: parent
        // Solid RGB (233, 71, 37) PPM. No profile, remote images, or SVG plugin.
        source: "data:image/x-portable-pixmap;base64,UDMKMSAxCjI1NQoyMzMgNzEgMzcK"
        radius: 12
    }

    TestCase {
        name: "CoverArt"
        when: windowShown
        property bool previousBlur

        function initTestCase() { previousBlur = Theme.glassBlur; }
        function cleanupTestCase() { Theme.glassBlur = previousBlur; }

        function test_surface_data() {
            return [
                { tag: "square", round: false, blur: true },
                { tag: "rounded", round: true, blur: true },
                { tag: "lite", round: true, blur: false }
            ];
        }

        function test_surface(data) {
            cover.masked = data.round;
            Theme.glassBlur = data.blur;
            const expectMask = data.round && data.blur && cover.GraphicsInfo.api !== GraphicsInfo.Software;
            tryVerify(() => {
                const image = grabImage(cover);
                const x = Math.floor(image.width / 2);
                const y = Math.floor(image.height / 2);
                return Math.abs(image.red(x, y) - 233) < 4
                        && Math.abs(image.green(x, y) - 71) < 4
                        && Math.abs(image.blue(x, y) - 37) < 4
                        && (Math.abs(image.green(1, 1) - 71) > 8) === expectMask;
            }, 2000, "The loaded cover must remain visible with or without a mask");
            compare(cover.useMask, expectMask);
        }
    }
}
