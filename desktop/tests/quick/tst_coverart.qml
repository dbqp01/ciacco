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

        function test_physical_decode_budget_rounds_up() {
            for (const pixels of [32, 59, 119, 256, 400, 790, 1080]) {
                for (const dpr of [1, 1.25, 1.5, 2]) {
                    const expected = Math.ceil(pixels * dpr * 1.06)
                    const requested = Theme.rasterPixels(pixels, dpr, 1.06)
                    verify(requested >= expected && requested < expected + 128)
                }
            }
            compare(Theme.rasterPixels(57, 1, 1.06), Theme.rasterPixels(60, 1, 1.06))
            verify(cover.decodeTarget.width >= cover.width * cover.coverDpr)
        }

        function test_internal_image_tracks_decode_target() {
            const image = findChild(cover, "coverImage")
            verify(image)
            compare(image.asynchronous, true)
            tryVerify(() => image.sourceSize.width === cover.decodeTarget.width
                            && image.sourceSize.height === cover.decodeTarget.height)
            // Resizing the surface must update the decode budget, not reload at a stale size.
            const surface = cover.parent
            const oldWidth = surface.width
            const oldHeight = surface.height
            try {
                surface.width = 64
                surface.height = 64
                tryCompare(cover, "width", 64)
                const resized = Theme.rasterPixels(64, cover.coverDpr, 1.06)
                tryVerify(() => image.sourceSize.width === resized
                                && image.sourceSize.height === resized)
            } finally {
                surface.width = oldWidth
                surface.height = oldHeight
            }
        }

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

        function test_cache_gating_by_decode_target() {
            const image = findChild(cover, "coverImage")
            verify(image)
            const surface = cover.parent
            const oldWidth = surface.width
            const oldHeight = surface.height
            try {
                for (const sz of [48, 96, 160, 200, 240, 360]) {
                    surface.width = sz
                    surface.height = sz
                    tryCompare(cover, "width", sz)
                    const maxDim = Math.max(cover.decodeTarget.width, cover.decodeTarget.height)
                    const expectCached = maxDim <= 192
                        && !Qt.application.arguments.includes("--qa-no-image-cache")
                    compare(cover.cacheDecoded, expectCached,
                            "cacheDecoded mismatch at " + sz + "px (decodeTarget=" + maxDim + ")")
                    compare(image.cache, expectCached,
                            "Image.cache mismatch at " + sz + "px (decodeTarget=" + maxDim + ")")
                }
            } finally {
                surface.width = oldWidth
                surface.height = oldHeight
                tryCompare(cover, "width", oldWidth)
                tryCompare(cover, "height", oldHeight)
                tryVerify(() => image.sourceSize.width === cover.decodeTarget.width
                                && image.sourceSize.height === cover.decodeTarget.height
                                && image.status === Image.Ready)
            }
        }
    }
}
