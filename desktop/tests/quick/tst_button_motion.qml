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
        SignalSpy { id: actionStarts; target: action.gesture; signalName: "started" }
        SignalSpy { id: textStarts; target: textButton.gesture; signalName: "started" }
        SignalSpy { id: gestureStarts; target: icon.gesture; signalName: "started" }

        function init() {
            prior = Theme.motion;
            Theme.motion = true;
            mouseMove(stage, 1, 1);
            textStarts.clear();
            actionStarts.clear();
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
            compare(actionStarts.signalArguments.map(args => args[0]).join(","), "press,close");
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

        function test_registry_matches_rendered_glyphs() {
            const names = atlas.iconNames();
            compare(atlas.iconVersion(), "1.0.0");
            compare(names.slice().sort().join("|"),
                    test_semantic_atlas_data().map(row => row.icon).sort().join("|"));
            const paths = names.map(name => atlas.iconPath(name));
            compare(new Set(paths).size, names.length);
            const families = names.map(name => atlas.iconFamily(name));
            verify(families.every(family => family.length > 0));
            compare(new Set(families).size, 7);
            for (const unknown of ["", "unknown", "toString", "__proto__", "constructor"]) {
                compare(atlas.iconFamily(unknown), "");
                compare(atlas.iconPath(unknown), atlas.iconPath("unknown"));
                atlas.name = unknown;
                atlas.gesture.play("press");
                compare(atlas.pathData, atlas.iconPath("unknown"));
                atlas.gesture.settle();
            }
        }

        function test_album_contrast_data() {
            return [
                {tag:"dark-violet", ink:"#421a7f", base:"#140e1c", adjust:true},
                {tag:"pale-lemon", ink:"#f7ebaf", base:"#fffdea", adjust:true},
                {tag:"grey-album", ink:"#878787", base:"#828282", adjust:true},
                {tag:"legible-accent", ink:"#f7c682", base:"#111113", adjust:false},
                {tag:"white-disc", ink:"#101010", base:"#fffefe", adjust:false},
                {tag:"unspecified", ink:"#3d2764", base:"transparent", adjust:false}
            ];
        }

        function test_album_contrast(row) {
            atlas.color = row.ink;
            atlas.surface = row.base;
            compare(!Qt.colorEqual(atlas.ink, atlas.color), row.adjust);
            if (atlas.surface.a > .99) {
                const a = Theme.luminance(atlas.ink), b = Theme.luminance(atlas.surface);
                verify((Math.max(a,b) + .05) / (Math.min(a,b) + .05) >= 3);
            }
            atlas.surface = "transparent";
            atlas.color = Theme.text;
        }

        function test_touch_text_button_has_no_preflight() {
            const finger = touchEvent(textButton);
            finger.press(0, textButton, 12, 12).commit();
            tryCompare(textButton.gesture, "action", "press");
            finger.release(0, textButton, 12, 12).commit();
            tryCompare(panel, "visible", true);
            panel.visible = false;
            compare(textStarts.signalArguments.map(args => args[0]).join(","), "press,close");
        }

        function test_touch_has_no_preflight() {
            const finger = touchEvent(icon);
            finger.press(0, icon, 21, 21).commit();
            tryCompare(icon.gesture, "action", "press");
            finger.release(0, icon, 21, 21).commit();
            tryCompare(drawer, "opened", true);
            keyClick(Qt.Key_Escape);
            tryCompare(drawer, "opened", false);
            compare(gestureStarts.signalArguments.map(args => args[0]).join(","), "press,close");
        }

        function test_popup_returns_have_their_own_pose() {
            const menus = ["queue", "eq", "timer", "more", "chevron-down", "volume", "volume-low",
                           "volume-mute", "floating", "search", "close", "palette", "lyrics", "sparkle",
                           "info", "settings", "list", "plus", "folder", "edit", "upload", "trash",
                           "sliders-horizontal"];
            for (const name of menus) {
                atlas.name = name;
                const rest = atlas.pathData + "/" + atlas.turnAngle;
                const hover = pose(atlas.gesture, "hover");
                const press = pose(atlas.gesture, "press");
                const close = pose(atlas.gesture, "close");
                verify(close !== rest && close !== hover && close !== press, name + " dismissal");
                atlas.gesture.settle();
                compare(atlas.pathData + "/" + atlas.turnAngle, rest);
            }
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
