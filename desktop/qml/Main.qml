import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import QtQuick.Window
import Ciacco.Desktop

Window {
    id: win

    width: 1280
    height: 800
    minimumWidth: 960
    minimumHeight: 620
    visible: true
    color: Theme.bg
    title: "Ciacco"
    flags: Qt.Window | Qt.FramelessWindowHint

    property alias store: app
    property int smokeIndex: -1
    property bool smokeDone: false

    readonly property bool maximized: visibility === Window.Maximized
    readonly property string sectionLabel: {
        if (app.studioOpen) return qsTr("Lyrics Studio");
        if (app.nowPlayingOpen) return qsTr("En reproducción");
        if (app.searchOpen || app.section === "search") return qsTr("Buscar");
        switch (app.section) {
        case "library": return qsTr("Biblioteca");
        case "artists": return qsTr("Artistas");
        case "genres": return qsTr("Géneros");
        case "settings": return qsTr("Ajustes");
        default: return qsTr("Inicio");
        }
    }

    Store { id: app }

    function pad2(value) {
        return value < 10 ? "0" + value : String(value);
    }

    function captureSmoke(name) {
        if (captureDir.length === 0) {
            return;
        }
        shell.captureWindow(win, captureDir + "/" + pad2(smokeIndex + 1) + "-" + name + ".png");
    }

    readonly property var smokeSteps: [
        {
            name: "onboarding",
            run: function () {
                return app.onboardingOpen;
            }
        },
        {
            name: "home",
            run: function () {
                if (app.onboardingOpen) {
                    app.finishOnboarding();
                }
                app.closeOverlays();
                app.searchOpen = false;
                app.section = "home";
                return true;
            }
        },
        {
            name: "library-songs",
            run: function () {
                app.libraryTab = "songs";
                app.selectedAlbumKey = "";
                app.section = "library";
                return true;
            }
        },
        {
            name: "play",
            run: function () {
                if (app.tracks.length > 0) {
                    app.playTrack(app.sortedTracks[0] || app.tracks[0]);
                }
                return true;
            }
        },
        {
            name: "library-albums",
            run: function () {
                app.libraryTab = "albums";
                return true;
            }
        },
        {
            name: "library-folders",
            run: function () {
                app.libraryTab = "folders";
                return true;
            }
        },
        {
            name: "artists",
            run: function () {
                app.selectedArtist = "";
                app.section = "artists";
                return true;
            }
        },
        {
            name: "genres",
            run: function () {
                app.selectedGenre = "";
                app.section = "genres";
                return true;
            }
        },
        {
            name: "search",
            run: function () {
                app.searchQuery = "";
                app.openSearch();
                return true;
            }
        },
        {
            name: "settings-biblioteca",
            run: function () {
                app.closeSearch();
                app.openSettings(0);
                return true;
            }
        },
        {
            name: "settings-audio",
            run: function () {
                app.openSettings(1);
                return true;
            }
        },
        {
            name: "settings-apariencia",
            run: function () {
                app.openSettings(3);
                return true;
            }
        },
        {
            name: "settings-sync",
            run: function () {
                app.openSettings(5);
                return true;
            }
        },
        {
            name: "settings-acerca",
            run: function () {
                app.openSettings(8);
                return true;
            }
        },
        {
            name: "queue",
            run: function () {
                app.openSettings(0);
                app.queueOpen = true;
                return true;
            }
        },
        {
            name: "equalizer",
            run: function () {
                app.queueOpen = false;
                app.eqOpen = true;
                return true;
            }
        },
        {
            name: "nowplaying",
            run: function () {
                app.eqOpen = false;
                if (!app.currentTrack) {
                    return false;
                }
                app.nowPlayingOpen = true;
                return true;
            }
        },
        {
            name: "lyrics-studio",
            run: function () {
                app.nowPlayingOpen = false;
                if (!app.currentTrack) {
                    return false;
                }
                app.studioOpen = true;
                return true;
            }
        },
        {
            name: "lyrics-ai",
            run: function () {
                app.closeOverlays();
                app.go("lyrics");
                return true;
            }
        },
        {
            name: "home-playing",
            run: function () {
                if (!app.currentTrack) return false;
                app.closeOverlays();
                app.go("home");
                return true;
            }
        },
        {
            name: "search-radio",
            run: function () {
                if (!Qt.application.arguments.includes("--smoke-radio")) return false;
                app.studioOpen = false;
                app.nowPlayingOpen = false;
                app.searchQuery = "";
                app.openSearch();
                app.searchPlugin("internet-radio", "", "track", 0);
                return true;
            }
        }
    ]

    function runSmokeStep() {
        smokeIndex += 1;
        if (smokeIndex >= smokeSteps.length) {
            smokeDone = true;
            smokeFinish.start();
            return;
        }
        const step = smokeSteps[smokeIndex];
        const accepted = step.run();
        if (accepted === false) {
            runSmokeStep();
            return;
        }
        smokeCapture.start();
    }

    Timer {
        id: smokeStartTimer
        interval: 1200
        onTriggered: {
            if (!smokeDone) {
                if (Qt.application.arguments.includes("--smoke-compact")) {
                    win.width = win.minimumWidth;
                    win.height = win.minimumHeight;
                }
                win.runSmokeStep();
            }
        }
    }

    Timer {
        id: smokeCapture
        interval: 460
        onTriggered: {
            const step = win.smokeIndex >= 0 && win.smokeIndex < win.smokeSteps.length
                         ? win.smokeSteps[win.smokeIndex] : null;
            if (step && step.name === "search-radio") {
                if (app.pluginSearching) {
                    smokeCapture.restart();
                    return;
                }
                if (!app.activeSource || app.pluginSearchResults.length !== 3 || app.pluginSearchError) {
                    console.error("Radio smoke failed", app.pluginSearchError, app.pluginSearchResults.length);
                    Qt.exit(4);
                    return;
                }
            }
            if (step) {
                win.captureSmoke(step.name);
            }
            smokeStepTimer.start();
        }
    }

    Timer {
        id: smokeStepTimer
        interval: 260
        onTriggered: win.runSmokeStep()
    }

    Timer {
        id: smokeFinish
        interval: 320
        onTriggered: Qt.quit()
    }

    Component.onCompleted: {
        if (smokeMode) {
            width = 1536;
            height = 864;
            smokeStartTimer.start();
        }
    }

    // ----- Scene host (backdrop + views) captured by floating PlaybackBar glass -----
    Item {
        id: glassScene
        anchors.fill: parent

    // ----- Background ambience (captured by Sidebar & drawer GlassSurface) -----
    Item {
        id: stageBackdrop
        anchors.fill: parent

        Rectangle {
            anchors.fill: parent
            color: Theme.bg
            Behavior on color { ColorAnimation { duration: Theme.durSlow } }
        }

        // Exact v4.6.1 top-edge vertical ambient wash over pure AMOLED #000000 (never a giant blob)
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 240
            visible: Theme.hasAmbientColor && !app.nowPlayingOpen && !app.studioOpen
            gradient: Gradient {
                GradientStop {
                    position: 0.0
                    color: Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, Theme.dark ? 0.24 : 0.16)
                }
                GradientStop {
                    position: 0.45
                    color: Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, Theme.dark ? 0.08 : 0.05)
                }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }

        EffectCanvas {
            anchors.fill: parent
            store: app
            intensity: 0.35
            synOn: !app.nowPlayingOpen && !app.studioOpen && !app.onboardingOpen
        }
    }
    } // end glassScene

    // ----- Title bar -----
    Item {
        id: titleBar
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: Theme.titlebarHeight
        z: 90

        MouseArea {
            anchors.left: parent.left
            anchors.right: windowControlsRow.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            onPressed: win.startSystemMove()
            onDoubleClicked: win.maximized ? win.showNormal() : win.showMaximized()
        }

        Text {
            x: Theme.sidebarWidth + Theme.pagePadding
            anchors.verticalCenter: parent.verticalCenter
            visible: !app.nowPlayingOpen && !app.studioOpen && !app.onboardingOpen
            text: win.sectionLabel
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: 12
            font.weight: 500
        }

        Rectangle {
            anchors.centerIn: parent
            visible: !!app.syncInfo.running
            height: 22
            width: syncBadgeText.implicitWidth + 22
            radius: 11
            color: Theme.accentSoft
            border.width: 1
            border.color: Theme.navActiveBorder

            Row {
                anchors.centerIn: parent
                spacing: 6

                Rectangle {
                    width: 6
                    height: 6
                    radius: 3
                    anchors.verticalCenter: parent.verticalCenter
                    color: Theme.success
                }

                Text {
                    id: syncBadgeText
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Sync LAN activa")
                    color: Theme.ink
                    font.family: Theme.font
                    font.pixelSize: 11
                    font.weight: 600
                }
            }
        }

        Row {
            id: windowControlsRow
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.top: parent.top
            anchors.topMargin: 5
            spacing: 3

            Rectangle {
                width: 38
                height: 22
                radius: Theme.radiusSm
                color: minHover.hovered ? Theme.hover : "transparent"

                AppIcon {
                    anchors.centerIn: parent
                    width: 11
                    height: 11
                    name: "minimize"
                    color: Theme.textSecondary
                }

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: shell.minimize()
                }

                HoverHandler { id: minHover }
            }

            Rectangle {
                width: 38
                height: 22
                radius: Theme.radiusSm
                color: maxHover.hovered ? Theme.hover : "transparent"

                AppIcon {
                    anchors.centerIn: parent
                    width: 10
                    height: 10
                    name: win.maximized ? "restore" : "maximize"
                    color: Theme.textSecondary
                }

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: shell.toggleMaximize()
                }

                HoverHandler { id: maxHover }
            }

            Rectangle {
                width: 38
                height: 22
                radius: Theme.radiusSm
                color: closeHover.hovered ? "#c42b1c" : "transparent"

                AppIcon {
                    anchors.centerIn: parent
                    width: 11
                    height: 11
                    name: "close"
                    color: closeHover.hovered ? "#ffffff" : Theme.textSecondary
                }

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: shell.quit()
                }

                HoverHandler { id: closeHover }
            }
        }
    }

    // ----- Sidebar -----
    Sidebar {
        id: sidebar
        x: 0
        y: 0
        width: Theme.sidebarWidth
        height: win.height - Theme.footerHeight
        store: app
        backdropSource: stageBackdrop
        z: 2
    }

    // ----- Main views -----
    // Inline components pass the required `store` before instantiation;
    // Loader.onLoaded would assign it too late for required properties.
    Component { id: homeViewComponent; HomeView { store: app } }
    Component { id: searchViewComponent; SearchView { store: app } }
    Component { id: libraryViewComponent; LibraryView { store: app } }
    Component { id: artistsViewComponent; ArtistsView { store: app } }
    Component { id: genresViewComponent; GenresView { store: app } }
    Component { id: lyricsAiViewComponent; LyricsAiView { store: app } }
    Component { id: settingsViewComponent; SettingsView { store: app } }

    Loader {
        id: viewLoader
        parent: glassScene
        x: sidebar.width + Math.max(0, (win.width - sidebar.width - 1600) / 2)
        y: Theme.titlebarHeight
        width: Math.min(1600, win.width - sidebar.width)
        height: win.height - Theme.titlebarHeight
        z: 1
        asynchronous: false

        transform: Translate { id: viewShift }

        sourceComponent: {
            if (app.searchOpen || app.section === "search") {
                return searchViewComponent;
            }
            switch (app.section) {
            case "library": return libraryViewComponent;
            case "artists": return artistsViewComponent;
            case "genres": return genresViewComponent;
            case "lyrics": return lyricsAiViewComponent;
            case "settings": return settingsViewComponent;
            default: return homeViewComponent;
            }
        }

        ParallelAnimation {
            id: viewIntro
            NumberAnimation {
                target: viewLoader
                property: "opacity"
                from: 0
                to: 1
                duration: Theme.durMed
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: viewShift
                property: "y"
                from: 18
                to: 0
                duration: Theme.durMed
                easing.type: Easing.OutCubic
            }
        }

        Connections {
            target: app
            function onSectionChanged() { viewIntro.restart(); }
            function onLibraryTabChanged() { if (app.section === "library") viewIntro.restart(); }
            function onSelectedArtistChanged() { if (app.section === "artists") viewIntro.restart(); }
            function onSelectedGenreChanged() { if (app.section === "genres") viewIntro.restart(); }
            function onSearchOpenChanged() { viewIntro.restart(); }
        }
    }

    // ----- Footer -----
    PlaybackBar {
        id: footer
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: Theme.footerHeight
        store: app
        backdropSource: glassScene
        z: 10
        opacity: (app.nowPlayingOpen || app.studioOpen) ? 0 : 1
        visible: opacity > 0.01

        Behavior on opacity {
            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
        }
    }

    // ----- Queue scrim -----
    Rectangle {
        anchors.left: sidebar.right
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        color: "#000000"
        opacity: app.queueOpen ? 0.44 : 0
        visible: opacity > 0.001
        z: 30

        Behavior on opacity {
            NumberAnimation { duration: Theme.durFast }
        }

        MouseArea {
            anchors.fill: parent
            onClicked: app.queueOpen = false
        }
    }

    QueuePanel {
        id: queuePanel
        x: app.queueOpen ? win.width - width : win.width
        y: Theme.titlebarHeight
        width: 372
        height: win.height - Theme.titlebarHeight
        visible: x < win.width - 1
        store: app
        backdropSource: stageBackdrop
        z: 40

        Behavior on x {
            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
        }
    }

    // ----- Equalizer overlay -----
    Rectangle {
        id: eqScrim
        anchors.left: sidebar.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: Math.max(0, win.width - sidebar.width - 472)
        color: "#000000"
        opacity: app.eqOpen ? 0.38 : 0
        visible: opacity > 0.001
        z: 44

        Behavior on opacity {
            NumberAnimation { duration: Theme.durFast }
        }

        MouseArea {
            anchors.fill: parent
            onClicked: app.eqOpen = false
        }
    }

    Component { id: equalizerViewComponent; EqualizerView { store: app; backdropSource: stageBackdrop } }

    Loader {
        id: equalizerLoader
        x: app.eqOpen ? win.width - 472 : win.width
        y: Theme.titlebarHeight
        width: 472
        height: win.height - Theme.titlebarHeight
        visible: x < win.width - 1
        z: 46
        sourceComponent: equalizerViewComponent

        Behavior on x {
            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
        }
    }

    // ----- Now playing -----
    Component { id: nowPlayingViewComponent; NowPlayingView { store: app } }

    Loader {
        id: nowPlayingLoader
        anchors.fill: parent
        z: 50
        opacity: app.nowPlayingOpen ? 1 : 0
        scale: app.nowPlayingOpen ? 1 : 0.965
        Behavior on scale { NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutCubic } }
        visible: opacity > 0.001
        sourceComponent: nowPlayingViewComponent

        Behavior on opacity {
            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
        }
    }

    // ----- Lyrics Studio -----
    Component { id: lyricsStudioComponent; LyricsStudio { store: app } }

    Loader {
        id: studioLoader
        anchors.fill: parent
        z: 55
        opacity: app.studioOpen ? 1 : 0
        scale: app.studioOpen ? 1 : 0.965
        Behavior on scale { NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutCubic } }
        visible: opacity > 0.001
        sourceComponent: lyricsStudioComponent

        Behavior on opacity {
            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
        }
    }

    // ----- Similar tracks -----
    Item {
        anchors.fill: parent
        visible: app.similarOpen
        z: 60

        Rectangle {
            anchors.fill: parent
            color: "#000000"
            opacity: 0.5

            MouseArea {
                anchors.fill: parent
                onClicked: app.similarOpen = false
            }
        }

        GlassSurface {
            anchors.centerIn: parent
            width: Math.min(480, win.width - 80)
            height: Math.min(520, win.height - 140)
            radius: Theme.radiusLg
            tint: Theme.glassPanel
            borderColor: Theme.glassBorderStrong
            backdropSource: stageBackdrop
            backdropX: x
            backdropY: y

            Item {
                id: similarHeader
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 60

                Column {
                    x: 20
                    width: parent.width - 76
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2

                    Text {
                        text: qsTr("PISTAS SIMILARES")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 700
                        font.letterSpacing: 1.0
                    }

                    Text {
                        width: parent.width
                        text: app.similarTrackTitle
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 14
                        font.weight: 600
                        elide: Text.ElideRight
                    }
                }

                IconButton {
                    anchors.right: parent.right
                    anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    icon: "close"
                    tooltip: qsTr("Cerrar")
                    buttonSize: 26
                    iconSize: 12
                    onClicked: app.similarOpen = false
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: Theme.border
                }
            }

            ListView {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: similarHeader.bottom
                anchors.bottom: parent.bottom
                anchors.margins: 8
                clip: true
                model: app.similarTracks
                spacing: 2

                delegate: Rectangle {
                    required property int index
                    required property var modelData
                    width: ListView.view.width
                    height: 50
                    radius: Theme.radiusSm
                    color: simHover.hovered ? Theme.hover : "transparent"

                    CoverArt {
                        x: 4
                        width: 36
                        height: 36
                        anchors.verticalCenter: parent.verticalCenter
                        title: modelData.title
                        source: modelData.artworkId ? app.fileUrl(modelData.artworkId) : ""
                    }

                    Text {
                        x: 50
                        width: parent.width - 50 - 70
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.title
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: Math.round((modelData.similarity || 0) * 100) + "%"
                        color: Theme.muted
                        font.family: Theme.mono
                        font.pixelSize: 11
                    }

                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            app.playTrack(modelData);
                            app.similarOpen = false;
                        }
                    }

                    HoverHandler { id: simHover }
                }

                Column {
                    anchors.centerIn: parent
                    width: 280
                    spacing: 8
                    visible: app.similarTracks.length === 0

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: qsTr("No se encontraron pistas parecidas.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                    }
                }
            }
        }
    }

    // ----- Onboarding -----
    Component { id: onboardingViewComponent; OnboardingView { store: app } }

    Loader {
        anchors.fill: parent
        z: 80
        active: app.onboardingOpen
        visible: active
        sourceComponent: onboardingViewComponent
    }

    // ----- Toast -----
    Toast {
        id: toast
        anchors.horizontalCenter: parent.horizontalCenter
        y: win.height - (footer.visible ? Theme.footerHeight : 0) - 56
        z: 95
    }

    Timer {
        id: toastHideTimer
        interval: 2600
        onTriggered: toast.hide()
    }

    Connections {
        target: app
        function onToastRequested(message) {
            toast.show(message);
            toastHideTimer.restart();
        }
    }

    // ----- Floating player window -----
    FloatingPlayer {
        store: app
    }

    // Subtle frameless window glass edge
    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.width: win.maximized ? 0 : 1
        border.color: Theme.glassBorder
        z: 100
    }

    // ----- Shortcuts -----
    Shortcut {
        sequence: "Space"
        enabled: !app.typing && !app.onboardingOpen
        onActivated: app.togglePlay()
    }

    Shortcut {
        sequence: "Escape"
        enabled: !app.onboardingOpen
        onActivated: app.closeOverlays()
    }

    Shortcut {
        sequence: "Ctrl+K"
        onActivated: app.searchOpen ? app.closeSearch() : app.openSearch()
    }

    Shortcut {
        sequence: "Ctrl+F"
        onActivated: app.openSearch()
    }

    Shortcut {
        sequence: "Ctrl+Right"
        enabled: !app.typing
        onActivated: app.next()
    }

    Shortcut {
        sequence: "Ctrl+Left"
        enabled: !app.typing
        onActivated: app.previous()
    }

    Shortcut {
        sequence: "Ctrl+Up"
        enabled: !app.typing
        onActivated: app.setVolume(Math.min(1, app.player.volume + 0.05))
    }

    Shortcut {
        sequence: "Ctrl+Down"
        enabled: !app.typing
        onActivated: app.setVolume(Math.max(0, app.player.volume - 0.05))
    }
}
