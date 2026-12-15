pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    id: t
    name: "DockLife"
    readonly property var s: win.store
    readonly property bool wide: captureDir.indexOf("frames100") > 0
    readonly property bool before: captureDir.indexOf("before") >= 0
    readonly property string style: captureDir.indexOf("solid") >= 0 ? "solid" :
        captureDir.indexOf("duo") >= 0 ? "duo" : "line"
    SignalSpy { id: frames; target: t.win; signalName: "frameSwapped" }
    function initTestCase() {
        verify(s.isReady, s.bootError)
        s.finishOnboarding()
        verify(s.setSetting("downloadArtistInformation",false))
        verify(s.setSetting("downloadLyricsOnline",false))
        verify(s.setSetting("reducedMotion",false))
        verify(s.setSetting("liteMode",false))
        verify(shell.saveIconFamily(style))
        tryCompare(Theme,"iconFamily",style)
        win.width = wide ? 1400 : 960
        win.height = wide ? 926 : 620
        win.requestActivate()
        tryCompare(s,"onboardingOpen",false)
        const folder=fixture.createHighlightsFixture()
        verify(folder && s.addFolder(folder))
        tryCompare(s,"trackCount",2,10000)
        tryVerify(()=>s.scanJob?.state === "done",10000)
        const songs=s.albumTracks(s.albums[0].albumKey)
        s.playTracksList([songs[0],songs[1],songs[0],songs[1]],0)
        tryCompare(s,"currentQueueIndex",0)
        s.pause()
        tryCompare(s,"paused",true)
        s.seekTo(560)
        tryCompare(s,"positionMs",560)
        s.go("home")
        wait(3000)
    }
    function entries() { return s.queue.map(x=>x.entryId).join(",") }
    function point(item) { return item.mapToItem(win.contentItem,0,0) }
    function away() { mouseMove(win.contentItem,1,1); }
    function record(tag,input,elapse) {
        if (!captureDir) return;
        const start=Date.now()
        const events=[]
        let n=0
        let fired=0
        let slip=0
        while (Date.now() - start < elapse + slip) {
            while (fired < input.length && Date.now()-start >= input[fired][0] + slip) {
                input[fired][1]()
                const actual = Date.now() - start
                events.push(actual)
                // If a screenshot is late, keep the next independent input
                // separated; never synthesize frames or slow QML animations.
                slip = actual - input[fired][0]
                fired++
            }
            const ms = Date.now()-start
            const path = captureDir + "/" + tag + "-" + String(n).padStart(3,"0") + "-" + String(ms).padStart(4,"0") + ".bmp"
            ++n
            verify(shell.captureWindow(win,path),tag)
            wait(8)
        }
        compare(fired,input.length)
        console.info("REC",tag,"frames",n,"durationMs",Date.now()-start,"eventMs",events.join(","))
    }
    function test_native_hover_click_and_reduce() {
        const clock=itemNamed("dockSleep") || visibleItem(item => item.icon === "timer")
        const open=itemNamed("dockQueue")
        verify(clock && open)
        const anchor=point(clock)
        const queueAnchor=point(open)
        const original=entries()
        away()
        if (!captureDir) {
            // CI runs no screenshot loop. Exercise the same native inputs
            // and assert eventual disposal of the two consequence cues.
            mouseMove(clock)
            verify(clock.microPhase < 1)
            compare(s.sleepMode.kind,"off")
            mouseClick(clock)
            tryVerify(()=>findChild(clock,"dockSleepMenu")?.visible)
            verify(clock.openEcho > 0)
            keyClick(Qt.Key_Escape)
            tryCompare(clock,"openEcho",0)
            away()
        }
        record("01-reloj", [
            [320,()=>{ mouseMove(clock); if (!before) verify(clock.microPhase < 1); }],
            [720,()=>{ mouseClick(clock); compare(s.sleepMode.kind,"off");
                if (!before) {
                    const menu=findChild(clock,"dockSleepMenu");
                    verify(menu && menu.visible);
                    verify(clock.openEcho > 0);
                } }],
            [1145,()=>{ keyClick(Qt.Key_Escape); away(); }]
        ],1620)
        compare(point(clock),anchor)
        compare(s.sleepMode.kind,"off")
        s.queueOpen=false
        record("02-cola", [
            [330,()=>{ mouseMove(open); if (!before) verify(open.microPhase < 1); }],
            [695,()=>{ mouseClick(open); verify(s.queueOpen); }],
            [695,()=>{ away(); }]
        ],1730)
        compare(point(open),queueAnchor)
        compare(entries(),original)
        compare(s.currentQueueIndex,0)
        compare(s.positionMs,560)
        if(s.queueOpen) s.queueOpen=false
        wait(300)
        if (before) return
        const menu=findChild(clock,"dockSleepMenu")
        verify(menu && !menu.visible)
        compare(clock.openEcho,0)
        // Release outside: the bounce can be interrupted without opening or arming.
        mouseMove(clock)
        mousePress(clock)
        away()
        mouseRelease(win.contentItem,1,1)
        verify(!menu.visible)
        compare(s.sleepMode.kind,"off")
        wait(100)
        mouseMove(clock)
        verify(clock.microPhase < 1)
        wait(55)
        away()
        wait(34)
        const previous=clock.microPhase
        mouseMove(clock)
        verify(clock.microPhase >= previous, "A fast return should not snap back to the first pose")
        wait(310)
        tryVerify(()=>!clock.microBusy)
        compare(clock.microPhase,1)
        away()
        clock.forceActiveFocus(Qt.TabFocusReason)
        verify(!clock.microBusy)
        keyClick(Qt.Key_Return)
        tryCompare(menu,"visible",true)
        compare(s.sleepMode.kind,"off")
        compare(clock.openEcho,0)
        verify(!clock.microBusy)
        keyClick(Qt.Key_Escape)
        tryCompare(menu,"visible",false)
        tryCompare(clock,"activeFocus",true)
        open.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(s,"queueOpen",true)
        const panel=itemNamed("queueDrawer")
        compare(panel.peekEntry,"")
        compare(panel.peekStrength,0)
        compare(entries(),original)
        s.queueOpen=false
        wait(300)
        mouseClick(open)
        verify(s.queueOpen)
        verify(panel.peekEntry === s.queue[1].entryId)
        compare(entries(),original)
        compare(s.currentQueueIndex,0)
        s.queueMove(1,2)
        compare(panel.peekEntry,"")
        compare(panel.peekStrength,0)
        s.queueMove(2,1)
        compare(entries(),original)
        s.queueOpen=false
        away()
        mouseMove(clock)
        verify(clock.microBusy)
        verify(s.setSetting("reducedMotion",true))
        tryVerify(()=>!clock.microBusy)
        compare(clock.microPhase,1)
        away()
        mouseMove(open)
        verify(!open.microBusy)
        mouseClick(open)
        verify(s.queueOpen)
        compare(panel.peekStrength,0)
        compare(entries(),original)
        compare(s.sleepMode.kind,"off")
        s.queueOpen=false
        away()
        wait(1000)
        frames.clear()
        wait(650)
        console.info("IDLE",frames.count,"still frames over 650ms")
        // An exposed offscreen window can get an unrelated final redraw.
        verify(frames.count <= 1, "Idle window should not sustain rendering")
        verify(!clock.microBusy && !open.microBusy)
        compare(panel.peekStrength,0)
    }
}
