pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "StudioWorkbench"

    readonly property int verseIndex: 6
    readonly property var timings: [1240, 1250, 1630, 2040, 2550, 2930]
    readonly property var tokens: ["Voces ", "Voces ", "el ", "pulso ", "vuelve ", "hoy"]

    function time(ms) {
        return String(Math.floor(ms / 60000)).padStart(2, "0") + ":"
            + String(Math.floor(ms / 1000) % 60).padStart(2, "0") + "."
            + String(Math.floor(ms / 10) % 100).padStart(2, "0")
    }

    function originalLrc() {
        const lines = Array.from({length: verseIndex}, (_, i) => "[" + time(i * 200) + "]Entrada " + (i + 1))
        lines.push("[" + time(timings[0]) + "]" + tokens.map((token, i) => "<" + time(timings[i]) + ">" + token).join(""))
        for (let i = 0; i < 55; ++i)
            lines.push("[" + time(3490 + i * 540) + "]Coda " + (i + 1))
        return lines.join("\r\n")
    }

    function asciiHex(value) {
        return Array.from(value, ch => ch.charCodeAt(0).toString(16).padStart(2, "0")).join("")
    }

    function open() {
        win.requestActivate()
        tryCompare(win, "active", true)
        win.store.studioOpen = true
        tryVerify(() => itemNamed("lyricsStudio") !== null)
        const e = itemNamed("lyricsStudio")
        tryCompare(e, "activeFocus", true)
        tryCompare(e, "editable", true)
        return e
    }

    function initTestCase() {
        const store = win.store
        verify(store.isReady, store.bootError)
        store.finishOnboarding()
        verify(store.setSetting("downloadLyricsOnline", false))
        verify(store.setSetting("downloadArtistInformation", false))
        verify(store.setSetting("reducedMotion", true))
        verify(store.setSetting("saveLyricsToLrc", true))
        win.requestActivate()
        tryCompare(win, "active", true)
        verify(store.addFolder(musicFolder))
        tryCompare(store, "trackCount", 1, 10000)
        store.playTrack(store.tracks[0])
        tryCompare(store, "currentId", store.tracks[0].id)
        store.pause()
        store.openNowPlaying()
        tryCompare(store, "lyricsLoading", false)
        verify(store.saveLyrics(originalLrc(), true))
        store.ensureLyrics(false)
        tryCompare(store, "lyricsLoading", false)
        tryVerify(() => store.lyricLines.length === verseIndex + 56)
    }

    function test_focus_listen_adjust_and_save() {
        const store = win.store
        win.width = 960
        win.height = 620
        verify(store.setSetting("theme", "dark"))
        store.seekTo(timings[0])
        tryCompare(store, "positionMs", timings[0])
        const e = open()
        const disk = asciiHex(originalLrc())
        compare(fixture.studioFixtureSidecarHex(false), disk)
        compare(fixture.studioFixtureSidecarHex(true), "")
        compare(e.selectedLine, verseIndex)
        compare(e.words.length, 6)
        compare(e.words[0].timeMs, timings[0])
        compare(e.words[1].timeMs, timings[1])
        verify(!e.dirty)
        const list = itemNamed("studioLines")
        verify(list.count > 50 && list.contentItem.children.length < list.count)
        list.positionViewAtIndex(58, ListView.Contain)
        tryVerify(() => itemNamed("studioLine58") !== null)
        const end = itemNamed("studioLine58")
        end.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(e.selectedLine, 58)
        list.positionViewAtIndex(verseIndex, ListView.Contain)
        tryVerify(() => itemNamed("studioLine" + verseIndex) !== null)
        mouseClick(itemNamed("studioLine" + verseIndex))
        compare(e.selectedLine, verseIndex)
        verify(!e.dirty)
        const ruler = itemNamed("studioRuler")
        const high = ruler.labels.filter(s => !!s).sort((a,b) => a.x - b.x)
        verify(high.length >= 2 && high.length < e.words.length)
        for (let i = 1; i < high.length; ++i)
            verify(high[i-1].x + high[i-1].width <= high[i].x, "Cue labels may not overlap")

        // Click the second of two very close cues, then use the roving word
        // focus. Neither changing selection nor following sound edits data.
        const close = itemNamed("studioWord1")
        tryVerify(() => close && close.visible && close.width > 20)
        const first = itemNamed("studioWord0")
        tryVerify(() => first && (close.x > first.x + first.width || close.y > first.y + first.height))
        waitForPolish(win)
        mouseClick(close)
        compare(e.selectedWord, 1)
        compare(e.selectedTime, timings[1])
        compare(close.Accessible.selected, true)
        compare(itemNamed("studioText").text, "Voces")
        verify(!!ruler.labels[1] && !ruler.labels[0])
        keyClick(Qt.Key_Right)
        compare(e.selectedWord, 2)
        tryCompare(itemNamed("studioWord2"), "activeFocus", true)
        mouseClick(itemNamed("studioAudition"))
        tryCompare(store, "positionMs", timings[2] - 450)
        compare(e.selectedWord, 2)
        compare(e.selectedLine, verseIndex)
        verify(store.paused && !store.playing && !e.dirty)
        compare(fixture.studioFixtureSidecarHex(false), disk)

        const play = itemNamed("studioPlay")
        mouseClick(play)
        tryCompare(store, "playing", true)
        mouseClick(play)
        tryCompare(store, "paused", true)
        compare(e.selectedWord, 2)
        compare(e.selectedLine, verseIndex)

        mouseClick(itemNamed("studioWord3"))
        compare(e.selectedWord, 3)
        const field = itemNamed("studioText")
        mouseClick(field)
        tryCompare(field, "activeFocus", true)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        for (const letter of "ritmo") keyClick(letter)
        compare(e.marker.text, "ritmo")
        mouseClick(itemNamed("studioNudge10"))
        compare(e.selectedTime, 2050)
        mouseClick(itemNamed("studioNudge-100"))
        compare(e.selectedTime, 1950)
        store.seekTo(2090)
        tryCompare(store, "positionMs", 2090)
        capture("studio-compacto-edicion")
        mouseClick(itemNamed("studioMarkNow"))
        compare(e.words[3].timeMs, 2090)
        compare(e.selectedWord, 4)
        verify(e.dirty && itemNamed("studioDirty"))
        compare(fixture.studioFixtureSidecarHex(false), disk)
        keyClick(Qt.Key_Escape)
        const popup = findChild(e, "studioConfirmDiscard")
        tryCompare(popup, "opened", true)
        mouseClick(findChild(e, "studioCancel"))
        tryCompare(popup, "opened", false)
        verify(e.dirty && store.studioOpen)
        compare(e.words[3].timeMs, 2090)

        const expected = e.buildLrc()
        mouseClick(itemNamed("studioSave"))
        tryCompare(store, "studioOpen", false)
        tryVerify(() => !store.lyricsLoading && store.lyricLines.some(line => line.words.some(word => word.text === "ritmo")))
        compare(fixture.studioFixtureSidecarHex(false), asciiHex(expected))
        compare(fixture.studioFixtureSidecarHex(true), disk)
        const edited = store.lyricLines.findIndex(line => line.words.some(word => word.text === "ritmo"))
        verify(edited >= 0)
        const reopened = open()
        reopened.selectLine(edited)
        compare(reopened.words[3].timeMs, 2090)
        compare(reopened.words[3].text, "ritmo")
        compare(reopened.draft.length, verseIndex + 56)
        verify(!reopened.dirty)
        win.width = 1400
        win.height = 900
        verify(store.setSetting("theme", "light"))
        capture("studio-amplio-reabierto")
        keyClick(Qt.Key_Escape)
        tryCompare(store, "studioOpen", false)
        compare(fixture.studioFixtureSidecarHex(true), disk)
    }
}
