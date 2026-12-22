pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root
    objectName: "foldersView"
    required property var store
    property real topControlInset: 0

    // Navigation derives only from indexed tracks. It never probes the file
    // system, and the first root is a fallback rather than a new preference.
    property string currentSubPath: ""
    property bool includeSubfolders: true
    property bool filterOpen: false
    property bool manualOpen: false
    readonly property string query: fold(filter.text.trim())
    readonly property var watched: store.folders
    readonly property var activeRoot: watched.find(f => f.path === store.selectedFolderPath) || watched[0] || null
    readonly property string rootPath: normalize(activeRoot?.path)
    readonly property string base: currentSubPath ? rootPath + "/" + currentSubPath : rootPath
    readonly property string prefix: base.toLowerCase() + "/"
    readonly property bool readFailed: !!store.folderError || store.scanJob?.state === "failed"
    onRootPathChanged: {
        currentSubPath = "";
        if (!activeRoot && filterOpen) closeFilter();
        if (activeRoot && manualOpen) { manualOpen = false; pathInput.clear(); }
    }
    onBaseChanged: {
        if (childrenList) childrenList.positionViewAtBeginning();
        if (tracks) tracks.positionViewAtBeginning();
    }
    onIncludeSubfoldersChanged: if (tracks) tracks.positionViewAtBeginning()
    onQueryChanged: {
        if (childrenList) childrenList.positionViewAtBeginning();
        if (tracks) tracks.positionViewAtBeginning();
    }

    function normalize(path) {
        return String(path || "").replace(/\\/g, "/").replace(/\/+$/, "");
    }
    function displayName(path) {
        const norm = normalize(path);
        return norm.slice(norm.lastIndexOf("/") + 1) || norm || path;
    }
    function fold(text) {
        return text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
    }
    // Only a successful add initiated here may move this browser. The native
    // chooser is shared with other views; a new request or navigation wins.
    property bool pendingAddition: false
    readonly property bool browsing: visible && store.section === "library"
        && store.libraryTab === "folders" && !store.searchOpen && !store.nowPlayingOpen
        && !store.studioOpen && !store.onboardingOpen
    onBrowsingChanged: if (!browsing) pendingAddition = false
    onCurrentSubPathChanged: pendingAddition = false
    function browse() {
        pendingAddition = store.requestMusicFolder() && browsing;
    }
    function submitPath() {
        if (!add.enabled) return;
        const url = store.manualFolderUrl(pathInput.text);
        pathInput.invalidPath = !String(url);
        if (pathInput.invalidPath) return;
        pendingAddition = true;
        if (!store.addFolder(url)) pendingAddition = false;
    }
    Connections {
        target: root.store
        function onMusicFolderRequested() { root.pendingAddition = false; }
        function onSelectedFolderPathChanged() { root.pendingAddition = false; }
        function onMusicFolderAdded(path) {
            if (!root.pendingAddition || !root.browsing) return;
            root.pendingAddition = false;
            const key = root.normalize(path).toLowerCase();
            const index = root.watched.findIndex(f => root.normalize(f.path).toLowerCase() === key);
            if (index < 0) return;
            root.selectRoot(root.watched[index]);
            roots.forceLayout();
            roots.positionViewAtIndex(index, ListView.Contain);
        }
    }
    function selectRoot(folder) {
        pendingAddition = false;
        currentSubPath = "";
        store.selectedFolderPath = folder.path;
    }
    function closeFilter() {
        filter.clear();
        filterOpen = false;
        filterButton.forceActiveFocus(Qt.TabFocusReason);
    }

    // Match a directory boundary, not a bare prefix: "Live" excludes
    // "Live 2". Keep original spelling in the labels and original track
    // objects for the playback commands.
    readonly property var paths: store.tracks.map(t => {
        const path = normalize(t.path);
        return {track:t, path, lower:path.toLowerCase()};
    })
    readonly property var descendants: {
        if (!activeRoot) return [];
        const start = prefix;
        const q = query;
        return paths.filter(p => {
            if (!p.lower.startsWith(start)) return false;
            const t = p.track;
            return !q || fold([t.title, t.albumTitle, t.fileName, t.artists?.join(" "),
                               t.genres?.join(" ")].join(" ")).includes(q);
        });
    }
    readonly property var subfolders: {
        const counts = new Map();
        for (const p of descendants) {
            const rest = p.path.slice(base.length + 1);
            const slash = rest.indexOf("/");
            if (slash <= 0) continue;
            const name = rest.slice(0, slash);
            const key = name.toLowerCase();
            const found = counts.get(key);
            if (found) found.count++;
            else counts.set(key, {name, path: currentSubPath ? currentSubPath + "/" + name : name, count:1});
        }
        return Array.from(counts.values()).sort((a, b) => a.name.localeCompare(b.name));
    }
    readonly property var songs: {
        const start = base.length + 1;
        const list = includeSubfolders ? descendants : descendants.filter(p => p.path.indexOf("/", start) < 0);
        return list.map(p => p.track).sort((a, b) => a.path.localeCompare(b.path));
    }
    readonly property var crumbs: {
        if (!activeRoot) return [];
        const list = [{name:displayName(activeRoot.path), path:""}];
        let path = "";
        for (const name of currentSubPath.split("/").filter(Boolean)) {
            path = path ? path + "/" + name : name;
            list.push({name, path});
        }
        return list;
    }

    readonly property color accent: Theme.vividAccent(Theme.accent, Theme.dark)
    readonly property color ink: Theme.accentInk
    readonly property color tint: accent
    readonly property color muted: Theme.muted
    readonly property color selected: Theme.accentSoft
    readonly property color soft: Qt.rgba(tint.r, tint.g, tint.b, Theme.dark ? 0.11 : 0.085)
    readonly property bool audioActive: root.visible && root.store.playing && Theme.motion
                                        && !(root.store.settings?.liteMode ?? false)
    readonly property string playingPath: root.store.currentTrack?.path
        ? normalize(root.store.currentTrack.path).toLowerCase() : ""
    function isPlayingFolder(folder) {
        if (!folder?.path || !playingPath) return false;
        const p = normalize(folder.path).toLowerCase() + "/";
        return playingPath.startsWith(p);
    }

    component LabelText: Text {
        font.family: Theme.font
        font.pixelSize: 13
        textFormat: Text.PlainText
        color: Theme.text
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }
    component Count: LabelText {
        font.family: Theme.editorial
        font.italic: true; font.pixelSize: 14
        font.features: { "tnum": 1 }
        color: root.muted
    }
    component Action: GestureButton {
        id: actionBtn
        property bool pointerFocus: false
        padding: 0; horizontalPadding: 0
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.name: text
        onPressed: pointerFocus = true
        onActiveFocusChanged: if (!activeFocus) pointerFocus = false
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && !actionBtn.pointerFocus && event.modifiers === Qt.NoModifier)
                event.accepted = true;
        }
        Keys.onReturnPressed: { pointerFocus = false; clicked(); }
        Keys.onEnterPressed: { pointerFocus = false; clicked(); }
        background: Rectangle {
            radius: 4
            color: actionBtn.hovered ? Theme.hover : "transparent"
            border.color: (!actionBtn.pointerFocus && actionBtn.visualFocus) ? Theme.focusRing : "transparent"
        }
    }
    component Solid: Action {
        id: solid
        textCue: false
        required property string glyph
        property bool rounded: true
        property int size: 12
        width: caption.implicitWidth + size + 31
        contentItem: Item {
            scale: 1 - 0.04 * solid.gesture.press
            Row {
                anchors.centerIn: parent; spacing: 5
                AppIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    width: solid.size; height: solid.size
                    name: solid.glyph; filled: name === "play"
                    gesture: solid.gesture
                    color: caption.color
                }
                LabelText {
                    id: caption
                    text: solid.text
                    font.pixelSize: solid.size; font.weight: Font.Medium
                    color: Theme.readableInk(root.accent)
                }
            }
        }
        background: Rectangle {
            radius: Theme.radiusSm
            color: solid.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
            border.width: (!solid.pointerFocus && solid.visualFocus) ? 2 : 0; border.color: caption.color
        }
    }

    component Rise: Translate {
        id: rise
        required property int delay
        property real progress: 1
        readonly property bool enabled: Theme.motion
        y: 8 * (1 - progress)
        property SequentialAnimation animation: SequentialAnimation {
            PauseAnimation { duration: rise.delay }
            NumberAnimation { target: rise; property: "progress"; to: 1; duration: 420; easing.type: Easing.OutQuart }
        }
        Component.onCompleted: if (enabled) { progress = 0; animation.start(); }
        onEnabledChanged: if (!enabled && animation) { animation.stop(); progress = 1; }
    }

    component Tool: IconButton {
        buttonSize: 24; iconSize: 14
        Keys.onShortcutOverride: function(event) { if (event.key === Qt.Key_Space) event.accepted = true; }
    }
    component Section: LabelText {
        font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 1
        color: root.muted
        height: 18
    }

    Rectangle {
        id: pane
        objectName: "folderBrowser"
        width: root.activeRoot ? 290 : root.width
        height: parent.height
        color: Theme.side

        Row {
            visible: !root.filterOpen
            x: 16; y: 13; spacing: 7
            LabelText {
                text: qsTr("TU MÚSICA"); color: root.ink
                font.pixelSize: 10; font.weight: Font.DemiBold; font.letterSpacing: 1.6
            }
            Count { text: "05"; color: root.ink; font.pixelSize: 12; font.weight: Font.DemiBold }
        }
        Row {
            visible: !root.filterOpen
            x: 16; y: 30; spacing: 8
            LabelText {
                objectName: "localFilesTitle"
                text: qsTr("Archivos locales"); height: 26
                font.pixelSize: 21; font.weight: Font.Bold; font.letterSpacing: -0.59
            }
            Count { text: root.watched.length; height: 26 }
        }
        Row {
            id: tools
            visible: !!root.activeRoot
            anchors.right: parent.right; anchors.rightMargin: 14
            y: 61; spacing: 4
            Tool {
                id: filterButton
                panelOpen: root.filterOpen
                objectName: "folderFilterButton"
                icon: root.filterOpen ? "close" : "search"; baseColor: root.muted
                tooltip: root.filterOpen ? qsTr("Quitar filtro") : qsTr("Filtrar canciones de la carpeta")
                buttonSize: 28
                onClicked: {
                    if (root.filterOpen) root.closeFilter();
                    else {
                        root.filterOpen = true;
                        filter.forceActiveFocus(Qt.TabFocusReason);
                    }
                }
            }
            Tool {
                id: more
                panelOpen: menu.opened
                objectName: "folderOptions"
                buttonSize: 28; iconSize: 16
                icon: "more"; baseColor: root.muted
                tooltip: qsTr("Escaneo y análisis")
                onClicked: menu.popup(more, more.width - menu.width, more.height + 2)
            }
            Solid {
                objectName: root.activeRoot ? "libraryAddFolder" : ""
                height: 28
                rounded: false
                glyph: "folder"; text: qsTr("Añadir carpeta")
                Accessible.name: qsTr("Añadir carpeta de música")
                enabled: !root.store.scanning
                onClicked: root.browse()
            }
        }

        Menu {
            id: menu
            objectName: "folderMenu"
            width: 196; padding: 4
            height: 2 * padding + 4 * 34
            background: Rectangle { radius: Theme.radiusSm; color: Theme.elevated; border.color: Theme.borderStrong }
            component Command: GestureMenuItem {
                id: action
                height: 34
                Accessible.name: text
                background: Rectangle {
                    radius: 5
                    color: action.highlighted ? Theme.hover : "transparent"
                }
                contentItem: LabelText {
                    leftPadding: 6; text: action.text
                    color: action.enabled ? Theme.text : root.muted
                }
            }
            Command {
                text: qsTr("Escanear cambios")
                enabled: !root.store.scanning
                onTriggered: root.store.scanLibrary(false)
            }
            Command {
                text: qsTr("Volver a escanear")
                enabled: !root.store.scanning
                onTriggered: root.store.scanLibrary(true)
            }
            Command {
                text: qsTr("Analizar Mood")
                enabled: !root.store.busy && root.store.trackCount > 0
                onTriggered: root.store.analyzeLibrary(false)
            }
            Command {
                text: qsTr("Reanalizar todo")
                enabled: !root.store.busy && root.store.trackCount > 0
                onTriggered: root.store.analyzeLibrary(true)
            }
            onClosed: if (more.visible) more.forceActiveFocus(Qt.TabFocusReason)
        }

        TextField {
            id: filter
            objectName: "folderFilter"
            visible: root.filterOpen
            x: 12; y: 26
            width: parent.width - 24; height: 34
            leftPadding: 10; rightPadding: 6
            placeholderText: qsTr("Filtrar música"); Accessible.name: placeholderText
            color: Theme.text; placeholderTextColor: root.muted
            selectionColor: root.accent; selectedTextColor: Theme.readableInk(root.accent)
            font.family: Theme.font; font.pixelSize: 12
            background: Rectangle {
                radius: Theme.radiusSm; color: Theme.searchBg
                border.color: filter.activeFocus ? Theme.focusRing : Theme.border
            }
            Keys.onShortcutOverride: function(event) {
                if (event.key === Qt.Key_Escape || event.key === Qt.Key_Space
                        || (event.modifiers === Qt.ControlModifier
                            && (event.key === Qt.Key_Left || event.key === Qt.Key_Right)))
                    event.accepted = true;
            }
            Keys.onEscapePressed: root.closeFilter()
        }
        Rectangle { x: 16; y: root.activeRoot ? 98 : 68; width: parent.width - 30; height: 1; color: Theme.glassBorder }

        Item {
            id: form
            visible: root.manualOpen && !root.activeRoot
            x: 12; y: 69; width: parent.width - 24; height: 30
            TextField {
                id: pathInput
                objectName: "folderPathInput"
                property bool invalidPath: false
                onTextChanged: invalidPath = false
                onVisibleChanged: if (!visible) invalidPath = false
                Accessible.description: invalidPath ? pathError.text : ""
                width: form.width - 6 - add.width; height: 30
                leftPadding: 9; rightPadding: 9
                placeholderText: Qt.platform.os === "windows" ? qsTr("C:\\Música") : qsTr("/home/usuario/Música")
                Accessible.name: qsTr("Ruta de la carpeta")
                color: Theme.text; placeholderTextColor: root.muted
                selectionColor: root.accent; selectedTextColor: Theme.readableInk(root.accent)
                font.family: Theme.font; font.pixelSize: 12
                background: Rectangle {
                    radius: 4; color: Theme.bg
                    border.color: pathInput.invalidPath ? Theme.danger : pathInput.activeFocus ? root.ink : Theme.border
                }
                Keys.onShortcutOverride: function(event) {
                    if (event.key === Qt.Key_Escape || event.key === Qt.Key_Space
                            || (event.modifiers === Qt.ControlModifier
                                && (event.key === Qt.Key_Left || event.key === Qt.Key_Right)))
                        event.accepted = true;
                }
                Keys.onEscapePressed: manualToggle.clicked()
                onAccepted: root.submitPath()
            }
            Action {
                id: add
                objectName: "folderPathSubmit"
                anchors.right: parent.right
                width: Math.max(66, addText.implicitWidth + 22); height: 30
                text: qsTr("Agregar")
                enabled: root.store.isReady && !root.store.scanning && pathInput.text.trim().length > 0
                opacity: enabled ? 1 : 0.4
                contentItem: LabelText {
                    id: addText
                    text: add.text; horizontalAlignment: Text.AlignHCenter
                    font.pixelSize: 12; font.weight: Font.DemiBold
                    color: Theme.readableInk(root.accent)
                }
                background: Rectangle {
                    radius: 4; color: add.hovered ? Qt.lighter(root.accent, 1.08) : root.accent
                    border.width: add.visualFocus ? 2 : 0; border.color: addText.color
                }
                onClicked: root.submitPath()
            }
        }

        LabelText {
            id: pathError
            objectName: "folderPathError"
            visible: form.visible && pathInput.invalidPath
            x: form.x; y: form.y + form.height + 5; width: form.width
            color: Theme.danger; font.pixelSize: 12
            text: qsTr("Escribe la ruta completa de una carpeta local que exista.")
        }
        Column {
            id: empty
            visible: !root.activeRoot
            anchors.horizontalCenter: parent.horizontalCenter
            readonly property real contentTop: form.visible ? 109 : 69
            y: contentTop + Math.max(0, (pane.height - contentTop - height) / 2)
            width: Math.min(336, parent.width - 24)
            topPadding: 32; spacing: 10
            AppIcon {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 34; height: 34; name: "folder"
                strokeWidth: 1.3; color: root.muted
            }
            LabelText {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                font.pixelSize: 16; font.weight: Font.DemiBold
                text: root.store.scanning ? qsTr("Buscando música…") : qsTr("Todavía no has añadido carpetas")
            }
            LabelText {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                color: Theme.textSecondary; font.letterSpacing: -0.18
                text: root.store.folderFeedback || qsTr("Añade una carpeta de tu equipo para ver sus canciones y subcarpetas. Tus archivos se quedan donde están.")
            }
            Solid {
                objectName: !root.activeRoot ? "libraryAddFolder" : ""
                anchors.horizontalCenter: parent.horizontalCenter
                height: 32; size: 13
                enabled: !root.store.scanning
                glyph: "folder"; text: qsTr("Agregar carpeta de música")
                onClicked: root.browse()
            }
            Item { height: 24; width: 1 } // v4 EmptyState bottom inset before the link
            Action {
                id: manualToggle
                panelOpen: root.manualOpen
                objectName: "folderManualToggle"
                anchors.horizontalCenter: parent.horizontalCenter
                width: link.implicitWidth + 8; height: 22
                text: root.manualOpen ? qsTr("Ocultar ruta manual") : qsTr("O escribe la ruta manualmente")
                contentItem: LabelText {
                    id: link
                    text: manualToggle.text; horizontalAlignment: Text.AlignHCenter
                    font.pixelSize: 12; font.underline: true
                    color: manualToggle.hovered ? Theme.text : root.muted
                }
                onClicked: {
                    root.manualOpen = !root.manualOpen;
                    if (root.manualOpen) pathInput.forceActiveFocus(Qt.TabFocusReason);
                    else manualToggle.forceActiveFocus(Qt.TabFocusReason);
                }
            }
        }

        Section {
            visible: !!root.activeRoot
            x: 20; y: 105
            text: qsTr("CARPETAS AÑADIDAS")
        }
        ListView {
            id: roots
            objectName: "folderRoots"
            x: 6; y: 128.5
            width: parent.width - 12; height: Math.min(contentHeight, pane.height * 0.38 - 40)
            clip: true; spacing: 2
            boundsBehavior: Flickable.StopAtBounds
            model: root.watched.length
            ScrollBar.vertical: ScrollBar {}
            delegate: Item {
                id: line
                required property int index
                readonly property var folder: root.watched[index]
                readonly property bool selected: !!folder && folder.id === root.activeRoot?.id
                width: roots.width; height: 34
                HoverHandler { id: enter }
                function reveal() { roots.positionViewAtIndex(index, ListView.Contain); }

                Action {
                    id: choice
                    textCue: false
                    objectName: "libraryFolder-" + line.folder?.id
                    anchors.fill: parent
                    text: line.folder?.path || ""
                    Accessible.selected: line.selected
                    ToolTip.text: hovered && line.folder
                        ? qsTr("%1 · %2 pistas").arg(text).arg(root.store.folderTrackCount(line.folder)) : ""
                    ToolTip.visible: hovered && text.length > 0
                    ToolTip.delay: 700
                    background: Rectangle {
                        radius: 4
                        color: line.selected ? root.selected : enter.hovered ? Theme.hover : "transparent"
                        border.color: (!choice.pointerFocus && choice.visualFocus) ? Theme.focusRing : "transparent"
                    }
                    contentItem: Item {
                        transform: Rise { delay: Math.min(line.index, 9) * 32 }
                        AppIcon {
                            x: 8; anchors.verticalCenter: parent.verticalCenter
                            height: 15; width: 15; name: "folder"
                            gesture: choice.gesture
                            color: line.selected ? root.ink : root.muted
                        }
                        LabelText {
                            x: 31; height: parent.height
                            width: parent.width - x - (rowTools.opacity > 0 ? rowTools.width + 8 : (folderBars.visible ? 26 : 8))
                            text: root.displayName(choice.text)
                            color: line.selected ? root.ink : enter.hovered ? Theme.text : Theme.textSecondary
                            font.weight: line.selected ? Font.DemiBold : Font.Normal
                            transform: Translate {
                                x: enter.hovered && Theme.motion ? 2 : 0
                                Behavior on x {
                                    NumberAnimation { duration: Theme.motion ? 130 : 0; easing.type: Easing.OutCubic }
                                }
                            }
                        }
                        Row {
                            id: folderBars
                            visible: root.isPlayingFolder(line.folder) && rowTools.opacity === 0
                            anchors.right: parent.right; anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2; height: 12
                            Repeater {
                                model: folderBars.visible ? 3 : 0
                                Rectangle {
                                    required property int index
                                    width: 2.5; height: 12; radius: 1.25
                                    color: root.accent
                                    readonly property real level: root.audioActive
                                        ? (index === 0 ? Number(root.store.meters?.low ?? 0)
                                           : index === 1 ? Number(root.store.meters?.mid ?? 0)
                                           : Number(root.store.meters?.high ?? 0))
                                        : (index === 0 ? 0.35 : index === 1 ? 0.62 : 0.44)
                                    transform: Scale {
                                        origin.y: 12
                                        yScale: Math.max(0.24, Math.min(1, isFinite(level) ? level : 0.24))
                                    }
                                }
                            }
                        }
                    }
                    onClicked: if (line.folder) root.selectRoot(line.folder)
                    onActiveFocusChanged: if (activeFocus) line.reveal()
                }
                Row {
                    id: rowTools
                    anchors.right: parent.right; anchors.rightMargin: 6
                    anchors.verticalCenter: parent.verticalCenter
                    opacity: enter.hovered || choice.activeFocus || songsLink.activeFocus
                             || reveal.activeFocus || remove.activeFocus ? 1 : 0
                    Tool {
                        id: songsLink
                        objectName: "folderSongs-" + line.folder?.id
                        icon: "music"; tooltip: qsTr("Ver en Canciones")
                        onActiveFocusChanged: if (activeFocus) line.reveal()
                        onClicked: if (line.folder) root.store.openFolder(line.folder)
                    }
                    Tool {
                        id: reveal
                        objectName: "revealFolder-" + line.folder?.id
                        icon: "external"; tooltip: qsTr("Abrir en el explorador")
                        onActiveFocusChanged: if (activeFocus) line.reveal()
                        onClicked: if (line.folder) root.store.revealPath(line.folder.path)
                    }
                    Tool {
                        id: remove
                        objectName: "removeFolder-" + line.folder?.id
                        icon: "trash"; tooltip: qsTr("Quitar carpeta raíz")
                        Accessible.name: qsTr("Quitar %1").arg(choice.text)
                        enabled: !root.store.scanning
                        onActiveFocusChanged: if (activeFocus) line.reveal()
                        onClicked: if (line.folder) root.store.removeFolder(line.folder)
                    }
                }
            }
        }
        Rectangle {
            id: split
            visible: !!root.activeRoot
            y: roots.y + roots.height + 10
            width: parent.width; height: 1; color: Theme.glassBorder
        }
        Section {
            visible: !!root.activeRoot
            x: 14; y: split.y + 13
            text: qsTr("SUBCARPETAS")
        }
        ListView {
            id: childrenList
            objectName: "folderChildren"
            visible: !!root.activeRoot
            x: 6; y: split.y + 34.5
            width: parent.width - 12; height: Math.max(0, parent.height - y)
            clip: true; spacing: 2; bottomMargin: 14
            boundsBehavior: Flickable.StopAtBounds
            model: root.subfolders.length
            ScrollBar.vertical: ScrollBar {}
            header: Action {
                id: up
                textCue: false
                objectName: "folderUp"
                width: childrenList.width
                visible: !!root.currentSubPath
                height: visible ? 32.8 : 0
                text: qsTr("Subir un nivel")
                contentItem: Item {
                    AppIcon {
                        x: 8; anchors.verticalCenter: parent.verticalCenter
                        height: 14; width: 14; name: "chevron-left"; color: root.muted
                        gesture: up.gesture
                    }
                    LabelText {
                        x: 31; height: parent.height
                        text: up.text; color: root.muted
                    }
                }
                onClicked: root.currentSubPath = root.crumbs[root.crumbs.length - 2]?.path || ""
            }
            delegate: Action {
                id: sub
                textCue: false
                required property int index
                readonly property var child: root.subfolders[index]
                objectName: "subfolder-" + index
                height: 30.8; width: childrenList.width
                text: child?.name || ""
                Accessible.name: text + ", " + count.text
                contentItem: Item {
                    transform: Rise { delay: Math.min(sub.index, 9) * 32 }
                    AppIcon {
                        x: 8; anchors.verticalCenter: parent.verticalCenter
                        height: 15; width: 15; name: "folder"; color: Theme.textSecondary
                        gesture: sub.gesture
                    }
                    LabelText {
                        x: 31; width: count.x - x - 8; height: parent.height
                        text: sub.text
                    }
                    Count {
                        id: count
                        anchors.right: parent.right; anchors.rightMargin: 8
                        height: parent.height; font.pixelSize: 13
                        text: sub.child?.count ?? 0
                    }
                }
                onClicked: if (child) root.currentSubPath = child.path
                onActiveFocusChanged: if (activeFocus) childrenList.positionViewAtIndex(index, ListView.Contain)
            }
            footer: LabelText {
                visible: childrenList.count === 0 && text.length > 0
                text: root.readFailed || root.store.scanning ? "" : root.query
                    ? qsTr("No hay subcarpetas que coincidan.") : qsTr("No hay subcarpetas con música indexada aquí.")
                color: root.muted; font.pixelSize: 12
                width: childrenList.width; height: visible ? 36 : 0; leftPadding: 8
            }
        }
        Rectangle {
            visible: !!root.activeRoot
            anchors.right: parent.right
            width: 1
            height: parent.height
            color: Theme.glassBorder
        }
    }

    Item {
        id: paneRight
        objectName: "folderTracksPane"
        visible: !!root.activeRoot
        x: pane.width; width: Math.max(0, root.width - x)
        // Keep the rightmost transport actions below the native title bar.
        y: root.topControlInset
        height: Math.max(0, parent.height - y)

        Item {
            id: header
            width: parent.width
            height: Math.max(root.songs.length ? 51 : 48, trail.height + 23)

            Flickable {
                id: trail
                x: 18; width: Math.max(0, controls.x - x - 12)
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: -2
                readonly property int maxHeight: 78
                height: Math.min(maxHeight, flow.implicitHeight)
                contentHeight: flow.implicitHeight; contentWidth: width
                boundsBehavior: Flickable.StopAtBounds; clip: true
                // The Flickable may still have its previous height as a crumb is removed.
                onContentHeightChanged: contentY = Math.max(0, contentHeight - maxHeight)
                Flow {
                    id: flow
                    width: trail.width; spacing: 2
                    Repeater {
                        model: root.crumbs.length
                        // Repeater initially creates every button at (0,0).
                        // Lay out the final set before a rapid "up" click.
                        onItemAdded: function(index) {
                            if (index + 1 === root.crumbs.length) flow.forceLayout();
                        }
                        Item {
                            id: crumb
                            required property int index
                            readonly property var entry: root.crumbs[index]
                            width: Math.min(flow.width, button.implicitWidth + button.x)
                            height: 25
                            AppIcon {
                                visible: crumb.index > 0
                                anchors.verticalCenter: parent.verticalCenter
                                width: 13; height: 13; name: "chevron-right"; color: root.muted
                            }
                            Action {
                                id: button
                                objectName: "folderCrumb-" + crumb.index
                                x: crumb.index ? 15 : 0
                                width: Math.max(0, parent.width - x); height: parent.height
                                implicitWidth: label.implicitWidth
                                text: crumb.entry?.name || ""
                                Accessible.description: crumb.index === 0
                                    ? qsTr("Carpeta añadida: %1").arg(root.rootPath) : qsTr("Subcarpeta")
                                Accessible.selected: label.current
                                ToolTip.text: crumb.index === 0 ? root.rootPath : text
                                ToolTip.visible: hovered && (crumb.index === 0 || label.truncated)
                                onClicked: if (crumb.entry) root.currentSubPath = crumb.entry.path
                                onActiveFocusChanged: if (activeFocus)
                                    trail.contentY = Math.min(crumb.y, Math.max(0, trail.contentHeight - trail.maxHeight))
                                contentItem: LabelText {
                                    id: label
                                    readonly property bool current: crumb.index === root.crumbs.length - 1
                                    text: button.text; leftPadding: 7; rightPadding: 7
                                    font.weight: current ? Font.DemiBold : Font.Normal
                                    color: current ? Theme.text : Theme.textSecondary
                                }
                            }
                        }
                    }
                }
            }

            Row {
                id: controls
                anchors.right: parent.right; anchors.rightMargin: 18
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: -2
                spacing: 10
                Action {
                    id: nested
                    objectName: "includeSubfolders"
                    width: nestedText.implicitWidth + 18; height: 28
                    text: qsTr("Incluir subcarpetas")
                    Accessible.role: Accessible.CheckBox
                    Accessible.checkable: true; Accessible.checked: root.includeSubfolders
                    contentItem: Item {
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 13; height: 13; radius: 2
                            color: root.includeSubfolders ? root.ink : "transparent"
                            border.color: root.includeSubfolders ? root.ink : root.muted
                            AppIcon {
                                anchors.centerIn: parent
                                width: 11; height: 11; name: "check"; strokeWidth: 3
                                gesture: nested.gesture
                                visible: root.includeSubfolders; color: Theme.readableInk(root.ink)
                            }
                        }
                        LabelText {
                            id: nestedText
                            x: 18; height: parent.height
                            text: nested.text; font.pixelSize: 12; color: Theme.textSecondary
                        }
                    }
                    onClicked: root.includeSubfolders = !root.includeSubfolders
                }
                Solid {
                    objectName: "folderPlay"
                    visible: root.songs.length > 0
                    height: 28; glyph: "play"
                    text: qsTr("Reproducir (%1)").arg(root.songs.length)
                    onClicked: root.store.playTracksList(root.songs, 0)
                }
                Tool {
                    objectName: "folderShuffle"
                    visible: root.songs.length > 0
                    buttonSize: 28; icon: "shuffle"; motion: "shuffle"; circular: true
                    tooltip: qsTr("Reproducir carpeta en aleatorio")
                    onClicked: root.store.shuffleTracksList(root.songs)
                }
            }
            Rectangle { width: parent.width; height: 1; y: parent.height - 1; color: Theme.border }
        }

        ListView {
            id: tracks
            objectName: "folderTracks"
            x: 14; width: Math.max(0, parent.width - 28)
            y: header.height + 8; height: Math.max(0, feedback.y - y)
            clip: true; bottomMargin: 16; cacheBuffer: 276
            reuseItems: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.songs.length
            ScrollBar.vertical: ScrollBar {}
            delegate: TrackRow {
                required index
                ListView.onPooled: {
                    // Transient actions belong to the old song; retire them
                    // before Qt binds this row to a different folder entry.
                    const menu = rowMenu;
                    const picker = playlistPicker;
                    rowMenu = null;
                    playlistPicker = null;
                    if (menu) { menu.close(); menu.destroy(); }
                    if (picker) { picker.close(); picker.destroy(); }
                    focus = false;
                }
                objectName: "folderTrack-" + index
                width: tracks.width
                store: root.store
                track: root.songs[index]
                folderDetail: true; showAlbum: false
                currentBackground: root.soft
                externalPlayback: true
                onPlayRequested: root.store.playTracksList(root.songs, index)
                onActiveFocusChanged: if (activeFocus) tracks.positionViewAtIndex(index, ListView.Contain)
            }
        }
        LabelText {
            objectName: "folderEmptyTracks"
            visible: !tracks.count && !root.readFailed && !root.store.scanning
            anchors.centerIn: tracks
            width: Math.max(0, tracks.width - 28)
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            color: root.muted
            text: root.query ? qsTr("No se encontraron canciones.")
                : root.includeSubfolders ? qsTr("No hay canciones indexadas en esta carpeta.")
                : qsTr("No hay canciones aquí. Prueba activar «Incluir subcarpetas».")
        }

        // New v5 operations stay within reach without replacing the browser.
        Column {
            id: feedback
            x: 14; width: Math.max(0, parent.width - 28)
            anchors.bottom: parent.bottom
            spacing: 4
            JobProgress {
                objectName: "folderScanJob"
                width: parent.width
                store: root.store
                job: root.store.scanning ? root.store.scanJob : null
                fallbackLabel: qsTr("Escaneando")
            }
            LabelText {
                objectName: "folderReadFeedback"
                width: parent.width; topPadding: 6; bottomPadding: 10
                visible: !root.store.scanning && !!root.store.folderFeedback
                text: root.store.folderFeedback
                color: Theme.textSecondary; wrapMode: Text.WordWrap; maximumLineCount: 3
                ToolTip.visible: truncated && help.hovered
                ToolTip.text: text
                HoverHandler { id: help }
            }
            JobProgress {
                objectName: "folderMoodJob"
                width: parent.width
                store: root.store
                job: root.store.analysisJob
                cancellable: active
                fallbackLabel: job ? qsTr("Mood CLAP / %1").arg(root.store.jobStateLabel(job)) : ""
            }
        }
    }
}
