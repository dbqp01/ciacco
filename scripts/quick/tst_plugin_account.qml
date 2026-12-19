import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

Item {
    id: root
    width: 520
    height: 320

    QtObject {
        id: fakeStore
        property var pluginAuthBusy: ({})
        property var auth: ({
            authenticated: false,
            libraryImportAvailable: false,
            method: "guest",
            state: "idle",
            error: "Modo invitado: no hace falta cuenta.",
        })

        function pluginById(pluginId) {
            return {
                manifest: {
                    id: pluginId,
                    name: "Apple Music",
                    capabilities: ["auth", "stream"],
                },
                enabled: true,
                service: { installed: true, state: "running" },
            };
        }

        function pluginServiceConnected(info) {
            return !!info;
        }

        function pluginAuthFor(pluginId) {
            return pluginId === "apple-music" ? auth : ({});
        }

        function checkPluginAuth(pluginId, visible) {
            return pluginId;
        }
    }

    PluginAccountPanel {
        id: panel
        anchors.fill: parent
        store: fakeStore
        pluginId: "apple-music"
    }

    TestCase {
        id: testCase
        name: "PluginAccountState"

        function test_guest_mode_hides_account_actions() {
            compare(panel.guestOnly, true);
            compare(panel.signInLabel, "Modo invitado");
            const start = findChild(panel, "pluginAuthStart-apple-music");
            verify(start !== null);
            compare(start.visible, false);
        }
    }
}
