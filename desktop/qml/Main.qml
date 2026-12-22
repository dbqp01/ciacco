import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtCore
import Ciacco.Desktop

Window {
    id: win

    width: 1280
    height: 800
    // Per-monitor work area, already in logical pixels (not the virtual desktop).
    property rect workArea: shell.mainScreen?.availableGeometry ?? Qt.rect(0, 0, 1280, 800)
    // Keep a windowed size distinct from maximized even on short displays:
    // allow 16 logical pixels of desktop on either side of the compact shell.
    readonly property int windowedInset: 16
    minimumWidth: Math.min(960, Math.max(1, Math.floor(workArea.width) - 2 * windowedInset))
    minimumHeight: Math.min(620, Math.max(1, Math.floor(workArea.height) - 2 * windowedInset))
    property var lastWorkScreen: null
    onWorkAreaChanged: Qt.callLater(fitWindowToWorkArea)
    function fitWindowToWorkArea() {
        const current = shell.mainScreen;
        const changedScreen = current !== lastWorkScreen;
        lastWorkScreen = current;
        // Don't snap a window back while it is being dragged across monitors.
        // On the same screen, a moved taskbar can cover a window that still fits.
        if (visibility !== Window.Windowed || workArea.width < 1 || workArea.height < 1
            || (changedScreen && width <= workArea.width && height <= workArea.height)) return;
        width = Math.min(width, workArea.width);
        height = Math.min(height, workArea.height);
        x = Math.max(workArea.x, Math.min(x, workArea.x + workArea.width - width));
        y = Math.max(workArea.y, Math.min(y, workArea.y + workArea.height - height));
    }
    visible: true
    color: Theme.bg
    title: "Ciacco"
    flags: Qt.Window | Qt.FramelessWindowHint

    property alias store: app
    property int smokeIndex: -1
    property bool smokeDone: false
    function qaSmokePhase() {
        return smokeMode ? (smokeDone ? "finished" : activeSmokeSteps()[smokeIndex]?.name ?? "startup") : "";
    }
    property Item focusBeforeSearch: null
    property var collectionBeforeSearch: null
    property int pluginInventoryPage: 0
    property var localSearchReturn: null
    property bool artistSourceDetour: false
    readonly property bool canReturnToSearchResults: !!localSearchReturn && !app.searchOpen
        && (localSearchReturn.kind === "album"
            ? app.section === "library" && app.libraryTab === "albums" && app.selectedAlbumKey === localSearchReturn.key
            : localSearchReturn.kind === "playlist"
                ? app.section === "library" && app.libraryTab === "playlists" && app.selectedPlaylistPath === localSearchReturn.key
                : app.section === "artists" && app.selectedArtist === localSearchReturn.key)

    onCanReturnToSearchResultsChanged: {
        if (canReturnToSearchResults && artistSourceDetour) artistSourceDetour = false;
        else if (!canReturnToSearchResults && localSearchReturn?.entered && !artistSourceDetour)
            localSearchReturn = null;
    }

    Connections {
        target: app
        function onSectionChanged() {
            if (app.section === "folders") {
                app.setLibraryTab("folders");
                return;
            }
            if (win.artistSourceDetour && app.section !== "search"
                    && (app.section !== "artists" || app.selectedArtist !== win.localSearchReturn?.key)) {
                win.artistSourceDetour = false;
                win.localSearchReturn = null;
            }
        }
    }

    function openLocalSearchResult(kind, key, state) {
        localSearchReturn = null;
        const origin = {
            kind: kind, key: key, state: state, section: app.previousSection,
            location: collectionBeforeSearch, focus: focusBeforeSearch
        };
        if (kind === "album") app.openAlbum(key);
        else if (kind === "playlist") {
            const playlist = app.localPlaylistForKey(key);
            if (!playlist) return;
            app.openPlaylist(playlist);
        } else if (kind === "artist") app.openArtist(key);
        else return;
        localSearchReturn = Object.assign(origin, { entered: true });
    }

    function returnToSearchResults() {
        if (!canReturnToSearchResults) return;
        const origin = localSearchReturn;
        localSearchReturn = null;
        app.searchQuery = "";
        app.openSearch();
        app.previousSection = origin.section;
        collectionBeforeSearch = origin.location;
        focusBeforeSearch = origin.focus ?? null;
        viewLoader.item?.restoreResultLocation(origin.state);
        sidebar.focusSearch(false);
    }

    readonly property bool searchAvailable: !app.onboardingOpen && !app.studioOpen
                                            && !app.eqOpen && !app.queueOpen && !app.similarOpen

    function focusSearch() {
        if (!searchAvailable) return;
        if (!app.searchOpen) {
            focusBeforeSearch = app.nowPlayingOpen || sidebar.searchFocused ? null : activeFocusItem;
            const page = viewLoader.item;
            collectionBeforeSearch = typeof page?.rememberBrowsing === "function" ? page.rememberBrowsing() : null;
        }
        // Search lives in the collection; never give focus to a field under the player.
        if (app.nowPlayingOpen) app.nowPlayingOpen = false;
        if (!app.searchOpen) app.openSearch();
        sidebar.focusSearch(true);
    }

    function browseSourceCatalogue(pluginId, browse, keyboard) {
        const location = viewLoader.item?.rememberBrowsing(pluginId, keyboard);
        if (!app.openPluginSource(pluginId, !browse) || !app.searchOpen) return;
        collectionBeforeSearch = location;
        focusBeforeSearch = null;
        if (!browse) sidebar.focusSearch(false);
    }

    function closeSearchAndRestoreFocus() {
        if (!app.searchOpen || !searchAvailable || app.nowPlayingOpen) return;
        const previous = focusBeforeSearch;
        const location = collectionBeforeSearch;
        focusBeforeSearch = null;
        collectionBeforeSearch = null;
        app.closeSearch();
        Qt.callLater(function () {
            if (app.searchOpen || !win.searchAvailable || app.nowPlayingOpen) return;
            const page = viewLoader.item;
            if (location && typeof page?.resumeBrowsing === "function" && page.resumeBrowsing(location))
                return;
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
        case "folders": return qsTr("Biblioteca");
        case "lyrics": return qsTr("Letras");
        case "sources": return qsTr("Plugins");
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
    // Directed routes close one surface and return, unlike the cumulative tour.
    readonly property string smokeRoute: {
        for (const arg of Qt.application.arguments) {
            if (arg.startsWith("--smoke-route=")) return arg.slice(14);
        }
        return "";
    }
    readonly property int smokeCycles: {
        for (const arg of Qt.application.arguments) {
            if (arg.startsWith("--smoke-cycles="))
                return Math.max(0, Math.min(20, Number(arg.slice(15)) || 0));
        }
        return 0;
    }
    // QA-only probe: force a JS collection after leaving, to tell garbage from live cache.
    readonly property bool smokeGc: smokeMode && Qt.application.arguments.includes("--smoke-gc")
    // QA-only probe: drop the retention latches a few seconds after leaving, to measure them.
    readonly property bool qaDropLatches: smokeMode && Qt.application.arguments.includes("--qa-drop-latches")
    // QA-only probe: ask Windows to decommit free heap pages after leaving.
    readonly property bool qaTrim: smokeMode && Qt.application.arguments.includes("--qa-heap-trim")

    function routeStep(name, action, hold) {
        return {
            name: name,
            hold: hold || 0,
            run: function () {
                if (action) action();
                return true;
            }
        };
    }

    function routeHome() {
        app.closeOverlays();
        app.go("home");
        if (app.tracks.length > 0) {
            app.playTracksList(app.tracks, 0);
            app.pause();
        }
    }

    function routeOpen(route) {
        if (route === "home-settings-home") {
            app.openSettings(3);
        } else if (route === "home-settings-library-audio-library") {
            app.openSettings(0);
        } else if (route === "home-queue-home") {
            app.queueOpen = true;
        } else if (route === "settings-queue-settings") {
            app.openSettings(3);
            app.queueOpen = true;
        } else if (route === "home-eq-home") {
            app.eqOpen = true;
        } else if (route === "home-nowplaying-home") {
            app.openNowPlaying();
        } else if (route === "home-studio-home") {
            app.nowPlayingOpen = false;
            app.studioOpen = true;
        } else if (route === "home-library-home") {
            app.setLibraryTab("albums");
        } else if (route === "home-genres-home") {
            app.section = "genres";
            app.selectedGenre = "";
        }
    }

    function routeClose(route) {
        if (route === "home-settings-home" || route === "home-settings-library-audio-library") {
            app.go("home");
        } else if (route === "home-queue-home" || route === "settings-queue-settings") {
            app.queueOpen = false;
        } else if (route === "home-eq-home") {
            app.eqOpen = false;
        } else if (route === "home-nowplaying-home") {
            app.nowPlayingOpen = false;
        } else if (route === "home-studio-home") {
            app.studioOpen = false;
        } else if (route === "home-library-home" || route === "home-genres-home") {
            app.go("home");
        }
    }

    function buildRouteSteps() {
        const known = ["home-settings-home", "home-queue-home",
                       "home-settings-library-audio-library", "settings-queue-settings",
                       "home-library-home", "home-genres-home",
                       "home-eq-home", "home-nowplaying-home", "home-studio-home"];
        if (!smokeMode || known.indexOf(smokeRoute) < 0) return [];
        const steps = [routeStep("route-home", routeHome, 3200),
                       routeStep("route-paused", function () { app.pause(); }, 1200)];
        if (smokeCycles > 0) {
            // Library cycles alternate shelves through the sidebar path so a
            // repeated switch measures what a user's tab click costs.
            const alternateLibrary = smokeRoute === "home-library-home";
            for (let i = 1; i <= smokeCycles; ++i) {
                steps.push(routeStep("cycle-" + i + "-open", alternateLibrary
                    ? function () { app.setLibraryTab(i % 2 ? "songs" : "albums"); }
                    : function () { routeOpen(smokeRoute); }, 1200));
                steps.push(routeStep("cycle-" + i + "-closed", function () { routeClose(smokeRoute); }, 1200));
            }
        } else if (smokeRoute === "home-settings-library-audio-library") {
            steps.push(routeStep("settings-biblioteca", function () { app.openSettings(0); }));
            steps.push(routeStep("settings-audio", function () { app.openSettings(1); }));
            steps.push(routeStep("settings-biblioteca-again", function () { app.openSettings(0); }));
            steps.push(routeStep("settings-closed", function () { app.go("home"); }));
        } else if (smokeRoute === "home-library-home") {
            steps.push(routeStep("library-albums", function () { app.setLibraryTab("albums"); }));
            steps.push(routeStep("library-songs", function () { app.setLibraryTab("songs"); }));
            steps.push(routeStep("library-artists", function () {
                app.section = "artists";
                app.selectedArtist = "";
            }));
            steps.push(routeStep("library-genres", function () {
                app.section = "genres";
                app.selectedGenre = "";
            }));
            steps.push(routeStep("library-closed", function () { app.go("home"); }));
        } else {
            steps.push(routeStep("route-open", function () { routeOpen(smokeRoute); }));
            steps.push(routeStep("route-close", function () { routeClose(smokeRoute); }));
        }
        if (smokeGc)
            steps.push(routeStep("route-gc", function () { gc(); gc(); }, 1500));
        if (qaTrim)
            steps.push(routeStep("route-trim", function () { shell.qaTrimHeap(); }, 2000));
        steps.push(routeStep("route-retained-10", null, 10000));
        steps.push(routeStep("route-retained-60", null, 50000));
        return steps;
    }
    readonly property var routeSmokeSteps: buildRouteSteps()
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
                    app.playTrack(app.sortedTracksForPlayback()[0] || app.tracks[0]);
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
    ].concat(journeySmoke ? journeySteps : [],
             smokeMode && smokeRoute.length === 0 && Qt.application.arguments.includes("--qa-frame-count") ? [
        {
            name: "home-paused",
            run: function () {
                if (!app.playing) return false;
                app.pause();
                return true;
            }
        }
    ] : [])

    function activeSmokeSteps() {
        return smokeRoute.length > 0 ? routeSmokeSteps : smokeSteps;
    }

    function runSmokeStep() {
        smokeIndex += 1;
        const steps = activeSmokeSteps();
        if (smokeIndex >= steps.length) {
            smokeDone = true;
            smokeFinish.start();
            return;
        }
        const step = steps[smokeIndex];
        const accepted = step.run();
        if (smokeDone) return;
        if (accepted === false) {
            runSmokeStep();
            return;
        }
        smokeCapture.interval = step.hold > 0 ? step.hold : win.smokeHold;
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
            const steps = win.activeSmokeSteps();
            const step = win.smokeIndex >= 0 && win.smokeIndex < steps.length
                         ? steps[win.smokeIndex] : null;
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

    Component {
        id: ciaccoToolTipBg
        Rectangle {
            radius: 5
            color: Theme.dark ? Qt.rgba(0.07, 0.07, 0.09, 0.96) : Qt.rgba(0.99, 0.99, 1.0, 0.96)
            border.width: 1
            border.color: Theme.dark ? Qt.rgba(1, 1, 1, 0.12) : Theme.borderStrong
        }
    }

    Component {
        id: ciaccoToolTipContent
        Text {
            text: glassScene.ToolTip.toolTip.text
            font.family: Theme.font
            font.pixelSize: 11
            font.weight: 500
            color: Theme.text
        }
    }

    Component.onCompleted: {
        const tip = glassScene.ToolTip.toolTip;
        if (tip) {
            tip.topPadding = 4;
            tip.bottomPadding = 4;
            tip.leftPadding = 8;
            tip.rightPadding = 8;
            tip.margins = 8;
            const host = tip.contentItem ? tip.contentItem.parent : glassScene;
            tip.background = ciaccoToolTipBg.createObject(host);
            tip.contentItem = ciaccoToolTipContent.createObject(host);
        }
        if (smokeMode) {
            width = 1536;
            height = 864;
            smokeStartTimer.start();
        }
    }

    // ----- Scene host (backdrop + views) captured by floating PlaybackBar glass -----
    Item {
        id: glassScene
        readonly property bool backdropMoving: stageBackdrop.backdropMoving
        anchors.fill: parent

    // Browsing shares a shallow color wash with the frosted rail; the
    // immersive listening and lyrics surfaces still own their own backdrop.
    Item {
        id: stageBackdrop
        objectName: "collectionBackdrop"
        readonly property bool browsing: !app.nowPlayingOpen && !app.studioOpen
            && !app.onboardingOpen && (app.section !== "lyrics" || app.searchOpen)
        readonly property bool backdropMoving: browseEffects.animating
        anchors.fill: parent

        Rectangle {
            anchors.fill: parent
            color: Theme.bg
            Behavior on color { ColorAnimation { duration: Theme.durSlow } }
        }

        Rectangle {
            objectName: "collectionAmbientWash"
            width: parent.width
            height: Math.min(280, parent.height)
            visible: stageBackdrop.browsing && Theme.hasAmbientColor && Theme.glassBlur
            gradient: Gradient {
                GradientStop {
                    position: 0.0
                    color: Theme.accentWash(Theme.bg, Theme.ambientColor, .82, Theme.dark ? .22 : .14)
                }
                GradientStop {
                    position: 0.52
                    color: Theme.accentWash(Theme.bg, Theme.ambientColor, .64, Theme.dark ? .08 : .05)
                }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }

        EffectCanvas {
            id: browseEffects
            anchors.fill: parent
            store: app
            intensity: 0.35
            synOn: stageBackdrop.browsing && Theme.glassBlur
        }
    }
    } // end glassScene

    // ----- Frameless window controls -----
    // The interface fills the window to the top edge; only an invisible drag
    // strip and the three borderless window controls float above it.
    Item {
        id: titleBar
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 44
        z: 90

        MouseArea {
            anchors.left: cornerBack.visible ? cornerBack.right : parent.left
            anchors.right: windowControlsRow.left
            anchors.top: parent.top
            height: 20
            onPressed: win.startSystemMove()
            onDoubleClicked: win.maximized ? win.showNormal() : win.showMaximized()
        }

        component WindowAction: AbstractButton {
            id: action
            required property string glyph
            property bool danger: false
            width: 46
            height: 44
            hoverEnabled: true
            focusPolicy: Qt.StrongFocus
            Accessible.name: text
            background: Rectangle {
                anchors.fill: parent
                anchors.margins: 4
                radius: 7
                color: action.down ? Theme.active : action.hovered ? Theme.hover : "transparent"
                border.width: action.visualFocus ? 2 : 0
                border.color: Theme.focusRing
            }
            contentItem: Item {
                AppIcon {
                    anchors.centerIn: parent
                    width: 14
                    height: 14
                    name: action.glyph
                    color: action.danger && action.hovered ? (Theme.dark ? "#ff6b6b" : "#c42b1c")
                         : action.hovered || action.visualFocus ? Theme.text : Theme.textSecondary
                }
            }
        }
        WindowAction {
            id: cornerBack
            objectName: "windowCornerBack"
            anchors.left: parent.left
            anchors.top: parent.top
            text: win.canReturnToSearchResults ? qsTr("Volver a resultados") : qsTr("Atrás")
            ToolTip.visible: hovered && win.canReturnToSearchResults
            ToolTip.text: text
            glyph: "arrow-left"
            visible: !app.onboardingOpen && !app.studioOpen && !app.eqOpen
                     && !app.queueOpen && !app.similarOpen
                     && (app.nowPlayingOpen || app.searchOpen || app.section === "settings" || win.canReturnToSearchResults)
            onClicked: {
                if (app.nowPlayingOpen) win.leavePlayer();
                else if (app.searchOpen && app.pluginDetail) app.closePluginDetail();
                else if (app.searchOpen) win.closeSearchAndRestoreFocus();
                else if (win.canReturnToSearchResults) win.returnToSearchResults();
                else if (app.section === "settings") app.toggleSettings();
            }
        }
        Row {
            id: windowControlsRow
            objectName: "windowControls"
            anchors.right: parent.right
            anchors.top: parent.top
            WindowAction {
                objectName: "windowMinimize"
                text: qsTr("Minimizar")
                glyph: "minimize"
                onClicked: shell.minimize()
            }
            WindowAction {
                objectName: "windowMaximize"
                text: win.maximized ? qsTr("Restaurar") : qsTr("Maximizar")
                glyph: win.maximized ? "restore" : "maximize"
                onClicked: shell.toggleMaximize()
            }
            WindowAction {
                objectName: "windowClose"
                text: qsTr("Cerrar")
                glyph: "close"
                danger: true
                onClicked: shell.quit()
            }
        }
    }

    // ----- Sidebar -----
    Sidebar {
        id: sidebar
        cornerBackVisible: cornerBack.visible
        x: 0
        y: 0
        width: win.width <= 1000 ? 64 : implicitWidth
        height: win.height - Theme.footerHeight
        store: app
        backdropSource: stageBackdrop.browsing ? stageBackdrop : null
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
    Component {
        id: homeViewComponent
        HomeView {
            store: app
            windowWidth: win.width
            chromeClearance: Math.max(0, titleBar.height - viewLoader.y)
        }
    }
    Component {
        id: highlightsViewComponent
        HighlightsView { store: app; windowWidth: win.width; windowHeight: win.height }
    }
    Component { id: searchViewComponent; SearchView { chromeClearance: Math.max(0, titleBar.height - viewLoader.y); store: app } }
    Component {
        id: libraryViewComponent
        LibraryView {
            store: app
            topControlInset: Math.max(0, Theme.titlebarHeight - viewLoader.y)
            albumChromeClearance: Math.max(0, titleBar.height - viewLoader.y)
        }
    }
    Component {
        id: artistsViewComponent
        ArtistsView {
            store: app
            onlineContext: win.canReturnToSearchResults && win.localSearchReturn?.kind === "artist"
                ? win.localSearchReturn.state.artistOnline ?? null : null
            onFindOnline: name => {
                const provider = app.searchSources.find(source => source.id === "yt-music") || app.searchSources[0];
                if (provider) app.searchArtistInPlugin(provider.id, name);
            }
            onOpenArtistSource: row => {
                win.artistSourceDetour = win.canReturnToSearchResults;
                if (!app.openPluginSource(row.providerId, true)) {
                    win.artistSourceDetour = false;
                    return;
                }
                app.pluginDetailFromHome = true;
                if (row.media.kind === "album")
                    app.openPluginAlbum(row.providerId, row.media.remoteId, row.media.title);
                else app.openPluginArtist(row.providerId, row.media.remoteId, row.media.name);
            }
        }
    }
    Component { id: genresViewComponent; GenresView { store: app } }
    Component { id: lyricsAiViewComponent; LyricsAiView { store: app } }
    Component {
        id: sourcesViewComponent
        SourcesView {
            chromeClearance: Math.max(0, titleBar.height - viewLoader.y)
            store: app
            appDataDir: shell.appDataDir
            requestedPage: win.pluginInventoryPage
            onPageRequested: page => win.pluginInventoryPage = page
            onCatalogueRequested: (pluginId, browse, keyboard) => win.browseSourceCatalogue(pluginId, browse, keyboard)
        }
    }
    Component { id: settingsViewComponent; SettingsView { topInset: Math.max(25, titleBar.height + 4 - viewLoader.y); store: app } }

    Item {
        id: viewLoader
        objectName: "collectionStage"
        parent: glassScene
        x: sidebar.width + Math.max(0, (win.width - sidebar.width - 1600) / 2)
        y: sidebar.searchInset > 0 ? Theme.titlebarHeight + sidebar.searchInset : 0
        width: Math.min(1600, win.width - sidebar.width)
        height: Math.max(0, win.height - y - footer.height)
        z: 1
        // Release closed overlays and invoke GC briefly after navigation settles
        // so switching tabs never accumulates multiple heavy views in RAM.
        Timer {
            id: viewReleaseTimer
            interval: 350
            onTriggered: gc()
        }
        readonly property bool searchActive: app.searchOpen || app.section === "search"
        readonly property bool libraryActive: !searchActive && app.section === "library"
        readonly property bool artistsActive: !searchActive && app.section === "artists"
        readonly property bool highlightsActive: !searchActive && app.section === "highlights"
        readonly property bool genresActive: !searchActive && app.section === "genres"
        readonly property bool settingsActive: !searchActive && app.section === "settings"
        readonly property bool normalActive: !libraryActive && !artistsActive
                                             && !highlightsActive && !genresActive && !settingsActive
        readonly property Item item: genresActive ? genreSlot.item
                                   : settingsActive ? settingsSlot.item
                                   : libraryActive ? librarySlot.item
                                   : artistsActive ? artistsSlot.item
                                   : highlightsActive ? highlightsSlot.item
                                   : normalSlot.item
        Loader {
            id: librarySlot
            anchors.fill: parent
            active: viewLoader.libraryActive
            visible: viewLoader.libraryActive
            enabled: visible
            sourceComponent: libraryViewComponent
        }
        Loader {
            id: artistsSlot
            anchors.fill: parent
            active: viewLoader.artistsActive
            visible: viewLoader.artistsActive
            enabled: visible
            sourceComponent: artistsViewComponent
        }
        Loader {
            id: highlightsSlot
            asynchronous: true
            anchors.fill: parent
            active: viewLoader.highlightsActive
            visible: viewLoader.highlightsActive
            enabled: visible
            sourceComponent: highlightsViewComponent
        }
        Loader {
            id: genreSlot
            asynchronous: true
            anchors.fill: parent
            active: viewLoader.genresActive
            visible: viewLoader.genresActive
            enabled: visible
            sourceComponent: genresViewComponent
        }
        Loader {
            id: settingsSlot
            asynchronous: true
            anchors.fill: parent
            active: viewLoader.settingsActive
            visible: viewLoader.settingsActive
            enabled: visible
            sourceComponent: settingsViewComponent
        }

        // The rail stays still. Search opens down from its field, Settings
        // comes from the side and browsing follows the order of the rail.
        readonly property string route: app.searchOpen ? "search"
                                        : app.section === "library" ? app.libraryTab : app.section
        property string lastRoute: ""
        property real offsetX: 0
        property real offsetY: 0
        transform: Translate {
            x: viewLoader.offsetX * 0.42 * pageMotion.remaining
            y: viewLoader.offsetY * 0.42 * pageMotion.remaining
        }

        StageMotion {
            id: pageMotion
            objectName: "sectionArrival"
            enabled: !app.onboardingOpen && !app.nowPlayingOpen && !app.studioOpen
        }
        onRouteChanged: {
            const previous = lastRoute;
            lastRoute = route;
            viewReleaseTimer.restart();
            if (!previous || previous === route) return;
            nowPlayingLoader.item?.finishDeparture();
            if (previous === "artists" && route !== "artists" && artistsSlot.item)
                artistsSlot.item.albumKey = "";
            // Picking a different destination instead of dismissing Buscar
            // must not restore a stale browsing position on a later visit.
            if (previous === "search") {
                win.collectionBeforeSearch = null;
                if (route !== "songs" && librarySlot.item && typeof librarySlot.item.resetSongsBrowsing === "function")
                    librarySlot.item.resetSongsBrowsing();
            }
            const shelves = ["albums", "songs", "playlists", "favorites", "genres", "folders"];
            // LibraryView keeps its own loader and scroll state between shelves.
            if (shelves.includes(previous) && shelves.includes(route)) {
                pageMotion.finish();
                return;
            }
            const order = ["home", "highlights", "sources", "albums", "artists", "songs", "genres",
                           "folders", "playlists", "lyrics", "favorites"];
            const direction = order.indexOf(route) >= order.indexOf(previous) ? 1 : -1;
            const search = route === "search" || previous === "search";
            const settings = route === "settings" || previous === "settings";
            // Highlights already stages its own podium. Sources and settings
            // follow the horizontal detail axis instead of lifting a long list.
            offsetX = search ? 0 : settings ? (route === "settings" ? 24 : -16)
                      : route === "sources" ? 19 : 0;
            offsetY = search ? (route === "search" ? -11 : 8)
                      : offsetX || route === "highlights" ? 0 : direction * 15;
            pageMotion.enterMs = search ? 125 : 135;
            pageMotion.replay();
        }

        Loader {
            id: normalSlot
            anchors.fill: parent
            active: viewLoader.normalActive
            visible: active
            sourceComponent: {
                if (viewLoader.searchActive) return searchViewComponent;
                switch (app.section) {
                case "lyrics": return lyricsAiViewComponent;
                case "sources": return sourcesViewComponent;
                default: return homeViewComponent;
                }
            }
        }

    }

    // ----- Footer -----
    PlaybackBar {
        id: footer
        objectName: "shellFooter"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: Theme.footerHeight
        store: app
        backdropSource: stageBackdrop
        z: 10
        // The dock gives up its cover, not a second fading copy of it.
        opacity: 1 - Math.min(1, Math.max(nowPlayingLoader.item?.arrival ?? 0,
                                         studioLoader.item?.arrival ?? 0) * 1.6)
        visible: (!app.nowPlayingOpen && !app.studioOpen) || opacity > 0.001
        Binding {
            target: footer.coverAnchor
            property: "opacity"
            value: 0
            when: nowPlayingLoader.item?.coverInFlight === true
        }
    }

    // The desktop drawer overlays the stage, not the transport.
    // Dismiss on an outside press without taking it from the actual control.
    MouseArea {
        anchors.left: app.nowPlayingOpen ? parent.left : sidebar.right
        anchors.right: queuePanel.left
        anchors.top: parent.top
        anchors.bottom: app.nowPlayingOpen ? parent.bottom : footer.top
        visible: app.queueOpen
        z: app.nowPlayingOpen ? 51 : 30

        onPressed: mouse => {
            mouse.accepted = false;
            app.queueOpen = false;
        }
    }

    Loader {
        id: queuePanel
        objectName: "queueDrawer"
        // Keep the geometry and focus-return owner in the shell; construct the
        // actual drawer only on first use and retain its scroll/editor state.
        property bool instantiated: false
        readonly property Item entryFocus: item?.entryFocus ?? null
        active: app.queueOpen
        onLoaded: {
            instantiated = true;
            if (app.queueOpen && previousFocus && !activeFocus)
                entryFocus?.forceActiveFocus(Qt.ShortcutFocusReason);
        }
        sourceComponent: QueuePanel {
            objectName: "queueDrawerBody"
            store: app
            onSearchRequested: {
                // Do not send a previous library-only query to a provider.
                app.searchQuery = "";
                if (app.searchOpen && viewLoader.item)
                    viewLoader.item.choose("", false);
                app.clearSourceResults();
                app.queueOpen = false;
                win.focusSearch();
            }
        }
        property bool openedByPointer: false
        property Item previousFocus: null
        property string originSection: ""
        StageMotion {
            id: queueTravel
            objectName: "queueTravel"
            open: app.queueOpen
            enterMs: 235
            exitMs: 175
            curve: Easing.InOutCubic
        }
        // Bring the queue in from the right edge, retracing the same path on Escape.
        readonly property real slide: Theme.motion ? queueTravel.remaining * 36 : 0
        x: win.width - width + slide
        y: 0
        width: item?.implicitWidth ?? 326
        height: win.height - y - (app.nowPlayingOpen ? 0 : Theme.footerHeight)
        opacity: Math.min(1, queueTravel.progress * 1.5)
        visible: app.queueOpen || queueTravel.progress > 0
        enabled: app.queueOpen
        z: app.nowPlayingOpen ? 52 : 40
    }

    // Give each layer the keyboard while it is open. Otherwise letters can
    // reach a hidden search field, or a hidden EQ slider can keep the arrows.
    function focusLayer(layer, open, initial) {
        if (open) {
            // IconButton clears its input flags on blur. Remember the gesture
            // before handing the queue focus so a click never becomes a Tab cue.
            if (layer === queuePanel)
                queuePanel.openedByPointer = activeFocusItem instanceof IconButton && activeFocusItem.pointerFocus;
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
        if (!layer.activeFocus && !((layer === queuePanel || layer === nowPlayingLoader || layer === equalizerLoader)
                && (!activeFocusItem || activeFocusItem === win.contentItem))) return;
        if (app.section === layer.originSection && previous && previous !== win.contentItem
                && previous.visible && previous.enabled) {
            previous.forceActiveFocus(layer === queuePanel && queuePanel.openedByPointer
                                      ? Qt.MouseFocusReason : Qt.ShortcutFocusReason);
        } else if (app.nowPlayingOpen) {
            nowPlayingLoader.item?.forceActiveFocus();
        } else {
            viewLoader.item?.forceActiveFocus();
        }
    }

    Connections {
        target: app
        function onEqOpenChanged() { win.focusLayer(equalizerLoader, app.eqOpen); }
        function onQueueOpenChanged() { win.focusLayer(queuePanel, app.queueOpen, queuePanel.entryFocus); }
        function onNowPlayingOpenChanged() { win.focusLayer(nowPlayingLoader, app.nowPlayingOpen); }
        function onLyricsTabRequested() {
            if (nowPlayingLoader.item) nowPlayingLoader.item.tab = 0;
        }
    }

    // The scrim covers both the collection and transport. The sheet sits at
    // the bottom on narrow windows and clears the transport on wider ones.
    StageMotion {
        id: eqTravel
        objectName: "eqTravel"
        open: app.eqOpen
        enterMs: 195
        exitMs: 135
    }

    Rectangle {
        id: eqScrim
        objectName: "eqShade"
        anchors.fill: parent
        color: Theme.bg
        opacity: 0.60 * eqTravel.progress
        visible: app.eqOpen || eqTravel.progress > 0
        enabled: app.eqOpen
        z: app.nowPlayingOpen ? 51 : 44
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
        // Closing unloads the mixer item; reopening creates a new one.
        property bool mixerLoaded: false
        active: app.eqOpen
        onLoaded: {
            mixerLoaded = true;
            Qt.callLater(restoreMixerFocus);
        }
        function restoreMixerFocus() {
            if (app.eqOpen && item && !activeFocus)
                item.forceActiveFocus(Qt.ShortcutFocusReason);
        }
        readonly property bool sheet: win.width <= 768
        readonly property int bottomGap: sheet ? 0 : Theme.footerHeight + 14
        readonly property real limit: sheet ? win.height * 0.86 : win.height - bottomGap - 24
        width: sheet ? win.width : Math.min(640, win.width * 0.94)
        height: Math.min(item?.implicitHeight || 0, Math.max(0, Math.floor(limit)))
        x: Math.round((win.width - width) / 2)
        y: win.height - height - bottomGap
        visible: app.eqOpen || eqTravel.progress > 0
        enabled: app.eqOpen
        z: app.nowPlayingOpen ? 52 : 46
        sourceComponent: equalizerViewComponent
        // The mixer rises out of the transport, anchored at the bottom edge.
        opacity: eqTravel.progress
        transform: Translate { y: eqTravel.remaining * (equalizerLoader.sheet ? 46 : 22) }
        transformOrigin: Item.Bottom
        scale: 1 - eqTravel.remaining * 0.028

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

        // Component-level focus cycling stays within the sheet. The native
        // desktop window intercepts Tab and Shift+Tab before these shortcuts.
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
    Component {
        id: nowPlayingViewComponent
        NowPlayingView {
            store: app
            dockCover: footer.coverAnchor
        }
    }

    Loader {
        id: nowPlayingLoader
        objectName: "nowLayer"
        property bool instantiated: false
        property bool settling: false
        active: app.nowPlayingOpen || settling
        Timer {
            id: nowPlayingReleaseTimer
            interval: 450
            onTriggered: { nowPlayingLoader.settling = false; gc(); }
        }
        Connections {
            target: app
            function onNowPlayingOpenChanged() {
                if (app.nowPlayingOpen) {
                    nowPlayingReleaseTimer.stop();
                    nowPlayingLoader.settling = true;
                } else if (nowPlayingLoader.item) {
                    nowPlayingReleaseTimer.restart();
                } else {
                    nowPlayingLoader.settling = false;
                }
            }
        }
        onLoaded: {
            instantiated = true;
            if (app.nowPlayingOpen) {
                settling = true;
                item.replayFirstEntry();
                Qt.callLater(restoreInitialPlayerFocus);
            }
        }
        property Item previousFocus: null
        property string originSection: ""
        anchors.fill: parent
        z: 50
        // Let the open handler remember the dock control before this fallback.
        function restoreInitialPlayerFocus() {
            if (app.nowPlayingOpen && item && !activeFocus)
                item.forceActiveFocus(Qt.ShortcutFocusReason);
        }
        // The actual cover travels above the backdrop. Scaling this loader
        // would bend the origin and also scale the lyrics and hit targets.
        visible: app.nowPlayingOpen || (item?.arrival ?? 0) > 0
        // Keep the art flight, not a full-screen pointer grab during departure.
        enabled: app.nowPlayingOpen
        sourceComponent: nowPlayingViewComponent
    }

    // ----- Lyrics Studio -----
    Loader {
        active: app.lyricComparisonOpen
        sourceComponent: Component { LyricsCompare { parent: win.contentItem; store: app } }
    }

    Component { id: lyricsStudioComponent; LyricsStudio { store: app } }

    Loader {
        id: studioLoader
        objectName: "studioSlot"
        property bool instantiated: false
        property bool settling: false
        active: app.studioOpen || settling
        Timer {
            id: studioReleaseTimer
            interval: 450
            onTriggered: { studioLoader.settling = false; gc(); }
        }
        Connections {
            target: app
            function onStudioOpenChanged() {
                if (app.studioOpen) {
                    studioReleaseTimer.stop();
                    studioLoader.settling = true;
                } else if (studioLoader.item) {
                    studioReleaseTimer.restart();
                } else {
                    studioLoader.settling = false;
                }
            }
        }
        onLoaded: {
            instantiated = true;
            if (app.studioOpen) {
                settling = true;
                item.replayFirstEntry();
            }
        }
        anchors.fill: parent
        z: 55
        visible: app.studioOpen || (item?.arrival ?? 0) > 0
        enabled: app.studioOpen
        sourceComponent: lyricsStudioComponent
    }

    // ----- Similar tracks -----
    Item {
        anchors.fill: parent
        visible: app.similarOpen || recommendations.progress > 0
        enabled: app.similarOpen
        opacity: recommendations.progress
        z: 60

        StageMotion {
            id: recommendations
            objectName: "similarTravel"
            open: app.similarOpen
            enterMs: 210
            exitMs: 145
        }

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
            transformOrigin: Item.Bottom
            scale: 1 - .045 * recommendations.remaining
            transform: Translate { y: 14 * recommendations.remaining }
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
                        source: typeof app.coverUrlForTrack === "function"
                            ? app.coverUrlForTrack(modelData) : ""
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
        anchors.fill: parent
        z: 80
        active: app.onboardingOpen
        visible: active
        sourceComponent: onboardingViewComponent
    }

    // ----- Toast -----
    Toast {
        id: toast
        objectName: "appToast"
        property var failedSelection: null
        anchors.horizontalCenter: parent.horizontalCenter
        y: win.height - (footer.visible ? Theme.footerHeight : 0) - 56
        z: 95
    }

    Timer {
        id: toastHideTimer
        interval: 2600
        onTriggered: {
            toast.failedSelection = null;
            toast.hide();
        }
    }

    Connections {
        target: app
        function onMusicFolderRequested() {
            if (!musicFolderDialog.visible) musicFolderDialog.open();
        }
        function onToastRequested(message) {
            const failure = app.failedPluginPlayback;
            toast.failedSelection = failure?.message === message ? failure : null;
            toast.show(message);
            toastHideTimer.restart();
        }
        // Retry reuses the exact failed selection. Never dismiss an unrelated
        // notification that arrived while the source was unavailable.
        function onPendingPluginPlaybackChanged() {
            if (!toast.failedSelection || app.pendingPluginPlayback !== toast.failedSelection) return;
            toast.failedSelection = null;
            toastHideTimer.stop();
            toast.hide();
        }
    }

    // ----- Floating player window -----
    Loader {
        objectName: "floatingPlayerSlot"
        // The mini is a separate native window. Do not allocate it or restore
        // its bounds when the profile has never asked to open it this run.
        active: app.settings.floatingPlayerEnabled === true || instantiated
        property bool instantiated: false
        onLoaded: instantiated = true
        sourceComponent: FloatingPlayer { store: app }
    }

    // Subtle frameless window glass edge
    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.width: win.maximized ? 0 : 1
        border.color: Theme.dark ? "#17201f" : "#d1d7dd"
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
    // The native window handles Space before a pointer-focused button can
    // consume it; editors and modal overlays keep their normal text input.
    readonly property bool desktopSpaceTransport: shortcutsReady && !editorFocused && !sidebar.searchFocused
                                                   && !app.queueOpen && !app.similarOpen && !app.eqOpen
    function desktopTogglePlayback() { app.togglePlay(); }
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
        onActivated: app.togglePlay()
    }
    Shortcut {
        sequence: "Escape"
        autoRepeat: false
        enabled: win.shortcutsReady && (!win.editorFocused || sidebar.searchFocused || equalizerLoader.modalFocus)
        onActivated: {
            if (app.similarOpen) app.similarOpen = false;
            else if (app.eqOpen || app.queueOpen) app.closeOverlays();
            else if (app.nowPlayingOpen) {
                if (!nowPlayingLoader.item?.dismissLyricsAssistant()) win.leavePlayer();
            }
            else if (app.searchOpen && app.pluginDetail && !win.editorFocused)
                app.closePluginDetail();
            else if (app.searchOpen) win.closeSearchAndRestoreFocus();
            else if (win.canReturnToSearchResults) win.returnToSearchResults();
            else if (app.section === "sources") viewLoader.item?.closeDetails();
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
        enabled: win.playbackKeys && app.settings.ambientMode !== true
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
        onActivated: app.openNowPlayingLyrics()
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
        enabled: win.playbackKeys && app.settings.ambientMode !== true
        onActivated: app.setVolume(Math.min(1, app.player.volume + 0.05))
    }
    Shortcut {
        sequence: "Ctrl+Down"
        enabled: win.playbackKeys && app.settings.ambientMode !== true
        onActivated: app.setVolume(Math.max(0, app.player.volume - 0.05))
    }
}
