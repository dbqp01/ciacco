pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "RailContrast"

    readonly property var app: win.store
    property string localArt: ""

    Window {
        id: sampleCover
        visible: true
        width: 120; height: 120
        color: "#402055"
    }

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("downloadArtistInformation", false))
        verify(app.setSetting("downloadLyricsOnline", false))
        verify(app.setSetting("reducedMotion", true))
        win.width = 1280
        win.height = 800
        win.requestActivate()
        tryCompare(win, "active", true)
        const folder = fixture.createHighlightsFixture()
        verify(folder)
        localArt = shell.localFolderPath(folder) + "/cover.png"
        waitForPolish(sampleCover)
        verify(shell.captureWindow(sampleCover, localArt))
        sampleCover.hide()
        verify(app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        tryVerify(() => app.scanJob?.state === "done", 10000)
        verify(app.setSetting("followAlbumCoverColor", true))
        app.playTracksList(app.albumTracks(app.albums[0].albumKey), 0)
        tryVerify(() => !!app.currentTrack?.artworkId)
        app.pause()
        tryCompare(app, "paused", true)
        tryCompare(Theme, "hasAmbientColor", true)
        const expected = Qt.color("#402055")
        verify([Theme.accent.r - expected.r, Theme.accent.g - expected.g, Theme.accent.b - expected.b]
                   .every(c => Math.abs(c) <= 0.02), "The actual indexed PNG must supply the purple palette.")
        // No leftover fixture scan toast or focus decoration in A/B shots.
        wait(2900)
    }

    function rgb(col) {
        return [col.r, col.g, col.b, col.a]
    }

    function mix(top, bottom) {
        return Qt.rgba(...[0, 1, 2].map(i => rgb(top)[i] * top.a + rgb(bottom)[i] * (1 - top.a)), 1)
    }

    function lum(col) {
        const rgb = [col.r, col.g, col.b].map(x => x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4)
        return 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
    }

    function ratio(ink, surface) {
        const a = lum(mix(ink, surface))
        const b = lum(surface)
        return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
    }

    function test_source_over_and_preferred_ink() {
        const white = Qt.color("#ffffff")
        const black = Qt.color("#000000")
        const clear = Qt.rgba(0, 0, 0, 0)
        const violet = Qt.rgba(0.6, 0.2, 0.8, 0.5)
        const veil = Qt.rgba(0.8, 0.0, 0.2, 0.5)
        compare(Theme.compositeOn(veil, clear), veil)
        compare(Theme.compositeOn(clear, violet), violet)
        const over = Theme.compositeOn(veil, violet)
        fuzzyCompare(over.a, 0.75, 0.0001)
        fuzzyCompare(over.r, 0.733333, 0.0001)
        fuzzyCompare(over.g, 0.066667, 0.0001)
        fuzzyCompare(over.b, 0.40, 0.0001)

        const tinted = Theme.surfaceOver(violet, [black, white])
        verify(rgb(tinted[0]).every((x, i) => Math.abs(x - rgb(mix(violet, black))[i]) < 0.0001))
        verify(rgb(tinted[1]).every((x, i) => Math.abs(x - rgb(mix(violet, white))[i]) < 0.0001))
        compare(Theme.foregroundRatio(black, [white, white]), 21)
        compare(Theme.foregroundRatio(Qt.color("#808080"), [black, white]), 1)
        verify(Theme.foregroundRatio(Qt.rgba(1, 1, 1, 0.2), [black, black]) < 3)
        compare(Theme.foregroundOn(Qt.color("#c592fb"), [black, black], 4.68, white), Qt.color("#c592fb"))
        const altered = Theme.foregroundOn(Qt.color("#310c51"), [black, black], 4.68, white)
        verify(altered !== white && altered !== Qt.color("#310c51"))
        verify(ratio(altered, black) >= 4.68)
    }

    function test_palette_data() {
        const variants = [
            { name: "morado", color: "#402055" },
            { name: "magenta", color: "#ec00b9" },
            { name: "ambar", color: "#ffa521" },
            { name: "casi-blanco", color: "#fff8eb" },
            { name: "casi-negro", color: "#140821" },
            { name: "cal-viva", color: "#edff29" }
        ]
        const rows = []
        for (const theme of ["dark", "light"])
            for (const follow of [false, true])
                for (const strong of [false, true])
                    for (const variant of variants)
                        rows.push({
                            tag: [theme, follow ? "portada" : "manual", strong ? "contraste" : "normal", variant.name].join("-"),
                            theme, follow, strong, hue: variant.color,
                            shot: (variant.name === "morado" && follow) || (variant.name === "magenta" && !follow)
                        })
        return rows
    }

    function test_palette(data) {
        const rail = itemNamed("collectionRail")
        rail.preferHighContrast = data.strong
        verify(app.setSetting("theme", data.theme))
        verify(app.setSetting("followAlbumCoverColor", data.follow))
        verify(app.setSetting("accentColor", data.hue))
        // Reproduce the exact state published by the cover reader while
        // varying the palette (one real PNG was exercised in initTestCase).
        if (data.follow)
            app.cachePalette(app.currentTrack.artworkId, {accent: data.hue})
        tryCompare(Theme, "accentColor", Qt.color(data.hue))
        tryCompare(Theme, "light", data.theme === "light")
        app.go("lyrics")
        const row = itemNamed("rail-lyrics")
        const pill = itemNamed("railIndicator")
        tryCompare(row, "active", true)
        tryCompare(pill, "selected", true)
        row.showDot = true // Only in this fixture: no actual alignment job.
        const glyph = findChild(row, "railNavGlyph")
        const title = findChild(row, "railNavTitle")
        const dot = findChild(row, "railStatusDot")
        const badge = findChild(row, "railBadge")
        const badgeText = findChild(row, "railBadgeLabel")
        const marker = findChild(pill, "railSelectionMark")
        verify(glyph && title && dot && badge && badgeText && marker)
        verify(dot.visible && badgeText.visible && marker.visible && glyph.visible)

        // Along the glass gradient, under very bright/dark/colored
        // backdrops and through hover/pill travel. These are independently
        // composed samples, not calls to the production contrast functions.
        let controlMin = Infinity
        let typeMin = Infinity
        for (const under of ["#000000", "#ffffff", "#26083d", "#fdf5de", "#ff0000", "#00ff00", "#0000ff"].map(c => Qt.color(c))) {
            for (const offset of [0, 0.23, 0.55, 0.78, 1]) {
                const u = mix(rail.washTop, under)
                const v = mix(rail.washBottom, under)
                const base = Qt.rgba(u.r + (v.r-u.r)*offset, u.g + (v.g-u.g)*offset, u.b + (v.b-u.b)*offset, 1)
                const wash = mix(rail.shadowPaint, base)
                for (const backing of [base, wash, rail.shadowFill]) {
                    for (const skin of [backing, mix(pill.color, backing)]) {
                        const activeBadge = mix(badge.color, skin)
                        controlMin = Math.min(controlMin, ratio(glyph.color, skin), ratio(dot.color, skin), ratio(marker.color, skin))
                        typeMin = Math.min(typeMin, ratio(title.color, skin), ratio(badgeText.color, activeBadge))
                    }
                }
            }
        }
        verify(controlMin >= 3, "Control contrast: " + controlMin)
        verify(typeMin >= 4.5, "Text contrast: " + typeMin)
        console.log("METRIC", data.tag, controlMin.toFixed(2), typeMin.toFixed(2))

        if (data.shot) {
            win.contentItem.forceActiveFocus()
            waitForPolish(rail)
            capture(data.tag)
        }
        compare(row.Accessible.selected, true)
        compare(glyph.parent.opacity, 1)
        row.enabled = false
        compare(glyph.parent.opacity, 0.48)
        row.enabled = true
        const previous = itemNamed("rail-playlists")
        win.requestActivate()
        tryCompare(win, "active", true, 800)
        previous.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(previous, "activeFocus", true, 800)
        keyClick(Qt.Key_Tab)
        tryVerify(() => row.visualFocus, 800)
        compare(row.background.border.width, data.strong ? 3 : 2)
        verify(Theme.foregroundRatio(row.background.border.color, rail.navRange) >= 3)
        if (data.follow) compare(Theme.ambientColor, Qt.color(data.hue))
    }
}
