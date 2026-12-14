import QtQuick
import QtQuick.Window
import QtTest
import Ciacco.Desktop

TestCase {
    name: "GlassSurface"
    when: windowShown && demo.visible

    Window {
        id: demo
        visible: true
        width: 200
        height: 100
        Rectangle {
            id: backdrop
            width: 80
            height: 80
            color: "red"
        }
        GlassSurface {
            id: panel
            x: 100
            width: 80
            height: 80
            backdropSource: backdrop
            backdropX: 0
            tint: useBlur ? "transparent" : "#0c6038"
            topHighlight: false
        }
    }

    function pixel() {
        const image = grabImage(demo.contentItem)
        const x = Math.round(image.width * 0.70)
        const y = Math.round(image.height * 0.40)
        return { r: image.red(x, y), g: image.green(x, y), b: image.blue(x, y) }
    }

    function test_follow_updates_without_polling() {
        demo.requestActivate()
        tryCompare(demo, "active", true)
        const original = Theme.glassBlur
        try {
            Theme.glassBlur = true
            const shaders = panel.GraphicsInfo.api !== GraphicsInfo.Software
                         && panel.GraphicsInfo.api !== GraphicsInfo.Unknown
            tryCompare(panel, "useBlur", shaders)
            compare(panel.followBackdrop, shaders)
            verify(!Array.from(panel.resources).some(obj => obj instanceof Timer && obj.repeat))
            if (shaders) {
                tryVerify(() => { const p = pixel(); return p.r > p.b + 10 })
                backdrop.color = "blue"
                tryVerify(() => { const p = pixel(); return p.b > p.r + 10 })
            }
            Theme.glassBlur = false
            compare(panel.followBackdrop, false)
            tryVerify(() => pixel().g === 96)
            Theme.glassBlur = true
            panel.visible = false
            compare(panel.followBackdrop, false)
            panel.visible = true
            compare(panel.followBackdrop, shaders)
            panel.backdropSource = null
            compare(panel.useBlur, false)
        } finally {
            panel.backdropSource = backdrop
            backdrop.color = "red"
            Theme.glassBlur = original
        }
    }
}
