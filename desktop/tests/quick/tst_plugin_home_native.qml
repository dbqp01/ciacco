pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    id: root
    width: 1040
    height: 760

    Store { id: app }
    HomeView { id: home; anchors.fill: parent; store: app; visible: !app.searchOpen }
    SearchView { id: search; anchors.fill: parent; store: app; visible: app.searchOpen }

    TestCase {
        name: "PluginHomeNative"
        when: windowShown && app.isReady

        function capture(name) {
            if (!captureDir) return;
            wait(230);
            verify(shell.captureWindow(root.Window.window, captureDir + "/" + name + ".png"));
        }

        function install(expanded) {
            const path = fixture.createHomePluginFixture(expanded);
            verify(path.length > 0);
            verify(app.installPluginPath(path));
            tryCompare(app, "pluginInstalling", false, 10000);
            verify(!!app.pluginById("fixture-home"));
        }

        function test_explicit_opt_in_native_navigation_and_permissions_update() {
            install(false);
            compare(app.pluginById("fixture-home").enabled, false);
            compare(app.pluginHomeSourceId, "");
            verify(findChild(home, "homeEmpty").visible);
            verify(app.setPluginEnabled("fixture-home", true));
            tryCompare(app, "pluginHomeSourceId", "fixture-home");
            tryVerify(() => app.pluginHomeFeed.shelves.length === 1, 10000);
            const items = app.pluginHomeFeed.shelves[0].items;
            compare(items.length, 4);
            compare(items[0].name, "Fixture Artist");
            compare(items[3].title, "Fixture Track");
            tryVerify(() => !!findChild(home, "pluginHomeItem0-0"));
            verify(!findChild(home, "pluginHomeItem0-3").enabled);
            verify(!findChild(home, "homeSearchSources").visible);
            capture("home-native-shelves");
            mouseClick(findChild(home, "pluginHomeItem0-0"));
            tryCompare(app, "searchOpen", true);
            tryCompare(app, "pluginDetailLoading", false);
            compare(app.pluginDetail.description, "Biography");
            verify(findChild(search, "pluginDetail").visible);
            capture("home-native-detail");
            app.openPluginAlbum("fixture-home", "record", "Fixture Album");
            tryCompare(app, "pluginDetailLoading", false);
            compare(app.pluginDetail.tracks[0].title, "Fixture Track");
            app.closePluginDetail();
            compare(app.pluginDetail.kind, "artist");
            app.closePluginDetail();
            tryCompare(app, "searchOpen", false);
            app.openPluginHomeDetail("fixture-home", items[2]);
            tryCompare(app, "pluginDetailLoading", false);
            verify(app.pluginDetail.incomplete);
            app.closePluginDetail();

            install(true);
            compare(app.pluginById("fixture-home").enabled, false);
            tryCompare(app, "pluginHomeSourceId", "");
            tryVerify(() => app.pluginHomeFeed.shelves.length === 0);
            verify(findChild(home, "homeEmpty").visible);
            verify(app.setPluginEnabled("fixture-home", true));
            tryVerify(() => !!findChild(home, "pluginHomeItem0-3"), 10000);
            verify(findChild(home, "pluginHomeItem0-3").enabled);
            root.width = 960;
            root.height = 620;
            home.windowWidth = 960;
            tryVerify(() => findChild(home, "homeSearchSources")?.visible === true);
            const lookup = findChild(home, "homeSearchSources");
            compare(lookup.text, "Buscar en Fixture Home");
            const local = findChild(home, "homeAddLocalFolder");
            verify(lookup.primary && !local.primary && local.visible);
            waitForPolish(home);
            verify(lookup.x + lookup.width <= local.x);
            mouseClick(lookup);
            tryCompare(app, "searchOpen", true);
            tryCompare(app, "pluginSearchPluginId", "fixture-home");
            tryCompare(app, "searchExplicitSource", true);
            verify(app.searchSources.some(source => source.id === "fixture-home"));
            app.closeSearch();
            tryCompare(app, "searchOpen", false);
            capture("home-native-expanded");
            verify(app.addFolder(musicFolder));
            tryCompare(app, "trackCount", 1, 10000);
            verify(findChild(home, "homeSearchSources").visible,
                   "Adding local music must not hide the online entry point");
            verify(!findChild(home, "homeAddLocalFolder").visible);
            verify(app.setPluginEnabled("fixture-home", false));
            tryVerify(() => app.pluginHomeFeed.shelves.length === 0);
            verify(!findChild(home, "homeSearchSources").visible);
        }
    }
}
