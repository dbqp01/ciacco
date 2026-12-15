pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

FolderCase {
    name: "GlassRefreshBudget"

    Component {
        id: sample
        Item {
            property alias moving: backdrop.backdropMoving
            property alias glass: glass
            width: 120
            height: 80
            Rectangle {
                id: backdrop
                property bool backdropMoving: false
                anchors.fill: parent
                color: "#332c52"
            }
            GlassSurface {
                id: glass
                anchors.fill: parent
                backdropSource: backdrop
            }
        }
    }

    SignalSpy { id: refreshes; signalName: "triggered" }
    function test_still_hidden_reduced_and_live() {
        verify(win.store.isReady, win.store.bootError)
        win.store.finishOnboarding()
        win.requestActivate()
        tryCompare(win, "active", true)
        const previousMotion = Theme.motion
        const previousGlass = Theme.glassBlur
        try {
            Theme.motion = true
            Theme.glassBlur = true
            const stage = createTemporaryObject(sample, win.contentItem)
            const timer = findChild(stage, "glassRefresh")
            verify(!!timer)
            refreshes.target = timer
            verify(refreshes.valid)
            verify(stage.glass.useBlur)
            compare(timer.running, false)
            stage.moving = true
            tryCompare(timer, "running", true)
            tryVerify(() => refreshes.count > 0)
            stage.visible = false
            compare(timer.running, false)
            stage.visible = true
            compare(timer.running, true)
            Theme.motion = false
            compare(timer.running, false)
            Theme.motion = true
            Theme.glassBlur = false
            compare(timer.running, false)
            Theme.glassBlur = true
            stage.moving = false
            compare(timer.running, false)
            refreshes.clear()
            wait(120)
            compare(refreshes.count, 0)
        } finally {
            refreshes.target = null
            Theme.motion = previousMotion
            Theme.glassBlur = previousGlass
        }
    }
}
