import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 500
    height: 650

    Store { id: player }
    SettingsView {
        id: settings
        anchors.fill: parent
        store: player
    }

    TestCase {
        name: "JamHostNativeLab"
        when: windowShown
        property var lobby

        function activateButton(name) {
            const item = findChild(lobby, name);
            verify(!!item && item.enabled && item.visible, name);
            item.forceActiveFocus(Qt.TabFocusReason);
            tryCompare(item, "activeFocus", true);
            keyClick(Qt.Key_Space);
        }

        function guest(port, token, action, data) {
            const xhr = new XMLHttpRequest();
            xhr.open(data === undefined ? "GET" : "POST",
                     "http://127.0.0.1:" + port + "/v1/jam/guest/" + action);
            xhr.setRequestHeader("Authorization", "Bearer " + token);
            if (data !== undefined) xhr.setRequestHeader("Content-Type", "application/json");
            xhr.send(data === undefined ? null : JSON.stringify(data));
            tryCompare(xhr, "readyState", XMLHttpRequest.DONE, 3000);
            return {status:xhr.status, data:JSON.parse(xhr.responseText || "{}")};
        }

        function test_host_panel_choreographs_real_guest_proposal() {
            const oldMotion = Theme.motion;
            Theme.motion = false;
            player.settingsTab = 5;
            tryCompare(settings, "activeGroup", 3);
            if (!player.jamLabAvailable) {
                verify(!findChild(settings, "jamLabToggle"));
                Theme.motion = oldMotion;
                return;
            }
            tryVerify(() => !!findChild(settings, "jamLabToggle"));
            const openButton = findChild(settings, "jamLabToggle");
            lobby = openButton.parent.parent;
            tryCompare(lobby, "visible", true);
            verify(player.addFolder(musicFolder));
            tryVerify(() => player.tracks.length === 1, 10000);
            verify(core.playTracks([player.tracks[0].id], 0));
            tryCompare(lobby, "hasLocalTrack", true);
            const open = findChild(lobby, "jamLabToggle");
            open.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => lobby.snapshot.open);
            tryVerify(() => lobby.snapshot.port > 1024);

            const publish = findChild(lobby, "jamLabPublish");
            tryVerify(() => publish.visible && publish.width > 0 && publish.height > 0);
            waitForRendering(publish, 1000);
            mouseClick(publish);
            tryVerify(() => lobby.snapshot.offers?.length === 1, 3000, lobby.feedback);
            activateButton("jamLabGuest");
            tryVerify(() => lobby.credential.length === 64, 3000, lobby.feedback);
            const invite = lobby.credential;
            const port = lobby.snapshot.port;
            const offers = guest(port, invite, "shortlist");
            compare(offers.status, 200);
            compare(offers.data.offers.length, 1);
            const proposed = guest(port, invite, "propose", {id:offers.data.offers[0].id});
            compare(proposed.status, 200);
            compare(player.queue.length, 1);
            activateButton("jamLabRefresh");
            tryVerify(() => lobby.snapshot.proposals?.length === 1);
            const accept = findChild(lobby, "jamLabApprove");
            verify(!!accept);
            accept.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            tryVerify(() => player.queue.length === 2);
            compare(lobby.snapshot.proposals.length, 0);

            activateButton("jamLabRevoke");
            tryVerify(() => lobby.snapshot.guests?.length === 0);
            compare(guest(port, invite, "shortlist").status, 401);
            activateButton("jamLabToggle");
            tryVerify(() => lobby.snapshot.open === false);
            compare(lobby.credential, "");
            Theme.motion = oldMotion;
        }
    }
}
