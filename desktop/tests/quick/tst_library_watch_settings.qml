pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

FolderCase {
    id: qa
    name: "LibraryWatchSettings"
    readonly property var app: win.store

    function initTestCase() {
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        verify(app.setSetting("reducedMotion", true))
        win.width = 960
        win.height = 620
        win.requestActivate()
        tryCompare(win, "active", true)
    }

    function openLibrarySettings() {
        app.openSettings(0)
        tryVerify(() => !!itemNamed("settingsLibraryWatch"))
        const settingsPage = visibleItem(item => item instanceof SettingsView)
        tryCompare(settingsPage, "settingsContentReady", true)
        return settingsPage
    }

    function activateControl(name, key) {
        tryVerify(() => !!itemNamed(name)?.enabled, 5000, "Expected active " + name)
        const control = itemNamed(name)
        if (key) {
            control.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(control, "activeFocus", true)
        }
        waitForPolish(win)
        const viewport = itemNamed("settingsContent")
        tryVerify(() => {
            const center = control.mapToItem(viewport, control.width / 2, control.height / 2)
            return control.visible && control.enabled && control.width > 0 && control.height > 0
                && center.x >= 0 && center.x < viewport.width && center.y >= 0 && center.y < viewport.height
        }, 3000, name + " must be inside the Settings viewport")
        if (key) keyClick(key)
        else mouseClick(control)
    }

    function test_presentation_is_off_by_default_and_uses_aggregate_counts() {
        const page = openLibrarySettings()
        const setting = itemNamed("settingsLibraryWatchPreference")
        const toggle = itemNamed("settingsLibraryWatch")
        compare(setting.title, "Detectar cambios automáticamente")
        compare(toggle.Accessible.name, setting.title)
        compare(toggle.Accessible.role, Accessible.CheckBox)
        verify(toggle.Accessible.description.includes("Escanear cambios"))
        compare(toggle.checked, false)
        if (!testLibraryWatchOptIn) verify(!toggle.enabled, "Smoke cannot opt in to watching")

        const unavailable = page.libraryWatchSummary({available: false})
        verify(unavailable.includes("no está disponible"))
        const aggregate = page.libraryWatchSummary({
            available: true, preferred: true, active: true, support: "available",
            watching: 1, unsupported: 2, missing: 1, paths: ["C:/never-show/Some profile"]
        })
        verify(aggregate.includes("1 carpeta"))
        verify(aggregate.includes("no admiten detección automática"))
        verify(aggregate.includes("no se pueden vigilar ahora"))
        verify(!aggregate.includes("never-show"))
        const waiting = page.libraryWatchSummary({
            available: true, preferred: true, active: false, support: "pending", pending: true
        })
        verify(waiting.includes("Preparando"))
        verify(!waiting.includes("Detectando cambios"))
        const unsupported = page.libraryWatchSummary({
            available: true, preferred: true, active: false, support: "unsupported", unsupported: 2
        })
        verify(unsupported.includes("no está disponible"))
        verify(!unsupported.includes("Detectando cambios"))
        if (!testLibraryWatchOptIn)
            capture("biblioteca-deteccion-no-disponible")
        app.go("home")
    }

    function test_switch_watches_new_files_and_keeps_manual_scan_available() {
        if (!testLibraryWatchOptIn) skip("The native watcher is tested with an explicitly isolated Qt fixture")
        verify(Qt.platform.os === "windows")
        verify(core.libraryWatchStatus.available)
        verify(!app.internetEnabled)
        verify(app.addFolder(musicFolder))
        tryVerify(() => app.trackCount === 1 && !app.scanning, 15000)
        openLibrarySettings()
        compare(itemNamed("settingsLibraryWatch").checked, false)
        compare(core.libraryWatchStatus.preferred, false)
        compare(core.libraryWatchStatus.active, false)

        activateControl("settingsLibraryWatch", Qt.Key_Space)
        tryVerify(() => core.libraryWatchStatus.preferred && core.libraryWatchStatus.active, 12000)
        tryVerify(() => core.libraryWatchStatus.watching === 1, 12000)
        tryCompare(itemNamed("settingsLibraryWatch"), "checked", true)
        verify(itemNamed("settingsLibraryWatch").Accessible.description.includes("1 carpeta"))
        capture("biblioteca-autoescaneo-vigilando-carpeta")

        verify(fixture.writeLibraryWatchTrack(false))
        tryVerify(() => app.trackCount === 2 && !app.scanning, 15000,
                  "The WAV must appear after enabling the real watcher, without a scan command")
        verify(app.tracks.some(track => track.title === "Cambio automático"))

        activateControl("settingsLibraryWatch", Qt.Key_Return)
        tryVerify(() => !core.libraryWatchStatus.preferred && !core.libraryWatchStatus.active
                     && core.libraryWatchStatus.watching === 0, 10000)
        tryCompare(itemNamed("settingsLibraryWatch"), "checked", false)
        verify(fixture.writeLibraryWatchTrack(true))
        wait(3000)
        compare(app.trackCount, 2, "With the switch off the new file remains unindexed before a manual scan")
        verify(!app.scanning)

        activateControl("settingsScanChanges", Qt.Key_Return)
        tryVerify(() => app.trackCount === 3 && !app.scanning, 15000)
        verify(app.tracks.some(track => track.title === "Cambio manual"))
        compare(core.libraryWatchStatus.preferred, false)
        capture("biblioteca-escaneo-manual-disponible")
    }
}
