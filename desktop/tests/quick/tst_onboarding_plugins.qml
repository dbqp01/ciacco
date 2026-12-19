import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 1280
    height: 800

    QtObject {
        id: fixture
        property var settings: ({
            theme: "dark",
            accentColor: "#ededed",
            pluginRegistries: ["https://example.test/registry.json"],
            localSyncPlan: "lite"
        })
        property var localAlignStatus: ({ supported: true, ready: true, mediumSupported: false })
        property bool localAlignBusy: false
        property bool localAlignPreparing: false
        property var tracks: []
        property var albums: []
        property var folders: []
        property bool scanning: false
        property bool canRetryScan: false
        property string folderFeedback: ""
        property string folderError: ""
        property bool pluginInstalling: false
        property string pluginInstallingId: ""
        property int fetchCalls: 0
        property int openCalls: 0
        property string action: ""
        property bool marketplaceLoading: false
        property string marketplaceError: ""
        property var bundledPlugins: [{
            id: "bundled-demo",
            name: "Bundled Demo",
            version: "1.0.0",
            description: "Radio incluida de prueba",
            capabilities: ["search", "stream"],
            allowedDomains: ["radio.example.test"],
            sessionOnly: false
        }]
        property var marketplacePlugins: [{
            id: "registry-demo",
            name: "Registry Demo",
            version: "0.4.0",
            description: "Fuente publicada en el repositorio",
            author: "Comunidad",
            capabilities: ["home", "search", "stream"],
            allowedDomains: ["music.example.test"],
            downloadUrl: "https://example.test/registry-demo.zip",
            sha256: "a".repeat(64)
        }]
        property var plugins: []
        property var streamingCatalog: []
        property var pluginAuth: ({})
        property var pluginAuthBusy: ({})
        property int authChecks: 0
        readonly property var streamingSources: []

        function setSetting(key, value) {
            const next = Object.assign({}, settings);
            next[key] = value;
            settings = next;
            return true;
        }
        function completeOnboarding() { action = "listen"; }
        function applyTheme() {}
        function fileUrl(id) { return "file:///" + id; }
        function saveEqualizer() {}
        function setCrossfade() {}
        function requestMusicFolder() { action = "folders"; }
        function removeFolder() {}
        function scanLibrary() {}
        function installBundledPlugin(id) { action = "install-bundled:" + id; return true; }
        function installMarketplacePlugin(entry) { action = "install-entry:" + entry.id; return true; }
        function installCatalogueAndConnect(entry) { action = "install-and-connect:" + entry.id; return true; }
        function hasPinnedCataloguePackage(entry) { return /^[a-f0-9]{64}$/i.test(entry.sha256); }
        function catalogueRequiresService(manifest) { return manifest.runtime === "http" && manifest.allowLocalhost === true; }
        function pluginById(id) {
            for (let i = 0; i < plugins.length; ++i) {
                if (plugins[i]?.manifest?.id === id) return plugins[i];
            }
            return null;
        }
        function pluginServiceConnected(info) {
            if (!info || info.enabled !== true) return false;
            if (info.manifest?.service == null) return true;
            return info.service?.installed === true && info.service?.state === "running";
        }
        function pluginStateLabel(info) {
            if (!info) return qsTr("Sin instalar");
            if (info.manifest?.service == null) return info.enabled ? qsTr("Activa") : qsTr("Desactivada");
            if (info.service?.state === "running" && info.enabled) return qsTr("Conectada");
            if (info.service?.state === "failed") return qsTr("Error");
            return info.service?.installed ? qsTr("Detenida") : qsTr("Sin instalar");
        }
        function connectPlugin(id) { action = "connect-plugin:" + id; return true; }
        function disconnectPlugin(id) { action = "disconnect-plugin:" + id; return true; }
        function connectStreamingProvider(provider) {
            const info = pluginById(provider.id);
            const outdated = !!(info && provider.entry
                && info.manifest?.version !== provider.entry.version);
            if (info && !outdated) return connectPlugin(provider.id);
            if (provider.entry) return installCatalogueAndConnect(provider.entry);
            action = "connect-provider:" + provider.id;
            return true;
        }
        function pluginAuthFor(id) { return pluginAuth[id] || null; }
        function checkPluginAuth(id, force) {
            authChecks += 1;
            return true;
        }
        function beginPluginAuth(id) {
            action = "begin-auth:" + id;
            return true;
        }
        function refreshPluginAuth(id) {
            action = "refresh-auth:" + id;
            return true;
        }
        function logoutPluginAuth(id) {
            action = "logout-auth:" + id;
            return true;
        }
        function setPluginEnabled(id, enabled) {
            action = "toggle:" + id + ":" + enabled;
            return true;
        }
        function fetchMarketplace() { fetchCalls += 1; }
        function openPluginCatalog() {
            if (settings.pluginCatalogueOnline !== false) openCalls += 1;
        }
        function setPluginCatalogueOnline(enabled, discover) {
            setSetting("pluginCatalogueOnline", enabled);
            if (enabled && discover) openPluginCatalog();
        }
        function addPluginRegistry(url) {
            action = "add-registry:" + url;
            const next = Object.assign({}, settings);
            next.pluginRegistries = (settings.pluginRegistries || []).concat([url]);
            settings = next;
            return true;
        }
        function removePluginRegistry(url) {
            action = "remove-registry:" + url;
            const next = Object.assign({}, settings);
            next.pluginRegistries = (settings.pluginRegistries || []).filter(item => item !== url);
            settings = next;
        }
        function pluginCapabilityLabels(caps) {
            return (caps || []).map(cap => ({ home: "Inicio", search: "Buscar", stream: "Streaming" }[cap] || cap));
        }
    }

    OnboardingView {
        id: tour
        store: fixture
        width: parent.width
        height: parent.height
    }

    TestCase {
        name: "OnboardingPlugins"
        when: windowShown

        function test_welcome_offers_listening_before_configuration_data() {
            return [{tag: "compact", w: 960, h: 620}, {tag: "standard", w: 1280, h: 800}];
        }

        function test_welcome_offers_listening_before_configuration(data) {
            tour.width = data.w;
            tour.height = data.h;
            try {
                tryCompare(tour, "step", 0);
                const listen = findChild(tour, "onboardingListen");
                const guide = findChild(tour, "onboardingExplore");
                verify(listen && listen.visible && guide && guide.visible);
                compare(listen.text, "Empezar a escuchar");
                compare(guide.text, "Ver la guía");
                verify(listen.primary && !guide.primary);
                verify(!findChild(tour, "onboardingSkip").visible);
                waitForPolish(tour);
                waitForRendering(listen, 500);
                const page = findChild(tour, "onboardingPage");
                for (const action of [listen, guide]) {
                    const p = action.mapToItem(page, 0, 0);
                    verify(p.x >= 0 && p.x + action.width <= page.width);
                    verify(p.y >= 0 && p.y + action.height <= page.height);
                }
                mouseClick(listen);
                compare(fixture.action, "listen");
                compare(tour.step, 0);
            } finally {
                tour.width = Qt.binding(() => tour.parent.width);
                tour.height = Qt.binding(() => tour.parent.height);
            }
        }

        function openPlugins() {
            tour.goStep(6);
            tryVerify(() => tour.hasCatalog);
            tour.openCatalog();
            tryVerify(() => tour.browsing);
            waitForPolish(tour);
        }

        function init() {
            Theme.motion = false;
            tour.closeCatalog();
            tour.goStep(0);
            tour.selectedStreamingId = "";
            tour.streamingConsentId = "";
            fixture.settings = ({
                theme: "dark",
                accentColor: "#ededed",
                pluginRegistries: ["https://example.test/registry.json"],
                localSyncPlan: "lite"
            });
            fixture.plugins = [];
            fixture.streamingCatalog = [];
            fixture.pluginAuth = ({});
            fixture.pluginAuthBusy = ({});
            fixture.authChecks = 0;
            fixture.pluginInstalling = false;
            fixture.pluginInstallingId = "";
            fixture.action = "";
            fixture.fetchCalls = 0;
            fixture.openCalls = 0;
            fixture.marketplaceLoading = false;
            fixture.marketplaceError = "";
            wait(60);
        }

        function test_explicit_open_and_refresh_render_bundled_and_registry_cards() {
            openPlugins();
            verify(findChild(tour, "onboardingPlugins").visible);
            tryCompare(fixture, "openCalls", 1);
            compare(fixture.fetchCalls, 0, "opening does not trigger a forced network refresh");
            const advanced = findChild(tour, "onboardingPluginAdvanced");
            verify(advanced && advanced.visible);
            advanced.clicked();
            const refresh = findChild(tour, "onboardingRefreshRegistries");
            verify(refresh && refresh.visible);
            refresh.clicked();
            compare(fixture.fetchCalls, 1);
            verify(findChild(tour, "onboardingPluginCard-bundled-demo").visible);
            verify(findChild(tour, "onboardingPluginCard-registry-demo").visible);
            verify(withTextHelper("Bundled Demo") !== null);
            verify(withTextHelper("Registry Demo") !== null);

            const bundledAction = findChild(tour, "onboardingPluginAction-bundled-demo");
            verify(bundledAction && bundledAction.visible);
            mouseClick(bundledAction);
            compare(fixture.action, "install-bundled:bundled-demo");

            const registryAction = findChild(tour, "onboardingPluginAction-registry-demo");
            verify(registryAction && !registryAction.enabled);
            const review = findChild(tour, "onboardingPluginConsent-registry-demo");
            verify(review && review.visible);
            review.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => registryAction.enabled);
            registryAction.clicked();
            compare(fixture.action, "install-entry:registry-demo");
        }

        function test_catalog_returns_to_same_guided_example() {
            tour.openMarker(1);
            const workshop = findChild(tour, "onboardingWorkshop");
            tryVerify(() => workshop !== null);
            workshop.jump(14);
            workshop.panel.choice = 2;
            compare(workshop.entry.key, "radio");
            const launcher = findChild(workshop, "workshopOpenCatalog");
            verify(launcher && launcher.visible);
            launcher.forceActiveFocus(Qt.TabFocusReason);
            launcher.clicked();
            tryVerify(() => tour.browsing);
            const done = findChild(tour, "onboardingCatalogClose");
            verify(done && done.visible);
            mouseClick(done);
            tryVerify(() => !tour.browsing);
            compare(workshop.entry.key, "radio");
            compare(workshop.panel.choice, 2);
            tryVerify(() => launcher.activeFocus);
            compare(fixture.fetchCalls, 0);
            tour.exitWorkshop();
        }

        function test_escape_and_offline_leave_bundled_choices_and_do_not_change_settings() {
            const old = fixture.marketplacePlugins;
            try {
                fixture.marketplacePlugins = [];
                fixture.marketplaceError = "Servidor local no disponible";
                const before = Object.assign({}, fixture.settings);
                openPlugins();
                const error = findChild(tour, "onboardingRepositoryError");
                verify(error && error.visible);
                compare(error.text, fixture.marketplaceError);
                verify(findChild(tour, "onboardingPluginAction-bundled-demo").enabled);
                verify(!findChild(tour, "onboardingPluginAction-registry-demo"));
                const close = findChild(tour, "onboardingCatalogClose");
                close.forceActiveFocus(Qt.TabFocusReason);
                keyClick(Qt.Key_Escape);
                tryVerify(() => !tour.browsing);
                compare(tour.step, 6);
                compare(fixture.settings, before);
                compare(fixture.fetchCalls, 0);
            } finally {
                fixture.marketplacePlugins = old;
            }
        }

        function test_session_source_requires_keyboard_confirmation_and_failed_install_stays_available() {
            const original = fixture.marketplacePlugins;
            fixture.marketplacePlugins = [Object.assign({}, original[0], {
                sessionOnly: true,
                allowedDomains: ["localhost"],
                downloadUrl: "http://127.0.0.1:48139/mock-plugin.zip"
            })];
            openPlugins();
            const toggle = findChild(tour, "onboardingPluginConsent-registry-demo");
            const install = findChild(tour, "onboardingPluginAction-registry-demo");
            verify(toggle && toggle.visible && !install.enabled);
            toggle.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => install.enabled);
            mouseClick(install);
            compare(fixture.action, "install-entry:registry-demo");
            // Mock does not resolve an installation. The card must remain uninstalled.
            verify(install.visible && !install.enabled);
            compare(fixture.plugins.length, 0);
            fixture.marketplacePlugins = original;
        }

        function test_installed_plugin_toggle_uses_native_enable() {
            fixture.plugins = [{
                manifest: Object.assign({}, fixture.marketplacePlugins[0], { allowedDomains: ["installed.example.test"], capabilities: ["search"], sessionOnly: true }),
                enabled: false,
                config: {}
            }];
            openPlugins();
            wait(60);
            verify(withTextHelper("Solo accede a installed.example.test"));
            verify(!withTextHelper("Solo accede a music.example.test"));
            const toggle = findChild(tour, "onboardingPluginToggle-registry-demo");
            verify(toggle && toggle.visible);
            mouseClick(toggle);
            compare(fixture.action, "toggle:registry-demo:true");
            fixture.plugins = [Object.assign({}, fixture.plugins[0], { enabled: true })];
            tryVerify(() => toggle.checked);
            mouseClick(toggle);
            compare(fixture.action, "toggle:registry-demo:false");
        }

        function test_repositories_are_added_and_removed_only_by_explicit_controls() {
            openPlugins();
            const advanced = findChild(tour, "onboardingPluginAdvanced");
            verify(advanced && advanced.visible);
            advanced.clicked();
            const url = "http://127.0.0.1:48139/local-registry.json";
            const entry = findChild(tour, "onboardingRegistryField");
            verify(entry);
            entry.edited(url);
            compare(fixture.settings.pluginRegistries.length, 1);
            const add = findChild(tour, "onboardingAddRegistry");
            tryVerify(() => add.enabled);
            add.clicked();
            compare(fixture.action, "add-registry:" + url);
            tryVerify(() => fixture.settings.pluginRegistries.includes(url));
            const remove = findChild(tour, "onboardingRemoveRegistry-" + url);
            verify(remove);
            remove.clicked();
            compare(fixture.action, "remove-registry:" + url);
            tryVerify(() => !fixture.settings.pluginRegistries.includes(url));
        }

        function test_discovery_open_does_not_register_a_repository_and_can_go_offline() {
            fixture.settings = Object.assign({}, fixture.settings, { pluginRegistries: [] });
            compare(fixture.openCalls, 0);
            openPlugins();
            tryCompare(fixture, "openCalls", 1);
            compare(fixture.fetchCalls, 0);
            compare(fixture.settings.pluginRegistries.length, 0);
            verify(findChild(tour, "onboardingPluginCard-registry-demo").visible);
            const advanced = findChild(tour, "onboardingPluginRepos");
            verify(advanced && !advanced.visible);
            const online = findChild(tour, "onboardingPluginCatalogueOnline");
            online.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryCompare(fixture.settings, "pluginCatalogueOnline", false);
            compare(fixture.openCalls, 1);
            tour.closeCatalog();
            openPlugins();
            compare(fixture.openCalls, 1);
            compare(fixture.settings.pluginRegistries.length, 0);
            verify(findChild(tour, "onboardingPluginCard-registry-demo").visible);
            verify(!findChild(tour, "onboardingPluginAction-registry-demo").enabled);
        }

        function streamingProvider(id, name, options) {
            const provider = Object.assign({
                id: id,
                origin: "catalogue",
                name: name,
                version: "0.4.0",
                author: "Comunidad",
                license: "GPL-3.0-or-later",
                description: name + " en Ciacco",
                icon: "music",
                accentColor: "#ff0033",
                capabilities: ["home", "search", "stream"],
                service: { artifacts: [], executable: "bridge.exe", args: [] },
                entry: { id: id, version: "0.4.0", sha256: "b".repeat(64) }
            }, options || {});
            provider.entry = Object.assign({
                id: id,
                version: provider.version,
                sha256: "b".repeat(64)
            }, provider.entry || {});
            return provider;
        }

        function test_streaming_step_is_dynamic_requires_consent_and_offers_offline() {
            const ytm = streamingProvider("ytm-bridge", "YouTube Music");
            const other = streamingProvider("other-service", "Otro servicio", {
                accentColor: "#10b981"
            });
            fixture.streamingCatalog = [ytm, other];
            tour.goStep(6);
            waitForPolish(tour);
            tryVerify(() => findChild(tour, "onboardingStreamingCard-ytm-bridge") !== null);
            verify(findChild(tour, "onboardingStreamingCard-ytm-bridge").visible);
            verify(findChild(tour, "onboardingStreamingCard-other-service").visible);
            verify(findChild(tour, "onboardingStreamingOffline").visible);

            const action = findChild(tour, "onboardingStreamingAction-ytm-bridge");
            const consent = findChild(tour, "onboardingStreamingConsent-ytm-bridge");
            verify(action && consent && consent.visible);
            verify(!action.enabled, "Consent must be explicit before installing a service");
            // The guided step animates before it owns the pointer target.
            // Drive both halves of a real click after the card has rendered.
            verify(waitForRendering(consent));
            mouseMove(consent);
            mousePress(consent);
            tryCompare(consent, "down", true);
            mouseRelease(consent);
            tryVerify(() => action.enabled);
            mousePress(consent);
            tryCompare(consent, "down", true);
            mouseRelease(consent);
            tryVerify(() => !action.enabled);
            consent.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => action.enabled);
            action.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            compare(fixture.action, "install-and-connect:ytm-bridge");

            fixture.plugins = [{
                manifest: Object.assign({}, ytm, { service: ytm.service }),
                enabled: true,
                service: { installed: true, state: "running", running: true, health: "ok" }
            }];
            tryVerify(() => findChild(tour, "onboardingStreamingStop-ytm-bridge")?.visible);
            verify(!findChild(tour, "onboardingStreamingAction-ytm-bridge").visible);
            const stop = findChild(tour, "onboardingStreamingStop-ytm-bridge");
            stop.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            compare(fixture.action, "disconnect-plugin:ytm-bridge");

            // Choosing another provider clears any consent from the previous one.
            tour.selectStreaming("other-service");
            waitForPolish(tour);
            verify(!findChild(tour, "onboardingStreamingAction-other-service").enabled);
            const otherConsent = findChild(tour, "onboardingStreamingConsent-other-service");
            otherConsent.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => findChild(tour, "onboardingStreamingAction-other-service").enabled);

            // A provider published later appears without editing the step.
            fixture.streamingCatalog = [ytm, other,
                streamingProvider("late-provider", "Servicio tardío")];
            tryVerify(() => findChild(tour, "onboardingStreamingCard-late-provider") !== null);

            const offline = findChild(tour, "onboardingStreamingOffline");
            offline.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => findChild(tour, "onboardingStreamingOffline").selected);
            verify(withTextHelper("Tu biblioteca funciona sin conexión") !== null);
        }

        function test_connected_auth_provider_shows_account_panel_and_pending_code() {
            const ytm = streamingProvider("ytm-bridge", "YouTube Music", {
                capabilities: ["home", "search", "stream", "auth"]
            });
            fixture.streamingCatalog = [ytm];
            fixture.plugins = [{
                manifest: Object.assign({}, ytm, { service: ytm.service }),
                enabled: true,
                service: { installed: true, state: "running", running: true, health: "ok" }
            }];
            tour.goStep(6);
            waitForPolish(tour);
            tryVerify(() => !!findChild(tour, "pluginAuthStart-ytm-bridge"), 5000);
            tryVerify(() => fixture.authChecks >= 1);
            const start = findChild(tour, "pluginAuthStart-ytm-bridge");
            verify(start.visible && start.enabled);
            start.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            compare(fixture.action, "begin-auth:ytm-bridge");

            fixture.pluginAuth = ({
                "ytm-bridge": {
                    authenticated: false,
                    state: "pending",
                    userCode: "ABCD-EFGH",
                    verificationUrl: "https://www.google.com/device",
                    error: ""
                }
            });
            tryVerify(() => findChild(tour, "pluginAuthCode-ytm-bridge")?.visible);
            compare(findChild(tour, "pluginAuthCode-ytm-bridge").text, "ABCD-EFGH");
            verify(findChild(tour, "pluginAuthOpen-ytm-bridge").visible);
            verify(!findChild(tour, "pluginAuthStart-ytm-bridge").visible);
            const cancel = findChild(tour, "pluginAuthCancel-ytm-bridge");
            verify(cancel.visible && cancel.enabled);
            cancel.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            compare(fixture.action, "logout-auth:ytm-bridge");

            fixture.pluginAuth = ({
                "ytm-bridge": {
                    authenticated: true,
                    method: "oauth",
                    state: "connected",
                    userCode: "",
                    verificationUrl: "",
                    error: ""
                }
            });
            tryVerify(() => findChild(tour, "pluginAuthLogout-ytm-bridge")?.visible);
            verify(!findChild(tour, "pluginAuthStart-ytm-bridge").visible);
            verify(withTextContaining("Sesión iniciada con Google") !== null);
            const logout = findChild(tour, "pluginAuthLogout-ytm-bridge");
            logout.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            compare(fixture.action, "logout-auth:ytm-bridge");
        }

        function test_installed_streaming_service_shows_error_and_reconnects_without_consent() {
            const ytm = streamingProvider("ytm-bridge", "YouTube Music");
            fixture.streamingCatalog = [ytm];
            fixture.plugins = [{
                manifest: Object.assign({}, ytm, { service: ytm.service }),
                enabled: true,
                service: {
                    installed: true,
                    state: "failed",
                    running: false,
                    error: "El servicio local no responde."
                }
            }];
            tour.goStep(6);
            waitForPolish(tour);
            const error = findChild(tour, "onboardingStreamingError-ytm-bridge");
            verify(error && error.visible);
            compare(error.text, "El servicio local no responde.");
            const action = findChild(tour, "onboardingStreamingAction-ytm-bridge");
            verify(action && action.enabled, "An installed failed service can be retried directly");
            compare(action.text, "Reintentar");
            verify(!findChild(tour, "onboardingStreamingConsent-ytm-bridge").visible);
            action.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            compare(fixture.action, "connect-plugin:ytm-bridge");
        }

        function test_outdated_streaming_provider_requires_update_consent_and_offers_update() {
            const ytm = streamingProvider("ytm-bridge", "YouTube Music");
            fixture.streamingCatalog = [ytm];
            fixture.plugins = [{
                manifest: Object.assign({}, ytm, { version: "0.3.0", service: null }),
                enabled: true,
                service: null
            }];
            tour.goStep(6);
            waitForPolish(tour);

            const action = findChild(tour, "onboardingStreamingAction-ytm-bridge");
            const consent = findChild(tour, "onboardingStreamingConsent-ytm-bridge");
            verify(action && action.visible);
            verify(consent && consent.visible, "Updating a service requires fresh consent");
            compare(action.text, "Actualizar");
            verify(!action.enabled, "Update cannot run before explicit consent");
            verify(findChild(tour, "onboardingStreamingStop-ytm-bridge").visible);
            verify(withTextContaining("Actualización disponible") !== null);

            consent.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => action.enabled);
            action.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Return);
            compare(fixture.action, "install-and-connect:ytm-bridge");

            fixture.plugins = [Object.assign({}, fixture.plugins[0], { enabled: false })];
            tryVerify(() => action.text === "Actualizar y conectar");
            verify(!findChild(tour, "onboardingStreamingStop-ytm-bridge").visible);
        }

        function withTextHelper(label) {
            return visibleItem(item => item.text === label, tour);
        }

        function withTextContaining(part) {
            return visibleItem(item => typeof item.text === "string" && item.text.includes(part), tour);
        }

        function visibleItem(predicate, item = tour) {
            if (!item.visible) return null;
            if (predicate(item)) return item;
            for (const child of item.children) {
                const found = visibleItem(predicate, child);
                if (found) return found;
            }
            return null;
        }
    }
}
