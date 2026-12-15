import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import Ciacco.Desktop

Item {
    id: root

    required property var store
    required property bool hasReference
    required property bool sceneOpen
    required property real availableWidth
    required property real clearanceBelow

    width: Math.min(172, Math.max(0, availableWidth))
    height: 34
    readonly property bool panelOpen: assistantPanel.visible || detailsExpanded
    property bool detailsExpanded: false
    readonly property bool windowActive: root.Window.window?.active === true
    readonly property bool spinnerMayRun: visible && trigger.visible && available && !!phase
                                            && windowActive && Theme.motion
    // The menu is glazed directly over the app, not an extra blurred
    // texture. Guarantee ink against the full range of possible backdrops.
    readonly property bool glassy: GraphicsInfo.api !== GraphicsInfo.Software
        && GraphicsInfo.api !== GraphicsInfo.Unknown && Theme.glassBlur && Theme.motion && !store.settings.liteMode
    function glassTint(base, strength, alpha) {
        const tint = Theme.ambientColor;
        const weight = Theme.hasAmbientColor ? strength : 0;
        return Qt.rgba(base.r * (1 - weight) + tint.r * weight,
                       base.g * (1 - weight) + tint.g * weight,
                       base.b * (1 - weight) + tint.b * weight, alpha);
    }
    readonly property color menuTop: glassTint(Qt.color(Theme.dark ? "#373042" : "#fffdfd"),
        Theme.dark ? 0.13 : 0.08, glassy ? 0.91 : 1)
    readonly property color menuBase: glassTint(Qt.color(Theme.dark ? "#1c1825" : "#eeeaf4"),
        Theme.dark ? 0.15 : 0.06, glassy ? 0.94 : 1)
    readonly property color menuHover: Theme.dark ? Qt.rgba(1, 1, 1, 0.065) : Qt.rgba(0, 0, 0, 0.055)
    readonly property color menuTextInk: Theme.dark ? "#faf6ff" : "#21192a"
    readonly property color menuGlyphInk: Theme.dark ? "#e1d4eb" : "#54465e"
    readonly property color menuFocusInk: Theme.focusRing
    readonly property string trackKey: String(store.playbackInteractionKey || "")
    readonly property string alignState: store.lyricsAlignmentState || "idle"
    readonly property bool processing: store.lyricsAligning === true
    readonly property bool searching: store.lyricsLoading === true && !processing
    readonly property string phase: processing ? "process" : searching ? "search" : ""
    readonly property string reportedPhase: processing ? store.currentLyricsAlignment?.phase || "" : ""
    readonly property string phaseLabel: {
        switch (reportedPhase) {
        case "checkingReference": return qsTr("Comprobando la letra de referencia…");
        case "waitingForEngine": return qsTr("Esperando turno del motor…");
        case "preparingEngine": return qsTr("Preparando el motor…");
        case "preparingAudio": return qsTr("Preparando el audio…");
        case "separatingVocals": return qsTr("Preparando y separando la voz…");
        case "loadingAlignmentModel": return qsTr("Cargando el modelo de sincronización…");
        case "aligning": return qsTr("Calculando tiempos de letra…");
        case "whisperLoadingAndTranscribing": return qsTr("Cargando Whisper y transcribiendo…");
        case "finalizing": return qsTr("Preparando el resultado…");
        default: return "";
        }
    }
    readonly property bool plugin: store.pluginLyricsSupported === true
    readonly property bool available: sceneOpen && !!store.currentTrack
                                      && (plugin || !store.remoteLyricsUnavailable)
    readonly property bool online: store.settings.downloadLyricsOnline !== false
    readonly property bool canAlign: !plugin && (store.currentTrack?.id || 0) > 0
    readonly property bool canGenerate: canAlign && (store.settings.localSyncPlan || "lite") !== "lite"
    readonly property bool timed: store.hasSyncedLyrics === true
    readonly property bool words: store.lyricsData?.hasWordTiming === true
    readonly property string errorText: alignState === "failed"
        ? (store.lyricsAlignmentError || store.lyricsAlignmentStatus || qsTr("No se pudo procesar la letra."))
        : (store.lyricsError || "")
    readonly property var install: store.localAlignStatus || ({})
    readonly property bool installing: install.state === "downloading" || install.state === "extracting"
    readonly property string installLabel: {
        if (install.state === "extracting") return qsTr("Extrayendo los archivos del modelo.");
        if (install.state !== "downloading") return "";
        if (!(install.totalBytes > 0)) return qsTr("Descargando el modelo.");
        const progress = Math.floor(100 * Math.max(0, Math.min(1, (install.downloadedBytes || 0) / install.totalBytes)));
        return qsTr("Descargando el modelo · %1 %").arg(progress);
    }
    readonly property string alignToken: trackKey + ":" + String(store.currentLyricsAlignment?.requestId ?? "")
    readonly property string phaseToken: {
        if (processing) return "align:" + alignToken + ":" + reportedPhase;
        if (searching) return "fetch:" + trackKey + ":" + String(store.lyricsFetches?.[store.currentTrack?.id]?.requestId ?? "");
        return "";
    }
    readonly property string alignSnapshot: alignToken + "|" + alignState

    property string observedJob: ""
    property string recentSuccess: ""
    property var lastAction: null
    property double phaseObservedAt: 0
    property int elapsed: 0

    readonly property bool successVisible: recentSuccess.length > 0 && recentSuccess === alignToken
                                          && alignState === "succeeded" && !phase
    readonly property string stateLabel: {
        if (processing) return qsTr("Procesando letra…");
        if (searching) return qsTr("Buscando letra…");
        if (errorText) return qsTr("Revisar letra");
        if (successVisible) return qsTr("Letra sincronizada");
        return "";
    }
    readonly property string stateIcon: errorText ? "warning" : successVisible ? "check" : "sparkle"

    function followAlignment() {
        if (alignState === "running") {
            observedJob = alignToken;
            recentSuccess = "";
            successNotice.stop();
        } else if (alignState === "succeeded" && observedJob === alignToken) {
            observedJob = "";
            if (available) {
                recentSuccess = alignToken;
                successNotice.restart();
            }
        } else {
            observedJob = "";
            recentSuccess = "";
            successNotice.stop();
        }
    }

    onAlignSnapshotChanged: followAlignment()
    Component.onCompleted: followAlignment()
    onTrackKeyChanged: {
        if (assistantPanel.visible) assistantPanel.close();
        detailsExpanded = false;
        lastAction = null;
    }
    onAvailableChanged: if (!available) {
        if (assistantPanel.visible) assistantPanel.close();
        detailsExpanded = false;
    }
    onPhaseTokenChanged: {
        phaseObservedAt = phaseToken ? Date.now() : 0;
        elapsed = 0;
    }

    function dismiss() {
        if (assistantPanel.visible) {
            assistantPanel.close();
            return true;
        }
        if (!detailsExpanded) return false;
        detailsExpanded = false;
        trigger.forceActiveFocus(Qt.PopupFocusReason);
        return true;
    }

    function updateElapsed() {
        elapsed = phaseObservedAt ? Math.max(0, Math.floor((Date.now() - phaseObservedAt) / 1000)) : 0;
    }

    function padClock(seconds) {
        return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
    }

    // This is wall time observed by the UI, not an estimate of completion.
    Timer {
        objectName: "lyricsElapsedClock"
        interval: 1000
        running: root.visible && root.available && root.windowActive && root.detailsExpanded && !!root.phaseToken
        repeat: true
        triggeredOnStart: true
        onTriggered: root.updateElapsed()
    }
    Timer {
        id: successNotice
        objectName: "lyricsSuccessNotice"
        interval: 3600
        onTriggered: {
            root.recentSuccess = "";
            if (!root.phase && !root.errorText) root.detailsExpanded = false;
        }
    }

    readonly property var actions: {
        const result = [];
        const search = {id: "search", icon: "refresh", label: plugin ? qsTr("Actualizar letra de la fuente")
            : online ? qsTr("Buscar en LRCLIB") : qsTr("Actualizar letra local")};
        if (plugin) return [search];
        if (canAlign && !words && (hasReference || !canGenerate))
            result.push({id: "sync", icon: "sparkle", label: qsTr("Sincronizar letra")});
        if (timed)
            result.push({id: "studio", icon: "edit", label: qsTr("Ajustar tiempos en Studio")});
        if (words && canAlign)
            result.push({id: "repair", icon: "sparkle", label: qsTr("Reparar sincronización")});
        result.push(search);
        if (canGenerate)
            result.push({id: "generate", icon: "sparkle", label: hasReference
                         ? qsTr("Regenerar letra desde el audio") : qsTr("Generar letra desde el audio")});
        return result;
    }

    readonly property var retry: {
        if (!errorText || !lastAction || lastAction.track !== trackKey) return null;
        return actions.find(item => item.id === lastAction.id) || null;
    }
    readonly property var modelManagement: canAlign && installing && typeof store.go === "function"
        ? [{id: "manage", icon: "settings", label: qsTr("Gestionar instalación del modelo")}] : []
    readonly property var offeredActions: (phase ? [] : (retry
        ? [{id: retry.id, icon: "refresh", label: qsTr("Reintentar: %1").arg(retry.label)}]
          .concat(actions.filter(item => item.id !== retry.id))
        : actions)).concat(modelManagement)

    function runAction(action) {
        if (!available) return;
        if (action === "manage" && modelManagement.length) {
            assistantPanel.close();
            store.nowPlayingOpen = false;
            store.go("lyrics-ai");
            return;
        }
        if (phase || !actions.some(item => item.id === action)) return;
        if (action === "studio") {
            lastAction = null;
            store.studioOpen = true;
            assistantPanel.close();
            return;
        }
        assistantPanel.close();
        lastAction = {id: action, track: trackKey};
        switch (action) {
        case "search": store.requestLyrics(!plugin && online); break;
        case "sync": store.requestAlignment(false, false); break;
        case "repair": store.requestAlignment(true, false); break;
        case "generate": store.requestAlignment(false, hasReference || words); break;
        }
    }

    GestureButton {
        id: trigger
        panelOpen: root.panelOpen
        textCue: false
        objectName: "lyricsAssistantTrigger"
        anchors.fill: parent
        enabled: root.available
        visible: root.available && width > 30
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        text: width <= 164 && root.processing ? qsTr("En curso")
              : width <= 164 && root.searching ? qsTr("Buscando…")
              : root.stateLabel || (width > 164 ? qsTr("Asistente de letras") : qsTr("Asistente"))
        Accessible.name: qsTr("Asistente de letras")
        Accessible.description: root.phaseLabel || root.stateLabel || qsTr("Buscar, generar o ajustar la letra de esta pista")
        ToolTip.visible: hovered && width <= 164 && !root.stateLabel
        ToolTip.text: root.stateLabel ? qsTr("Asistente de letras · %1").arg(root.stateLabel) : qsTr("Asistente de letras")
        ToolTip.delay: 500
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        Keys.onEscapePressed: event => {
            event.accepted = root.detailsExpanded;
            if (root.detailsExpanded) root.detailsExpanded = false;
        }
        onClicked: {
            if (root.phase || root.errorText) {
                if (assistantPanel.visible) assistantPanel.close();
                root.detailsExpanded = !root.detailsExpanded;
                if (root.detailsExpanded) root.updateElapsed();
                return;
            }
            root.detailsExpanded = false;
            if (assistantPanel.visible) assistantPanel.close();
            else assistantPanel.open();
        }
        background: Rectangle {
            radius: 7
            color: "transparent"
            border.color: trigger.visualFocus ? Theme.focusRing : "transparent"
        }
        contentItem: Item {
            Item {
                id: symbol
                width: 14
                height: 14
                anchors.left: parent.left
                anchors.leftMargin: 7
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: trigger.hovered && Theme.motion ? -1 : 0
                Behavior on anchors.verticalCenterOffset { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                AppIcon {
                    anchors.fill: parent
                    visible: !root.phase
                    name: root.stateIcon
                    gesture: trigger.gesture
                    color: root.errorText ? Theme.warning : root.successVisible ? Theme.success : Theme.textSecondary
                }
                Shape {
                    id: phaseSpinner
                    objectName: "lyricsPhaseSpinner"
                    anchors.fill: parent
                    visible: !!root.phase
                    antialiasing: true
                    transform: Rotation { id: arcSpin; objectName: "lyricsSpinnerRotation"; origin.x: 7; origin.y: 7; angle: 0 }

                    // A single open arc. No dial, centre dot, mark or hand.
                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: Theme.text
                        strokeWidth: 1.65
                        capStyle: ShapePath.RoundCap
                        PathAngleArc { centerX: 7; centerY: 7; radiusX: 5.05; radiusY: 5.05
                                       startAngle: -65; sweepAngle: 264 }
                    }

                    NumberAnimation {
                        id: spinnerMotion
                        objectName: "lyricsSpinnerMotion"
                        target: arcSpin
                        property: "angle"
                        from: 0; to: 360
                        duration: 950
                        loops: Animation.Infinite
                        running: root.spinnerMayRun
                        onStopped: arcSpin.angle = 0
                    }
                }
            }
            Text {
                anchors.left: symbol.right
                anchors.leftMargin: 6
                anchors.right: arrow.left
                anchors.rightMargin: 5
                anchors.verticalCenter: parent.verticalCenter
                visible: root.width > 74
                text: trigger.text
                color: trigger.hovered || trigger.visualFocus || assistantPanel.visible ? Theme.text : Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                font.weight: 550
                elide: Text.ElideRight
            }
            AppIcon {
                id: arrow
                width: 10
                height: 10
                anchors.right: parent.right
                anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                name: "chevron-down"
                rotation: root.detailsExpanded || assistantPanel.visible ? 180 : 0
                Behavior on rotation { NumberAnimation { duration: Theme.durFast } }
                opacity: 0.64
                color: Theme.textSecondary
            }
        }
    }

    // Optional detail fits in the existing header space. It is never
    // part of the verse layout and never uses a card or a backdrop.
    Item {
        id: detailsRail
        objectName: "lyricsAssistantRail"
        visible: root.available && root.detailsExpanded && (!!root.phase || !!root.errorText)
        anchors.right: parent.right
        y: root.height + 5
        width: Math.min(350, Math.max(0, root.parent.width - 40))
        height: 36
        z: 2

        Text {
            id: detailText
            objectName: "lyricsAssistantDetails"
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: railAction.visible ? railAction.left : parent.right
            anchors.rightMargin: railAction.visible ? 5 : 0
            color: root.errorText && !root.phase ? Theme.warning : Theme.text
            font.family: Theme.font
            font.pixelSize: 12
            font.weight: 550
            horizontalAlignment: Text.AlignRight
            textFormat: Text.PlainText
            wrapMode: root.errorText && !root.phase ? Text.Wrap : Text.NoWrap
            maximumLineCount: root.errorText && !root.phase ? 2 : 1
            elide: Text.ElideRight
            Accessible.role: Accessible.StaticText
            Accessible.name: text
            text: root.phase ? (root.phaseLabel || root.stateLabel) : root.errorText
            HoverHandler { id: detailHover }
            ToolTip.visible: detailHover.hovered && truncated
            ToolTip.text: detailText.text
        }

        Text {
            objectName: "lyricsAssistantElapsed"
            visible: !!root.phase
            anchors.top: detailText.bottom
            anchors.topMargin: 2
            anchors.left: parent.left
            anchors.right: railAction.visible ? railAction.left : parent.right
            anchors.rightMargin: railAction.visible ? 5 : 0
            horizontalAlignment: Text.AlignRight
            font.family: Theme.font
            font.pixelSize: 11
            color: Theme.textSecondary
            textFormat: Text.PlainText
            elide: Text.ElideRight
            text: {
                if (!root.phase) return "";
                const age = root.padClock(root.elapsed);
                if (root.installing) return qsTr("Instalación general · %1").arg(root.installLabel);
                return root.elapsed >= 15
                    ? qsTr("%1 · Sin avance nuevo reportado").arg(age)
                    : (root.phaseLabel ? qsTr("En esta fase: %1") : qsTr("Tiempo observado: %1")).arg(age);
            }
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }

        Button {
            id: railAction
            objectName: "lyricsAssistantRailAction"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 25
            visible: root.phase ? root.modelManagement.length > 0 : !!root.errorText
            padding: 4
            text: root.phase ? qsTr("Modelo") : qsTr("Opciones")
            hoverEnabled: true
            focusPolicy: Qt.StrongFocus
            Accessible.name: root.phase ? qsTr("Gestionar instalación del modelo") : qsTr("Opciones y reintentar")
            Keys.onReturnPressed: clicked()
            Keys.onEnterPressed: clicked()
            Keys.onEscapePressed: event => {
                event.accepted = true;
                root.detailsExpanded = false;
                trigger.forceActiveFocus(Qt.PopupFocusReason);
            }
            onClicked: {
                if (root.phase) root.runAction("manage");
                else assistantPanel.open();
            }
            background: Rectangle {
                radius: 5
                color: railAction.hovered ? Theme.hover : "transparent"
                border.color: railAction.visualFocus ? Theme.focusRing : "transparent"
            }
            contentItem: Text {
                text: railAction.text
                verticalAlignment: Text.AlignVCenter
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: 11
                font.underline: railAction.hovered || railAction.visualFocus
            }
        }
    }

    Popup {
        id: assistantPanel
        objectName: "lyricsAssistantPanel"
        popupType: Popup.Item
        x: root.width - width
        y: root.height + (root.detailsExpanded ? 44 : 3)
        width: 270
        height: Math.min(implicitHeight, Math.max(111, root.clearanceBelow - (root.detailsExpanded ? 38 : 0)))
        implicitHeight: body.implicitHeight + topPadding + bottomPadding
        margins: 12
        padding: 7
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        focus: true
        onAboutToShow: {
            root.updateElapsed();
            body.forceLayout();
        }
        onOpened: {
            // A zero-duration entrance still needs distinct mouse hit targets.
            body.forceLayout();
            panelScroll.contentY = 0;
            panelScroll.forceActiveFocus(Qt.PopupFocusReason);
        }
        onClosed: if (root.available && !root.store.studioOpen)
            trigger.forceActiveFocus(Qt.PopupFocusReason)
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durFast } }
        background: Rectangle {
            objectName: "lyricsAssistantGlassSurface"
            radius: 10
            gradient: Gradient {
                GradientStop { position: 0; color: root.menuTop }
                GradientStop { position: 1; color: root.menuBase }
            }
            border.color: Theme.dark ? Qt.rgba(1, 1, 1, 0.24) : Qt.rgba(0.26, 0.16, 0.38, 0.24)
            Rectangle {
                // A tiny bevel only, not a second outline or blur layer.
                anchors.top: parent.top
                anchors.topMargin: 1
                anchors.right: parent.right
                anchors.rightMargin: 10
                width: parent.width * 0.46
                height: 1
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "transparent" }
                    GradientStop { position: 0.68; color: Qt.rgba(1, 1, 1, Theme.dark ? 0.25 : 0.58) }
                    GradientStop { position: 1; color: "transparent" }
                }
            }
        }

        function focusAction(direction) {
            const count = rows.count;
            if (!count) return;
            let index = -1;
            for (let i = 0; i < count; ++i) if (rows.itemAt(i)?.activeFocus) { index = i; break; }
            const next = index < 0 ? (direction > 0 ? 0 : count - 1) : (index + direction + count) % count;
            rows.itemAt(next)?.forceActiveFocus(Qt.TabFocusReason);
        }

        contentItem: Flickable {
            id: panelScroll
            clip: true
            contentWidth: width
            contentHeight: body.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            Keys.onDownPressed: assistantPanel.focusAction(1)
            Keys.onUpPressed: assistantPanel.focusAction(-1)
            Keys.onTabPressed: assistantPanel.focusAction(1)
            Keys.onBacktabPressed: assistantPanel.focusAction(-1)

            Column {
                id: body
                width: panelScroll.width
                spacing: 2

                Repeater {
                    id: rows
                    model: root.offeredActions

                    delegate: GestureButton {
                        id: action
                        textCue: false
                        required property var modelData
                        objectName: "lyricsAssistantAction-" + modelData.id
                        width: body.width - 7
                        height: 33
                        hoverEnabled: true
                        focusPolicy: Qt.StrongFocus
                        text: modelData.label
                        Keys.onReturnPressed: clicked()
                        Keys.onEnterPressed: clicked()
                        onClicked: root.runAction(modelData.id)
                        onActiveFocusChanged: if (activeFocus) {
                            if (y < panelScroll.contentY) panelScroll.contentY = y;
                            else if (y + height > panelScroll.contentY + panelScroll.height)
                                panelScroll.contentY = Math.max(0, y + height - panelScroll.height);
                        }
                        background: Rectangle {
                            radius: 6
                            color: action.hovered || action.visualFocus ? root.menuHover : "transparent"
                            border.width: action.visualFocus ? 2 : 0
                            border.color: action.visualFocus ? root.menuFocusInk : "transparent"
                        }
                        contentItem: Item {
                            AppIcon {
                                id: glyph
                                width: 14
                                height: 14
                                anchors.left: parent.left
                                anchors.leftMargin: 5
                                anchors.verticalCenter: parent.verticalCenter
                                name: action.modelData.icon
                                gesture: action.gesture
                                color: root.menuGlyphInk
                            }
                            Text {
                                anchors.left: glyph.right
                                anchors.leftMargin: 8
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: action.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                color: root.menuTextInk
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
            }
        }
    }
}
