pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// First-run tour (v4-native): copy + live stage on every step, editable
// summary at the end. Everything shown here is real app state.
Rectangle {
    id: root

    required property var store
    objectName: "onboardingView"

    readonly property alias entryFocus: nextButton
    property int step: 0
    readonly property int lastStep: 5
    property bool editingFromSummary: false
    property real demoPositionMs: 0
    property double demoAnchor: 0
    property int pulseTick: 0

    readonly property var settings: store ? (store.settings || ({})) : ({})
    readonly property var alignStatus: store ? (store.localAlignStatus || ({})) : ({})
    readonly property bool alignSupported: alignStatus.supported === true
    readonly property bool alignReady: alignStatus.ready === true
    readonly property bool alignBusy: store ? (store.localAlignBusy === true || store.localAlignPreparing === true) : false
    readonly property bool mediumAllowed: alignStatus.mediumSupported === true
    readonly property string activePlan: settings.localSyncPlan || "lite"
    readonly property var tracks: store && store.tracks ? store.tracks : []
    readonly property var albums: store && store.albums ? store.albums : []
    readonly property var folders: store && store.folders ? store.folders : []
    readonly property var bundled: store && store.bundledPlugins ? store.bundledPlugins : []

    readonly property var showcaseTrack: (store && store.currentTrack)
                                         || (tracks.length > 0 ? tracks[0] : null)
    readonly property string showcaseTitle: showcaseTrack ? (showcaseTrack.title || "Ámbar") : "Ámbar"
    readonly property string showcaseArtist: {
        if (showcaseTrack && showcaseTrack.artists && showcaseTrack.artists.length > 0)
            return showcaseTrack.artists.join(", ");
        return "Lena Ríos";
    }
    readonly property string showcaseArtwork: {
        const id = (showcaseTrack && showcaseTrack.artworkId)
                   || (albums.length > 0 ? albums[0].artworkId : "");
        return root.coverSource(id);
    }

    readonly property var accents: [
        { hex: "#ededed", name: qsTr("Neutro") },
        { hex: "#6260e3", name: qsTr("Índigo") },
        { hex: "#f0266f", name: qsTr("Magenta") },
        { hex: "#f5004a", name: qsTr("Carmesí") },
        { hex: "#f78f1e", name: qsTr("Ámbar") },
        { hex: "#10b981", name: qsTr("Jade") },
        { hex: "#3fdcdd", name: qsTr("Cian") },
        { hex: "#88c0d0", name: qsTr("Ártico") },
        { hex: "#a682ff", name: qsTr("Lavanda") },
        { hex: "#fb7185", name: qsTr("Rubí") }
    ]

    readonly property var engines: [
        { id: "lite", name: qsTr("Lite"), copy: qsTr("Alinea letras existentes."), specs: "wav2vec2 int8 · ~380 MB" },
        { id: "basic", name: qsTr("Turbo"), copy: qsTr("Transcribe y alinea."), specs: "Whisper turbo q8 · ~1,1 GB" },
        { id: "medium", name: qsTr("Studio"), copy: qsTr("Para mezclas densas."), specs: "Whisper large-v3 f16\nNVIDIA 5 GB" },
        { id: "auto", name: qsTr("Smart"), copy: qsTr("Lite si ya hay letra."), specs: qsTr("Whisper si falta.") }
    ]

    readonly property var summaryRows: [
        { key: "appearance", term: qsTr("Apariencia"), value: themeLabel() + " · " + accentName()
          + " · " + qsTr("Iconos %1").arg(Theme.iconFamily === "solid" ? qsTr("Sólido")
                                    : Theme.iconFamily === "duo" ? qsTr("Dúo") : qsTr("Línea")), step: 1 },
        {
            key: "library",
            term: qsTr("Biblioteca"),
            value: folders.length === 0
                   ? qsTr("Sin carpetas todavía")
                   : String(store.librarySummary || "") + " · " + folders.length
                     + (folders.length === 1 ? qsTr(" carpeta") : qsTr(" carpetas")),
            step: 2
        },
        {
            key: "audio",
            term: qsTr("Audio"),
            value: [
                !(settings.equalizer && settings.equalizer.loudness === false) ? qsTr("Loudness") : qsTr("Sin loudness"),
                settings.gaplessPlayback === true ? qsTr("gapless") : "",
                (Number(settings.crossfadeSeconds) || 0) > 0 ? qsTr("fundido %1 s").arg(Number(settings.crossfadeSeconds)) : ""
            ].filter(function (part) { return part.length > 0; }).join(" · "),
            step: 3
        },
        {
            key: "lyrics",
            term: qsTr("Letras"),
            value: planName(activePlan)
                   + " · " + (settings.downloadLyricsOnline !== false ? qsTr("descarga online") : qsTr("solo locales"))
                   + (settings.saveLyricsToLrc === true ? qsTr(" · guarda .lrc") : ""),
            step: 4
        },
        {
            key: "sources",
            term: qsTr("Fuentes"),
            value: sourceSummary(),
            step: 4
        }
    ]

    readonly property var demoLyrics: ({
        source: "lrc",
        text: "Nel mezzo del cammin di nostra vita\nmi ritrovai per una selva oscura\nché la diritta via era smarrita",
        isSynced: true,
        hasWordTiming: true,
        lines: [
            { timeMs: 0, text: "Nel mezzo del cammin di nostra vita",
              words: root.timedWords(0, 2300, "Nel mezzo del cammin di nostra vita") },
            { timeMs: 2700, text: "mi ritrovai per una selva oscura",
              words: root.timedWords(2700, 2500, "mi ritrovai per una selva oscura") },
            { timeMs: 5600, text: "ché la diritta via era smarrita",
              words: root.timedWords(5600, 2200, "ché la diritta via era smarrita") }
        ]
    })

    color: Theme.bg
    focus: true

    RadialWash {
        anchors.fill: parent
        baseColor: Theme.bg
        tintA: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.dark ? 0.20 : 0.12)
        tintB: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.dark ? 0.09 : 0.06)
        spotA: [0.16, 0.24, 0.62, 0.85]
        spotB: [0.88, 0.82, 0.58, 0.72]
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: event => event.accepted = true
    }

    component TourChoice: Rectangle {
        id: choice
        signal selectedByUser()
        activeFocusOnTab: enabled
        Accessible.role: Accessible.RadioButton
        Accessible.checkable: true
        Accessible.onPressAction: if (enabled) selectedByUser()
        Keys.onPressed: function (event) {
            if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                event.accepted = true;
                selectedByUser();
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                choice.forceActiveFocus();
                choice.selectedByUser();
            }
        }
        Rectangle {
            anchors.fill: parent
            anchors.margins: -3
            radius: choice.radius + 3
            color: "transparent"
            border.width: 2
            border.color: Theme.focusRing
            visible: choice.activeFocus
        }
    }

    function timedWords(startMs, durationMs, text) {
        const tokens = String(text).split(/\s+/);
        const weights = tokens.map(function (token) { return Math.max(1, Array.from(token).length); });
        const total = weights.reduce(function (sum, weight) { return sum + weight; }, 0);
        let cumulative = 0;
        return tokens.map(function (token, index) {
            const from = startMs + Math.round((durationMs * cumulative) / total);
            cumulative += weights[index];
            const to = startMs + Math.round((durationMs * cumulative) / total);
            return { timeMs: from, endMs: to, text: token };
        });
    }

    function coverSource(artworkId) {
        if (!artworkId) return "";
        return typeof store.fileUrl === "function" ? store.fileUrl(artworkId) : "";
    }

    function save(key, value) {
        if (!store) return false;
        return store.setSetting(key, value);
    }

    function applyThemeNow() {
        if (store && typeof store.applyTheme === "function") store.applyTheme();
    }

    function themeValue() {
        const value = settings.theme || "dark";
        return value === "light" || value === "system" ? value : "dark";
    }

    function themeLabel() {
        const value = themeValue();
        return value === "light" ? qsTr("Claro") : value === "system" ? qsTr("Sistema") : qsTr("Oscuro");
    }

    function accentHex() {
        return String(settings.accentColor || "#ededed").toLowerCase();
    }

    function accentName() {
        const hex = accentHex();
        for (let i = 0; i < accents.length; ++i) {
            if (accents[i].hex === hex) return accents[i].name;
        }
        return qsTr("Personalizado");
    }

    function sourceSummary() {
        const names = (store && store.streamingSources ? store.streamingSources : []).map(function (plugin) {
            return plugin.name || plugin.id;
        });
        return names.length > 0 ? names.join(", ") : qsTr("Ninguna activa");
    }

    function planName(plan) {
        for (let i = 0; i < engines.length; ++i) {
            if (engines[i].id === plan) return engines[i].name;
        }
        return "Lite";
    }

    function planLocked(plan) {
        return plan === "medium" && !mediumAllowed;
    }

    function selectEngine(plan) {
        if (!alignSupported || planLocked(plan)) return;
        save("localSyncPlan", plan);
    }

    function findSource(pluginId, installedOnly) {
        const list = installedOnly ? (store.plugins || []) : bundled;
        for (let i = 0; i < list.length; ++i) {
            if (installedOnly) {
                if (list[i].manifest && list[i].manifest.id === pluginId) return list[i];
            } else if (list[i].id === pluginId) {
                return list[i];
            }
        }
        return null;
    }

    function sourceInstalled(pluginId) {
        return findSource(pluginId, true) !== null;
    }

    // A local package can share an ID with a bundled source. Never present
    // its permissions as those of the copy embedded in this build.
    function reviewInSources(pluginId) {
        const info = findSource(pluginId, true);
        return !!info && (info.matchesBundled !== true
                || (pluginId === "internet-radio" && info.manifest.sessionOnly === true));
    }

    function sourceEnabled(pluginId) {
        const info = findSource(pluginId, true);
        return !!info && info.enabled === true;
    }

    function goStep(target) {
        const nextStep = Math.max(0, Math.min(lastStep, target));
        if (nextStep === step) return;
        step = nextStep;
    }

    function next() {
        if (step === lastStep) {
            root.store.completeOnboarding();
            return;
        }
        if (editingFromSummary) {
            editingFromSummary = false;
            goStep(lastStep);
            return;
        }
        goStep(step + 1);
    }

    function back() {
        if (editingFromSummary) {
            editingFromSummary = false;
            goStep(lastStep);
            return;
        }
        if (step > 0) goStep(step - 1);
        else root.store.completeOnboarding();
    }

    function editFromSummary(target) {
        editingFromSummary = true;
        goStep(target);
    }

    function stepLabel() {
        if (step === 0) return qsTr("Bienvenida");
        if (step === lastStep) return qsTr("Resumen");
        return qsTr("Paso %1 de %2").arg(step).arg(lastStep);
    }

    // Rebuild the short chain on demand. Folders, permissions and summary
    // actions can appear or disappear while a step is open.
    function cycleFocus(current, reverse) {
        const controls = [];
        for (let next = root.nextItemInFocusChain(true); next && next !== root && next !== controls[0];
             next = next.nextItemInFocusChain(true)) {
            let ancestor = next.parent;
            while (ancestor && ancestor !== root) ancestor = ancestor.parent;
            if (!ancestor) break;
            controls.push(next);
        }
        if (!controls.length) return;
        const index = controls.indexOf(current);
        const target = controls[reverse ? (index <= 0 ? controls.length - 1 : index - 1)
                                        : (index + 1) % controls.length];
        target.forceActiveFocus(reverse ? Qt.BacktabFocusReason : Qt.TabFocusReason);
        reveal(target);
    }

    function reveal(target) {
        let ancestor = target.parent;
        while (ancestor && ancestor !== copyScroll && ancestor !== root) ancestor = ancestor.parent;
        if (ancestor !== copyScroll) return;
        copyScroll.cancelFlick();
        const y = target.mapToItem(copyScroll.contentItem, 0, 0).y;
        if (y - 4 < copyScroll.contentY)
            copyScroll.contentY = Math.max(0, y - 4);
        else if (y + target.height + 4 > copyScroll.contentY + copyScroll.height)
            copyScroll.contentY = Math.max(0, Math.min(copyScroll.contentHeight - copyScroll.height,
                                                       y + target.height + 4 - copyScroll.height));
    }

    onStepChanged: {
        copyScroll.cancelFlick();
        copyScroll.contentY = 0;
        nextButton.forceActiveFocus(Qt.TabFocusReason);
        if (step === 4) {
            demoAnchor = Date.now();
            demoPositionMs = Theme.motion ? 0 : 1200;
        }
        if (Theme.motion) {
            stepFade.restart();
        }
    }

    Keys.onPressed: function (event) {
        if (event.modifiers !== Qt.NoModifier) return;
        if (event.key === Qt.Key_Right) {
            next();
            event.accepted = true;
        } else if (event.key === Qt.Key_Left) {
            back();
            event.accepted = true;
        }
    }

    Timer {
        id: demoClock
        interval: 50
        repeat: true
        running: root.visible && root.step === 4 && Theme.motion
        onTriggered: root.demoPositionMs = (Date.now() - root.demoAnchor) % 9400
    }

    Timer {
        interval: 80
        repeat: true
        running: root.visible && Theme.motion && (root.step === 1 || root.step === 3)
        onTriggered: root.pulseTick += 1
    }

    SequentialAnimation {
        id: stepFade
        NumberAnimation { target: bodyRow; property: "opacity"; from: 0.0; to: 1.0; duration: 180; easing.type: Easing.OutCubic }
    }

    // ----- Header: progress + skip -----
    Item {
        id: header
        x: Math.max(28, (root.width - 1180) / 2)
        y: Theme.titlebarHeight + 10
        width: Math.min(1180, root.width - 56)
        height: 44

        Row {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12

            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 5

                Repeater {
                    model: 5

                    Rectangle {
                        required property int index
                        width: 26
                        height: 3
                        radius: 1.5
                        anchors.verticalCenter: parent.verticalCenter
                        color: index < root.step ? Theme.accent : Theme.borderStrong
                        Behavior on color { ColorAnimation { duration: Theme.durFast } }
                    }
                }
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: root.stepLabel()
                color: Theme.muted
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 13
            }
        }

        ActionButton {
            objectName: "onboardingSkip"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: root.step < root.lastStep
            small: true
            text: qsTr("Saltar")
            Accessible.name: qsTr("Saltar configuración inicial")
            onClicked: root.store.completeOnboarding()
        }
    }

    // ----- Body: copy + live stage -----
    Row {
        id: bodyRow
        x: header.x
        y: header.y + header.height + 12
        width: header.width
        height: Math.max(240, root.height - y - 78)
        spacing: 32

        Item {
            id: copyPane
            width: Math.min(430, Math.max(300, bodyRow.width * 0.4))
            height: bodyRow.height

            Flickable {
                id: copyScroll
                objectName: "onboardingScroll"
                anchors.fill: parent
                contentWidth: width
                contentHeight: copyColumn.implicitHeight + 8
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                Column {
                    id: copyColumn
                    x: 3
                    width: copyScroll.width - 13
                    spacing: 12

                    // ===== Step 0: Welcome =====
                    Column {
                        width: parent.width
                        visible: root.step === 0
                        spacing: 12

                        Text { text: qsTr("PRIMERA VEZ"); color: Theme.accent; font.family: Theme.font; font.pixelSize: 11; font.weight: 700; font.letterSpacing: 1.4 }
                        Text {
                            width: parent.width
                            text: qsTr("Tu música, a tu manera.")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 34
                            font.weight: 800
                            font.letterSpacing: -0.9
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Ciacco lee tu biblioteca tal como está: etiquetas, carátulas y letras. Configura lo esencial en unos minutos y empieza a escuchar.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 14
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: qsTr("5 pasos, unos 2 minutos. Puedes saltarlo cuando quieras.")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }

                        Flow {
                            width: parent.width
                            spacing: 8

                            Repeater {
                                model: [
                                    { icon: "library", title: qsTr("Biblioteca local"), sub: qsTr("FLAC, MP3, Opus y más") },
                                    { icon: "eq", title: qsTr("Audio DSP real"), sub: qsTr("EQ 10 bandas y AutoEQ") },
                                    { icon: "lyrics", title: qsTr("Letras a tiempo"), sub: qsTr("Alineado local y Studio") },
                                    { icon: "radio", title: qsTr("Fuentes y LAN"), sub: qsTr("Radio, Audius y sync") }
                                ]

                                Rectangle {
                                    required property var modelData
                                    width: Math.floor((parent.width - 8) / 2)
                                    height: 50
                                    radius: Theme.radiusMd
                                    color: Theme.glassCard
                                    border.width: 1
                                    border.color: Theme.glassBorder

                                    Row {
                                        anchors.fill: parent
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 10
                                        spacing: 10

                                        AppIcon {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: 16
                                            height: 16
                                            name: modelData.icon
                                            color: Theme.accent
                                        }

                                        Column {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: parent.width - 26
                                            spacing: 1

                                            Text {
                                                width: parent.width
                                                text: modelData.title
                                                color: Theme.text
                                                font.family: Theme.font
                                                font.pixelSize: 12
                                                font.weight: 600
                                                elide: Text.ElideRight
                                            }
                                            Text {
                                                width: parent.width
                                                text: modelData.sub
                                                color: Theme.muted
                                                font.family: Theme.font
                                                font.pixelSize: 11
                                                elide: Text.ElideRight
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // ===== Step 1: Appearance =====
                    Column {
                        width: parent.width
                        visible: root.step === 1
                        spacing: 12

                        Text { text: qsTr("APARIENCIA"); color: Theme.accent; font.family: Theme.font; font.pixelSize: 11; font.weight: 700; font.letterSpacing: 1.4 }
                        Text {
                            width: parent.width
                            text: qsTr("Hazla tuya.")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 32
                            font.weight: 800
                            font.letterSpacing: -0.8
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Puedes cambiarlo todo después en Ajustes → Apariencia.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }

                        Text { text: qsTr("Tema"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: 600 }
                        Row {
                            spacing: 8

                            Repeater {
                                model: [
                                    { id: "dark", label: qsTr("Oscuro") },
                                    { id: "light", label: qsTr("Claro") },
                                    { id: "system", label: qsTr("Sistema") }
                                ]

                                ActionButton {
                                    required property var modelData
                                    small: true
                                    text: modelData.label
                                    primary: root.themeValue() === modelData.id
                                    onClicked: {
                                        root.save("theme", modelData.id);
                                        root.applyThemeNow();
                                    }
                                }
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 6

                            Text {
                                text: qsTr("Iconos · Solo en este equipo")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 11
                                font.weight: 600
                            }
                            SettingsIcons {
                                objectName: "onboardingIcons"
                                width: parent.width
                                onChosen: family => {
                                    if (!shell.saveIconFamily(family))
                                        root.store.showToast(qsTr("No se pudo guardar el estilo de iconos."));
                                }
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 6

                            Row {
                                width: parent.width
                                spacing: 8

                                Text { text: qsTr("Acento"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: 600 }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.accentName() + " · " + root.accentHex().toUpperCase()
                                    color: Theme.textSecondary
                                    font.family: Theme.mono
                                    font.pixelSize: 11
                                }
                            }

                            Flow {
                                width: parent.width
                                spacing: 8

                                Repeater {
                                    model: root.accents

                                    TourChoice {
                                        required property var modelData
                                        objectName: "onboardingAccent-" + modelData.hex
                                        readonly property bool selected: root.accentHex() === modelData.hex
                                        width: 26
                                        height: 26
                                        radius: 13
                                        color: modelData.hex
                                        border.width: selected ? 2 : 1
                                        border.color: selected ? Theme.text : Theme.glassBorderStrong
                                        Accessible.name: qsTr("Color ") + modelData.name
                                        Accessible.checked: selected
                                        onSelectedByUser: {
                                            root.save("accentColor", modelData.hex);
                                            root.applyThemeNow();
                                        }
                                    }
                                }
                            }
                        }

                        SettingRow {
                            width: parent.width
                            id: followCoverRow
                            title: qsTr("Seguir la carátula")
                            subtitle: qsTr("El acento cambia con cada disco.")
                            ToggleSwitch {
                                label: followCoverRow.title
                                checked: root.settings.followAlbumCoverColor !== false
                                onToggled: function (value) {
                                    root.save("followAlbumCoverColor", value);
                                    root.applyThemeNow();
                                }
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 6

                            Text { text: qsTr("Fondo reactivo"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: 600 }
                            Flow {
                                width: parent.width
                                spacing: 6

                                Repeater {
                                    model: [
                                        { id: "bokeh", label: qsTr("Bokeh") },
                                        { id: "lava", label: qsTr("Lava") },
                                        { id: "rorschach", label: qsTr("Rorschach") },
                                        { id: "intense", label: qsTr("Intenso"), group: "intensity" },
                                        { id: "subtle", label: qsTr("Sutil"), group: "intensity" },
                                        { id: "off", label: qsTr("Apagado"), group: "intensity" }
                                    ]

                                    ActionButton {
                                        required property var modelData
                                        small: true
                                        text: modelData.label
                                        primary: modelData.group === "intensity"
                                                 ? (root.settings.bloomIntensity || "intense") === modelData.id
                                                 : (root.settings.bloomStyle || "bokeh") === modelData.id
                                        onClicked: root.save(modelData.group === "intensity" ? "bloomIntensity" : "bloomStyle", modelData.id)
                                    }
                                }
                            }
                        }
                    }

                    // ===== Step 2: Library =====
                    Column {
                        width: parent.width
                        visible: root.step === 2
                        spacing: 12

                        Text { text: qsTr("BIBLIOTECA"); color: Theme.accent; font.family: Theme.font; font.pixelSize: 11; font.weight: 700; font.letterSpacing: 1.4 }
                        Text {
                            width: parent.width
                            text: qsTr("Tu música, adentro.")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 32
                            font.weight: 800
                            font.letterSpacing: -0.8
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Elige la carpeta donde vive tu biblioteca. Ciacco lee etiquetas, carátulas y letras sin mover un archivo.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }

                        Row {
                            width: parent.width
                            spacing: 8

                            Text {
                                text: qsTr("Carpetas de música")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                                font.weight: 600
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.folders.length + (root.folders.length === 1 ? qsTr(" carpeta") : qsTr(" carpetas"))
                                color: Theme.textSecondary
                                font.family: Theme.mono
                                font.pixelSize: 11
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 4
                            visible: root.folders.length > 0

                            Repeater {
                                model: root.folders

                                Rectangle {
                                    required property var modelData
                                    width: parent.width
                                    height: 34
                                    radius: Theme.radiusSm
                                    color: Theme.glassInput
                                    border.width: 1
                                    border.color: Theme.border

                                    Row {
                                        anchors.fill: parent
                                        anchors.leftMargin: 10
                                        anchors.rightMargin: 4
                                        spacing: 8

                                        AppIcon {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: 13
                                            height: 13
                                            name: "folder"
                                            color: Theme.textSecondary
                                        }
                                        Text {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: parent.width - 13 - removeFolderButton.width - 24
                                            text: modelData.path
                                            color: Theme.textSecondary
                                            font.family: Theme.mono
                                            font.pixelSize: 11
                                            elide: Text.ElideMiddle
                                        }
                                        ActionButton {
                                            id: removeFolderButton
                                            anchors.verticalCenter: parent.verticalCenter
                                            small: true
                                            text: qsTr("Quitar")
                                            destructive: true
                                            enabled: !root.store.scanning
                                            onClicked: root.store.removeFolder(modelData)
                                        }
                                    }
                                }
                            }
                        }

                        Text {
                            visible: root.folders.length === 0
                            width: parent.width
                            text: qsTr("Aún no agregaste carpetas. Puedes hacerlo ahora o después.")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }

                        Row {
                            spacing: 8

                            ActionButton {
                                objectName: "onboardingAddFolder"
                                text: qsTr("Elegir carpeta")
                                icon: "folder"
                                primary: true
                                enabled: !root.store.scanning
                                onClicked: root.store.requestMusicFolder()
                            }
                            ActionButton {
                                visible: root.store.canRetryScan === true
                                text: qsTr("Volver a escanear")
                                icon: "refresh"
                                enabled: !root.store.scanning
                                onClicked: root.store.scanLibrary()
                            }
                        }

                        Text {
                            visible: !root.store.scanning && (root.store.folderFeedback || "").length > 0
                            width: parent.width
                            text: root.store.folderFeedback || ""
                            color: (root.store.folderError || "").length > 0 ? Theme.danger : Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }

                    // ===== Step 3: Audio =====
                    Column {
                        width: parent.width
                        visible: root.step === 3
                        spacing: 12

                        Text { text: qsTr("AUDIO"); color: Theme.accent; font.family: Theme.font; font.pixelSize: 11; font.weight: 700; font.letterSpacing: 1.4 }
                        Text {
                            width: parent.width
                            text: qsTr("Suena como quieres.")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 32
                            font.weight: 800
                            font.letterSpacing: -0.8
                        }
                        Text {
                            width: parent.width
                            text: qsTr("El sonido y el encadenado se aplican al instante. El ecualizador de 10 bandas y AutoEQ están en Ajustes.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }

                        Column {
                            width: parent.width
                            spacing: 0

                            SettingRow {
                                width: parent.width
                                id: loudnessRow
                                title: qsTr("Compensación de volumen")
                                subtitle: qsTr("Mantiene graves y agudos equilibrados a volumen bajo.")
                                ToggleSwitch {
                                    label: loudnessRow.title
                                    checked: !(root.settings.equalizer && root.settings.equalizer.loudness === false)
                                    onToggled: function (value) {
                                        const next = JSON.parse(JSON.stringify(root.settings.equalizer || {}));
                                        next.loudness = value;
                                        root.store.saveEqualizer(next);
                                    }
                                }
                            }

                            SettingRow {
                                width: parent.width
                                id: gaplessRow
                                title: qsTr("Reproducción sin pausas")
                                subtitle: qsTr("Gapless entre pistas del mismo álbum.")
                                ToggleSwitch {
                                    label: gaplessRow.title
                                    checked: root.settings.gaplessPlayback === true
                                    onToggled: function (value) { root.save("gaplessPlayback", value); }
                                }
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 6

                            Text { text: qsTr("Fundido entre pistas"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: 600 }
                            Flow {
                                width: parent.width
                                spacing: 6

                                Repeater {
                                    model: [
                                        { value: 0, label: qsTr("Sin fundido") },
                                        { value: 2, label: "2 s" },
                                        { value: 4, label: "4 s" },
                                        { value: 6, label: "6 s" },
                                        { value: 8, label: "8 s" }
                                    ]

                                    ActionButton {
                                        required property var modelData
                                        small: true
                                        text: modelData.label
                                        primary: (Number(root.settings.crossfadeSeconds) || 0) === modelData.value
                                        onClicked: root.store.setCrossfade(modelData.value)
                                    }
                                }
                            }
                        }
                    }

                    // ===== Step 4: Lyrics, engine and sources =====
                    Column {
                        width: parent.width
                        visible: root.step === 4
                        spacing: root.height < 700 ? 8 : 12

                        Text { text: qsTr("LETRAS E INTEGRACIONES"); color: Theme.accent; font.family: Theme.font; font.pixelSize: 11; font.weight: 700; font.letterSpacing: 1.4 }
                        Text {
                            width: parent.width
                            text: qsTr("Cada palabra a tiempo.")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 32
                            font.weight: 800
                            font.letterSpacing: -0.8
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Busca letras y sincronízalas en tu equipo.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }

                        Column {
                            width: parent.width
                            spacing: 0

                            SettingRow {
                                width: parent.width
                                id: downloadLyricsRow
                                title: qsTr("Descargar letras")
                                subtitle: qsTr("Busca las que faltan en LRCLIB.")
                                ToggleSwitch {
                                    label: downloadLyricsRow.title
                                    checked: root.settings.downloadLyricsOnline !== false
                                    onToggled: function (value) { root.save("downloadLyricsOnline", value); }
                                }
                            }

                            SettingRow {
                                width: parent.width
                                id: saveLrcRow
                                title: qsTr("Guardar letras como .lrc")
                                subtitle: qsTr("Quedan junto al archivo de audio.")
                                ToggleSwitch {
                                    label: saveLrcRow.title
                                    checked: root.settings.saveLyricsToLrc === true
                                    onToggled: function (value) { root.save("saveLyricsToLrc", value); }
                                }
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 6

                            Row {
                                width: parent.width
                                spacing: 8

                                Text { text: qsTr("Alineación local"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: 600 }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: {
                                        if (!root.alignSupported) return qsTr("Solo Windows");
                                        if (root.alignBusy) return qsTr("Instalando…");
                                        if (root.alignReady) return qsTr("Motor listo");
                                        return qsTr("Se instala desde Letras");
                                    }
                                    color: root.alignSupported && root.alignReady ? Theme.success : Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                }
                            }

                            Grid {
                                id: engineGrid
                                width: parent.width
                                columns: 2
                                columnSpacing: 8
                                rowSpacing: 8

                                // Let the longest description set the rhythm for
                                // both rows, even at fractional DPI or in translation.
                                readonly property real tileHeight: {
                                    let tallest = 72;
                                    for (let i = 0; i < engineCards.count; ++i) {
                                        const tile = engineCards.itemAt(i);
                                        if (tile) tallest = Math.max(tallest, tile.implicitHeight);
                                    }
                                    return Math.ceil(tallest);
                                }

                                Repeater {
                                    id: engineCards
                                    model: root.engines

                                    TourChoice {
                                        id: engineCard
                                        required property var modelData
                                        objectName: "onboardingEngine-" + modelData.id
                                        readonly property bool active: root.activePlan === modelData.id
                                        readonly property bool locked: root.planLocked(modelData.id)
                                        width: Math.floor((engineGrid.width - engineGrid.columnSpacing) / 2)
                                        implicitHeight: engineText.implicitHeight + 14
                                        height: engineGrid.tileHeight
                                        radius: Theme.radiusMd
                                        color: active ? Theme.accentSoft : Theme.glassCard
                                        border.width: 1
                                        border.color: active ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.5)
                                                             : Theme.glassBorder
                                        enabled: !locked && root.alignSupported
                                        Accessible.name: qsTr("Motor ") + modelData.name
                                        Accessible.description: modelData.copy + " " + modelData.specs
                                        Accessible.checked: active
                                        onSelectedByUser: root.selectEngine(modelData.id)

                                        Column {
                                            id: engineText
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.leftMargin: 9
                                            anchors.rightMargin: 9
                                            anchors.topMargin: 7
                                            spacing: 1

                                            Text {
                                                width: parent.width - stateTag.width - 5
                                                text: engineCard.modelData.name
                                                color: Theme.text
                                                font.family: Theme.font
                                                font.pixelSize: 13
                                                font.weight: 600
                                                wrapMode: Text.Wrap
                                            }
                                            Text {
                                                objectName: engineCard.objectName + "-copy"
                                                width: parent.width
                                                text: engineCard.modelData.copy
                                                color: Theme.textSecondary
                                                font.family: Theme.font
                                                font.pixelSize: 11
                                                wrapMode: Text.Wrap
                                            }
                                            Text {
                                                objectName: engineCard.objectName + "-specs"
                                                width: parent.width
                                                text: engineCard.modelData.specs
                                                color: Theme.textSecondary
                                                font.family: Theme.font
                                                font.pixelSize: 10
                                                wrapMode: Text.Wrap
                                            }
                                        }

                                        Text {
                                            id: stateTag
                                            anchors.right: parent.right
                                            anchors.rightMargin: 8
                                            anchors.top: parent.top
                                            anchors.topMargin: 8
                                            text: !root.alignSupported ? qsTr("Windows")
                                                  : engineCard.locked ? qsTr("GPU")
                                                  : engineCard.active ? qsTr("Activo") : qsTr("Usar")
                                            color: engineCard.active ? Theme.accent : Theme.textSecondary
                                            font.family: Theme.font
                                            font.pixelSize: 10
                                            font.weight: 600
                                        }
                                    }
                                }
                            }

                            Text {
                                width: parent.width
                                text: root.alignSupported
                                      ? qsTr("El motor local está disponible en Windows y no sube tu audio.")
                                      : qsTr("La alineación local está disponible en Windows.")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                                wrapMode: Text.WordWrap
                            }
                        }

                        Column {
                            width: parent.width
                            spacing: 6

                            Text { text: qsTr("Fuentes incluidas"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: 600 }

                            Rectangle {
                                width: parent.width
                                height: radioRow.height + 16
                                radius: Theme.radiusMd
                                color: Theme.glassCard
                                border.width: 1
                                border.color: Theme.glassBorder

                                Item {
                                    id: radioRow
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: Math.max(radioCopy.implicitHeight, radioButton.height)

                                    Column {
                                        id: radioCopy
                                        anchors.left: parent.left
                                        anchors.right: radioButton.left
                                        anchors.rightMargin: 10
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 1

                                        Text {
                                            text: qsTr("Internet Radio")
                                            color: Theme.text
                                            font.family: Theme.font
                                            font.pixelSize: 13
                                            font.weight: 600
                                        }
                                        Text {
                                            width: parent.width
                                            text: qsTr("Emisoras por internet y presets propios.")
                                            color: Theme.textSecondary
                                            font.family: Theme.font
                                            font.pixelSize: 11
                                            wrapMode: Text.WordWrap
                                        }
                                    }

                                    ActionButton {
                                        id: radioButton
                                        objectName: "onboardingRadio"
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        small: true
                                        primary: !root.sourceInstalled("internet-radio")
                                        text: root.reviewInSources("internet-radio") ? qsTr("Revisar en Fuentes")
                                              : root.sourceInstalled("internet-radio")
                                              ? (root.sourceEnabled("internet-radio") ? qsTr("Lista") : qsTr("Activar"))
                                              : qsTr("Instalar")
                                        enabled: !root.store.pluginInstalling && !root.sourceEnabled("internet-radio")
                                                 && !root.reviewInSources("internet-radio")
                                        onClicked: {
                                            if (!root.sourceInstalled("internet-radio")) {
                                                root.store.installBundledPlugin("internet-radio");
                                            } else if (typeof root.store.setPluginEnabled === "function") {
                                                root.store.setPluginEnabled("internet-radio", true);
                                            }
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                width: parent.width
                                height: audiusRow.implicitHeight + 16
                                radius: Theme.radiusMd
                                color: Theme.glassCard
                                border.width: 1
                                border.color: Theme.glassBorder

                                Column {
                                    id: audiusRow
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 6

                                    Item {
                                        width: parent.width
                                        height: Math.max(audiusCopy.implicitHeight, audiusButton.height)

                                        Column {
                                            id: audiusCopy
                                            anchors.left: parent.left
                                            anchors.right: audiusButton.left
                                            anchors.rightMargin: 10
                                            anchors.verticalCenter: parent.verticalCenter
                                            spacing: 1

                                            Text {
                                                text: qsTr("Audius")
                                                color: Theme.text
                                                font.family: Theme.font
                                                font.pixelSize: 13
                                                font.weight: 600
                                            }
                                            Text {
                                                width: parent.width
                                                text: qsTr("Catálogo público, solo en esta sesión.")
                                                color: Theme.textSecondary
                                                font.family: Theme.font
                                                font.pixelSize: 11
                                                wrapMode: Text.WordWrap
                                            }
                                        }

                                        ActionButton {
                                            id: audiusButton
                                            objectName: "onboardingAudius"
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter
                                            small: true
                                            visible: !audiusConsent.visible
                                            primary: !root.sourceInstalled("audius")
                                            text: root.reviewInSources("audius") ? qsTr("Revisar en Fuentes")
                                                  : root.sourceInstalled("audius")
                                                  ? (root.sourceEnabled("audius") ? qsTr("Listo") : qsTr("Activar"))
                                                  : qsTr("Ver")
                                            enabled: !root.store.pluginInstalling && !root.sourceEnabled("audius")
                                                     && !root.reviewInSources("audius")
                                            onClicked: audiusConsent.requested = true
                                        }
                                    }

                                    Column {
                                        id: audiusConsent
                                        property bool requested: false
                                        visible: requested && root.step === 4 && !root.reviewInSources("audius")
                                                 && !root.sourceEnabled("audius")
                                        onVisibleChanged: if (!visible) requested = false
                                        width: parent.width
                                        spacing: 6

                                        Text {
                                            width: parent.width
                                            text: qsTr("Las búsquedas consultan api.audius.co. Las pistas no se descargan, importan ni guardan al cerrar.")
                                            color: Theme.textSecondary
                                            font.family: Theme.font
                                            font.pixelSize: 11
                                            wrapMode: Text.WordWrap
                                        }
                                        Flow {
                                            width: parent.width
                                            spacing: 6
                                            ActionButton {
                                                small: true
                                                text: qsTr("Términos")
                                                onClicked: shell.openExternal("https://audius.co/documents/ApiTerms.pdf")
                                            }
                                            ActionButton {
                                                small: true
                                                text: qsTr("Privacidad")
                                                onClicked: shell.openExternal("https://audius.co/documents/PrivacyPolicy.pdf")
                                            }
                                            ActionButton {
                                                small: true
                                                text: qsTr("Licencia OML")
                                                onClicked: shell.openExternal("https://openaudiofoundation.org/open-music-license.pdf")
                                            }
                                        }
                                        Text {
                                            width: parent.width
                                            text: qsTr("¿Aceptas usar este catálogo externo?")
                                            color: Theme.textSecondary
                                            font.family: Theme.font
                                            font.pixelSize: 11
                                            wrapMode: Text.WordWrap
                                        }

                                        Row {
                                            spacing: 8

                                            ActionButton {
                                                small: true
                                                primary: true
                                                objectName: "onboardingConfirmAudius"
                                                text: qsTr("Aceptar y activar")
                                                enabled: !root.store.pluginInstalling
                                                onClicked: {
                                                    if (root.reviewInSources("audius")) return;
                                                    audiusConsent.requested = false;
                                                    if (root.sourceInstalled("audius"))
                                                        root.store.setPluginEnabled("audius", true, true);
                                                    else
                                                        root.store.installBundledPlugin("audius", true);
                                                }
                                            }
                                            ActionButton {
                                                small: true
                                                text: qsTr("Cancelar")
                                                onClicked: audiusConsent.requested = false
                                            }
                                        }
                                    }
                                }
                            }

                            Text {
                                width: parent.width
                                text: qsTr("Puedes añadir más fuentes o instalar plugins desde Fuentes cuando quieras.")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                                wrapMode: Text.WordWrap
                            }
                        }
                    }

                    // ===== Step 5: Summary =====
                    Column {
                        width: parent.width
                        visible: root.step === root.lastStep
                        spacing: 12

                        Text { text: qsTr("LISTO"); color: Theme.accent; font.family: Theme.font; font.pixelSize: 11; font.weight: 700; font.letterSpacing: 1.4 }
                        Text {
                            width: parent.width
                            text: qsTr("Todo listo para sonar.")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 32
                            font.weight: 800
                            font.letterSpacing: -0.8
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Esta es tu configuración. Puedes ajustarla cuando quieras desde Ajustes.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }

                        Column {
                            width: parent.width
                            spacing: 0

                            Repeater {
                                model: root.summaryRows

                                Rectangle {
                                    required property var modelData
                                    width: parent.width
                                    height: 46
                                    color: "transparent"

                                    Text {
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 78
                                        text: modelData.term
                                        color: Theme.muted
                                        font.family: Theme.font
                                        font.pixelSize: 12
                                        font.weight: 600
                                    }

                                    Text {
                                        anchors.left: parent.left
                                        anchors.leftMargin: 82
                                        anchors.right: editButton.left
                                        anchors.rightMargin: 10
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: modelData.value
                                        color: Theme.text
                                        font.family: Theme.font
                                        font.pixelSize: 12
                                        elide: Text.ElideRight
                                    }

                                    ActionButton {
                                        id: editButton
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        small: true
                                        objectName: "onboardingEdit-" + modelData.key
                                        text: qsTr("Editar")
                                        Accessible.name: qsTr("Editar ") + modelData.term
                                        onClicked: root.editFromSummary(modelData.step)
                                    }

                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                        height: 1
                                        color: Theme.border
                                    }
                                }
                            }
                        }

                        SettingRow {
                            width: parent.width
                            id: updatesRow
                            title: qsTr("Buscar actualizaciones al iniciar")
                            subtitle: qsTr("Ciacco revisa si hay una versión nueva al abrir.")
                            ToggleSwitch {
                                label: updatesRow.title
                                checked: root.settings.autoCheckUpdates !== false
                                onToggled: function (value) { root.save("autoCheckUpdates", value); }
                            }
                        }
                    }
                }
            }
        }

        // ----- Live stage -----
        Rectangle {
            id: stageSurface
            width: bodyRow.width - copyPane.width - bodyRow.spacing
            height: bodyRow.height
            radius: 20
            color: Theme.glassCard
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            Text {
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.rightMargin: 18
                anchors.bottomMargin: 14
                visible: root.step !== 5
                text: qsTr("Vista previa en vivo")
                color: Theme.muted
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 11
            }

            // ===== Stage 0: Welcome fan =====
            Item {
                anchors.fill: parent
                visible: root.step === 0

                Item {
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: -12
                    width: parent.width
                    height: 236

                    Rectangle {
                        x: parent.width / 2 - 156
                        y: 44
                        width: 132
                        height: 132
                        radius: 14
                        rotation: -9
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder
                        CoverArt {
                            anchors.fill: parent
                            anchors.margins: 5
                            radius: 10
                            title: root.albums.length > 1 ? root.albums[1].title : "Noche"
                            source: root.albums.length > 1 ? root.coverSource(root.albums[1].artworkId) : ""
                        }
                    }

                    Rectangle {
                        x: parent.width / 2 + 24
                        y: 44
                        width: 132
                        height: 132
                        radius: 14
                        rotation: 9
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder
                        CoverArt {
                            anchors.fill: parent
                            anchors.margins: 5
                            radius: 10
                            title: root.albums.length > 2 ? root.albums[2].title : "Estudio 9"
                            source: root.albums.length > 2 ? root.coverSource(root.albums[2].artworkId) : ""
                        }
                    }

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 8
                        width: 184
                        height: 184
                        radius: 18
                        color: Theme.elevated
                        border.width: 1
                        border.color: Theme.glassBorderStrong
                        CoverArt {
                            anchors.fill: parent
                            anchors.margins: 6
                            radius: 14
                            masked: true
                            animateReveal: true
                            title: root.showcaseTitle
                            source: root.showcaseArtwork
                        }
                    }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top
                    anchors.topMargin: parent.height * 0.62
                    text: qsTr("Nel mezzo del cammin di nostra vita")
                    color: Theme.textSecondary
                    font.family: Theme.editorial
                    font.italic: true
                    font.pixelSize: Math.max(14, Math.min(20, root.width * 0.016))
                }

                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 44
                    width: Math.min(parent.width - 44, 360)
                    height: 56
                    radius: Theme.radiusLg
                    color: Theme.elevated
                    border.width: 1
                    border.color: Theme.glassBorderStrong

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 14
                        spacing: 10

                        CoverArt {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 34
                            height: 34
                            radius: 6
                            title: root.showcaseTitle
                            source: root.showcaseArtwork
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 34 - 50
                            spacing: 1

                            Text {
                                width: parent.width
                                text: root.showcaseTitle
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: root.showcaseArtist
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                                elide: Text.ElideRight
                            }
                        }

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 32
                            height: 32
                            radius: 16
                            color: Theme.accent
                            PlayGlyph {
                                anchors.centerIn: parent
                                size: 13
                                playing: true
                                color: Theme.accentText
                            }
                        }
                    }
                }
            }

            // ===== Stage 1: Appearance live player =====
            Item {
                anchors.fill: parent
                visible: root.step === 1

                Rectangle {
                    id: glow
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: -70
                    width: 240
                    height: 240
                    radius: 120
                    color: Theme.accent
                    opacity: (root.settings.bloomIntensity || "intense") === "off"
                             ? 0
                             : ((root.settings.bloomIntensity === "subtle" ? 0.16 : 0.28)
                                + 0.05 * Math.sin(root.pulseTick * 0.08))
                    visible: Theme.glassBlur
                    Behavior on opacity { NumberAnimation { duration: 140 } }
                }

                Column {
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: -10
                    width: Math.min(parent.width - 48, 340)
                    spacing: 14

                    Row {
                        width: parent.width
                        spacing: 14

                        CoverArt {
                            width: 76
                            height: 76
                            radius: 12
                            masked: true
                            animateReveal: true
                            title: root.showcaseTitle
                            source: root.showcaseArtwork
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 90
                            spacing: 3

                            Text {
                                width: parent.width
                                text: root.showcaseTitle
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 19
                                font.weight: 700
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: root.showcaseArtist
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 13
                                elide: Text.ElideRight
                            }
                            Text {
                                text: root.themeLabel() + " · " + root.accentName()
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 6

                        Rectangle {
                            width: parent.width
                            height: 5
                            radius: 2.5
                            color: Theme.active
                            Rectangle {
                                width: parent.width * 0.43
                                height: parent.height
                                radius: 2.5
                                color: Theme.accent
                            }
                        }

                        Row {
                            width: parent.width

                            Text { text: "1:42"; color: Theme.muted; font.family: Theme.mono; font.pixelSize: 10 }
                            Item { width: parent.width - 42; height: 1 }
                            Text { text: "3:58"; color: Theme.muted; font.family: Theme.mono; font.pixelSize: 10 }
                        }
                    }

                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 20

                        AppIcon { anchors.verticalCenter: parent.verticalCenter; width: 15; height: 15; name: "shuffle"; color: Theme.textSecondary }
                        AppIcon { anchors.verticalCenter: parent.verticalCenter; width: 17; height: 17; name: "prev"; color: Theme.text }
                        Rectangle {
                            width: 42
                            height: 42
                            radius: 21
                            color: Theme.accent
                            PlayGlyph {
                                anchors.centerIn: parent
                                size: 17
                                playing: true
                                color: Theme.accentText
                            }
                        }
                        AppIcon { anchors.verticalCenter: parent.verticalCenter; width: 17; height: 17; name: "next"; color: Theme.text }
                        AppIcon { anchors.verticalCenter: parent.verticalCenter; width: 15; height: 15; name: "repeat"; color: Theme.textSecondary }
                    }
                }
            }

            // ===== Stage 2: Library preview =====
            Item {
                anchors.fill: parent
                visible: root.step === 2

                Column {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 24
                    anchors.bottomMargin: 40
                    spacing: 14

                    Row {
                        width: parent.width
                        spacing: 16

                        Text {
                            text: String(root.tracks.length)
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 36
                            font.weight: 800
                        }
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 1

                            Text {
                                text: root.tracks.length === 1 ? qsTr("pista") : qsTr("pistas")
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }
                            Text {
                                text: root.albums.length + qsTr(" álbumes · ")
                                      + (root.store.artists ? root.store.artists.length : 0) + qsTr(" artistas")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }
                        }
                    }

                    Grid {
                        width: parent.width
                        columns: 4
                        columnSpacing: 10
                        rowSpacing: 10

                        Repeater {
                            model: 8

                            Rectangle {
                                required property int index
                                readonly property var album: index < root.albums.length ? root.albums[index] : null
                                readonly property var demoTitles: ["Ámbar", "Inferno I", "Noche", "Estudio 9", "Sur", "Órbita", "Cénit", "Marea"]
                                width: Math.floor((parent.width - 30) / 4)
                                height: width
                                radius: 10
                                color: Theme.elevated
                                border.width: 1
                                border.color: Theme.glassBorder

                                CoverArt {
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    radius: 9
                                    title: album ? (album.title || "Álbum") : demoTitles[index]
                                    source: album ? root.coverSource(album.artworkId) : ""
                                }
                            }
                        }
                    }

                    JobProgress {
                        width: parent.width
                        visible: root.store.scanning === true
                        store: root.store
                        job: root.store.scanning ? root.store.scanJob : null
                        fallbackLabel: qsTr("Escaneando la biblioteca…")
                        cancellable: false
                    }

                    Text {
                        width: parent.width
                        text: root.store.scanning
                              ? qsTr("Escaneando la biblioteca…")
                              : (root.folders.length > 0
                                 ? (root.store.librarySummary || qsTr("Biblioteca lista"))
                                 : qsTr("Las carátulas de tu biblioteca aparecerán aquí."))
                        color: root.folders.length > 0 && !root.store.scanning ? Theme.textSecondary : Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }
                }
            }

            // ===== Stage 3: Audio preview =====
            Item {
                anchors.fill: parent
                visible: root.step === 3

                Column {
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: -12
                    width: Math.min(parent.width - 48, 340)
                    spacing: 20

                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: parent.width
                        spacing: 18

                        Item {
                            width: 104
                            height: 104
                            BrandMark {
                                anchors.centerIn: parent
                                size: 92
                                live: true
                                level: 0.3
                            }
                        }

                        Row {
                            id: bars
                            anchors.verticalCenter: parent.verticalCenter
                            height: 78
                            spacing: 5

                            Repeater {
                                model: 9

                                Rectangle {
                                    required property int index
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 6
                                    height: 16 + Math.abs(Math.sin(root.pulseTick * 0.14 + index * 0.8)) * 50
                                    radius: 3
                                    color: Theme.accent
                                    opacity: 0.35 + 0.55 * Math.abs(Math.sin(root.pulseTick * 0.14 + index * 0.8))
                                }
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 8

                        Row {
                            width: parent.width
                            spacing: 8

                            Text { width: 76; text: qsTr("Loudness"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                            Text {
                                text: !(root.settings.equalizer && root.settings.equalizer.loudness === false) ? qsTr("Activo") : qsTr("Apagado")
                                color: !(root.settings.equalizer && root.settings.equalizer.loudness === false) ? Theme.success : Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                                font.weight: 600
                            }
                        }

                        Row {
                            width: parent.width
                            spacing: 8

                            Text { width: 76; text: qsTr("Gapless"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                            Text {
                                text: root.settings.gaplessPlayback === true ? qsTr("Sin pausas") : qsTr("Con pausas")
                                color: root.settings.gaplessPlayback === true ? Theme.success : Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                                font.weight: 600
                            }
                        }

                        Row {
                            width: parent.width
                            spacing: 8

                            Text { width: 76; text: qsTr("Fundido"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                            Text {
                                text: (Number(root.settings.crossfadeSeconds) || 0) === 0
                                      ? qsTr("Sin fundido")
                                      : qsTr("%1 s entre pistas").arg(Number(root.settings.crossfadeSeconds) || 0)
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                font.weight: 600
                            }
                        }
                    }
                }
            }

            // ===== Stage 4: Lyrics and engine preview =====
            Item {
                anchors.fill: parent
                visible: root.step === 4

                Column {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 22
                    spacing: 14

                    Row {
                        width: parent.width
                        spacing: 10

                        CoverArt {
                            width: 44
                            height: 44
                            radius: 8
                            title: "Inferno I"
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 110
                            spacing: 1

                            Text {
                                text: "Inferno I"
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 15
                                font.weight: 700
                            }
                            Text {
                                text: qsTr("Dante · ") + root.planName(root.activePlan)
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                            }
                        }

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: planTag.implicitWidth + 16
                            height: 22
                            radius: 4
                            color: Theme.accentSoft
                            border.width: 1
                            border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                            Text {
                                id: planTag
                                anchors.centerIn: parent
                                text: root.planName(root.activePlan)
                                color: Theme.accent
                                font.family: Theme.font
                                font.pixelSize: 10
                                font.weight: 700
                            }
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: Math.max(150, parent.parent.height - 130)
                        radius: Theme.radiusLg
                        color: Theme.glassInput
                        border.width: 1
                        border.color: Theme.border

                        SyncedLyrics {
                            anchors.fill: parent
                            anchors.margins: 6
                            lyrics: root.demoLyrics
                            trackKey: "onboarding-demo"
                            playing: true
                            motion: Theme.motion
                            positionMs: root.demoPositionMs
                            heuristic: true
                        }
                    }
                }

                Text {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.leftMargin: 22
                    anchors.rightMargin: 22
                    anchors.bottomMargin: 28
                    text: root.alignSupported
                          ? qsTr("%1 trabaja en tu equipo: el audio no sale de aquí.").arg(root.planName(root.activePlan))
                          : qsTr("La alineación local está disponible en Windows; la vista previa es una demostración.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }
            }

            // ===== Stage 5: App teaser =====
            Item {
                anchors.fill: parent
                visible: root.step === 5

                Column {
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: -6
                    width: Math.min(parent.width - 48, 380)
                    spacing: 16

                    Rectangle {
                        width: parent.width
                        height: 46
                        radius: 12
                        color: Theme.elevated
                        border.width: 1
                        border.color: Theme.glassBorder

                        Row {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 14
                            spacing: 8

                            BrandMark {
                                anchors.verticalCenter: parent.verticalCenter
                                size: 22
                                live: true
                                level: 0.35
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: "iacco"
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 17
                                font.weight: 800
                                font.letterSpacing: -0.4
                            }

                            Item { width: 8; height: 1 }

                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 46
                                height: 22
                                radius: 4
                                color: Theme.accentSoft
                                Text {
                                    anchors.centerIn: parent
                                    text: qsTr("Inicio")
                                    color: Theme.accent
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    font.weight: 600
                                }
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: qsTr("Álbumes")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: qsTr("Artistas")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 108
                        radius: 16
                        color: Theme.elevated
                        border.width: 1
                        border.color: Theme.glassBorder

                        Row {
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 14

                            CoverArt {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 78
                                height: 78
                                radius: 12
                                title: root.showcaseTitle
                                source: root.showcaseArtwork
                            }

                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 92 - 40
                                spacing: 2

                                Text {
                                    text: qsTr("EN REPRODUCCIÓN")
                                    color: Theme.accent
                                    font.family: Theme.font
                                    font.pixelSize: 10
                                    font.weight: 700
                                    font.letterSpacing: 1.1
                                }
                                Text {
                                    width: parent.width
                                    text: root.showcaseTitle
                                    color: Theme.text
                                    font.family: Theme.display
                                    font.pixelSize: 18
                                    font.weight: 700
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    text: root.showcaseArtist
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                }
                            }

                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 34
                                height: 34
                                radius: 17
                                color: Theme.accent
                                PlayGlyph {
                                    anchors.centerIn: parent
                                    size: 14
                                    playing: true
                                    color: Theme.accentText
                                }
                            }
                        }
                    }

                    Row {
                        width: parent.width
                        spacing: 8

                        Repeater {
                            model: 5

                            Rectangle {
                                required property int index
                                readonly property var album: index < root.albums.length ? root.albums[index] : null
                                width: Math.floor((parent.width - 32) / 5)
                                height: width
                                radius: 8
                                CoverArt {
                                    anchors.fill: parent
                                    radius: 8
                                    title: album ? (album.title || "Álbum") : qsTr("Álbum")
                                    source: album ? root.coverSource(album.artworkId) : ""
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ----- Footer: meta + actions -----
    Item {
        id: footer
        x: header.x
        y: root.height - 68
        width: header.width
        height: 52

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 1
            color: Theme.border
        }

        Text {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: root.step === root.lastStep
                  ? qsTr("Puedes cambiar todo desde Ajustes")
                  : qsTr("5 pasos, alrededor de 2 minutos")
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: 12
            elide: Text.ElideRight
        }

        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            ActionButton {
                objectName: "onboardingBack"
                visible: root.step > 0
                text: qsTr("Atrás")
                icon: "chevron-left"
                onClicked: root.back()
            }

            ActionButton {
                id: nextButton
                objectName: "onboardingNext"
                text: {
                    if (root.step === 0) return qsTr("Empezar");
                    if (root.step === root.lastStep) return qsTr("Entrar a Ciacco");
                    if (root.editingFromSummary) return qsTr("Volver al resumen");
                    return qsTr("Continuar");
                }
                icon: "chevron-right"
                primary: true
                onClicked: root.next()
            }
        }
    }
}
