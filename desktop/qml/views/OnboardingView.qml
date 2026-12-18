pragma ComponentBehavior: Bound
import QtQuick
import "." as Guided
import QtQuick.Controls
import Ciacco.Desktop

// The optional plugin browser is retained as an isolated component while the
// catalog and the guided tour evolve independently. Do not instantiate it at boot.
Guided.OnboardingJourney {
    id: journey
    sourceBrowser: Component {
Rectangle {
    id: root

    property var store: journey.store
    readonly property bool marketplaceLoading: store?.marketplaceLoading === true
    readonly property bool catalogueOnline: settings.internetEnabled !== false && settings.pluginCatalogueOnline !== false
    property bool showAdvancedRegistries: false
    objectName: "onboardingCatalogHost"
    Component.onCompleted: Qt.callLater(function () {
        if (root && root.visible && typeof root.store?.openPluginCatalog === "function")
            root.store.openPluginCatalog();
    })

    readonly property int step: 5
    readonly property int lastStep: 6
    property bool editingFromSummary: false
    property real demoPositionMs: 0
    property double demoAnchor: 0
    property int pulseTick: 0
    property string registryDraft: ""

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
    readonly property var registries: (settings && settings.pluginRegistries) ? settings.pluginRegistries : []
    readonly property var marketplace: (store && store.marketplacePlugins) ? store.marketplacePlugins : []
    readonly property var installedPlugins: (store && store.plugins) ? store.plugins : []
    readonly property var pluginCards: buildPluginCards()
    readonly property int activePluginCount: installedPlugins.filter(p => p && p.enabled === true).length
    readonly property real pluginCardWidth: {
        const paneWidth = Math.min(1180, Math.max(0, root.width - 56));
        const w = Math.max(0, paneWidth - 48);
        const cols = w >= 920 ? 3 : w >= 600 ? 2 : 1;
        return Math.floor((w - (cols - 1) * 14) / cols);
    }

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
        { id: "lite", name: qsTr("Lite"), copy: qsTr("Alinea una letra existente o la crea desde el audio."), specs: "wav2vec2 int8 + Whisper compacto · ~470 MB" },
        { id: "basic", name: qsTr("Turbo"), copy: qsTr("Escribe y alinea desde el audio."), specs: "Whisper turbo q8 · ~1.1 GB" },
        { id: "medium", name: qsTr("Studio"), copy: qsTr("Máxima precisión en mezclas densas."), specs: "Whisper large-v3 f16 · NVIDIA 5 GB" },
        { id: "auto", name: qsTr("Smart"), copy: qsTr("Lite si hay letra, Whisper si falta."), specs: qsTr("Automático") }
    ]

    readonly property var summaryRows: [
        { key: "appearance", term: qsTr("Apariencia"), value: themeLabel() + " · " + accentName(), step: 1 },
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
            step: 5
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
        acceptedButtons: Qt.LeftButton | Qt.RightButton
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

    function arrayLike(value) {
        if (Array.isArray(value)) return value;
        if (value && typeof value.length === "number") return Array.prototype.slice.call(value);
        return [];
    }

    function buildPluginCards() {
        const result = [];
        const seen = {};
        const add = function (entry, origin) {
            if (!entry) return;
            const id = entry.id || "";
            if (!id || seen[id]) return;
            seen[id] = true;
            result.push({
                id: id,
                origin: origin,
                name: entry.name || id,
                version: entry.version || "0.1.0",
                description: entry.description || "",
                author: entry.author || "",
                license: entry.license || "",
                runtime: entry.runtime || "js",
                capabilities: arrayLike(entry.capabilities),
                allowedDomains: arrayLike(entry.allowedDomains),
                allowLocalhost: entry.allowLocalhost === true,
                sessionOnly: entry.sessionOnly === true,
                downloadUrl: entry.downloadUrl || "",
                sha256: entry.sha256 || "",
                service: entry.service || null
            });
        };
        const bundledList = arrayLike(bundled);
        for (let i = 0; i < bundledList.length; ++i) add(bundledList[i], "bundled");
        const marketList = arrayLike(marketplace);
        for (let i = 0; i < marketList.length; ++i) add(marketList[i], "registry");
        const installedList = arrayLike(installedPlugins);
        for (let i = 0; i < installedList.length; ++i) {
            if (installedList[i] && installedList[i].manifest)
                add(installedList[i].manifest, "installed");
        }
        return result;
    }

    function installedInfo(pluginId) {
        const list = arrayLike(installedPlugins);
        for (let i = 0; i < list.length; ++i) {
            if (list[i] && list[i].manifest && list[i].manifest.id === pluginId) return list[i];
        }
        return null;
    }

    function isCardInstalling(card) {
        if (!store || store.pluginInstalling !== true || !card) return false;
        const target = store.pluginInstallingId || "";
        return target === card.id || (card.downloadUrl.length > 0 && target === card.downloadUrl);
    }

    function installCard(card, confirmed) {
        const needsService = card.service != null || card.runtime === "http";
        if (!store || !card
                || ((card.sessionOnly || card.origin === "registry" || needsService) && confirmed !== true)) return;
        if (card.origin === "bundled") {
            if (card.service != null && typeof store.connectStreamingProvider === "function")
                store.connectStreamingProvider({ id: card.id, origin: "bundled", manifest: card });
            else store.installBundledPlugin(card.id);
        } else if (card.origin === "registry") {
            if (card.service != null && typeof store.installCatalogueAndConnect === "function")
                store.installCatalogueAndConnect(card);
            else if (typeof store.installMarketplacePlugin === "function")
                store.installMarketplacePlugin(card);
        }
    }

    function pluginIcon(card) {
        const caps = card.capabilities || [];
        if (caps.indexOf("home") >= 0) return "radio";
        if (caps.indexOf("stream") >= 0) return "sparkle";
        if (caps.indexOf("download") >= 0) return "download";
        if (caps.indexOf("search") >= 0) return "search";
        if (caps.indexOf("import_playlists") >= 0 || caps.indexOf("import_likes") >= 0
                || caps.indexOf("import_subscriptions") >= 0) return "queue";
        return "external";
    }

    function pluginOriginLabel(card) {
        if (card.origin === "bundled") return qsTr("Incluido en Ciacco");
        if (card.origin === "registry") return qsTr("Repositorio");
        return qsTr("Instalado");
    }

    function pluginCapabilities(card) {
        if (store && typeof store.pluginCapabilityLabels === "function")
            return arrayLike(store.pluginCapabilityLabels(card.capabilities || []));
        return arrayLike(card.capabilities);
    }

    function pluginDomains(card) {
        const manifest = installedInfo(card.id)?.manifest || card;
        const domains = arrayLike(manifest.allowedDomains);
        if (manifest.allowLocalhost === true) {
            const local = qsTr("Se conecta mediante un servicio local, que puede usar Internet.");
            return domains.length ? local + " " + qsTr("Dominios declarados: %1.").arg(domains.join(", ")) : local;
        }
        if (domains.length === 0) return qsTr("No se conecta a servidores externos.");
        return qsTr("Solo accede a ") + domains.join(", ");
    }

    function pluginStateHint(card, info) {
        if (!info || info.enabled !== true) return "";
        if (typeof store.catalogueRequiresService === "function" && store.catalogueRequiresService(info.manifest || card))
            return qsTr("Activarla no confirma que el servicio esté disponible.");
        const caps = card.capabilities || [];
        if (caps.indexOf("home") >= 0) return qsTr("Aparece en Inicio cuando la fuente responde.");
        return qsTr("Puedes probar la fuente en Ciacco.");
    }

    function refreshPlugins() {
        if (!store || typeof store.fetchMarketplace !== "function") return;
        store.fetchMarketplace();
    }

    function addRegistry() {
        const value = String(registryDraft || "").trim();
        if (!store || value.length === 0) return;
        if (store.addPluginRegistry(value)) {
            registryDraft = "";
            if (registryField) registryField.clear();
        }
    }

    function next() { back(); }
    function back() {
        if (!store.pluginInstalling) journey.closeCatalog();
    }

    function stepLabel() {
        if (step === 0) return qsTr("Bienvenida");
        if (step === lastStep) return qsTr("Resumen");
        return qsTr("Paso %1 de %2").arg(step).arg(lastStep);
    }

    function flickToTop() {
        copyScroll.contentY = 0;
        if (pluginScroll) pluginScroll.contentY = 0;
    }

    Keys.onEscapePressed: function (event) {
        back();
        event.accepted = true;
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
        NumberAnimation { target: pluginPane; property: "opacity"; from: 0.0; to: 1.0; duration: 180; easing.type: Easing.OutCubic }
    }

    // ----- Header: progress + skip -----
    Item {
        id: header
        x: Math.max(28, (root.width - 1180) / 2)
        y: Theme.titlebarHeight + 10
        width: Math.min(1180, root.width - 56)
        height: 44

        Text {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Conexiones   /   Plugins y repositorios")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 14
            font.weight: 600
        }

    }

    // ----- Body: copy + live stage -----
    Row {
        id: bodyRow
        visible: root.step !== 5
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
                anchors.fill: parent
                contentWidth: width
                contentHeight: copyColumn.implicitHeight + 8
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                Column {
                    id: copyColumn
                    width: copyScroll.width - 10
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
                            text: qsTr("6 pasos, unos 2 minutos. Puedes saltarlo cuando quieras.")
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
                                    { icon: "radio", title: qsTr("Fuentes y LAN"), sub: qsTr("Radio y sincronización") }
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
                            text: qsTr("El tema y el acento tiñen toda la app. La luz de fondo respira con la carátula que suena.")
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

                                    Rectangle {
                                        required property var modelData
                                        readonly property bool selected: root.accentHex() === modelData.hex
                                        id: swatch
                                        activeFocusOnTab: true
                                        Accessible.onPressAction: chooseAccent()
                                        Keys.onReturnPressed: chooseAccent()
                                        Keys.onEnterPressed: chooseAccent()
                                        Keys.onSpacePressed: chooseAccent()
                                        function chooseAccent() {
                                            accentScore.activate();
                                            root.save("accentColor", modelData.hex);
                                            root.applyThemeNow();
                                        }
                                        ButtonGesture {
                                            id: accentScore
                                            hovered: accentPointer.containsMouse
                                            held: accentPointer.pressed
                                        }
                                        Rectangle {
                                            anchors.centerIn: parent
                                            width: parent.width + 6
                                            height: width
                                            radius: width / 2
                                            color: "transparent"
                                            border.width: 1.5
                                            border.color: swatch.activeFocus ? Theme.focusRing : swatch.color
                                            opacity: swatch.activeFocus ? 1 : accentScore.wave
                                            scale: 1 + .06 * accentScore.approach - .24 * accentScore.press
                                        }
                                        width: 26
                                        height: 26
                                        radius: 13
                                        color: modelData.hex
                                        border.width: selected ? 2 : 1
                                        border.color: selected ? Theme.text : Theme.glassBorderStrong
                                        Accessible.role: Accessible.RadioButton
                                        Accessible.name: qsTr("Color ") + modelData.name
                                        Accessible.checkable: true
                                        Accessible.checked: selected

                                        MouseArea {
                                            id: accentPointer
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: swatch.chooseAccent()
                                        }
                                    }
                                }
                            }
                        }

                        SettingRow {
                            width: parent.width
                            title: qsTr("Seguir la carátula")
                            subtitle: qsTr("El acento cambia con cada disco.")
                            ToggleSwitch {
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
                                        { id: "bokeh", label: qsTr("Sinestesia") },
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
                                title: qsTr("Compensación de volumen")
                                subtitle: qsTr("Mantiene graves y agudos equilibrados a volumen bajo.")
                                ToggleSwitch {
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
                                title: qsTr("Reproducción sin pausas")
                                subtitle: qsTr("Gapless entre pistas del mismo álbum.")
                                ToggleSwitch {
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

                    // ===== Step 4: Lyrics and engine =====
                    Column {
                        width: parent.width
                        visible: root.step === 4
                        spacing: 12

                        Text { text: qsTr("LETRAS Y ALINEACIÓN"); color: Theme.accent; font.family: Theme.font; font.pixelSize: 11; font.weight: 700; font.letterSpacing: 1.4 }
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
                            text: qsTr("Busca letras, guárdalas junto a tu música y alinéalas en tu equipo. Sin subir nada a la nube.")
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
                                title: qsTr("Descargar letras")
                                subtitle: qsTr("Busca las que faltan en LRCLIB.")
                                ToggleSwitch {
                                    checked: root.settings.downloadLyricsOnline !== false
                                    onToggled: function (value) { root.save("downloadLyricsOnline", value); }
                                }
                            }

                            SettingRow {
                                width: parent.width
                                title: qsTr("Guardar letras como .lrc")
                                subtitle: qsTr("Quedan junto al archivo de audio.")
                                ToggleSwitch {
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
                                width: parent.width
                                columns: 2
                                columnSpacing: 8
                                rowSpacing: 8

                                Repeater {
                                    model: root.engines

                                    Rectangle {
                                        required property var modelData
                                        readonly property bool active: root.activePlan === modelData.id
                                        readonly property bool locked: root.planLocked(modelData.id)
                                        id: engineChoice
                                        activeFocusOnTab: !locked && root.alignSupported
                                        Accessible.onPressAction: pick()
                                        Keys.onReturnPressed: pick()
                                        Keys.onEnterPressed: pick()
                                        Keys.onSpacePressed: pick()
                                        function pick() {
                                            if (locked || !root.alignSupported) return;
                                            engineGesture.activate();
                                            root.selectEngine(modelData.id);
                                        }
                                        ButtonGesture {
                                            id: engineGesture
                                            hovered: enginePointer.containsMouse && enginePointer.enabled
                                            held: enginePointer.pressed
                                        }
                                        width: Math.floor((parent.width - 8) / 2)
                                        height: 64
                                        radius: Theme.radiusMd
                                        color: active ? Theme.accentSoft : Theme.glassCard
                                        border.width: 1
                                        border.color: activeFocus ? Theme.focusRing : active ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.5)
                                                             : Theme.glassBorder
                                        opacity: locked || !root.alignSupported ? 0.55 : 1
                                        Accessible.role: Accessible.RadioButton
                                        Accessible.name: qsTr("Motor ") + modelData.name
                                        Accessible.checkable: true
                                        Accessible.checked: active

                                        Column {
                                            anchors.left: parent.left
                                            anchors.right: stateTag.left
                                            anchors.leftMargin: 10
                                            anchors.rightMargin: 6
                                            anchors.verticalCenter: parent.verticalCenter
                                            spacing: 1

                                            Text {
                                                text: modelData.name
                                                color: Theme.text
                                                font.family: Theme.font
                                                font.pixelSize: 13
                                                font.weight: 600
                                            }
                                            Text {
                                                width: parent.width
                                                text: modelData.copy
                                                color: Theme.textSecondary
                                                font.family: Theme.font
                                                font.pixelSize: 11
                                                elide: Text.ElideRight
                                            }
                                            Text {
                                                width: parent.width
                                                text: modelData.specs
                                                color: Theme.muted
                                                font.family: Theme.font
                                                font.pixelSize: 10
                                                elide: Text.ElideRight
                                            }
                                        }

                                        Text {
                                            id: stateTag
                                            transform: Translate { y: 2 * engineGesture.press - 3 * engineGesture.approach }
                                            anchors.right: parent.right
                                            anchors.rightMargin: 8
                                            anchors.top: parent.top
                                            anchors.topMargin: 8
                                            text: locked ? qsTr("GPU") : (active ? qsTr("Activo") : qsTr("Usar"))
                                            color: active ? Theme.accent : Theme.muted
                                            font.family: Theme.font
                                            font.pixelSize: 10
                                            font.weight: 600
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            id: enginePointer
                                            enabled: !locked && root.alignSupported
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: engineChoice.pick()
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
                    }

                    // ===== Step 6: Summary =====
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
                            title: qsTr("Buscar actualizaciones al iniciar")
                            subtitle: qsTr("Ciacco revisa si hay una versión nueva al abrir.")
                            ToggleSwitch {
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
                visible: root.step !== root.lastStep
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

            // ===== Stage 6: App teaser =====
            Item {
                anchors.fill: parent
                visible: root.step === root.lastStep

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

    component OnboardingField: Rectangle {
        id: field
        property alias text: fieldInput.text
        property string placeholder: ""
        property var edited: null
        signal accepted()
        function clear() { fieldInput.text = ""; }
        height: 32
        radius: Theme.radiusSm
        color: Theme.searchBg
        border.width: 1
        border.color: fieldInput.activeFocus ? Theme.accentRing : Theme.borderStrong

        TextInput {
            id: fieldInput
            anchors.fill: parent
            anchors.leftMargin: 9
            anchors.rightMargin: 9
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            color: Theme.text
            font.family: Theme.mono
            font.pixelSize: 11
            selectByMouse: true
            onTextEdited: if (field.edited) field.edited(text)
            Keys.onReturnPressed: function (event) {
                field.accepted();
                event.accepted = true;
            }
        }
        Text {
            anchors.fill: parent
            anchors.leftMargin: 9
            anchors.rightMargin: 9
            verticalAlignment: Text.AlignVCenter
            text: field.placeholder
            color: Theme.faint
            font.family: Theme.font
            font.pixelSize: 11
            elide: Text.ElideRight
            visible: fieldInput.text.length === 0
        }
    }

    component PluginCard: Rectangle {
        id: cardSurface
        required property var card

        readonly property var info: root.installedInfo(card.id)
        readonly property bool installed: !!info
        readonly property bool active: installed && info.enabled === true
        readonly property bool installing: root.isCardInstalling(card)
        readonly property var manifest: info?.manifest || card
        property bool consent: false
        readonly property bool registryCard: card.origin === "registry"
        readonly property bool pinned: typeof root.store?.hasPinnedCataloguePackage === "function"
            && root.store.hasPinnedCataloguePackage(card)
        onCardChanged: consent = false

        width: root.pluginCardWidth
        height: cardColumn.implicitHeight + 32
        radius: Theme.radiusLg
        color: Theme.glassCard
        border.width: 1
        border.color: active ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.42)
                            : Theme.glassBorder

        Column {
            id: cardColumn
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 16
            spacing: 10

            Item {
                width: parent.width
                height: Math.max(iconBox.height, titleCol.height, stateLabel.height)

                Rectangle {
                    id: iconBox
                    width: 44
                    height: 44
                    radius: 10
                    color: Theme.hover
                    border.width: 1
                    border.color: Theme.border
                    AppIcon {
                        anchors.centerIn: parent
                        width: 20
                        height: 20
                        name: root.pluginIcon(cardSurface.manifest)
                        color: cardSurface.active ? Theme.accent : Theme.textSecondary
                    }
                }

                Column {
                    id: titleCol
                    anchors.left: iconBox.right
                    anchors.leftMargin: 11
                    anchors.right: stateLabel.left
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2

                    Text {
                        width: parent.width
                        text: cardSurface.manifest.name
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 16
                        font.weight: 700
                        elide: Text.ElideRight
                    }
                    Text {
                        width: parent.width
                        text: ["v" + cardSurface.manifest.version,
                               root.pluginOriginLabel(cardSurface.card),
                               cardSurface.card.author].filter(function (part) {
                                   return part && part.length > 0;
                               }).join(" · ")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        elide: Text.ElideRight
                    }
                }

                Text {
                    id: stateLabel
                    anchors.right: parent.right
                    anchors.top: parent.top
                    text: cardSurface.installed
                          ? (cardSurface.active ? qsTr("Activa") : qsTr("Instalada"))
                          : (cardSurface.installing ? qsTr("Instalando…") : qsTr("Disponible"))
                    color: cardSurface.active ? Theme.success
                           : cardSurface.installing ? Theme.accent : Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 700
                    font.letterSpacing: 0.4
                }
            }

            Text {
                visible: (cardSurface.manifest.description || "").length > 0
                width: parent.width
                text: cardSurface.manifest.description || ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                lineHeight: 1.25
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }

            Flow {
                width: parent.width
                spacing: 6

                Repeater {
                    model: root.pluginCapabilities(cardSurface.manifest)

                    Rectangle {
                        id: capBadge
                        required property var modelData
                        width: capText.implicitWidth + 14
                        height: 20
                        radius: 4
                        color: Theme.hover
                        border.width: 1
                        border.color: Theme.border
                        Text {
                            id: capText
                            anchors.centerIn: parent
                            text: capBadge.modelData
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 10
                            font.weight: 600
                        }
                    }
                }

                Rectangle {
                    visible: cardSurface.manifest.sessionOnly === true
                    width: sessionText.implicitWidth + 14
                    height: 20
                    radius: 4
                    color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.14)
                    border.width: 1
                    border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.35)
                    Text {
                        id: sessionText
                        anchors.centerIn: parent
                        text: qsTr("Solo esta sesión")
                        color: Theme.warning
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 600
                    }
                }
            }

            Text {
                width: parent.width
                visible: typeof root.store?.catalogueRequiresService === "function"
                    && root.store.catalogueRequiresService(cardSurface.manifest)
                text: cardSurface.manifest.service != null
                    ? qsTr("Incluye un servicio externo gestionado")
                    : qsTr("Requiere un servicio externo")
                color: Theme.warning
                font.family: Theme.font
                font.pixelSize: 11
                font.weight: 600
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width
                text: root.pluginDomains(cardSurface.manifest)
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 10
                elide: Text.ElideRight
            }

            Row {
                visible: !cardSurface.installed
                    && (cardSurface.manifest.sessionOnly === true
                        || cardSurface.registryCard
                        || cardSurface.manifest.service != null)
                width: parent.width
                spacing: 8

                ToggleSwitch {
                    id: consentToggle
                    objectName: "onboardingPluginConsent-" + cardSurface.card.id
                    anchors.verticalCenter: parent.verticalCenter
                    checked: cardSurface.consent
                    label: qsTr("Confirmo instalar %1").arg(cardSurface.manifest.name)
                    onToggled: function (value) { cardSurface.consent = value; }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - consentToggle.width - 8
                    text: cardSurface.manifest.sessionOnly === true
                        ? qsTr("Las pistas de esta fuente son de sesión y no se guardan en listas.")
                        : cardSurface.manifest.service != null
                            ? qsTr("Confirmo descargar y ejecutar el servicio externo declarado, con verificación SHA-256 y supervisión local.")
                            : qsTr("Confirmo los permisos indicados. El complemento se instala apagado.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }

            ActionButton {
                objectName: "onboardingPluginAction-" + cardSurface.card.id
                visible: !cardSurface.installed
                text: cardSurface.installing ? qsTr("Instalando…")
                    : cardSurface.manifest.service != null ? qsTr("Instalar y conectar") : qsTr("Instalar")
                icon: cardSurface.installing ? "" : "plus"
                primary: true
                small: true
                enabled: !root.store.pluginInstalling
                         && (cardSurface.card.origin === "bundled"
                             || (root.catalogueOnline && cardSurface.pinned))
                         && (!(cardSurface.card.sessionOnly === true
                               || cardSurface.registryCard
                               || cardSurface.manifest.service != null)
                             || cardSurface.consent)
                onClicked: {
                    const confirmed = cardSurface.consent;
                    cardSurface.consent = false;
                    root.installCard(cardSurface.card, confirmed);
                }
            }

            Column {
                visible: cardSurface.installed
                width: parent.width
                spacing: 3

                Row {
                    spacing: 8
                    ToggleSwitch {
                        id: enableToggle
                        objectName: "onboardingPluginToggle-" + cardSurface.card.id
                        anchors.verticalCenter: parent.verticalCenter
                        checked: cardSurface.active
                        label: cardSurface.active ? qsTr("Desactivar plugin") : qsTr("Activar plugin")
                        onToggled: function (value) {
                            if (root.store && typeof root.store.setPluginEnabled === "function")
                                root.store.setPluginEnabled(cardSurface.card.id, value);
                        }
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: cardSurface.active ? qsTr("Activada") : qsTr("Desactivada")
                        color: cardSurface.active ? Theme.success : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        font.weight: 600
                    }
                }
                ActionButton {
                    objectName: "onboardingPluginExplore-" + cardSurface.card.id
                    visible: cardSurface.active && (cardSurface.manifest.capabilities || []).includes("home")
                    enabled: visible && !root.store.pluginInstalling
                    text: qsTr("Terminar la guía y explorar")
                    icon: "chevron-right"
                    small: true
                    onClicked: {
                        // Closing the guide unloads this card. Hold only the Store and source id.
                        const app = root.store;
                        const sourceId = cardSurface.card.id;
                        if (app.finishOnboarding() === false) return;
                        app.go("home");
                        app.openPluginSource(sourceId);
                    }
                }
                Text {
                    visible: text.length > 0
                    width: parent.width
                    text: root.pluginStateHint(cardSurface.manifest, cardSurface.info)
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }
            }
        }
    }

    // ----- Step 5: Plugin and repository browser -----
    Rectangle {
        id: pluginPane
        objectName: "onboardingPlugins"
        visible: root.step === 5
        x: header.x
        y: header.y + header.height + 12
        width: header.width
        height: Math.max(240, root.height - y - 78)
        radius: 20
        color: Theme.glassCard
        border.width: 1
        border.color: Theme.glassBorder
        clip: true

        Flickable {
            id: pluginScroll
            anchors.fill: parent
            contentWidth: width
            contentHeight: pluginBody.implicitHeight + 44
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            Column {
                id: pluginBody
                x: 24
                y: 22
                width: pluginScroll.width - 48
                spacing: 18

                Item {
                    width: parent.width
                    height: Math.max(pluginHeading.height, pluginCountCol.height)

                    Column {
                        id: pluginHeading
                        width: parent.width - pluginCountCol.width - 24
                        spacing: 5

                        Text {
                            text: qsTr("PLUGINS Y REPOSITORIOS")
                            color: Theme.accent
                            font.family: Theme.font
                            font.pixelSize: 11
                            font.weight: 700
                            font.letterSpacing: 1.4
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Más música, desde tus fuentes.")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 30
                            font.weight: 800
                            font.letterSpacing: -0.8
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Estos plugins vienen de los repositorios que añadas y del catálogo incluido. Instálalos y actívalos aquí: las fuentes activas suenan de forma nativa en Ciacco y las que declaran Inicio aparecen en tu Home.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }
                    }

                    Column {
                        id: pluginCountCol
                        anchors.right: parent.right
                        anchors.top: parent.top
                        spacing: 2

                        Text {
                            anchors.right: parent.right
                            text: qsTr("EN EL CATÁLOGO")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 10
                            font.weight: 600
                            font.letterSpacing: 1.1
                        }
                        Text {
                            anchors.right: parent.right
                            text: String(root.pluginCards.length)
                            color: Theme.text
                            font.family: Theme.editorial
                            font.italic: true
                            font.pixelSize: 22
                        }
                        Text {
                            anchors.right: parent.right
                            text: root.activePluginCount === 1
                                  ? qsTr("1 activa")
                                  : qsTr("%1 activas").arg(root.activePluginCount)
                            color: root.activePluginCount > 0 ? Theme.success : Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                        }
                    }
                }

                Flow {
                    id: pluginGrid
                    objectName: "onboardingPluginGrid"
                    width: parent.width
                    spacing: 14

                    Repeater {
                        model: root.pluginCards

                        PluginCard {
                            required property var modelData
                            card: modelData
                            objectName: "onboardingPluginCard-" + modelData.id
                        }
                    }
                }

                Text {
                    visible: root.pluginCards.length === 0
                    width: parent.width
                    text: root.marketplaceLoading ? qsTr("Buscando plugins…") : qsTr("Por ahora no hay plugins en el catálogo.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Text {
                    width: parent.width
                    text: qsTr("Los permisos de cada plugin están a la vista; puedes revisarlos o quitar fuentes desde Fuentes cuando quieras.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Row {
                    width: parent.width
                    spacing: 8
                    ToggleSwitch {
                        anchors.verticalCenter: parent.verticalCenter
                        objectName: "onboardingPluginCatalogueOnline"
                        checked: root.catalogueOnline
                        label: qsTr("Consultar el catálogo en línea")
                        onToggled: value => {
                            if (typeof root.store?.setPluginCatalogueOnline === "function")
                                root.store.setPluginCatalogueOnline(value, true);
                        }
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 55
                        text: qsTr("Consultar el catálogo en línea")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }
                }

                Text {
                    objectName: "onboardingRepositoryError"
                    visible: text.length > 0
                    width: parent.width
                    text: root.store?.marketplaceError || root.store?.marketplaceNotice
                        || (root.marketplaceLoading ? qsTr("Buscando plugins en el catálogo…") : "")
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                ActionButton {
                    objectName: "onboardingPluginAdvanced"
                    text: qsTr("Repositorios avanzados")
                    icon: "settings"
                    small: true
                    panelOpen: root.showAdvancedRegistries
                    onClicked: root.showAdvancedRegistries = !root.showAdvancedRegistries
                }

                Rectangle {
                    objectName: "onboardingPluginRepos"
                    visible: root.showAdvancedRegistries
                    width: parent.width
                    implicitHeight: repoCol.implicitHeight + 26
                    radius: Theme.radiusMd
                    color: Theme.glassInput
                    border.width: 1
                    border.color: Theme.border

                    Column {
                        id: repoCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 14
                        spacing: 8

                        Row {
                            spacing: 8
                            Text {
                                text: qsTr("Repositorios de plugins")
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.registries.length === 0
                                      ? qsTr("Sin repositorios")
                                      : (root.registries.length === 1
                                         ? qsTr("1 repositorio")
                                         : qsTr("%1 repositorios").arg(root.registries.length))
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 11
                            }
                        }

                        Text {
                            width: parent.width
                            text: qsTr("Añade un repositorio público de GitHub o el enlace directo a su registry.json. Consultarlo no instala ni activa plugins.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }

                        Repeater {
                            model: root.registries

                            Rectangle {
                                required property var modelData
                                width: parent.width
                                height: 32
                                radius: Theme.radiusSm
                                color: Theme.hover
                                border.width: 1
                                border.color: Theme.border

                                Row {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 4
                                    spacing: 8

                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - removeRegistry.width - 12
                                        text: modelData
                                        color: Theme.textSecondary
                                        font.family: Theme.mono
                                        font.pixelSize: 11
                                        elide: Text.ElideMiddle
                                    }
                                    ActionButton {
                                        id: removeRegistry
                                        anchors.verticalCenter: parent.verticalCenter
                                        small: true
                                        objectName: "onboardingRemoveRegistry-" + modelData
                                        text: qsTr("Quitar")
                                        destructive: true
                                        onClicked: root.store.removePluginRegistry(modelData)
                                    }
                                }
                            }
                        }

                        Row {
                            width: parent.width
                            spacing: 8

                            OnboardingField {
                                id: registryField
                                objectName: "onboardingRegistryField"
                                width: Math.max(140, parent.width - addRegistryButton.width
                                                - refreshRegistryButton.width - 16)
                                placeholder: qsTr("https://github.com/autor/repo o URL del JSON")
                                edited: function (value) { root.registryDraft = value; }
                                onAccepted: root.addRegistry()
                            }
                            ActionButton {
                                id: addRegistryButton
                                objectName: "onboardingAddRegistry"
                                small: true
                                text: qsTr("Añadir")
                                enabled: root.registryDraft.trim().length > 0
                                onClicked: root.addRegistry()
                            }
                            ActionButton {
                                id: refreshRegistryButton
                                objectName: "onboardingRefreshRegistries"
                                small: true
                                icon: "refresh"
                                text: root.marketplaceLoading ? qsTr("Cargando…") : qsTr("Actualizar")
                                enabled: root.catalogueOnline && !root.marketplaceLoading
                                onClicked: root.refreshPlugins()
                            }
                        }

                        Text {
                            visible: root.marketplaceLoading
                            width: parent.width
                            text: qsTr("Buscando plugins en tus repositorios…")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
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
                  : qsTr("Consultar el catálogo no instala ni activa complementos.")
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
                objectName: "onboardingCatalogClose"
                enabled: !root.store.pluginInstalling
                text: qsTr("Volver a la guía")
                icon: "chevron-left"
                onClicked: root.back()
            }

            ActionButton {
                visible: false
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
    }
}
