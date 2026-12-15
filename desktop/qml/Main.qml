import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import QtQuick.Dialogs
import QtCore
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
    property Item focusBeforeSearch: null

    readonly property bool searchAvailable: !app.onboardingOpen && !app.studioOpen
                                            && !app.eqOpen && !app.queueOpen && !app.similarOpen

    function focusSearch() {
        if (!searchAvailable) return;
        if (!app.searchOpen)
            focusBeforeSearch = app.nowPlayingOpen || sidebar.searchFocused ? null : activeFocusItem;
        // Search lives in the collection; never give focus to a field under the player.
        if (app.nowPlayingOpen) app.nowPlayingOpen = false;
        if (!app.searchOpen) app.openSearch();
        sidebar.focusSearch(true);
    }

    function closeSearchAndRestoreFocus() {
        if (!app.searchOpen || !searchAvailable || app.nowPlayingOpen) return;
        const previous = focusBeforeSearch;
        focusBeforeSearch = null;
        app.closeSearch();
        Qt.callLater(function () {
            if (app.searchOpen || !win.searchAvailable || app.nowPlayingOpen) return;
            if (previous && previous.visible && previous.enabled) {
                previous.forceActiveFocus(Qt.TabFocusReason);
            } else if (sidebar.activeEntry && sidebar.activeEntry.active) {
                // Loading SearchView destroys the old page; restore its navigation target.
                sidebar.activeEntry.forceActiveFocus(Qt.TabFocusReason);
            } else if (viewLoader.item) {
                viewLoader.item.forceActiveFocus();
            }
        });
    }

    readonly property bool maximized: visibility === Window.Maximized
    readonly property string sectionLabel: {
        if (app.studioOpen) return qsTr("Lyrics Studio");
        if (app.nowPlayingOpen) return qsTr("En reproducción");
        if (app.searchOpen || app.section === "search") return qsTr("Buscar");
        switch (app.section) {
        case "highlights": return qsTr("Destacados");
        case "library": return qsTr("Biblioteca");
        case "artists": return qsTr("Artistas");
        case "genres": return qsTr("Géneros");
        case "lyrics": return qsTr("Letras");
        case "sources": return qsTr("Fuentes");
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

    readonly property bool journeySmoke: smokeMode && Qt.application.arguments.includes("--smoke-journey")
    // Let a perf run hold each step long enough to sample a steady state.
    readonly property int smokeHold: {
        for (const arg of Qt.application.arguments) {
            if (arg.startsWith("--smoke-hold=")) return Math.max(460, Number(arg.slice(13)) || 460);
        }
        return 460;
    }
    property var journeyView: null
    property var journeyRow: null
    property int journeyTrackId: -1
    property real journeyTargetMs: -1
    property string journeyQuery: ""
    property int smokeWaits: 0

    function failSmoke(message) {
        smokeDone = true;
        console.error("Ciacco smoke:", message);
        Qt.exit(5);
        return false;
    }

    // This path uses the same route, focus and row actions as the interactive UI.
    // The optional fixture must provide searchable tracks with synced .lrc files.
    readonly property var journeySteps: [
        {
            name: "journey-search",
            run: function () {
                const track = app.tracks.find(function (value) {
                    return value.title && value.durationMs > 2000;
                });
                if (!track) return win.failSmoke("journey needs a local synced-lyrics fixture");
                app.closeOverlays();
                app.go("home");
                win.focusSearch();
                win.journeyQuery = track.title;
                app.searchQuery = win.journeyQuery;
                return true;
            },
            verify: function () {
                return app.searchOpen && app.searchTrackResults.length > 0 && viewLoader.item;
            }
        },
        {
            name: "journey-play-result",
            run: function () {
                win.journeyView = viewLoader.item;
                win.journeyView.focusFirstResult();
                const row = win.activeFocusItem;
                if (!row || typeof row.play !== "function" || !row.track) {
                    return win.failSmoke("search did not focus a playable track row");
                }
                win.journeyRow = row;
                win.journeyTrackId = row.track.id;
                row.play();
                return true;
            },
            verify: function () {
                return app.currentId === win.journeyTrackId
                    && app.queue.length === app.searchTrackResults.length;
            }
        },
        {
            name: "journey-lyrics",
            run: function () {
                app.openNowPlaying();
                return true;
            },
            pending: function () { return app.lyricsLoading; },
            verify: function () {
                return app.nowPlayingOpen && app.lyricsTrackId === win.journeyTrackId
                    && app.hasSyncedLyrics && app.lyricLines.length > 1;
            }
        },
        {
            name: "journey-seek",
            run: function () {
                const line = app.lyricLines.find(function (value) {
                    return value.timeMs > 0 && value.timeMs < app.durationMs;
                });
                if (!line) return win.failSmoke("fixture has no seekable lyric line");
                win.journeyTargetMs = line.timeMs;
                app.seekTo(win.journeyTargetMs);
                return true;
            },
            verify: function () {
                return Math.abs(app.positionMs - win.journeyTargetMs) < 1200;
            }
        },
        {
            name: "journey-return",
            run: function () {
                app.closeOverlays();
                return true;
            },
            verify: function () {
                return !app.nowPlayingOpen && app.searchOpen && app.searchQuery === win.journeyQuery
                    && viewLoader.item === win.journeyView && win.activeFocusItem === win.journeyRow;
            }
        },
        {
            name: "journey-light-reduced",
            run: function () {
                win.closeSearchAndRestoreFocus();
                app.setSetting("theme", "light");
                app.setSetting("reducedMotion", true);
                return true;
            },
            verify: function () {
                return app.section === "home" && !app.searchOpen && Theme.light && !Theme.motion;
            }
        }
    ];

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
    ].concat(journeySmoke ? journeySteps : [])

    function runSmokeStep() {
        smokeIndex += 1;
        if (smokeIndex >= smokeSteps.length) {
            smokeDone = true;
            smokeFinish.start();
            return;
        }
        const step = smokeSteps[smokeIndex];
        const accepted = step.run();
        if (smokeDone) return;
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
        interval: win.smokeHold
        onTriggered: {
            const step = win.smokeIndex >= 0 && win.smokeIndex < win.smokeSteps.length
                         ? win.smokeSteps[win.smokeIndex] : null;
            if (step && typeof step.pending === "function" && step.pending()) {
                if (++win.smokeWaits >= 30) {
                    win.failSmoke(step.name + " did not finish in time");
                    return;
                }
                smokeCapture.restart();
                return;
            }
            win.smokeWaits = 0;
            if (step && typeof step.verify === "function") {
                if (!step.verify()) {
                    win.failSmoke(step.name + " failed");
                    return;
                }
                console.warn("Ciacco smoke:", step.name, "ok");
            }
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
            x: sidebar.width + Theme.pagePadding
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
        width: win.width <= 1000 ? 64 : implicitWidth
        height: win.height - Theme.footerHeight
        store: app
        backdropSource: stageBackdrop
        z: 2
        onOpenSearchRequested: win.focusSearch()
        onCloseSearchRequested: win.closeSearchAndRestoreFocus()
        onSearchResultsRequested: {
            if (viewLoader.item && typeof viewLoader.item.focusFirstResult === "function") {
                viewLoader.item.focusFirstResult();
            }
        }
    }

    // ----- Main views -----
    // Inline components pass the required `store` before instantiation;
    // Loader.onLoaded would assign it too late for required properties.
    Component { id: homeViewComponent; HomeView { store: app; windowWidth: win.width } }
    Component {
        id: highlightsViewComponent
        HighlightsView { store: app; windowWidth: win.width; windowHeight: win.height }
    }
    Component { id: searchViewComponent; SearchView { store: app } }
    Component { id: libraryViewComponent; LibraryView { store: app } }
    Component { id: artistsViewComponent; ArtistsView { store: app } }
    Component { id: genresViewComponent; GenresView { store: app } }
    Component { id: lyricsAiViewComponent; LyricsAiView { store: app } }
    Component { id: sourcesViewComponent; SourcesView { store: app } }
    Component { id: settingsViewComponent; SettingsView { store: app } }

    Loader {
        id: viewLoader
        parent: glassScene
        x: sidebar.width + Math.max(0, (win.width - sidebar.width - 1600) / 2)
        y: Theme.titlebarHeight + sidebar.searchInset
        width: Math.min(1600, win.width - sidebar.width)
        height: Math.max(0, win.height - y - footer.height)
        z: 1
        asynchronous: false

        transform: Translate { id: viewShift }

        sourceComponent: {
            if (app.searchOpen || app.section === "search") {
                return searchViewComponent;
            }
            switch (app.section) {
            case "highlights": return highlightsViewComponent;
            case "library": return libraryViewComponent;
            case "artists": return artistsViewComponent;
            case "genres": return genresViewComponent;
            case "lyrics": return lyricsAiViewComponent;
            case "sources": return sourcesViewComponent;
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
            function onSearchOpenChanged() { viewIntro.restart(); }
        }
    }

    // ----- Footer -----
    PlaybackBar {
        onQueuePeekRequested: queuePanel.peekNext()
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

    // The desktop drawer belongs to the collection; the player owns its own pane.
    // Dismiss on an outside press without taking it from the actual control.
    MouseArea {
        anchors.left: sidebar.right
        anchors.right: queuePanel.left
        anchors.top: titleBar.bottom
        anchors.bottom: footer.top
        visible: app.queueOpen && !app.nowPlayingOpen
        z: 30

        onPressed: mouse => {
            mouse.accepted = false;
            app.queueOpen = false;
        }
    }

    QueuePanel {
        id: queuePanel
        property Item previousFocus: null
        property string originSection: ""
        property real slide: app.queueOpen || !Theme.controlMotion ? 0 : 36
        x: win.width - width + slide
        y: Theme.titlebarHeight
        width: implicitWidth
        height: win.height - y - Theme.footerHeight
        visible: app.queueOpen && !app.nowPlayingOpen
        enabled: visible
        store: app
        z: 40

        // Open opaque at the button; a short lateral ease can settle it in
        // place without making the current and upcoming tracks transparent.
        Behavior on slide {
            enabled: app.queueOpen && Theme.controlMotion
            NumberAnimation { duration: 180; easing.type: Easing.OutCubic }
        }
    }

    // Give each layer the keyboard while it is open. Otherwise letters can
    // reach a hidden search field, or a hidden EQ slider can keep the arrows.
    function focusLayer(layer, open, initial) {
        if (open) {
            layer.previousFocus = activeFocusItem;
            layer.originSection = app.section;
            const target = initial || layer.item;
            target?.forceActiveFocus(Qt.ShortcutFocusReason);
            return;
        }
        const previous = layer.previousFocus;
        layer.previousFocus = null;
        // Disabling the drawer releases its focus to the root before this
        // signal. Do not steal it from a control just clicked outside.
        if (!layer.activeFocus && !(layer === queuePanel && activeFocusItem === win.contentItem)) return;
        if (app.section === layer.originSection && previous && previous !== win.contentItem
                && previous.visible && previous.enabled) {
            previous.forceActiveFocus(Qt.ShortcutFocusReason);
        } else if (app.nowPlayingOpen) {
            nowPlayingLoader.item?.forceActiveFocus();
        } else {
            viewLoader.item?.forceActiveFocus();
        }
    }

    Connections {
        target: app
        function onEqOpenChanged() { win.focusLayer(equalizerLoader, app.eqOpen); }
        function onQueueOpenChanged() {
            if (app.nowPlayingOpen) {
                if (app.queueOpen) {
                    nowPlayingLoader.item?.showQueue(true);
                    app.queueOpen = false;
                }
            } else {
                win.focusLayer(queuePanel, app.queueOpen, queuePanel.entryFocus);
            }
        }
        function onNowPlayingOpenChanged() {
            win.focusLayer(nowPlayingLoader, app.nowPlayingOpen);
            if (app.nowPlayingOpen && app.queueOpen) {
                app.queueOpen = false;
                nowPlayingLoader.item?.showQueue(true);
            }
        }
    }

    // EqualizerModal in 4.6.2 covers the collection and the player, with
    // the panel centered above the 88 px transport. Outside clicks dismiss.
    Rectangle {
        id: eqScrim
        objectName: "eqShade"
        anchors.fill: parent
        color: Theme.bg
        opacity: app.eqOpen ? 0.60 : 0
        visible: app.eqOpen
        z: app.nowPlayingOpen ? 51 : 44

        Behavior on opacity {
            enabled: app.eqOpen && Theme.motion
            NumberAnimation { duration: 170; easing.type: Easing.OutQuart }
        }
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: mouse => { if (mouse.button === Qt.LeftButton) app.eqOpen = false; }
            onWheel: event => event.accepted = true
        }
    }

    Component {
        id: equalizerViewComponent
        EqualizerView { store: app; sheet: equalizerLoader.sheet }
    }

    Loader {
        id: equalizerLoader
        objectName: "eqDrawer"
        readonly property bool sheet: win.width <= 768
        readonly property int bottomGap: sheet ? 0 : Theme.footerHeight + 14
        readonly property real limit: sheet ? win.height * 0.86 : win.height - bottomGap - 24
        width: sheet ? win.width : Math.min(640, win.width * 0.94)
        height: Math.min(item?.implicitHeight || 0, Math.max(0, Math.floor(limit)))
        x: Math.round((win.width - width) / 2)
        y: win.height - height - bottomGap
        visible: app.eqOpen
        z: app.nowPlayingOpen ? 52 : 46
        sourceComponent: equalizerViewComponent
        opacity: visible ? 1 : 0
        scale: visible ? 1 : 0.97

        Behavior on opacity {
            enabled: app.eqOpen && Theme.motion
            NumberAnimation { duration: 170; easing.type: Easing.OutQuart }
        }
        Behavior on scale {
            enabled: app.eqOpen && Theme.motion
            NumberAnimation { duration: 170; easing.type: Easing.OutQuart }
        }

        property Item previousFocus: null
        property string originSection: ""
        readonly property bool modalFocus: app.eqOpen && visible && activeFocus
                                           && status === Loader.Ready && !!item && win.shortcutsReady && !app.similarOpen
        Shortcut {
            sequence: "Tab"
            enabled: equalizerLoader.modalFocus
            onActivated: equalizerLoader.cycleFocus(false)
        }
        Shortcut {
            sequence: "Shift+Tab"
            enabled: equalizerLoader.modalFocus
            onActivated: equalizerLoader.cycleFocus(true)
        }

        // Match EqualizerModal: stay within the open sheet, including
        // dynamically added bands, without changing the EQ itself.
        function cycleFocus(reverse) {
            const controls = [];
            for (let next = item.nextItemInFocusChain(true); next && next !== item && next !== controls[0];
                 next = next.nextItemInFocusChain(true)) {
                let parent = next.parent;
                while (parent && parent !== item) parent = parent.parent;
                if (!parent) break;
                controls.push(next);
            }
            if (!controls.length) return;
            const current = controls.indexOf(win.activeFocusItem);
            const index = reverse ? (current <= 0 ? controls.length - 1 : current - 1)
                                  : (current + 1) % controls.length;
            const target = controls[index];
            target.forceActiveFocus(reverse ? Qt.BacktabFocusReason : Qt.TabFocusReason);
            for (let view = target.parent; view && view !== item; view = view.parent) {
                if (!(view instanceof Flickable)) continue;
                const pos = target.mapToItem(view.contentItem, 0, 0);
                if (view.contentWidth > view.width) {
                    if (pos.x < view.contentX) view.contentX = pos.x;
                    else if (pos.x + target.width > view.contentX + view.width)
                        view.contentX = pos.x + target.width - view.width;
                }
                if (view.contentHeight <= view.height) continue;
                if (pos.y < view.contentY) view.contentY = pos.y;
                else if (pos.y + target.height > view.contentY + view.height)
                    view.contentY = pos.y + target.height - view.height;
            }
        }
    }

    // ----- Now playing -----
    Component { id: nowPlayingViewComponent; NowPlayingView { store: app } }

    Loader {
        id: nowPlayingLoader
        objectName: "nowLayer"
        property Item previousFocus: null
        property string originSection: ""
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

    // A single window-owned picker survives navigation and Loader replacement.
    FolderDialog {
        id: musicFolderDialog
        objectName: "musicFolderDialog"
        parentWindow: win
        title: qsTr("Añadir carpeta de música")
        currentFolder: StandardPaths.writableLocation(StandardPaths.MusicLocation)
        acceptLabel: qsTr("Añadir")
        rejectLabel: qsTr("Cancelar")
        onAccepted: app.addFolder(selectedFolder)
    }

    // ----- Onboarding -----
    Component { id: onboardingViewComponent; OnboardingView { store: app } }

    Loader {
        id: onboardingLoader
        anchors.fill: parent
        z: 80
        active: app.onboardingOpen
        visible: active
        sourceComponent: onboardingViewComponent
        property Item previousFocus: null
        property string originSection: ""
        readonly property bool ownsKeys: active && visible && status === Loader.Ready && !!item
                                         && !musicFolderDialog.visible && !win.popupFocused
        onLoaded: win.focusLayer(onboardingLoader, true, item.entryFocus)
        onActiveChanged: {
            if (active) return;
            const previous = previousFocus;
            previousFocus = null;
            // Completing a first run can switch to Settings (empty library).
            // Wait for that navigation and never focus a dismissed page.
            Qt.callLater(function () {
                if (app.onboardingOpen || !win.shortcutsReady || app.eqOpen || app.queueOpen
                        || app.nowPlayingOpen || app.searchOpen || app.similarOpen) return;
                if (app.section === onboardingLoader.originSection && previous
                        && previous !== win.contentItem && previous.visible && previous.enabled)
                    previous.forceActiveFocus(Qt.ShortcutFocusReason);
                else if (sidebar.activeEntry && sidebar.activeEntry.active)
                    sidebar.activeEntry.forceActiveFocus(Qt.TabFocusReason);
            });
        }

        Shortcut {
            sequence: "Tab"
            enabled: onboardingLoader.ownsKeys
            onActivated: onboardingLoader.item.cycleFocus(win.activeFocusItem, false)
        }
        Shortcut {
            sequence: "Shift+Tab"
            enabled: onboardingLoader.ownsKeys
            onActivated: onboardingLoader.item.cycleFocus(win.activeFocusItem, true)
        }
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
        function onMusicFolderRequested() {
            if (!musicFolderDialog.visible) musicFolderDialog.open();
        }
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
    // Let the focused editor, native chooser or popup handle its own keys.
    // In particular, Escape in a menu must not also leave the underlying view.
    readonly property bool editorFocused: activeFocusItem instanceof TextInput || activeFocusItem instanceof TextEdit
                                           || activeFocusItem instanceof ComboBox || activeFocusItem instanceof SpinBox
    readonly property bool popupFocused: {
        for (let item = activeFocusItem; item; item = item.parent)
            if (item === win.Overlay.overlay) return true;
        return false;
    }
    readonly property bool shortcutsReady: !app.onboardingOpen && !app.studioOpen && !app.typing
                                          && !musicFolderDialog.visible && !popupFocused
                                          && !(editorFocused && activeFocusItem.inputMethodComposing)
    readonly property bool playbackKeys: shortcutsReady && !editorFocused && !sidebar.searchFocused
                                        && !app.queueOpen && !app.similarOpen && !app.eqOpen
                                        && activeFocusItem?.Accessible.role !== Accessible.Slider
    readonly property bool controlFocused: activeFocusItem instanceof Button
                                           || [Accessible.Button, Accessible.CheckBox, Accessible.PageTab,
                                               Accessible.Slider, Accessible.MenuItem].includes(activeFocusItem?.Accessible.role)

    function leavePlayer() {
        app.nowPlayingOpen = false;
        if (app.section === "settings") app.toggleSettings();
    }

    Shortcut {
        sequence: "Space"
        autoRepeat: false
        enabled: win.playbackKeys && !win.controlFocused
        onActivated: {
            const scene = app.nowPlayingOpen ? nowPlayingLoader.item : null;
            if (scene && !scene.chromeShown) scene.wakeChrome();
            else app.togglePlay();
        }
    }
    Shortcut {
        sequence: "Tab"
        enabled: win.shortcutsReady && app.nowPlayingOpen && !app.eqOpen && !app.queueOpen
                 && nowPlayingLoader.item && !nowPlayingLoader.item.chromeShown
        onActivated: nowPlayingLoader.item.focusControls(false)
    }
    Shortcut {
        sequence: "Shift+Tab"
        enabled: win.shortcutsReady && app.nowPlayingOpen && !app.eqOpen && !app.queueOpen
                 && nowPlayingLoader.item && !nowPlayingLoader.item.chromeShown
        onActivated: nowPlayingLoader.item.focusControls(true)
    }
    Shortcut {
        sequence: "Escape"
        autoRepeat: false
        enabled: win.shortcutsReady && (!win.editorFocused || sidebar.searchFocused || equalizerLoader.modalFocus)
        onActivated: {
            if (app.similarOpen) app.similarOpen = false;
            else if (app.eqOpen || app.queueOpen) app.closeOverlays();
            else if (app.nowPlayingOpen) {
                const scene = nowPlayingLoader.item;
                if (!scene?.dismissLyricsAssistant() && !scene?.leaveQueue()) win.leavePlayer();
            }
            else if (app.searchOpen) win.closeSearchAndRestoreFocus();
            else if (app.section === "settings") app.toggleSettings();
        }
    }
    Shortcut {
        sequences: ["Ctrl+K", "Ctrl+F"]
        autoRepeat: false
        enabled: win.searchAvailable && win.shortcutsReady && (sidebar.searchFocused || !win.editorFocused)
        onActivated: win.focusSearch()
    }
    Shortcut {
        sequences: ["E", "Shift+E"]
        autoRepeat: false
        enabled: win.playbackKeys || (win.shortcutsReady && app.eqOpen && !app.similarOpen
                                      && !win.editorFocused && !win.controlFocused)
        onActivated: app.eqOpen = !app.eqOpen
    }
    Shortcut {
        sequences: ["M", "Shift+M"]
        autoRepeat: false
        enabled: win.playbackKeys
        onActivated: app.toggleMute()
    }
    Shortcut {
        sequences: ["F", "Shift+F"]
        autoRepeat: false
        enabled: win.playbackKeys
        onActivated: {
            if (app.nowPlayingOpen) win.leavePlayer();
            else app.openNowPlaying();
        }
    }
    Shortcut {
        sequences: ["L", "Shift+L"]
        autoRepeat: false
        enabled: win.playbackKeys
        onActivated: {
            if (!app.nowPlayingOpen) app.openNowPlaying();
            if (app.nowPlayingOpen && nowPlayingLoader.item) nowPlayingLoader.item.selectPane(0);
        }
    }
    Shortcut {
        sequence: "Shift+Right"
        enabled: win.playbackKeys && !!app.currentTrack && app.durationMs > 0
        onActivated: app.seekTo(Math.min(app.durationMs, app.positionMs + 10000))
    }
    Shortcut {
        sequence: "Shift+Left"
        enabled: win.playbackKeys && !!app.currentTrack
        onActivated: app.seekTo(Math.max(0, app.positionMs - 10000))
    }
    Shortcut {
        sequence: "Ctrl+Right"
        enabled: win.playbackKeys
        onActivated: app.next()
    }
    Shortcut {
        sequence: "Ctrl+Left"
        enabled: win.playbackKeys
        onActivated: app.previous()
    }
    Shortcut {
        sequence: "Ctrl+Up"
        enabled: win.playbackKeys
        onActivated: app.setVolume(Math.min(1, app.player.volume + 0.05))
    }
    Shortcut {
        sequence: "Ctrl+Down"
        enabled: win.playbackKeys
        onActivated: app.setVolume(Math.max(0, app.player.volume - 0.05))
    }
}
