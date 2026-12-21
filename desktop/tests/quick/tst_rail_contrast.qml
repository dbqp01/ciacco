pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "RailContrast"
    readonly property var app: win.store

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
        verify(app.setSetting("theme", "dark"))
        win.width = 1130
        win.height = 690
        const folder = fixture.createHighlightsFixture()
        verify(folder)
        waitForPolish(sampleCover)
        verify(shell.captureWindow(sampleCover, shell.localFolderPath(folder) + "/cover.png"))
        sampleCover.hide()
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(app.addFolder(folder))
        tryCompare(app, "trackCount", 2, 10000)
        tryVerify(() => app.scanJob?.state === "done", 10000)
        verify(app.setSetting("followAlbumCoverColor", true))
        verify(app.setSetting("autoAnalyzeAfterScan", false))
        app.playTracksList(app.albumTracks(app.albums[0].albumKey), 0)
        tryVerify(() => !!app.currentTrack?.artworkId)
        app.pause()
        tryCompare(app, "paused", true)
        tryCompare(Theme, "hasAmbientColor", true)
        const expected = Qt.color("#402055")
        tryVerify(() => [Theme.accent.r-expected.r, Theme.accent.g-expected.g, Theme.accent.b-expected.b]
                        .every(c => Math.abs(c) <= .02), 10000)
        win.contentItem.forceActiveFocus()
        const rail = itemNamed("collectionRail")
        const activeRoute = findChild(rail, "rail-genres")
        rail.reveal(activeRoute)
        mouseClick(activeRoute)
        tryCompare(activeRoute, "active", true)
        tryCompare(app, "section", "library")
        tryCompare(app, "libraryTab", "genres")
        win.contentItem.forceActiveFocus()
        // Clear the scan notification before recording the untouched cover palette.
        if (captureDir.length > 0) { wait(2300); capture("portada-violeta-real"); }
    }

    function mix(top, bottom) {
        return Qt.rgba(top.r*top.a + bottom.r*(1-top.a),
                       top.g*top.a + bottom.g*(1-top.a),
                       top.b*top.a + bottom.b*(1-top.a), 1)
    }
    function lum(color) {
        const values = [color.r, color.g, color.b].map(v =>
            v <= .04045 ? v / 12.92 : ((v+.055)/1.055)**2.4)
        return .2126*values[0] + .7152*values[1] + .0722*values[2]
    }
    function ratio(ink, background) {
        const a = lum(mix(ink, background)), b = lum(background)
        return (Math.max(a,b)+.05)/(Math.min(a,b)+.05)
    }

    function test_alpha_and_neutral_fallback() {
        const transparent = Qt.rgba(0,0,0,0)
        const hue = Qt.rgba(.6,.2,.8,.5)
        const veil = Qt.rgba(.8,0,.2,.5)
        const over = Theme.compositeOn(veil, hue)
        compare(Theme.compositeOn(veil, transparent), veil)
        compare(Theme.compositeOn(transparent, hue), hue)
        fuzzyCompare(over.a,.75,.0001)
        fuzzyCompare(over.r,.733333,.0001)
        fuzzyCompare(over.g,.066667,.0001)
        fuzzyCompare(over.b,.4,.0001)
        const black=Qt.color("#000000"), white=Qt.color("#ffffff")
        compare(Theme.foregroundRatio(black, [white,white]),21)
        compare(Theme.foregroundRatio(Qt.color("#808080"), [black,white]),1)
        const preferred=Qt.color("#c592fb")
        compare(Theme.foregroundOn(preferred,[black,black],4.68,white),preferred)
        const processed=Theme.foregroundOn(Qt.color("#310c51"),[black,black],4.68,white)
        verify(processed.r > processed.g && processed.b > processed.r)
        verify(ratio(processed,black)>=4.68)
    }

    function test_palette_data() {
        const colors={ violet:"#402055", red:"#b51620", yellow:"#f3db15",
                      white:"#fff8eb", black:"#140821", amber:"#ffa521" }
        const rows=[]
        for (const theme of ["dark","light"]) {
            for (const [label,hue] of Object.entries(colors)) {
                for (const compact of [false,true]) {
                    for (const strong of [false,true]) {
                        rows.push({tag:[theme,label,compact?"compacto":"normal",strong?"alto":""].filter(Boolean).join("-"),
                                   theme,label,hue,compact,strong,follow:label!=="amber"})
                    }
                }
            }
        }
        return rows
    }
    function test_palette(row) {
        const rail=itemNamed("collectionRail")
        rail.preferHighContrast=row.strong
        win.width=row.compact?965:1130
        tryCompare(rail,"compact",row.compact)
        verify(app.setSetting("theme",row.theme))
        verify(app.setSetting("followAlbumCoverColor",row.follow))
        verify(app.setSetting("accentColor",row.hue))
        if(row.follow)
            app.cachePalette(app.currentTrack.artworkId,{accent:row.hue})
        tryCompare(Theme,"accentColor",Qt.color(row.hue))
        tryCompare(Theme,"light",row.theme==="light")
        const clicked=findChild(rail,"rail-genres")
        rail.reveal(clicked)
        mouseClick(clicked)
        tryCompare(clicked,"active",true)
        tryCompare(clicked,"glyphVisible",true)
        compare(clicked.Accessible.selected,true)
        const mark=itemNamed("railSelectionMark")
        const glyph=findChild(clicked,"railNavGlyph")
        const title=findChild(clicked,"railNavTitle")
        const badge=findChild(clicked,"railBadge")
        const label=findChild(clicked,"railBadgeLabel")
        const dot=findChild(clicked,"railStatusDot")
        verify(mark && glyph && title && badge && label && dot)
        clicked.showDot=true
        verify(dot.visible && glyph.visible)
        verify(title.visible)
        clicked.badge="2"
        compare(badge.visible,!row.compact)
        const pinned=findChild(rail,"rail-settings")
        const pinnedGlyph=findChild(pinned,"railNavGlyph")
        const pinnedTitle=findChild(pinned,"railNavTitle")
        verify(!pinned.active && !pinned.Accessible.selected)

        // Compare the foregrounds actually painted by the instrumented
        // controls, independently compositing each plausible layer and tint.
        const tone=rail.railInk
        let glyphMin=Infinity, markerMin=Infinity, textMin=Infinity, dotMin=Infinity,
            restGlyphMin=Infinity, restTextMin=Infinity, focusMin=Infinity
        for (const under of ["#000000","#ffffff","#26083d","#ff0000","#ffeb00","#0063ff"]) {
            const a=mix(tone.washTop,Qt.color(under)), b=mix(tone.washBottom,Qt.color(under))
            for (const offset of [0,.23,.55,.78,1]) {
                const railBg=Qt.rgba(a.r+(b.r-a.r)*offset,a.g+(b.g-a.g)*offset,a.b+(b.b-a.b)*offset,1)
                for(const back of [railBg,mix(tone.glow,railBg),tone.shadowFill]){
                    for (const skin of [back,mix(tone.pill,back)]) {
                        const hovered=mix(Theme.hover,skin)
                        glyphMin=Math.min(glyphMin,ratio(glyph.ink,skin))
                        markerMin=Math.min(markerMin,ratio(mark.color,skin))
                        dotMin=Math.min(dotMin,ratio(dot.color,skin),ratio(dot.color,hovered))
                        textMin=Math.min(textMin,ratio(title.color,skin),ratio(label.color,mix(badge.color,skin)))
                        restGlyphMin=Math.min(restGlyphMin,ratio(pinnedGlyph.ink,skin),ratio(tone.hoveredGlyph,hovered))
                        restTextMin=Math.min(restTextMin,ratio(pinnedTitle.color,skin),ratio(tone.title,hovered))
                        focusMin=Math.min(focusMin,ratio(tone.focus,skin),ratio(tone.focus,hovered))
                    }
                }
            }
        }
        const controlTarget=row.strong?4.5:3
        const textTarget=row.strong?7:4.5
        const ratios=[glyphMin,markerMin,dotMin,restGlyphMin,focusMin,textMin,restTextMin]
        console.log("RAIL_METRIC",row.tag,ratios.map(v=>v.toFixed(2)).join(" "))
        verify(Math.min(glyphMin,markerMin,dotMin,restGlyphMin,focusMin)>=controlTarget,ratios)
        verify(Math.min(textMin,restTextMin)>=textTarget,ratios)
        if (row.follow)
            compare(Theme.ambientColor,Qt.color(row.hue))
        compare(Theme.accent,Qt.color(row.hue))

        clicked.enabled=false
        compare(glyph.parent.opacity,.48)
        clicked.enabled=true
        compare(glyph.parent.opacity,1)
        const previous=findChild(rail,"rail-favorites")
        rail.reveal(previous)
        previous.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(previous,"activeFocus",true)
        keyClick(Qt.Key_Tab)
        tryVerify(()=>clicked.visualFocus)
        compare(clicked.background.border.width,row.strong?3:2)
        compare(clicked.background.border.color,tone.focus)
        clicked.showDot=false
        clicked.badge=""
        win.contentItem.forceActiveFocus()
        if(!row.strong && (row.label==="violet" || row.label==="red" && !row.compact || row.label==="yellow" && row.compact))
            capture(row.tag)
    }
    function test_motion_and_hit_target() {
        const rail=itemNamed("collectionRail")
        rail.preferHighContrast=false
        const entry=findChild(rail,"rail-genres")
        const glyph=findChild(entry,"railNavGlyph")
        verify(app.setSetting("reducedMotion",false))
        tryCompare(Theme,"motion",true)
        rail.reveal(entry)
        tryCompare(entry,"glyphVisible",true)
        mouseMove(entry.parent,3,3)
        const start=entry.mapToItem(rail,0,0)
        const hit=Qt.size(entry.width,entry.height)
        mouseMove(entry,entry.width/2,entry.height/2)
        tryCompare(entry.gesture,"action","hover")
        tryVerify(()=>entry.gesture.approach>.25 && glyph.pathData!==glyph.restPath)
        compare(entry.mapToItem(rail,0,0),start)
        compare(Qt.size(entry.width,entry.height),hit)
        tryCompare(entry.gesture,"running",false)
        compare(glyph.pathData,glyph.restPath)
        verify(app.setSetting("reducedMotion",true))
        tryCompare(Theme,"motion",false)
    }
}
