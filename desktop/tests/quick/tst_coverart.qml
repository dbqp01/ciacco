import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    id: stage
    width: 96
    height: 96

    CoverArt {
        id: cover
        anchors.fill: parent
        // Solid RGB (233, 71, 37) PPM. No profile, remote images, or SVG plugin.
        source: "data:image/x-portable-pixmap;base64,UDMKMSAxCjI1NQoyMzMgNzEgMzcK"
        radius: 12
    }

    Component {
        id: collectionCard
        AlbumCard {
            property string sleeveUrl: String(cover.source)
            cardWidth: 96
            rounded: true
            albumBrowser: true
            album: ({ albumKey: "fixture", title: "Fixture", artworkUrl: sleeveUrl })
        }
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
                { tag: "single-pass", round: true, blur: true, direct: true },
                { tag: "single-pass-lite", round: true, blur: false, direct: true },
                { tag: "lite", round: true, blur: false }
            ];
        }

        function albumCard() {
            const card = createTemporaryObject(collectionCard, stage);
            verify(!!card);
            return card;
        }

        function test_surface(data) {
            const card = data.direct ? albumCard() : null;
            const tile = card ? findChild(card, "albumCoverSurface") : cover;
            if (card) card.rounded = data.round;
            else cover.masked = data.round;
            Theme.glassBlur = data.blur;
            const expectMask = data.round && data.blur && tile.GraphicsInfo.api !== GraphicsInfo.Software;
            tryVerify(() => {
                const image = grabImage(tile);
                const x = Math.floor(image.width / 2);
                const y = Math.floor(image.height / 2);
                return Math.abs(image.red(x, y) - 233) < 4
                        && Math.abs(image.green(x, y) - 71) < 4
                        && Math.abs(image.blue(x, y) - 37) < 4
                        && (Math.abs(image.green(1, 1) - 71) > 8) === expectMask;
            }, 2000, "The loaded cover must remain visible with or without a mask");
            compare(tile.useMask, expectMask);
            compare(findChild(tile, "coverImage").layer.enabled, expectMask && !data.direct);
        }

        function test_single_pass_matches_mask_and_translucent_color() {
            if (cover.GraphicsInfo.api === GraphicsInfo.Software)
                skip("Software has no ShaderEffect; both paths use the ordinary Image");
            const card = albumCard();
            const tile = findChild(card, "albumCoverSurface");
            Theme.glassBlur = true;
            tile.fallbackColor = "#101010";
            card.sleeveUrl = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGO4FKDcAQAFCwHOPdCaOgAAAABJRU5ErkJggg==";
            card.albumBrowser = false;
            const art = findChild(tile, "coverImage");
            tryCompare(art, "status", Image.Ready);
            tryCompare(art.layer, "enabled", true);
            const before = grabImage(tile);
            const cx = Math.floor(before.width / 2), cy = Math.floor(before.height / 2);
            verify(before.red(cx, cy) > 100);
            card.albumBrowser = true;
            tryCompare(art.layer, "enabled", false);
            const after = grabImage(tile);
            for (const channel of ["red", "green", "blue", "alpha"])
                verify(Math.abs(before[channel](cx, cy) - after[channel](cx, cy)) <= 2, channel);
            // Test anti-aliased silhouette at physical pixel centers rather than
            // requiring two different rasterizers to quantize edge alpha identically.
            const threshold = Math.floor((before.red(cx, cy) + 16) / 2);
            function firstInk(image, y) {
                let x = 0;
                while (x < cx && image.red(x, y) < threshold) ++x;
                return x;
            }
            for (let y = 1; y < cy; ++y)
                verify(Math.abs(firstInk(before, y) - firstInk(after, y)) <= 1,
                       "Corner moved by more than a physical pixel at row " + y);
        }

        function test_single_pass_reused_card_updates_texture() {
            const card = albumCard();
            const tile = findChild(card, "albumCoverSurface");
            Theme.glassBlur = true;
            for (const color of [[10, 35, 230], [233, 71, 37]]) {
                const ppm = "P3\n1 1\n255\n" + color.join(" ") + "\n";
                card.sleeveUrl = "data:image/x-portable-pixmap;base64," + Qt.btoa(ppm);
                tryVerify(() => {
                    const image = grabImage(tile);
                    const x = Math.floor(image.width / 2), y = Math.floor(image.height / 2);
                    return Math.abs(image.red(x,y) - color[0]) < 4
                            && Math.abs(image.blue(x,y) - color[2]) < 4;
                });
            }
        }

        function test_single_pass_center_crop_data() {
            // Three equal red / green / blue bands. Only green fits the centered square.
            return [
                { tag: "wide", image: "iVBORw0KGgoAAAANSUhEUgAAADwAAAAUCAIAAABeYcl+AAAAOklEQVR4nGN4JSNENuL8Lko2khR8SDZiGHX0qKNHHT3q6FFHjzp61NGjjh519KijRx096uhRR9PC0QDz3wfMdsgGygAAAABJRU5ErkJggg==" },
                { tag: "tall", image: "iVBORw0KGgoAAAANSUhEUgAAABQAAAA8CAIAAADpFA0BAAAAOElEQVR4nO3LoQ0AIAwAsFkkJAgS/v8LywNYfpiZaVLbuHukhSzLcnFub6bJsixX59VPmizLcnH+n9YHzAWSJ4oAAAAASUVORK5CYII=" }
            ];
        }

        function test_single_pass_center_crop(data) {
            const card = albumCard();
            const tile = findChild(card, "albumCoverSurface");
            Theme.glassBlur = true;
            card.sleeveUrl = "data:image/png;base64," + data.image;
            tryCompare(findChild(tile, "coverImage"), "status", Image.Ready);
            tryVerify(() => {
                const image = grabImage(tile);
                for (const [u, v] of [[.15, .5], [.85, .5], [.5, .15], [.5, .85]]) {
                    const x = Math.floor(u * image.width), y = Math.floor(v * image.height);
                    if (image.green(x, y) < 235 || image.red(x, y) > 16 || image.blue(x, y) > 28)
                        return false;
                }
                return true;
            });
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
