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
        readonly property var streamingSources: []

        function setSetting(key, value) {
            const next = Object.assign({}, settings);
            next[key] = value;
            settings = next;
            return true;
        }
        function applyTheme() {}
        function fileUrl(id) { return "file:///" + id; }
        function saveEqualizer() {}
        function setCrossfade() {}
        function requestMusicFolder() { action = "folders"; }
        function removeFolder() {}
        function scanLibrary() {}
        function installBundledPlugin(id) { action = "install-bundled:" + id; return true; }
        function installMarketplacePlugin(entry) { action = "install-entry:" + entry.id; return true; }
        function hasPinnedCataloguePackage(entry) { return /^[a-f0-9]{64}$/i.test(entry.sha256); }
        function catalogueRequiresService(manifest) { return manifest.runtime === "http" && manifest.allowLocalhost === true; }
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
            fixture.settings = ({
                theme: "dark",
                accentColor: "#ededed",
                pluginRegistries: ["https://example.test/registry.json"],
                localSyncPlan: "lite"
            });
            fixture.plugins = [];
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

        function withTextHelper(label) {
            return visibleItem(item => item.text === label, tour);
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
