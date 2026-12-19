import QtQuick
import QtTest

FolderCase {
    name: "HomeClock"

    function test_refreshes_after_navigation_and_updates_visible_greeting() {
        const app = win.store
        verify(app.isReady, app.bootError)
        app.finishOnboarding()
        win.requestActivate()
        tryCompare(win, "active", true)

        const clock = findChild(app, "homeClockTimer")
        verify(!!clock)
        app.go("sources")
        tryCompare(clock, "running", false)
        app.homeClock = new Date(2000, 0, 1, 3, 18)
        compare(app.greeting, "Buenas noches")

        app.go("home")
        tryCompare(clock, "running", true)
        tryVerify(() => Math.abs(Date.now() - app.homeClock.getTime()) < 5000)
        tryVerify(() => itemNamed("homeGreeting")?.text === app.greeting)

        // Exercise the local clock boundary without setting the OS clock or waiting an hour.
        for (const [hours, minutes, label] of [[5, 59, "Buenas noches"], [6, 0, "Buenos días"],
             [11, 21, "Buenos días"], [12, 0, "Buenas tardes"], [20, 0, "Buenas noches"]]) {
            app.homeClock = new Date(2000, 0, 1, hours, minutes)
            compare(itemNamed("homeGreeting").text, label)
        }
        compare(app.todayLabel, "SÁBADO, 1 DE ENERO")
        app.homeClock = new Date(2000, 0, 2, 0, 0)
        compare(app.todayLabel, "DOMINGO, 2 DE ENERO")
    }
}
