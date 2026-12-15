pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

Item {
    id: stage
    width: 420; height: 280

    IconButton {
        id: icon
        x: 20; y: 20; buttonSize: 42; iconSize: 24
        icon: "eq"
        panelOpen: drawer.opened
        onClicked: drawer.popup(icon, 0, height + 2)
        Menu {
            id: drawer
            popupType: Popup.Item
            width: 160
            GestureMenuItem { text: "Ajuste" }
            GestureMenuItem { text: "Volver" }
        }
    }

    ActionButton {
        id: action
        x: 88; y: 24
        text: "Opciones"
        icon: "more"
        panelOpen: panel.visible
        onClicked: panel.visible = !panel.visible
    }
    Rectangle { id: panel; x: 88; y: 64; width: 90; height: 80; visible: false }

    GestureButton {
        id: textButton
        x: 210; y: 24; width: 90
        text: "Mostrar"
        panelOpen: panel.visible
        onClicked: panel.visible = !panel.visible
    }

    AppIcon {
        id: atlas
        x: 326; y: 26
        name: "timer"
        gesture: ButtonGesture {}
    }

    TestCase {
        name: "ControlMotion"
        when: windowShown
        property bool prior: true
        SignalSpy { id: activated; target: action; signalName: "clicked" }
        SignalSpy { id: gestureStarts; target: icon.gesture; signalName: "started" }

        function init() {
            prior = Theme.motion;
            Theme.motion = true;
            mouseMove(stage, 1, 1);
            gestureStarts.clear();
            activated.clear();
        }
        function cleanup() {
            drawer.close();
            panel.visible = false;
            action.enabled = true;
            mouseMove(stage, 1, 1);
            for (const target of [icon, action, textButton, atlas]) target.gesture.settle();
            Theme.motion = prior;
        }

        function test_panel_has_three_edges_data() {
            return [{tag:"mouse-Escape", keyboard:false}, {tag:"keyboard-outside", keyboard:true}];
        }
        function test_panel_has_three_edges(row) {
            const origin = icon.mapToItem(stage, 0, 0);
            mouseMove(icon, 21, 21);
            tryCompare(icon.gesture, "action", "hover");
            tryVerify(() => icon.gesture.approach > .25);
            if (row.keyboard) {
                icon.forceActiveFocus(Qt.TabFocusReason);
                keyClick(Qt.Key_Space);
            } else {
                mousePress(icon, 21, 21);
                compare(icon.gesture.action, "press");
                compare(icon.mapToItem(stage, 0, 0), origin);
                mouseRelease(icon, 21, 21);
            }
            tryCompare(drawer, "opened", true);
            compare(icon.gesture.action, "press");
            compare(icon.Accessible.expanded, true);
            if (row.keyboard) mouseClick(stage, 395, 258);
            else keyClick(Qt.Key_Escape);
            tryCompare(drawer, "opened", false);
            compare(icon.gesture.action, "close");
            tryVerify(() => icon.gesture.release > .2);
            compare(icon.mapToItem(stage, 0, 0), origin);
            tryCompare(icon.gesture, "running", false);
            compare(gestureStarts.count, 3);
            compare(icon.Accessible.expanded, false);
        }

        function test_disabled_and_reduced_motion() {
            action.enabled = false;
            action.triggerAction();
            compare(activated.count, 0);
            compare(action.gesture.running, false);
            action.enabled = true;
            action.triggerAction();
            compare(activated.count, 1);
            compare(action.gesture.action, "press");
            compare(panel.visible, true);
            Theme.motion = false;
            compare(action.gesture.running, false);
            action.triggerAction();
            compare(panel.visible, false);
            compare(activated.count, 2);
            compare(action.gesture.running, false);
            compare(action.gesture.wave, 0);
        }

        function test_touch_and_stable_target() {
            const origin = action.mapToItem(stage, 0, 0);
            const touch = touchEvent(action);
            touch.press(0, action, 8, 9).commit();
            tryCompare(action.gesture, "action", "press");
            compare(action.mapToItem(stage, 0, 0), origin);
            touch.release(0, action, 8, 9).commit();
            tryCompare(activated, "count", 1);
            panel.visible = false;
            tryCompare(action.gesture, "action", "close");
            action.visible = false;
            compare(action.gesture.running, false);
            action.visible = true;
        }

        function test_keyboard_activate_and_reopen() {
            textButton.forceActiveFocus(Qt.TabFocusReason);
            keyClick(Qt.Key_Space);
            compare(textButton.gesture.action, "press");
            compare(panel.visible, true);
            panel.visible = false;
            compare(textButton.gesture.action, "close");
            keyClick(Qt.Key_Space);
            compare(panel.visible, true);
            compare(textButton.gesture.action, "press");
        }

        function test_queue_fan_keeps_bullets_ordered_and_folds_as_one() {
            atlas.name = "queue";
            const rest = atlas.restPath;
            for (const action of ["hover", "press", "close"]) {
                atlas.gesture.play(action);
                atlas.gesture.phase = .5;
                // One bullet and one continuous stroke per row, even at the
                // extremes: no disappearing or crossed strokes in the fan.
                const coords = atlas.pathData.match(/-?[\d.]+/g).map(Number);
                compare(coords.length, 27);
                const hinge = [coords[1], coords[10], coords[19]];
                const end = [coords[8], coords[17], coords[26]];
                verify(hinge[0] < hinge[1] && hinge[1] < hinge[2]);
                compare(hinge[1], 12);
                compare(end[1], 12);
                if (action === "close") {
                    verify(end[0] > 8 && end[2] < 16);
                } else {
                    verify(end[0] < 2 && end[2] > 22);
                    verify(end[0] < hinge[0] && end[2] > hinge[2]);
                }
            }
            atlas.gesture.settle();
            compare(atlas.pathData, rest);
        }

        function test_semantic_atlas_data() {
            const names = [
            "home", "library", "artists", "genres", "arrow-left", "palette", "sliders-horizontal",
            "wifi", "settings", "search", "play", "pause", "next", "prev",
            "shuffle", "repeat", "repeat-one", "queue", "volume", "volume-low", "volume-mute",
            "eq", "moon", "sun", "expand", "floating", "close", "minimize",
            "maximize", "restore", "folder", "refresh", "scan", "lyrics", "sparkle",
            "heart", "star", "more", "chevron-left", "chevron-right", "chevron-down", "plus",
            "trash", "edit", "check", "external", "music", "album", "timer",
            "clock", "sleep", "info", "warning", "upload", "download", "sync",
            "discord", "list", "grid", "radio", "mood"
            ];
            return names.map(name => ({tag: name, icon: name}));
        }
        function pose(score, action) {
            score.play(action);
            score.phase = .39;
            const signature = atlas.pathData + "/" + atlas.turnAngle;
            verify(!/NaN|undefined|Infinity/.test(signature), atlas.name + ": " + signature);
            return signature;
        }
        function test_semantic_atlas(row) {
            atlas.name = row.icon;
            verify(atlas.restPath !== atlas.iconPath("unknown"));
            const rest = atlas.pathData + "/" + atlas.turnAngle;
            const hover = pose(atlas.gesture, "hover");
            const press = pose(atlas.gesture, "press");
            verify(hover !== rest, atlas.name + " hover");
            verify(press !== rest, atlas.name + " press");
            verify(hover !== press, atlas.name + " distinct poses");
            atlas.gesture.settle();
            compare(atlas.pathData + "/" + atlas.turnAngle, rest);
        }
    }
}
