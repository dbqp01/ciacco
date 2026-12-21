pragma ComponentBehavior: Bound
import QtQuick
import "." as Guided
import QtQuick.Controls
import QtQml.Models
import Ciacco.Desktop
import "OnboardingPlan.js" as Plan

// First run and replay share the same flow. Manual choices go through Store
// immediately; a pasted plan is inert until a separate review and approval.
Rectangle {
    id: root
    required property var store
    objectName: "onboardingView"
    property Component sourceBrowser
    property bool browsing: false
    property string workshopPage: ""
    property int firstMarker: 1
    readonly property bool guided: workshopPage === "guide"
    readonly property int marker: guided ? Math.max(0, workshop.item?.marker || firstMarker) : summary ? map.last : 0
    readonly property real hue: [.682, .72, .645, .685, .754, .624, .592, .682][1 + (map.score[marker]?.page ?? -1)]
    readonly property color chapterInk: strong ? Theme.text : Qt.hsla(hue, .78, Theme.light ? .34 : .83, 1)
    readonly property var brandPalette: ({
        outer: Qt.hsla(hue, .9, Theme.light ? .32 : .83, 1),
        inner: Qt.hsla(hue, .87, Theme.light ? .51 : .64, 1),
        dot: Qt.hsla(hue, .92, Theme.light ? .24 : .91, 1)
    })
    // Per-visit, never persisted: only synthetic selections and slider values.
    readonly property var workshopMemory: ({})
    readonly property bool exploring: workshopPage !== ""
    property var workshopOrigin: null
    readonly property bool hasCatalog: !!sourceBrowser
    property Item catalogOrigin: null
    color: Theme.bg
    focus: true

    property int step: 0
    property bool shortRoute: false
    property bool guidedReview: false
    property bool editingFromSummary: false
    property bool strong: Qt.HighContrast !== undefined
        && Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    readonly property int lastStep: chapters.length - 1
    readonly property bool compact: height < 720 || width < 1080
    readonly property bool motion: Theme.motion && !strong
    readonly property bool reviewing: step === -1
    readonly property bool summary: step === lastStep
    readonly property bool home: step === 0
    readonly property color quiet: strong ? Theme.text : Theme.textSecondary
    readonly property color violet: strong ? Theme.text : Theme.light ? "#66309e" : "#d5bbff"
    readonly property int gutter: Math.max(compact ? 42 : 64, (width - 1230) / 2)
    readonly property var settings: store.settings || ({})
    readonly property var folders: store.folders || []
    readonly property var align: store.localAlignStatus || ({})
    readonly property var stations: (store.plugins || []).find(p => p.manifest?.id === "internet-radio")
    readonly property bool radioBundled: (store.bundledPlugins || []).some(p => p.id === "internet-radio")
    property string selectedStreamingId: ""
    property string streamingConsentId: ""
    readonly property var streamingProviders: {
        if (!root.store) return [];
        if (root.store.streamingCatalog !== undefined) return root.store.streamingCatalog || [];
        return root.fallbackStreamingCatalog();
    }
    readonly property var activeStreamingProvider: {
        const list = root.streamingProviders || [];
        for (let i = 0; i < list.length; ++i) {
            if (list[i] && list[i].id === root.selectedStreamingId) return list[i];
        }
        return list.length > 0 ? list[0] : null;
    }
    readonly property string streamingFocusId: {
        if (root.selectedStreamingId === "__offline__") return "__offline__";
        return root.activeStreamingProvider ? root.activeStreamingProvider.id : "__offline__";
    }
    property bool reviewingRadio: false
    property string warning: ""
    property string proposal: ""
    property var review: null
    property int returnStep: 0
    property bool applied: false
    readonly property var chapters: [
        "", qsTr("Sinestesia"), qsTr("Biblioteca"), qsTr("Audio"), qsTr("Letras"),
        qsTr("Sincronización"), qsTr("Plugins"), qsTr("Resumen")
    ]
    readonly property var themes: [
        ["dark", qsTr("Oscuro")], ["light", qsTr("Claro")], ["system", qsTr("Sistema")]
    ]
    readonly property var styles: [
        ["bokeh", qsTr("Sinestesia")], ["lava", qsTr("Lava")], ["rorschach", qsTr("Rorschach")]
    ]
    readonly property var intensities: [
        ["subtle", qsTr("Sutil")], ["intense", qsTr("Intensa")], ["off", qsTr("Apagada")]
    ]
    readonly property var accents: [
        ["#ededed", qsTr("Neutro")], ["#6260e3", qsTr("Índigo")], ["#f0266f", qsTr("Magenta")],
        ["#f5004a", qsTr("Carmesí")], ["#f78f1e", qsTr("Ámbar")], ["#10b981", qsTr("Jade")],
        ["#3fdcdd", qsTr("Cian")], ["#88c0d0", qsTr("Ártico")], ["#a682ff", qsTr("Lavanda")],
        ["#fb7185", qsTr("Rubí")]
    ]
    readonly property var engines: [
        ["lite", qsTr("Lite"), qsTr("Alinea una letra existente o crea una nueva desde el audio con Whisper compacto.")],
        ["basic", qsTr("Turbo"), qsTr("Whisper transcribe el audio y alinea la letra. Revisa el resultado al terminar.")],
        ["medium", qsTr("Studio"), qsTr("Usa el modelo grande de Whisper. Necesita más memoria de vídeo.")],
        ["auto", qsTr("Smart"), qsTr("Elige entre los motores preparados para alinear. Sin texto, intenta transcribir con Studio, Turbo o Lite.")]
    ]
    readonly property string planName: settings.localSyncPlan || "lite"
    readonly property var summaryRows: [
        { key: "library", step: 2, icon: "folder", value: store.scanning ? qsTr("Buscando música…")
            : folders.length ? store.librarySummary : qsTr("Aún sin carpetas") },
        { key: "audio", step: 3, icon: "eq", value: (settings.gaplessPlayback ? qsTr("Sin pausas") : qsTr("Pistas separadas"))
            + (settings.crossfadeSeconds ? qsTr("  ·  Fundido de %1 s").arg(settings.crossfadeSeconds) : qsTr("  ·  Sin fundido"))
            + (settings.replayGainMode === "track" ? qsTr("  ·  Por pista") : settings.replayGainMode === "album" ? qsTr("  ·  Por álbum") : "") },
        { key: "appearance", step: 1, icon: "palette", value: label(themes, settings.theme) + "  ·  "
          + (settings.liteMode || settings.reducedMotion || settings.bloomIntensity === "off"
             ? qsTr("Sin movimiento de fondo") : label(styles, settings.bloomStyle) + " " + label(intensities, settings.bloomIntensity).toLowerCase()) },
        { key: "lyrics", step: 4, icon: "lyrics", value: (settings.downloadLyricsOnline ? qsTr("Búsqueda en línea") : qsTr("Sin búsqueda en línea"))
            + (settings.saveLyricsToLrc ? qsTr("  ·  Guarda .lrc") : "") },
        { key: "alignment", step: 5, icon: "sparkle", value: align.supported ? label(engines, planName)
            + (align.ready ? qsTr("  ·  Disponible") : qsTr("  ·  Por preparar")) : qsTr("Motor no disponible") },
        { key: "sources", step: 6, icon: "radio", value: root.streamingSummary() }
    ]

    function label(list, value) {
        const item = list.find(pair => pair[0] === value);
        return item ? item[1] : qsTr("Personalizado");
    }
    function save(key, value) {
        if (!store.setSetting(key, value)) {
            warning = qsTr("No se guardó el ajuste. Vuelve a intentarlo.");
            return false;
        }
        warning = "";
        return true;
    }
    function chooseAccent(value) {
        // A fixed swatch must actually change the ink when cover-follow was on.
        const next = Object.assign({}, settings, { accentColor: value, followAlbumCoverColor: false });
        warning = store.saveSettings(next) ? "" : qsTr("No se pudo cambiar el color.");
    }
    function fallbackStreamingCatalog() {
        const rows = [];
        const seen = {};
        const supports = function (manifest) {
            const caps = manifest?.capabilities || [];
            return ["home", "search", "stream", "download", "import_playlists",
                    "import_likes", "import_subscriptions"].some(cap => caps.includes(cap));
        };
        const append = function (manifest, entry, installed, origin) {
            if (!manifest || !manifest.id || seen[manifest.id] || !supports(manifest)) return;
            seen[manifest.id] = true;
            rows.push({
                id: manifest.id,
                origin: origin,
                entry: entry || null,
                installed: installed || null,
                manifest: manifest,
                service: manifest.service || entry?.service || null,
                name: manifest.name || manifest.id,
                version: manifest.version || "0.1.0",
                description: manifest.description || "",
                author: manifest.author || "",
                license: manifest.license || "",
                icon: manifest.icon || entry?.icon || "",
                accentColor: manifest.accentColor || entry?.accentColor || "",
                capabilities: manifest.capabilities || [],
                allowLocalhost: manifest.allowLocalhost === true
            });
        };
        for (const entry of (root.store.marketplacePlugins || [])) {
            const installed = root.pluginForId(entry.id);
            append(installed?.manifest || entry, entry, installed, "catalogue");
        }
        for (const manifest of (root.store.bundledPlugins || [])) {
            append(manifest, null, root.pluginForId(manifest.id), "bundled");
        }
        for (const info of (root.store.plugins || [])) {
            if (info?.manifest) append(info.manifest, null, info, "local");
        }
        return rows;
    }
    function pluginForId(pluginId) {
        if (!pluginId || !root.store) return null;
        if (typeof root.store.pluginById === "function") {
            const found = root.store.pluginById(pluginId);
            if (found) return found;
        }
        for (const info of (root.store.plugins || [])) {
            if (info?.manifest?.id === pluginId) return info;
        }
        return null;
    }
    function providerInfo(provider) {
        return root.pluginForId(provider?.id) || provider?.installed || null;
    }
    function providerInstalled(provider) {
        return !!root.providerInfo(provider);
    }
    function providerConnected(provider) {
        const info = root.providerInfo(provider);
        if (!info) return false;
        if (typeof root.store.pluginServiceConnected === "function")
            return root.store.pluginServiceConnected(info);
        return info.enabled === true;
    }
    function providerUpdateAvailable(provider) {
        if (!provider) return false;
        if (provider.updateAvailable === true) return true;
        const info = root.providerInfo(provider);
        return !!(info && provider.entry && info.manifest?.version && provider.version
            && info.manifest.version !== provider.version);
    }
    function providerStateLabel(provider) {
        const info = root.providerInfo(provider);
        if (typeof root.store.pluginStateLabel === "function")
            return root.store.pluginStateLabel(info);
        return info ? (info.enabled ? qsTr("Activa") : qsTr("Desactivada")) : qsTr("No instalada");
    }
    function providerBusy(provider) {
        if (!provider || !provider.id) return false;
        return (root.store.pluginInstalling === true && root.store.pluginInstallingId === provider.id)
            || (root.store.pluginConnecting === true && root.store.pluginConnectingId === provider.id);
    }
    function providerNeedsConsent(provider) {
        if (!provider) return false;
        if (root.providerUpdateAvailable(provider)) return true;
        if (root.providerInstalled(provider)) return false;
        const hasService = provider.service != null || provider.manifest?.service != null
            || provider.entry?.service != null;
        return hasService || !!provider.entry;
    }
    function providerActionLabel(provider) {
        if (!provider) return "";
        const update = root.providerUpdateAvailable(provider);
        if (root.providerBusy(provider)) return update ? qsTr("Actualizando…") : qsTr("Conectando…");
        if (update) return root.providerConnected(provider)
            ? qsTr("Actualizar") : qsTr("Actualizar y conectar");
        if (!root.providerInstalled(provider)) return qsTr("Instalar y conectar");
        const state = root.providerInfo(provider)?.service?.state;
        return state === "failed" ? qsTr("Reintentar") : qsTr("Conectar");
    }
    function providerMonogram(provider) {
        if (root.store && typeof root.store.pluginMonogram === "function")
            return root.store.pluginMonogram(provider?.name || provider?.id || "");
        const raw = String(provider?.name || provider?.id || "?").trim();
        const cleaned = raw.replace(/\([^)]*\)/g, " ").trim();
        const words = (cleaned || raw.replace(/[()]/g, " ").trim()).split(/\s+/).filter(Boolean);
        if (words.length === 0) return "?";
        if (words.length === 1) return Array.from(words[0]).slice(0, 2).join("").toUpperCase();
        return (Array.from(words[0])[0] + Array.from(words[1])[0]).toUpperCase();
    }
    function providerMark(provider) {
        const id = String(provider?.id || "");
        if (id === "internet-radio") return Qt.resolvedUrl("../marks/internet-radio.svg");
        if (id === "yt-music") return Qt.resolvedUrl("../marks/community-bridge.svg");
        return "";
    }
    function providerSummary(provider) {
        if (!provider) return "";
        const id = String(provider.id || "");
        const caps = provider.capabilities || [];
        if (id === "internet-radio") return qsTr("Busca emisoras y escucha radio en directo.");
        if (caps.includes("home") && caps.includes("search") && !caps.includes("stream"))
            return qsTr("Explora el catálogo y busca música.");
        const verbs = [];
        if (caps.includes("search")) verbs.push(qsTr("buscar"));
        if (caps.includes("stream")) verbs.push(qsTr("escuchar"));
        if (caps.includes("download")) verbs.push(qsTr("descargar"));
        if (verbs.length > 1) return qsTr("Puedes %1 y %2 música.").arg(verbs.slice(0, -1).join(", ")).arg(verbs[verbs.length - 1]);
        if (verbs.length) return qsTr("Puedes %1 música.").arg(verbs[0]);
        if (caps.includes("home")) return qsTr("Explora el catálogo de este servicio.");
        return provider.description || "";
    }
    function providerAccent(provider) {
        if (String(provider?.id || "") === "yt-music") return Theme.textSecondary;
        const color = String(provider?.accentColor || "");
        return /^#[0-9a-fA-F]{6}/.test(color) ? color : root.violet;
    }
    function providerMeta(provider) {
        if (!provider) return "";
        const parts = ["v" + (provider.version || "0.1.0")];
        if (provider.author) parts.push(provider.author);
        if (provider.license) parts.push(provider.license);
        if (provider.service) parts.push(qsTr("Servicio externo"));
        return parts.join(" · ");
    }
    function providerSubtitle(provider) {
        if (!provider) return "";
        if (root.providerUpdateAvailable(provider)) {
            const parts = [qsTr("Actualización disponible"), "v" + (provider.version || "0.1.0")];
            const current = root.providerInfo(provider)?.manifest?.version;
            if (current) parts.push(qsTr("instalada v%1").arg(current));
            return parts.join(" · ");
        }
        const parts = [root.providerStateLabel(provider)];
        if (provider.version) parts.push("v" + provider.version);
        if (provider.license) parts.push(provider.license);
        return parts.join(" · ");
    }
    function providerCapabilitiesText(provider) {
        const caps = provider?.capabilities || [];
        if (caps.length === 0) return "";
        const labels = root.store && typeof root.store.pluginCapabilityLabels === "function"
            ? root.store.pluginCapabilityLabels(caps) : caps;
        return labels.join(" · ");
    }
    function providerConsentText(provider) {
        if (!provider) return "";
        const name = provider.name || provider.id;
        const license = provider.license || qsTr("licencia del proveedor");
        const hasService = provider.service != null || provider.manifest?.service != null
            || provider.entry?.service != null;
        if (hasService) {
            return qsTr("Acepto descargar y ejecutar el servicio externo de %1 (%2). Ciacco verifica su SHA-256, lo instala aparte del núcleo MIT y lo supervisa en este equipo. No se usa el conector oficial.")
                .arg(name).arg(license);
        }
        return qsTr("Acepto descargar y verificar %1 (%2) desde el catálogo. Se instala aparte del núcleo MIT.")
            .arg(name).arg(license);
    }
    function providerError(provider) {
        return root.providerInfo(provider)?.service?.error || "";
    }
    function streamingInstallAllowed() {
        return root.settings.internetEnabled !== false
            && root.settings.pluginCatalogueOnline !== false;
    }
    function streamingSummary() {
        const names = (root.streamingProviders || [])
            .filter(p => root.providerConnected(p))
            .map(p => p.name || p.id);
        return names.length ? names.join(", ") : qsTr("Solo biblioteca local");
    }
    function selectStreaming(id) {
        if (root.selectedStreamingId === id) return;
        root.selectedStreamingId = id;
        root.streamingConsentId = "";
    }
    function toggleStreamingConsent(id) {
        root.streamingConsentId = root.streamingConsentId === id ? "" : id;
    }
    function connectStreamingProvider(provider) {
        if (!provider || !root.store) return;
        if (typeof root.store.connectStreamingProvider === "function") {
            root.store.connectStreamingProvider(provider);
            return;
        }
        if (root.providerInstalled(provider)) {
            if (typeof root.store.connectPlugin === "function") root.store.connectPlugin(provider.id);
            else if (typeof root.store.setPluginEnabled === "function")
                root.store.setPluginEnabled(provider.id, true);
        } else if (provider.entry && typeof root.store.installMarketplacePlugin === "function") {
            if (typeof root.store.installCatalogueAndConnect === "function")
                root.store.installCatalogueAndConnect(provider.entry);
            else
                root.store.installMarketplacePlugin(provider.entry);
        } else if (typeof root.store.installBundledPlugin === "function") {
            root.store.installBundledPlugin(provider.id);
        }
    }
    function requestStreamingCatalog() {
        if (!root.store || root.browsing || root.reviewing || root.exploring) return;
        if (!root.streamingInstallAllowed()) return;
        if ((root.store.marketplacePlugins || []).length > 0) return;
        if (typeof root.store.openPluginCatalog !== "function") return;
        Qt.callLater(function () {
            if (root.step === 6 && !root.browsing && !root.exploring && !root.reviewing)
                root.store.openPluginCatalog();
        });
    }
    function goStep(target) {
        if (target === step) return;
        browsing = false;
        warning = "";
        reviewingRadio = false;
        page.forceActiveFocus(Qt.OtherFocusReason);
        page.cancelFlick();
        step = target;
        page.contentY = 0;
        if (target === 6) root.requestStreamingCatalog();
        if (motion) reveal.restart();
    }
    function start(shortcut) {
        guidedReview = false;
        shortRoute = shortcut;
        goStep(shortcut ? 2 : 1);
    }
    function editFromSummary(target) {
        editingFromSummary = true;
        goStep(target);
    }
    function openCatalog() {
        if (!hasCatalog || browsing) return;
        catalogOrigin = Window.window?.activeFocusItem || null;
        browsing = true;
    }
    function closeCatalog() {
        const target = catalogOrigin;
        browsing = false;
        catalogOrigin = null;
        (target && target.visible ? target : workshop.item || page).forceActiveFocus(Qt.OtherFocusReason);
    }
    function openMarker(index) {
        if (index < 0 || index > map.last) return;
        if (index === map.last) { reviewJourney(); return; }
        if (index === 0) {
            if (exploring) exitWorkshop();
            guidedReview = false;
            goStep(0);
            return;
        }
        if (guided && workshop.item) workshop.item.jump(index);
        else { firstMarker = index; rehearse("guide"); }
    }
    function rehearse(key) {
        workshopOrigin = Window.window?.activeFocusItem || page;
        workshopPage = key;
    }
    function reviewJourney() {
        exitWorkshop();
        guidedReview = true;
        editingFromSummary = false;
        shortRoute = false;
        goStep(lastStep);
    }
    // Only the explicit "Usar" buttons cross this boundary. No demo panel
    // receives Store, a path, current song, credentials or a device list.
    function pickPreference(key, value) {
        if (key === "theme" && themes.some(t => t[0] === value)
            || key === "bloomStyle" && styles.some(s => s[0] === value)
            || key === "bloomIntensity" && intensities.some(level => level[0] === value)
            || key === "replayGainMode" && ["off", "track", "album"].includes(value)
            || key === "gaplessPlayback" && typeof value === "boolean") return save(key, value);
        if (key !== "crossfadeSeconds" || !Number.isInteger(value) || value < 0 || value > 10) return false;
        const ok = store.setCrossfade(value);
        warning = ok ? "" : qsTr("No se guardó el fundido. Vuelve a intentarlo.");
        return ok;
    }
    function exitWorkshop() {
        if (workshop.item) workshop.item.remember();
        workshopPage = "";
        (workshopOrigin || page).forceActiveFocus(Qt.OtherFocusReason);
        workshopOrigin = null;
    }
    function next() {
        if (home && !shortRoute) { openMarker(map.route[0]); return; }
        if (reviewing) { if (!review) reviewPlan(); return; }
        if (editingFromSummary) {
            editingFromSummary = false;
            goStep(lastStep);
        } else if (summary || shortRoute) {
            store.completeOnboarding();
        } else goStep(step + 1);
    }
    function back() {
        if (reviewing) {
            review = null;
            proposal = "";
            goStep(returnStep);
        } else if (editingFromSummary) {
            editingFromSummary = false;
            goStep(lastStep);
        } else if (shortRoute) {
            shortRoute = false;
            goStep(0);
        } else if (summary && guidedReview) openMarker(workshopMemory.marker || map.route[map.route.length - 1]);
        else if (step > 0) goStep(step - 1);
    }
    function openPlan() {
        returnStep = step;
        review = null;
        proposal = "";
        goStep(-1);
    }
    function fieldLabel(key) {
        switch (key) {
        case "theme": return qsTr("Tema");
        case "bloomStyle": return qsTr("Fondo");
        case "bloomIntensity": return qsTr("Intensidad");
        case "followAlbumCoverColor": return qsTr("Seguir la carátula");
        case "reducedMotion": return qsTr("Movimiento reducido");
        case "liteMode": return qsTr("Modo Lite");
        default: return "";
        }
    }
    function describe(key, value) {
        if (typeof value === "boolean") return value ? qsTr("Sí") : qsTr("No");
        return label(key === "theme" ? themes : key === "bloomStyle" ? styles : intensities, value);
    }
    function reviewPlan() {
        const result = Plan.review(proposal, settings);
        switch (result.error) {
        case "size": warning = qsTr("El plan supera los 1024 caracteres."); return;
        case "empty": warning = qsTr("Añade al menos una preferencia."); return;
        case "version": warning = qsTr("El plan necesita la clave «version» con el número 1."); return;
        case "field": warning = qsTr("El plan incluye un ajuste no permitido. No se cambió nada."); return;
        case "repeat": warning = qsTr("Hay claves duplicadas en el plan."); return;
        case "value": warning = qsTr("Revisa el valor de «%1».").arg(fieldLabel(result.key)); return;
        case "format": warning = qsTr("Pega solo el JSON, como en el ejemplo."); return;
        }
        warning = "";
        review = result;
    }
    function applyPlan() {
        if (!reviewing || !review?.changed) return;
        const nextSettings = Plan.merge(proposal, review.rows, settings);
        if (!nextSettings) {
            review = null;
            warning = qsTr("Cambió la configuración. Revisa de nuevo el plan.");
            return;
        }
        if (!store.saveSettings(nextSettings)) {
            warning = qsTr("No se pudo guardar el plan. Vuelve a intentarlo.");
            return;
        }
        review = null;
        proposal = "";
        applied = true;
        shortRoute = false;
        goStep(lastStep);
    }

    // Main stays mounted underneath this view. Do not let Tab, wheel or clicks
    // operate playback controls behind it. Native dialogs own their own focus.
    function inside(node, container) {
        for (let i = node; i; i = i.parent) if (i === container) return true;
        return false;
    }
    function traverse(event, forward) {
        const first = Window.window?.activeFocusItem || root;
        const start = first.nextItemInFocusChain(forward);
        let item = start;
        while (item && item !== first && !inside(item, root)) {
            item = item.nextItemInFocusChain(forward);
            if (item === start) break;
        }
        if (item && inside(item, root))
            item.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason);
        if (event) event.accepted = true;
    }
    // Controls consume Tab before a parent Keys handler can see it. A shortcut
    // limited to this layer keeps the dialog and native file picker independent.
    Shortcut {
        sequence: "Tab"
        enabled: root.visible && root.inside(root.Window.window?.activeFocusItem, root)
        onActivated: root.traverse(null, true)
    }
    Shortcut {
        sequence: "Shift+Tab"
        enabled: root.visible && root.inside(root.Window.window?.activeFocusItem, root)
        onActivated: root.traverse(null, false)
    }
    Keys.onTabPressed: event => traverse(event, true)
    Keys.onBacktabPressed: event => traverse(event, false)
    Keys.onPressed: event => {
        if (event.modifiers !== Qt.NoModifier) return;
        if (event.key === Qt.Key_Escape) {
            if (browsing) closeCatalog();
            else if (guided) workshop.item?.retreat();
            else if (exploring) exitWorkshop();
            else if (reviewing || !home) back();
            else store.finishOnboarding();
            event.accepted = true;
        } else if (!reviewing && !exploring && !event.isAutoRepeat) {
            if (event.key === Qt.Key_Right && !summary && !shortRoute) {
                next(); event.accepted = true;
            } else if (event.key === Qt.Key_Left) {
                back(); event.accepted = true;
            }
        }
    }
    Connections {
        target: root.Window.window
        function onActiveFocusItemChanged() {
            const item = root.Window.window?.activeFocusItem;
            if (!item || !root.inside(item, page.contentItem)) return;
            const y = item.mapToItem(page, 0, 0).y;
            if (y < 4) page.contentY = Math.max(0, page.contentY + y - 4);
            else if (y + item.height > page.height - 4)
                page.contentY = Math.min(Math.max(0, page.contentHeight - page.height), page.contentY + y + item.height - page.height + 4);
        }
    }
    Component.onCompleted: page.forceActiveFocus(Qt.OtherFocusReason)
    onMotionChanged: if (!motion && reveal) { reveal.stop(); lesson.opacity = 1; lesson.y = 0; }

    RadialWash {
        anchors.fill: parent
        visible: !root.strong
        tintA: Qt.alpha(root.violet, Theme.dark ? .11 : .09)
        tintB: Qt.alpha(Theme.dark ? "#474fff" : "#38ade7", Theme.dark ? .13 : .11)
        tintC: Qt.alpha(Theme.dark ? "#bf658c" : "#f6cdaa", Theme.dark ? .06 : .18)
        spotA: [.7, .4, .33, .65]
        spotB: [.85, .61, .24, .41]
        spotC: [.52, .72, .43, .46]
    }
    Item {
        id: wholeSurface
        anchors.fill: parent
        clip: true
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: event => event.accepted = true
    }

    component Copy: Text {
        width: parent.width
        font.family: Theme.font
        font.pixelSize: root.compact ? 14 : 15
        color: root.quiet
        lineHeight: 1.26
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }
    component Title: Copy {
        font.family: Theme.display
        font.pixelSize: root.compact ? 31 : 38
        font.weight: 630
        font.letterSpacing: -.83
        color: Theme.text
        lineHeight: 1.06
    }
    component Hint: Copy {
        font.pixelSize: 13
    }

    component Route: GestureButton {
        id: route
        property string glyph: ""
        property bool primary: false
        property bool compact: false
        property bool outlined: false
        property color ink: primary ? Theme.bg : hovered || outlined ? Theme.text : root.quiet
        focusPolicy: Qt.StrongFocus
        padding: 0
        horizontalPadding: primary || outlined ? (compact ? 10 : 17) : 7
        implicitWidth: words.implicitWidth + horizontalPadding * 2
        implicitHeight: compact ? 33 : 44
        opacity: enabled ? 1 : .55
        textCue: false
        Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
        Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        contentItem: Item {
            Row {
                id: words
                anchors.centerIn: parent
                spacing: 8
                AppIcon {
                    visible: !!route.glyph
                    anchors.verticalCenter: parent.verticalCenter
                    name: route.glyph
                    width: route.compact ? 15 : 18
                    height: width
                    color: route.ink
                    gesture: route.gesture
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: route.text
                    font.family: Theme.font
                    font.pixelSize: route.compact ? 13 : 14
                    font.weight: route.primary ? 620 : 530
                    color: route.ink
                }
            }
        }
        background: Rectangle {
            radius: route.compact ? 8 : 12
            color: route.primary ? (route.hovered ? root.violet : Theme.text)
                                 : route.down ? Theme.active : route.hovered ? Theme.hover : "transparent"
            border.color: route.visualFocus ? Theme.focusRing : route.outlined ? Theme.glassBorderStrong : "transparent"
            border.width: route.visualFocus ? 2 : 1
            Behavior on color { ColorAnimation { duration: root.motion ? 130 : 0 } }
            Rectangle {
                visible: route.visualFocus && route.primary
                anchors.fill: parent
                anchors.margins: 3
                color: "transparent"
                radius: parent.radius - 2
                border.color: Theme.bg
                border.width: 2
            }
        }
    }

    component StreamingCard: GestureButton {
        id: streamingCard
        required property var provider
        required property bool selected
        property real cardWidth: 360
        readonly property bool offline: provider === null || provider === undefined
        readonly property bool connected: offline ? false : root.providerConnected(provider)
        readonly property string titleText: offline ? qsTr("Sin conexión") : (provider.name || provider.id)
        readonly property string subtitleText: offline
            ? qsTr("Música local y radio")
            : root.providerSubtitle(provider)
        objectName: offline ? "onboardingStreamingOffline" : "onboardingStreamingCard-" + provider.id
        width: cardWidth
        height: 70
        padding: 0
        textCue: false
        focusPolicy: Qt.StrongFocus
        Accessible.role: Accessible.RadioButton
        Accessible.name: titleText
        Accessible.description: subtitleText
        Accessible.checkable: true
        Accessible.checked: selected
        onClicked: offline ? root.selectStreaming("__offline__") : root.selectStreaming(provider.id)
        Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
        Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
        Keys.onSpacePressed: event => {
            if (!event.isAutoRepeat) click();
            event.accepted = true;
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: 14
            color: streamingCard.hovered ? Theme.hover : (streamingCard.selected ? Theme.glassCard : Theme.glassInput)
            border.width: streamingCard.selected || streamingCard.visualFocus ? 2 : 1
            border.color: streamingCard.visualFocus ? Theme.focusRing
                : streamingCard.selected ? root.violet : Theme.glassBorder
            Behavior on color { ColorAnimation { duration: root.motion ? 120 : 0 } }
        }
        contentItem: Item {
            Row {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 10

                Item {
                    id: providerDisc
                    width: 40
                    height: 40
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property string markSource: streamingCard.offline ? "" : root.providerMark(streamingCard.provider)
                    readonly property color accent: streamingCard.offline
                        ? Theme.textSecondary : root.providerAccent(streamingCard.provider)

                    Image {
                        id: providerMarkImage
                        anchors.fill: parent
                        source: providerDisc.markSource
                        sourceSize.width: 80
                        sourceSize.height: 80
                        fillMode: Image.PreserveAspectFit
                        visible: !streamingCard.offline && providerDisc.markSource.length > 0 && status === Image.Ready
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 20
                        visible: streamingCard.offline || providerMarkImage.status !== Image.Ready
                        color: streamingCard.offline
                            ? Theme.hover : Qt.rgba(providerDisc.accent.r, providerDisc.accent.g, providerDisc.accent.b, 0.20)
                        border.width: 1
                        border.color: streamingCard.offline
                            ? Theme.glassBorder : Qt.rgba(providerDisc.accent.r, providerDisc.accent.g, providerDisc.accent.b, 0.55)

                        Text {
                            visible: !streamingCard.offline
                            anchors.centerIn: parent
                            text: root.providerMonogram(streamingCard.provider)
                            color: providerDisc.accent
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: 700
                        }
                        AppIcon {
                            visible: streamingCard.offline
                            anchors.centerIn: parent
                            width: 18
                            height: 18
                            name: "wifi"
                            color: Theme.textSecondary
                        }
                    }
                }

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(40, parent.width - 122)
                    spacing: 2

                    Text {
                        width: parent.width
                        text: streamingCard.titleText
                        textFormat: Text.PlainText
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 14
                        font.weight: 650
                        elide: Text.ElideRight
                    }
                    Text {
                        width: parent.width
                        text: streamingCard.subtitleText
                        textFormat: Text.PlainText
                        color: streamingCard.connected ? Theme.success : Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 52
                    horizontalAlignment: Text.AlignRight
                    text: streamingCard.offline ? qsTr("Elegir")
                        : streamingCard.connected ? qsTr("Conectada") : qsTr("Conectar")
                    color: streamingCard.connected ? Theme.success : Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 10
                    font.weight: 600
                    elide: Text.ElideRight
                }
            }
        }
    }

    component SwitchRow: GestureButton {
        id: toggle
        required property string key
        property string detail: ""
        property bool selected: root.settings[key] === true
        width: parent.width
        padding: 0
        implicitHeight: Math.max(38, toggleLabel.implicitHeight + 12)
        textCue: false
        focusPolicy: Qt.StrongFocus
        Accessible.role: Accessible.CheckBox
        Accessible.name: text
        Accessible.description: detail
        Accessible.checkable: true
        Accessible.checked: selected
        Accessible.onToggleAction: if (enabled) click()
        objectName: "onboardingSetting-" + key
        onClicked: {
            if (key === "loudness") {
                const eq = Object.assign({}, root.settings.equalizer, { loudness: !selected });
                root.warning = root.store.saveEqualizer(eq) ? "" : qsTr("No se pudo guardar el ajuste.");
            } else root.save(key, !selected);
        }
        Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
        Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: 9
            color: toggle.hovered ? Theme.hover : "transparent"
            border.width: toggle.visualFocus ? 2 : 0
            border.color: Theme.focusRing
        }
        contentItem: Item {
            Column {
                id: toggleLabel
                anchors.verticalCenter: parent.verticalCenter
                x: 5
                width: parent.width - 60
                spacing: 2
                Copy { text: toggle.text; font.pixelSize: 14; font.weight: 550; color: Theme.text }
                Hint { text: toggle.detail; visible: !!text; font.pixelSize: 12 }
            }
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: parent.right
                anchors.rightMargin: 5
                width: 36
                height: 21
                radius: 11
                color: toggle.selected ? root.violet : Theme.active
                border.color: toggle.selected ? "transparent" : root.quiet
                Rectangle {
                    property real slide: toggle.selected ? 1 : 0
                    width: 13 + 3 * toggle.gesture.press
                    height: 13
                    radius: 7
                    x: 4 + slide * (parent.width - 8 - width)
                    y: 4
                    color: toggle.selected ? Theme.bg : root.quiet
                    Behavior on slide { NumberAnimation { duration: root.motion ? 185 : 0; easing.type: Easing.OutCubic } }
                }
            }
        }
    }

    component Options: Flow {
        id: options
        required property var items
        required property string key
        width: parent.width
        spacing: 6
        Repeater {
            model: options.items
            Route {
                required property var modelData
                objectName: "onboardingChoice-" + options.key + "-" + modelData[0]
                compact: true
                outlined: true
                primary: root.settings[options.key] === modelData[0]
                text: modelData[1]
                enabled: options.key !== "localSyncPlan" || (root.align.supported === true
                         && (modelData[0] !== "medium" || root.align.mediumSupported === true))
                Accessible.role: Accessible.RadioButton
                Accessible.checkable: true
                Accessible.checked: primary
                onClicked: root.save(options.key, modelData[0])
            }
        }
    }

    Item {
        id: header
        visible: !root.browsing && (!root.exploring || root.guided)
        x: root.gutter
        y: Math.max(44, Theme.titlebarHeight) + (root.compact ? 3 : 13)
        width: root.width - 2 * x
        height: 43
        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: -2
            Accessible.role: Accessible.StaticText
            Accessible.name: "Ciacco"
            BrandMark {
                objectName: "onboardingC"
                size: 30
                sceneInk: root.brandPalette
                scale: root.home && !root.exploring && firstScore.playing ? 1 + firstScore.beat * .045 : 1
                anchors.verticalCenter: parent.verticalCenter
                Component.onCompleted: Qt.callLater(syncMotion)
            }
            Text {
                objectName: "onboardingName"
                text: "iacco"
                color: Theme.text
                font.family: "Segoe UI"
                font.weight: 800
                font.pixelSize: 21
                font.letterSpacing: -.63
                Accessible.ignored: true
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        Row {
            anchors.centerIn: parent
            visible: root.guided
            spacing: 10
            OnboardingDemoArt {
                id: playingArt
                objectName: "onboardingMotif"
                width: 30; height: width
                motion: root.motion
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                text: "La luz aprende a cantar  ·  Lía Nácar"
                color: root.quiet
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: 520
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        Row {
            anchors.centerIn: parent
            visible: !root.home && !root.guided
            spacing: 12
            Row {
                visible: !root.reviewing && !root.shortRoute && !root.guidedReview
                anchors.verticalCenter: parent.verticalCenter
                spacing: 5
                Repeater {
                    model: root.lastStep
                    Rectangle {
                        required property int index
                        width: index === root.step - 1 ? 27 : 12
                        height: 3
                        radius: 1.5
                        color: index < root.step ? root.violet : Theme.glassBorderStrong
                        Behavior on width { NumberAnimation { duration: root.motion ? 250 : 0; easing.type: Easing.OutCubic } }
                    }
                }
            }
            Text {
                text: root.reviewing ? qsTr("Plan de un agente") : root.shortRoute ? qsTr("Inicio rápido")
                    : root.guidedReview ? root.chapters[root.step]
                    : qsTr("%1 de %2  ·  %3").arg(root.step).arg(root.lastStep).arg(root.chapters[root.step])
                color: root.quiet
                font.family: Theme.font
                font.weight: 500
                font.pixelSize: 13
            }
        }
        Route {
            id: chapterJump
            objectName: "onboardingChapters"
            anchors.right: skipRoute.visible ? skipRoute.left : parent.right
            anchors.rightMargin: skipRoute.visible ? 8 : 0
            anchors.verticalCenter: parent.verticalCenter
            visible: !root.reviewing && !root.browsing && (!root.exploring || root.guided)
            compact: true
            text: qsTr("Capítulos")
            glyph: "chevron-down"
            Accessible.name: qsTr("Ir a un capítulo de la guía")
            onClicked: chapterMenu.open()
            Menu {
                id: chapterMenu
                y: chapterJump.height + 4
                Instantiator {
                    model: [0, 1, 2, 7, 10, 14, 15, map.last]
                    onObjectAdded: (index, object) => chapterMenu.insertItem(index, object)
                    onObjectRemoved: (index, object) => chapterMenu.removeItem(object)
                    delegate: MenuItem {
                        required property int modelData
                        objectName: "onboardingChapter-" + modelData
                        text: map.score[modelData].name
                        checkable: true
                        checked: root.marker === modelData
                        onTriggered: root.openMarker(modelData)
                    }
                }
            }
        }
        Route {
            id: skipRoute
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            objectName: "onboardingSkip"
            visible: root.guided || !root.home && !root.summary && !root.reviewing
            compact: true
            text: root.guided ? qsTr("Saltar guía") : qsTr("Salir de la guía")
            glyph: "close"
            onClicked: root.store.finishOnboarding()
        }
    }

    Guided.OnboardingMap {
        id: map
        visible: root.guided && !root.browsing
        z: 2
        x: header.x
        y: header.y + header.height + 5
        width: header.width
        motion: root.motion
        current: root.marker
        accent: root.chapterInk
    }
    Item {
        id: stage
        visible: !root.browsing && !root.exploring
        x: header.x
        y: (map.visible ? map.y + map.height : header.y + header.height) + (root.compact ? 8 : 12)
        width: header.width
        height: (root.home ? root.height - (root.compact ? 23 : 42) : footer.y - 12) - y
        readonly property real gap: root.compact ? 29 : 56
        readonly property bool wide: root.step === 6 && !root.reviewing && !root.summary && !root.home
        Flickable {
            id: page
            objectName: "onboardingPage"
            width: stage.wide ? stage.width
                : Math.floor((stage.width - stage.gap) * (root.home ? .47 : .48))
            height: parent.height
            contentWidth: width
            contentHeight: Math.max(height, lesson.height + 16)
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            WheelFlow { view: page }
            Loader {
                id: lesson
                x: 3
                width: page.width - (stage.wide ? 12 : 16)
                y: 0
                transform: Translate { y: Math.max(8, Math.round((page.height - lesson.height) / 2)) }
                sourceComponent: root.reviewing ? assistant : root.home ? welcome
                    : root.step === 1 ? colors : root.step === 2 ? library : root.step === 3 ? audio
                    : root.step === 4 ? lyrics : root.step === 5 ? alignment
                    : root.step === 6 ? sources : finished
            }
            ParallelAnimation {
                id: reveal
                NumberAnimation { target: lesson; property: "opacity"; from: .45; to: 1; duration: 210; easing.type: Easing.OutCubic }
                NumberAnimation { target: lesson; property: "y"; from: 8; to: 0; duration: 310; easing.type: Easing.OutCubic }
            }
        }

        Item {
            visible: !stage.wide
            anchors.left: page.right
            anchors.leftMargin: stage.gap
            anchors.right: parent.right
            height: parent.height
            OnboardingScene {
                id: firstScore
                anchors.fill: parent
                fieldHost: wholeSurface
                visible: !root.summary && !root.reviewing && !stage.wide
                chapter: root.step
                settings: root.settings
                strong: root.strong
                tracks: root.store.trackCount ?? 0
                albums: root.store.albumCount ?? 0
                artists: root.store.artistCount ?? 0
            }
            Loader {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                sourceComponent: root.summary ? summaryList : root.reviewing ? differences : null
            }
        }
    }

    Item {
        id: footer
        visible: !root.home && !root.browsing && !root.exploring
        x: header.x
        width: header.width
        y: root.height - height - (root.compact ? 18 : 32)
        height: 50
        Route {
            id: previous
            objectName: "onboardingBack"
            anchors.verticalCenter: parent.verticalCenter
            glyph: "arrow-left"
            text: root.editingFromSummary ? qsTr("Resumen") : root.reviewing ? qsTr("Cancelar") : qsTr("Atrás")
            onClicked: root.back()
        }
        Hint {
            objectName: "onboardingMessage"
            anchors.left: previous.right
            anchors.right: forward.left
            anchors.margins: 18
            anchors.verticalCenter: parent.verticalCenter
            horizontalAlignment: Text.AlignHCenter
            text: root.warning || (root.reviewing
                ? root.review?.changed ? qsTr("Solo se aplicarán los cambios de la derecha.") : qsTr("No se ha cambiado nada.")
                : root.summary ? qsTr("Puedes volver a esta guía desde Ajustes.")
                : qsTr("Los cambios se guardan al elegirlos."))
            color: root.warning ? Theme.danger : root.quiet
        }
        Route {
            id: forward
            objectName: "onboardingNext"
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            glyph: root.reviewing ? "search"
                : root.summary || root.shortRoute ? "check" : "chevron-right"
            primary: true
            enabled: !root.reviewing || !root.review
            text: root.reviewing ? qsTr("Revisar plan")
                : root.editingFromSummary ? qsTr("Volver al resumen")
                : root.summary || root.shortRoute ? qsTr("Entrar a Ciacco") : qsTr("Continuar")
            onClicked: root.next()
        }
    }

    Component {
        id: welcome
        Column {
            spacing: root.compact ? 16 : 22
            Column {
                width: parent.width
                spacing: -5
                Title {
                    text: qsTr("¿A qué suena")
                    font.pixelSize: Math.min(68, Math.floor(width / 6.45))
                    font.letterSpacing: -1.8
                    font.weight: 610
                }
                Title {
                    text: qsTr("el violeta?")
                    font.family: Theme.editorial
                    font.pixelSize: Math.min(78, Math.floor(width / 5.75))
                    font.weight: 400
                    font.italic: true
                    color: root.violet
                    font.letterSpacing: -2
                }
            }
            Copy {
                width: Math.min(parent.width, 435)
                text: qsTr("En Ciacco, el bajo mueve la luz y la voz enciende la letra, palabra por palabra.")
                font.pixelSize: root.compact ? 16 : 18
                lineHeight: 1.32
            }
            Flow {
                width: parent.width
                spacing: root.compact ? 8 : 10
                Route {
                    objectName: "onboardingListen"
                    primary: true
                    glyph: "play"
                    text: qsTr("Empezar a escuchar")
                    onClicked: root.store.completeOnboarding()
                }
                Route {
                    objectName: "onboardingExplore"
                    outlined: true
                    glyph: "chevron-right"
                    text: qsTr("Ver la guía")
                    onClicked: root.openMarker(map.route[0])
                }
            }
        }
    }

    Component {
        id: colors
        Column {
            spacing: root.compact ? 9 : 12
            Title { text: qsTr("Dale forma al sonido.") }
            Route {
                objectName: "onboardingLooks"
                compact: true
                glyph: "palette"
                text: qsTr("Comparar temas y fondos")
                outlined: true
                onClicked: root.rehearse("looks")
            }
            Copy {
                text: root.settings.reducedMotion || root.settings.liteMode
                    ? qsTr("Tu fondo está en reposo. Puedes explorar la letra dando un toque por palabra.")
                    : qsTr("Prueba un estilo y pulsa el disco. Al escuchar tu música, el fondo reaccionará al ritmo.")
            }
            Options { key: "bloomStyle"; items: root.styles }
            Options { key: "bloomIntensity"; items: root.intensities }
            Options { key: "theme"; items: root.themes }
            Row {
                spacing: root.compact ? 4 : 8
                Repeater {
                    model: root.accents
                    GestureButton {
                        id: swatch
                        required property var modelData
                        objectName: "onboardingAccent-" + modelData[0]
                        readonly property bool current: !root.settings.followAlbumCoverColor
                            && String(root.settings.accentColor).toLowerCase() === modelData[0]
                        width: 30
                        height: 30
                        padding: 0
                        textCue: false
                        focusPolicy: Qt.StrongFocus
                        Accessible.name: qsTr("Color fijo: %1").arg(modelData[1])
                        Accessible.role: Accessible.RadioButton
                        Accessible.checkable: true
                        Accessible.checked: current
                        onClicked: root.chooseAccent(modelData[0])
                        Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
                        Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        background: Rectangle {
                            radius: 15
                            color: "transparent"
                            border.color: Theme.focusRing
                            border.width: swatch.visualFocus ? 2 : swatch.current ? 1 : 0
                        }
                        contentItem: Item {
                            Rectangle {
                                anchors.centerIn: parent
                                width: 22 + swatch.gesture.approach * 3 - swatch.gesture.press * 2
                                height: width
                                radius: width / 2
                                border.color: Theme.glassBorderStrong
                                color: swatch.modelData[0]
                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 13; height: width
                                    visible: swatch.current
                                    color: Theme.readableInk(parent.color)
                                    name: "check"
                                }
                            }
                        }
                    }
                }
            }
            Column {
                width: parent.width
                SwitchRow { key: "followAlbumCoverColor"; text: qsTr("Seguir el color de la carátula") }
                SwitchRow { key: "reducedMotion"; text: qsTr("Reducir movimiento") }
                SwitchRow { key: "liteMode"; text: qsTr("Modo Lite, sin efectos intensos") }
            }
        }
    }

    Component {
        id: library
        Column {
            spacing: root.compact ? 10 : 14
            Title { text: qsTr("Tu música, en su sitio.") }
            Copy {
                text: qsTr("Elige la carpeta que ya usas. Ciacco leerá las etiquetas y las portadas sin mover ni copiar tus canciones.")
            }
            Flow {
                width: parent.width
                spacing: 6
                Route {
                    objectName: "onboardingFolder"
                    text: root.folders.length ? qsTr("Añadir otra carpeta") : qsTr("Elegir carpeta")
                    glyph: "folder"
                    outlined: true
                    enabled: !root.store.scanning
                    onClicked: root.store.requestMusicFolder()
                }
                Route {
                    objectName: "onboardingRetry"
                    visible: root.store.canRetryScan === true
                    text: qsTr("Reintentar")
                    glyph: "refresh"
                    enabled: !root.store.scanning
                    onClicked: root.store.scanLibrary(false)
                }
            }
            JobProgress {
                store: root.store
                width: parent.width
                job: store.scanning ? store.scanJob : null
                fallbackLabel: qsTr("Buscando música")
            }
            Hint {
                text: root.store.folderFeedback || ""
                visible: !!text && !root.store.scanning
                color: root.store.folderError ? Theme.danger : root.quiet
            }
            Column {
                width: parent.width
                SwitchRow {
                    key: "downloadArtistInformation"
                    text: qsTr("Consultar artistas en línea")
                    detail: qsTr("Busca fotos y biografías por nombre.")
                }
                SwitchRow {
                    key: "downloadLyricsOnline"
                    text: qsTr("Buscar letras en línea")
                    detail: qsTr("Consulta el título y el artista cuando falta la letra.")
                }
                SwitchRow {
                    key: "saveLyricsToLrc"
                    text: qsTr("Guardar la letra junto a la canción")
                    detail: qsTr("Permite crear un archivo .lrc en la misma carpeta.")
                }
            }
            Hint {
                visible: !root.folders.length
                text: qsTr("¿Todavía sin música? Puedes añadirla luego en Ajustes → Biblioteca y Letras.")
            }
            Repeater {
                model: root.folders
                Row {
                    required property var modelData
                    width: parent.width
                    spacing: 6
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - removeFolder.width - 6
                        text: modelData.path || ""
                        font.family: Theme.font
                        font.pixelSize: 13
                        textFormat: Text.PlainText
                        elide: Text.ElideMiddle
                        color: Theme.text
                    }
                    IconButton {
                        id: removeFolder
                        icon: "close"
                        tooltip: qsTr("Quitar de la biblioteca, sin borrar tus archivos")
                        enabled: !root.store.scanning
                        onClicked: root.store.removeFolder(parent.modelData)
                    }
                }
            }
        }
    }

    Component {
        id: audio
        Column {
            spacing: root.compact ? 13 : 18
            Title { text: qsTr("Entre dos canciones.") }
            Route {
                objectName: "onboardingAudio"
                compact: true
                glyph: "eq"
                text: qsTr("Probar la ruta de audio")
                outlined: true
                onClicked: root.rehearse("audio")
            }
            Copy { text: qsTr("Para un disco en vivo, deja que una pista siga a la otra sin pausa. Para una lista, prueba a superponer los finales y los comienzos.") }
            Column {
                width: parent.width
                SwitchRow {
                    key: "gaplessPlayback"
                    text: qsTr("Sin pausas")
                    detail: qsTr("Une pistas consecutivas del mismo álbum.")
                }
                SwitchRow {
                    key: "loudness"
                    text: qsTr("Compensación de volumen")
                    detail: qsTr("Refuerza graves y agudos cuando escuchas bajo.")
                    selected: root.settings.equalizer?.loudness !== false
                }
            }
            ValueSlider {
                objectName: "onboardingCrossfade"
                width: parent.width
                minimum: 0
                maximum: 10
                stepSize: 1
                value: root.settings.crossfadeSeconds || 0
                label: qsTr("Fundido entre pistas")
                valueText: value ? qsTr("%1 s").arg(value) : qsTr("Sin fundido")
                onMoved: seconds => root.store.setCrossfade(seconds)
            }
            Hint { text: qsTr("En Ajustes → Audio también puedes ajustar las diez bandas del ecualizador y probar perfiles AutoEQ.") }
        }
    }

    Component {
        id: lyrics
        Column {
            spacing: root.compact ? 13 : 18
            Title { text: qsTr("Sigue la voz.") }
            Route {
                objectName: "onboardingWords"
                compact: true
                glyph: "lyrics"
                text: qsTr("Comparar línea, palabra y estimación")
                outlined: true
                onClicked: root.rehearse("words")
            }
            Copy { text: qsTr("Abre la carátula que está sonando y ve a Letra. Prueba aquí: pulsa un verso o mueve el indicador para volver a esa palabra.") }
            Column {
                width: parent.width
                SwitchRow {
                    key: "downloadLyricsOnline"
                    text: qsTr("Buscar letras en línea")
                    detail: qsTr("Ciacco también lee las que vienen en el audio o en un .lrc.")
                }
                SwitchRow {
                    key: "saveLyricsToLrc"
                    text: qsTr("Guardar junto al audio")
                    detail: qsTr("Permite escribir un .lrc cuando la carpeta lo admita.")
                }
                SwitchRow {
                    key: "karaokeHeuristic"
                    text: qsTr("Estimar tiempos por palabra")
                    detail: qsTr("Si solo hay tiempos por línea, la posición de cada palabra será aproximada.")
                }
            }
            Hint { text: qsTr("Esta muestra tiene tiempos por palabra. No reproduce audio ni consulta servicios.") }
        }
    }

    Component {
        id: alignment
        Column {
            spacing: root.compact ? 13 : 18
            Title { text: qsTr("Si la voz se adelanta…") }
            Route {
                objectName: "onboardingModels"
                compact: true
                glyph: "sparkle"
                text: qsTr("Comparar motores y probar Studio")
                outlined: true
                onClicked: root.rehearse("models")
            }
            Copy { text: qsTr("En el Asistente de letras, abre Studio para elegir una palabra, mover su marca y guardar la corrección. Si prefieres, prueba un motor local.") }
            Options { key: "localSyncPlan"; items: root.engines }
            Copy {
                text: root.engines.find(engine => engine[0] === root.planName)?.[2] || ""
                color: Theme.text
            }
            Hint {
                text: !root.align.supported ? qsTr("El motor local no está disponible en este equipo.")
                    : root.align.ready ? qsTr("Motor disponible. Podrás usarlo desde Letras e IA.")
                    : qsTr("Elegir un motor no lo descarga. Puedes prepararlo después en Letras e IA.")
            }
            Hint {
                visible: root.align.supported && !root.align.mediumSupported
                text: qsTr("El modelo Studio no está disponible en esta GPU. El editor manual sí funciona.")
            }
            SwitchRow {
                key: "localLyricsRepair"
                text: qsTr("Reparar los tiempos al alinear")
                detail: qsTr("Corrige desfases y huecos en el texto sincronizado.")
            }
        }
    }

    Component {
        id: sources
        Column {
            id: streamingStep
            width: parent.width
            spacing: root.compact ? 9 : 12
            objectName: "onboardingStreamingStep"

            readonly property bool focusOffline: root.streamingFocusId === "__offline__"
            readonly property var focusProvider: focusOffline ? null : root.activeStreamingProvider
            readonly property int columns: width >= 760 ? 2 : 1
            readonly property real streamingCardWidth: Math.max(230,
                Math.floor((width - (columns - 1) * 10) / columns))

            Row {
                width: parent.width
                spacing: 10

                Column {
                    width: Math.max(180, parent.width - streamingRoutes.width - 10)
                    spacing: 2

                    Title {
                        text: qsTr("Servicios de streaming")
                        font.pixelSize: root.compact ? 29 : 35
                    }
                    Copy {
                        width: parent.width
                        text: qsTr("Conecta tus cuentas o catálogos comunitarios y escúchalos con el motor de audio de Ciacco. También puedes seguir solo con tu música local.")
                        font.pixelSize: 13
                        lineHeight: 1.24
                    }
                }

                Row {
                    id: streamingRoutes
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6

                    Route {
                        objectName: "onboardingConnections"
                        compact: true
                        outlined: true
                        glyph: "discord"
                        text: qsTr("Conexiones")
                        onClicked: root.rehearse("links")
                    }
                    Route {
                        objectName: "onboardingCatalog"
                        visible: root.hasCatalog
                        compact: true
                        outlined: true
                        glyph: "grid"
                        text: qsTr("Catálogo")
                        onClicked: root.openCatalog()
                    }
                }
            }

            // Selected provider summary, similar to a streaming account hero.
            Row {
                width: parent.width
                spacing: 12

                Item {
                    id: selectedDisc
                    width: 46
                    height: 46
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property string markSource: streamingStep.focusOffline ? "" : root.providerMark(streamingStep.focusProvider)
                    readonly property color accent: streamingStep.focusOffline
                        ? Theme.textSecondary
                        : root.providerAccent(streamingStep.focusProvider)

                    Image {
                        id: selectedMarkImage
                        anchors.fill: parent
                        source: selectedDisc.markSource
                        sourceSize.width: 92
                        sourceSize.height: 92
                        fillMode: Image.PreserveAspectFit
                        visible: !streamingStep.focusOffline && selectedDisc.markSource.length > 0 && status === Image.Ready
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 23
                        visible: streamingStep.focusOffline || selectedMarkImage.status !== Image.Ready
                        color: streamingStep.focusOffline
                            ? Theme.hover : Qt.rgba(selectedDisc.accent.r, selectedDisc.accent.g, selectedDisc.accent.b, 0.20)
                        border.width: 1
                        border.color: streamingStep.focusOffline
                            ? Theme.glassBorder : Qt.rgba(selectedDisc.accent.r, selectedDisc.accent.g, selectedDisc.accent.b, 0.55)

                        Text {
                            visible: !streamingStep.focusOffline && !!streamingStep.focusProvider
                            anchors.centerIn: parent
                            text: root.providerMonogram(streamingStep.focusProvider)
                            color: selectedDisc.accent
                            font.family: Theme.font
                            font.pixelSize: 15
                            font.weight: 700
                        }
                        AppIcon {
                            visible: streamingStep.focusOffline
                            anchors.centerIn: parent
                            width: 20
                            height: 20
                            name: "wifi"
                            color: Theme.textSecondary
                        }
                    }
                }

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(120, parent.width - 150)
                    spacing: 1

                    Text {
                        width: parent.width
                        text: streamingStep.focusOffline
                            ? qsTr("Sin conexión")
                            : (streamingStep.focusProvider?.name || qsTr("Sin proveedores"))
                        textFormat: Text.PlainText
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 19
                        font.weight: 700
                        elide: Text.ElideRight
                    }
                    Text {
                        width: parent.width
                        text: streamingStep.focusOffline
                            ? qsTr("Solo biblioteca local y radio incluida")
                            : streamingStep.focusProvider
                                ? root.providerSubtitle(streamingStep.focusProvider)
                                : qsTr("El catálogo aún no ha devuelto proveedores")
                        textFormat: Text.PlainText
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !streamingStep.focusOffline && !!streamingStep.focusProvider
                    width: 74
                    horizontalAlignment: Text.AlignRight
                    text: streamingStep.focusProvider && root.providerUpdateAvailable(streamingStep.focusProvider)
                        ? (root.providerConnected(streamingStep.focusProvider)
                           ? qsTr("Actualizar") : qsTr("Actualizar y conectar"))
                        : streamingStep.focusProvider && root.providerConnected(streamingStep.focusProvider)
                            ? qsTr("Conectada") : qsTr("Lista para conectar")
                    color: streamingStep.focusProvider && root.providerUpdateAvailable(streamingStep.focusProvider)
                        ? Theme.warning
                        : streamingStep.focusProvider && root.providerConnected(streamingStep.focusProvider)
                            ? Theme.success : Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                    font.weight: 600
                    wrapMode: Text.WordWrap
                }
            }

            // Provider grid built from the live catalogue, bundled manifests and
            // installed plugins. New streaming providers appear here without UI edits.
            Flow {
                id: streamingGrid
                width: parent.width
                spacing: 10

                Repeater {
                    model: root.streamingProviders
                    StreamingCard {
                        required property var modelData
                        provider: modelData
                        selected: !streamingStep.focusOffline
                            && streamingStep.focusProvider
                            && modelData.id === streamingStep.focusProvider.id
                        cardWidth: streamingStep.streamingCardWidth
                    }
                }
                StreamingCard {
                    provider: null
                    selected: streamingStep.focusOffline
                    cardWidth: streamingStep.streamingCardWidth
                }
            }

            Rectangle {
                width: parent.width
                height: streamingDetail.implicitHeight + 24
                radius: 14
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder

                Column {
                    id: streamingDetail
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 13
                    spacing: 8

                    Column {
                        visible: streamingStep.focusOffline
                        width: parent.width
                        spacing: 4

                        Text {
                            text: qsTr("Tu biblioteca funciona sin conexión")
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 14
                            font.weight: 600
                        }
                        Text {
                            width: parent.width
                            text: qsTr("No necesitas cuenta para escuchar tus archivos locales. Cuando quieras, vuelve a Plugins para conectar un proveedor de streaming.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }

                    Column {
                        visible: !streamingStep.focusOffline && !!streamingStep.focusProvider
                        width: parent.width
                        spacing: 7

                        Text {
                            visible: text.length > 0
                            width: parent.width
                            text: root.providerSummary(streamingStep.focusProvider)
                            textFormat: Text.PlainText
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            visible: streamingStep.focusProvider?.id === "yt-music"
                            width: parent.width
                            text: qsTr("Conector comunitario para YT Music. No es una integración oficial.")
                            textFormat: Text.PlainText
                            color: Theme.warning
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: root.providerMeta(streamingStep.focusProvider)
                            textFormat: Text.PlainText
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            visible: text.length > 0
                            width: parent.width
                            text: root.providerCapabilitiesText(streamingStep.focusProvider)
                            textFormat: Text.PlainText
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            objectName: "onboardingStreamingError-" + root.streamingFocusId
                            visible: text.length > 0
                            width: parent.width
                            text: root.providerError(streamingStep.focusProvider)
                            textFormat: Text.PlainText
                            color: Theme.warning
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }

                        GestureButton {
                            id: consentButton
                            visible: root.providerNeedsConsent(streamingStep.focusProvider)
                            objectName: "onboardingStreamingConsent-" + root.streamingFocusId
                            width: parent.width
                            height: consentCopy.implicitHeight + 12
                            padding: 0
                            textCue: false
                            focusPolicy: Qt.StrongFocus
                            Accessible.role: Accessible.CheckBox
                            Accessible.name: qsTr("Aceptar la descarga y ejecución del servicio externo")
                            Accessible.checkable: true
                            Accessible.checked: root.streamingConsentId === root.streamingFocusId
                            onClicked: root.toggleStreamingConsent(root.streamingFocusId)
                            Keys.onSpacePressed: event => {
                                if (!event.isAutoRepeat) click();
                                event.accepted = true;
                            }
                            Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
                            Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            background: Rectangle {
                                radius: 9
                                color: consentButton.hovered ? Theme.hover : "transparent"
                                border.width: consentButton.visualFocus ? 2 : 0
                                border.color: Theme.focusRing
                            }
                            contentItem: Row {
                                spacing: 9
                                Rectangle {
                                    width: 18
                                    height: 18
                                    radius: 4
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: root.streamingConsentId === root.streamingFocusId
                                        ? root.violet : "transparent"
                                    border.width: 1
                                    border.color: root.streamingConsentId === root.streamingFocusId
                                        ? root.violet : root.quiet
                                    AppIcon {
                                        anchors.centerIn: parent
                                        width: 12
                                        height: 12
                                        visible: root.streamingConsentId === root.streamingFocusId
                                        name: "check"
                                        color: Theme.bg
                                    }
                                }
                                Text {
                                    id: consentCopy
                                    width: consentButton.width - 27
                                    text: root.providerConsentText(streamingStep.focusProvider)
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    lineHeight: 1.2
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }

                        Hint {
                            visible: !root.providerInstalled(streamingStep.focusProvider)
                                && !root.streamingInstallAllowed()
                            text: qsTr("El catálogo en línea está desactivado o no hay conexión. Actívalo en Ajustes → Integraciones para instalar este proveedor.")
                        }

                        Row {
                            spacing: 8

                            Route {
                                objectName: "onboardingStreamingAction-" + root.streamingFocusId
                                visible: !!streamingStep.focusProvider
                                    && (!root.providerConnected(streamingStep.focusProvider)
                                        || root.providerUpdateAvailable(streamingStep.focusProvider))
                                enabled: !root.providerBusy(streamingStep.focusProvider)
                                    && (root.providerInstalled(streamingStep.focusProvider)
                                        || root.streamingInstallAllowed())
                                    && (!root.providerNeedsConsent(streamingStep.focusProvider)
                                        || root.streamingConsentId === root.streamingFocusId)
                                primary: true
                                compact: true
                                glyph: root.providerUpdateAvailable(streamingStep.focusProvider) ? "refresh"
                                    : root.providerInstalled(streamingStep.focusProvider) ? "play" : "download"
                                text: root.providerActionLabel(streamingStep.focusProvider)
                                onClicked: root.connectStreamingProvider(streamingStep.focusProvider)
                            }

                            Route {
                                objectName: "onboardingStreamingStop-" + root.streamingFocusId
                                visible: !!streamingStep.focusProvider
                                    && root.providerConnected(streamingStep.focusProvider)
                                enabled: !root.providerBusy(streamingStep.focusProvider)
                                compact: true
                                outlined: true
                                glyph: "pause"
                                text: qsTr("Detener")
                                onClicked: root.store.disconnectPlugin(streamingStep.focusProvider.id)
                            }
                        }

                        Hint {
                            visible: !!streamingStep.focusProvider
                                && root.providerConnected(streamingStep.focusProvider)
                                && !root.providerUpdateAvailable(streamingStep.focusProvider)
                            text: qsTr("Proveedor conectado. Ya puedes explorarlo desde Inicio o continuar con el resumen.")
                        }

                        PluginAccountPanel {
                            width: parent.width
                            store: root.store
                            pluginId: streamingStep.focusProvider ? streamingStep.focusProvider.id : ""
                            compact: true
                        }

                        Hint {
                            visible: !!streamingStep.focusProvider
                                && root.providerUpdateAvailable(streamingStep.focusProvider)
                            text: qsTr("Al confirmar se descargará la versión %1, se verificará su SHA-256 y se reiniciará el servicio. Se conservan la configuración y la sesión.")
                                .arg(streamingStep.focusProvider?.version || "")
                        }
                    }
                }
            }

            Hint {
                text: qsTr("Cada proveedor se instala y ejecuta solo cuando lo confirmas. Consultar el catálogo no descarga ni inicia nada.")
            }
        }
    }

    Component {
        id: finished
        Column {
            spacing: root.compact ? 14 : 20
            Title { text: root.applied ? qsTr("Plan aplicado.") : root.guidedReview ? qsTr("Ahora, tu música.") : qsTr("Todo listo para sonar.") }
            Copy {
                text: root.store.scanning ? qsTr("Ciacco sigue leyendo tus carpetas. Puedes entrar sin esperar a que termine.")
                    : root.store.trackCount > 0
                    ? qsTr("Elige una canción y abre su carátula. Allí encontrarás la letra, la cola y el perfil del artista.")
                    : root.guidedReview ? qsTr("La canción de ejemplo no se guardó. Elige tu carpeta o pulsa una fila para ajustar lo que acabas de probar.")
                    : qsTr("Aún no hay canciones. Entra para elegir una carpeta o repasa tus preferencias aquí.")
            }
            Hint {
                visible: root.applied
                text: qsTr("Solo se guardaron las preferencias visuales que aprobaste. El plan no concede al agente acceso a Ciacco.")
            }
            Route {
                objectName: "onboardingPickAfterReview"
                visible: (root.applied || root.guidedReview) && !root.store.trackCount && !root.store.scanning
                text: qsTr("Elegir mi música")
                glyph: "folder"
                primary: true
                onClicked: root.editFromSummary(2)
            }
            Route {
                objectName: "onboardingAgent"
                compact: true
                glyph: "sparkle"
                text: qsTr("Revisar un plan de agente")
                onClicked: root.openPlan()
            }
        }
    }
    Component {
        id: summaryList
        Column {
            spacing: 3
            Repeater {
                model: root.summaryRows
                GestureButton {
                    id: edit
                    required property var modelData
                    width: parent.width
                    height: root.compact ? 58 : 68
                    objectName: "onboardingEdit-" + modelData.key
                    Accessible.name: qsTr("Editar %1").arg(root.chapters[modelData.step])
                    Accessible.description: modelData.value
                    focusPolicy: Qt.StrongFocus
                    textCue: false
                    padding: 0
                    onClicked: root.editFromSummary(modelData.step)
                    Keys.onReturnPressed: event => { if (!event.isAutoRepeat) click(); }
                    Keys.onEnterPressed: event => { if (!event.isAutoRepeat) click(); }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    background: Rectangle {
                        radius: 12
                        color: edit.hovered ? Theme.hover : "transparent"
                        border.color: Theme.focusRing
                        border.width: edit.visualFocus ? 2 : 0
                    }
                    contentItem: Item {
                        AppIcon {
                            x: 12
                            anchors.verticalCenter: parent.verticalCenter
                            color: root.violet
                            name: edit.modelData.icon
                            gesture: edit.gesture
                        }
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 48
                            width: parent.width - 88
                            spacing: 2
                            Copy {
                                color: Theme.text
                                font.weight: 600
                                text: root.chapters[edit.modelData.step]
                            }
                            Hint {
                                text: edit.modelData.value
                                maximumLineCount: 1
                                elide: Text.ElideRight
                            }
                        }
                        AppIcon {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.right: parent.right
                            anchors.rightMargin: 8
                            name: "chevron-right"
                            color: root.quiet
                            width: 17; height: width
                        }
                    }
                }
            }
        }
    }

    Component {
        id: assistant
        Column {
            spacing: root.compact ? 13 : 18
            Title { text: qsTr("Tú das el visto bueno.") }
            Copy {
                text: qsTr("Copia la petición y pásasela a tu agente. Pega aquí su respuesta para comparar las preferencias antes de aplicarlas.")
            }
            TextEdit {
                id: request
                visible: false
                textFormat: TextEdit.PlainText
                readOnly: true
                text: qsTr("Propón un plan visual para Ciacco según mis preferencias. Devuelve solo un objeto JSON de hasta 1024 caracteres, con «version»:1 y uno o más campos opcionales: theme (dark, light, system), bloomStyle (bokeh, lava, rorschach), bloomIntensity (subtle, intense, off), followAlbumCoverColor (true o false), reducedMotion (solo true) y liteMode (solo true). No incluyas texto adicional, rutas, cuentas ni credenciales. Ejemplo: ") + Plan.example
            }
            Flow {
                width: parent.width
                spacing: 7
                Route {
                    objectName: "onboardingCopy"
                    property bool copied: false
                    glyph: copied ? "check" : "sparkle"
                    text: copied ? qsTr("Petición copiada") : qsTr("Copiar petición")
                    compact: true
                    outlined: true
                    onClicked: { request.selectAll(); request.copy(); request.deselect(); copied = true; }
                }
                Route {
                    objectName: "onboardingExample"
                    glyph: "edit"
                    text: qsTr("Usar ejemplo")
                    compact: true
                    enabled: !editor.length
                    onClicked: editor.text = Plan.example
                }
                Route {
                    objectName: "onboardingClear"
                    text: qsTr("Borrar")
                    visible: editor.length > 0
                    compact: true
                    onClicked: editor.clear()
                }
            }
            ScrollView {
                width: parent.width
                height: root.compact ? 123 : 167
                clip: true
                ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                contentWidth: availableWidth
                background: Rectangle {
                    radius: 10
                    color: Theme.glassInput
                    border.width: editor.activeFocus ? 2 : 1
                    border.color: editor.activeFocus ? root.violet : root.quiet
                }
                TextArea {
                    id: editor
                    objectName: "onboardingPlanInput"
                    Accessible.name: qsTr("Propuesta del agente en JSON")
                    textFormat: TextEdit.PlainText
                    placeholderText: qsTr("Pega el JSON o usa el ejemplo")
                    placeholderTextColor: root.quiet
                    wrapMode: TextEdit.Wrap
                    color: Theme.text
                    selectionColor: root.violet
                    selectedTextColor: Theme.bg
                    font.family: Theme.mono
                    font.pixelSize: 14
                    padding: 13
                    background: null
                    selectByMouse: true
                    Keys.onTabPressed: event => root.traverse(event, true)
                    Keys.onBacktabPressed: event => root.traverse(event, false)
                    onTextChanged: {
                        root.review = null;
                        root.warning = "";
                        if (length > Plan.limit) {
                            clear();
                            root.warning = qsTr("El plan supera los 1024 caracteres.");
                            return;
                        }
                        root.proposal = text;
                    }
                }
            }
            Hint { text: qsTr("Solo preferencias visuales. No pegues contraseñas, enlaces ni ubicaciones de archivos.") }
        }
    }

    Component {
        id: differences
        Column {
            spacing: root.compact ? 12 : 18
            Title { text: root.review ? qsTr("Antes y después") : qsTr("¿Qué puede proponer?"); font.pixelSize: 25 }
            Copy {
                visible: !root.review
                text: qsTr("Un tema, la relación con la carátula y la forma e intensidad de la sinestesia. También puede sugerir el modo Lite o reducir el movimiento.")
            }
            Hint {
                visible: !root.review
                text: qsTr("La revisión ocurre en este equipo. No abre conexiones, no instala complementos ni da control del reproductor.")
            }
            Repeater {
                model: root.review?.rows || []
                Row {
                    required property var modelData
                    width: parent.width
                    spacing: 6
                    Copy {
                        width: parent.width * .44
                        text: root.fieldLabel(parent.modelData.key)
                        color: Theme.text
                        font.weight: 560
                    }
                    Copy {
                        width: parent.width * .55 - 6
                        text: root.describe(parent.modelData.key, parent.modelData.before)
                            + (parent.modelData.before === parent.modelData.after ? qsTr("  ·  Igual")
                            : "  →  " + root.describe(parent.modelData.key, parent.modelData.after))
                        color: parent.modelData.before === parent.modelData.after ? root.quiet : root.violet
                    }
                }
            }
            Hint {
                visible: !!root.review && !root.review.changed
                text: qsTr("El plan coincide con tus ajustes actuales.")
            }
            Hint {
                visible: !!root.review && (root.review.rows.some(row => row.key === "liteMode" || row.key === "reducedMotion")
                        || root.settings.reducedMotion || root.settings.liteMode)
                text: qsTr("Con movimiento reducido o modo Lite, el fondo se mantiene quieto.")
            }
            // Deliberately separate from Review so a double click cannot consent.
            Route {
                objectName: "onboardingApply"
                visible: !!root.review
                enabled: root.review?.changed === true
                text: qsTr("Aplicar plan")
                glyph: "check"
                primary: true
                onClicked: root.applyPlan()
            }
        }
    }
    Loader {
        id: workshop
        anchors.fill: parent
        active: root.exploring
        visible: !root.browsing
        enabled: !root.browsing
        sourceComponent: Component {
            Guided.OnboardingWorkshop {
                compact: root.compact
                strong: root.strong
                gutter: root.gutter
                startPage: root.workshopPage
                score: map.score
                firstMarker: root.firstMarker
                topInset: map.y + map.height + 4
                route: map.route
                chapterInk: root.chapterInk
                memory: root.workshopMemory
                fieldHost: wholeSurface
                preferences: ({
                    theme: root.settings.theme || "system",
                    bloomStyle: root.settings.bloomStyle || "bokeh",
                    bloomIntensity: root.settings.bloomIntensity || "subtle",
                    reducedMotion: !!root.settings.reducedMotion,
                    liteMode: !!root.settings.liteMode,
                    replayGainMode: root.settings.replayGainMode || "off",
                    gaplessPlayback: !!root.settings.gaplessPlayback,
                    crossfadeSeconds: root.settings.crossfadeSeconds || 0
                })
                folders: root.folders.length
                scanning: root.store.scanning
                stationState: root.stations ? (root.stations.enabled ? "enabled" : "disabled")
                    : root.radioBundled ? "bundled" : "absent"
                modelKey: root.planName
                phrase: firstScore.sample.lines[2]
                canAlign: root.align.supported === true
                canUseStudio: root.align.mediumSupported === true
                onModelPicked: key => {
                    if (root.align.supported && root.engines.some(engine => engine[0] === key)
                        && (key !== "medium" || root.align.mediumSupported)) root.save("localSyncPlan", key);
                }
                saveWarning: root.warning
                hasCatalog: root.hasCatalog
                onCatalogRequested: root.openCatalog()
                onFolderRequested: root.store.requestMusicFolder()
                onPreferencePicked: (key, value) => root.pickPreference(key, value)
                onReviewRequested: root.reviewJourney()
                onCoverRequested: root.openMarker(0)
                onDismissed: root.exitWorkshop()
            }
        }
    }
    // Optional legacy source browser. It stays dormant outside Sources. The
    // plan never visits it or requests a refresh of a user's registries.
    Loader {
        id: browser
        anchors.fill: parent
        active: root.browsing && root.hasCatalog
        z: 3
        onLoaded: item.forceActiveFocus(Qt.OtherFocusReason)
        visible: root.browsing
        sourceComponent: root.sourceBrowser
    }
}
