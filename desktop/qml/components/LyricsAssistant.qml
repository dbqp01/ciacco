import QtQuick
import QtQuick.Controls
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
    readonly property bool panelOpen: assistantPanel.visible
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
    readonly property bool available: sceneOpen && !!store.currentTrack && !store.remoteLyricsUnavailable
    readonly property bool online: store.settings.downloadLyricsOnline === true
    readonly property bool canAlign: (store.currentTrack?.id || 0) > 0 && store.localAlignSupported === true
    readonly property bool canGenerate: canAlign && ["basic", "turbo", "medium", "studio", "auto", "smart"]
                                       .includes(store.settings.localSyncPlan || "lite")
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
    readonly property string stateIcon: phase ? "clock" : errorText ? "warning" : successVisible ? "check" : "sparkle"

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
        lastAction = null;
    }
    onAvailableChanged: if (!available && assistantPanel.visible) assistantPanel.close()
    onPhaseTokenChanged: {
        phaseObservedAt = phaseToken ? Date.now() : 0;
        elapsed = 0;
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
        running: root.available && assistantPanel.opened && !!root.phaseToken
        repeat: true
        triggeredOnStart: true
        onTriggered: root.updateElapsed()
    }
    Timer {
        id: successNotice
        objectName: "lyricsSuccessNotice"
        interval: 3600
        onTriggered: root.recentSuccess = ""
    }

    readonly property var actions: {
        const result = [];
        const search = {id: "search", icon: "refresh", label: online ? qsTr("Buscar en LRCLIB") : qsTr("Actualizar letra local")};
        if (hasReference && canAlign && !words)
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
    readonly property var modelManagement: installing && typeof store.go === "function"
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
        case "search": store.requestLyrics(false); break;
        case "sync": store.requestAlignment(false, false); break;
        case "repair": store.requestAlignment(true, false); break;
        case "generate": store.requestAlignment(false, true); break;
        }
    }

    Button {
        id: trigger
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
        ToolTip.visible: hovered && (width <= 164 || !!root.stateLabel)
        ToolTip.text: root.stateLabel ? qsTr("Asistente de letras · %1").arg(root.stateLabel) : qsTr("Asistente de letras")
        ToolTip.delay: 500
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        onClicked: {
            if (assistantPanel.visible) assistantPanel.close();
            else assistantPanel.open();
        }
        background: Rectangle {
            radius: 7
            color: trigger.down || assistantPanel.visible ? Theme.glassCard
                   : trigger.hovered || trigger.visualFocus ? Theme.hover : "transparent"
            border.color: trigger.visualFocus ? Theme.focusRing
                          : assistantPanel.visible ? Theme.borderStrong : "transparent"
            Behavior on color { ColorAnimation { duration: Theme.controlFade } }
        }
        contentItem: Item {
            AppIcon {
                id: symbol
                width: 14
                height: 14
                anchors.left: parent.left
                anchors.leftMargin: 7
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: trigger.hovered && Theme.controlMotion ? -1 : 0
                Behavior on anchors.verticalCenterOffset { NumberAnimation { duration: Theme.controlFade; easing.type: Easing.OutCubic } }
                name: root.stateIcon
                color: root.errorText && !root.phase ? Theme.warning : root.successVisible ? Theme.success : Theme.textSecondary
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
                opacity: 0.64
                color: Theme.textSecondary
            }
        }
    }

    Popup {
        id: assistantPanel
        objectName: "lyricsAssistantPanel"
        popupType: Popup.Item
        x: root.width - width
        y: root.height + 6
        width: 294
        height: Math.min(implicitHeight, Math.max(115, root.clearanceBelow))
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
        onClosed: if (root.available && !root.store.studioOpen) trigger.forceActiveFocus(Qt.PopupFocusReason)
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.controlFade } }
        background: Rectangle { radius: 10; color: Theme.elevated; border.color: Theme.borderStrong }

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

                Text {
                    objectName: "lyricsAssistantDetails"
                    visible: !!root.phase || !!root.errorText || root.successVisible
                    width: Math.max(0, parent.width - 20)
                    x: 10
                    topPadding: visible ? 6 : 0
                    bottomPadding: visible ? 8 : 0
                    wrapMode: Text.Wrap
                    font.family: Theme.font
                    font.pixelSize: 12
                    textFormat: Text.PlainText
                    color: root.errorText && !root.phase ? Theme.warning : Theme.text
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                    text: {
                        if (root.phase) {
                            const detail = root.elapsed >= 15
                               ? "\n" + qsTr("Sigue en curso; no se ha recibido un avance nuevo.")
                               : "";
                            return (root.phaseLabel || root.stateLabel) + "\n"
                                + (root.phaseLabel ? qsTr("En esta fase: %1") : qsTr("Tiempo observado: %1"))
                                  .arg(root.padClock(root.elapsed)) + detail;
                        }
                        if (root.errorText) return root.errorText;
                        return root.successVisible ? root.stateLabel : "";
                    }
                }

                Text {
                    objectName: "lyricsAssistantModelInstallation"
                    visible: root.installing
                    width: Math.max(0, parent.width - 20)
                    x: 10
                    topPadding: visible ? 4 : 0
                    bottomPadding: visible ? 8 : 0
                    wrapMode: Text.Wrap
                    font.family: Theme.font
                    font.pixelSize: 12
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    text: qsTr("Instalación general") + "\n" + root.installLabel
                }

                Repeater {
                    id: rows
                    model: root.offeredActions

                    delegate: Button {
                        id: action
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
                            color: action.hovered || action.visualFocus ? Theme.hover : "transparent"
                            border.color: action.visualFocus ? Theme.focusRing : "transparent"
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
                                color: Theme.textSecondary
                            }
                            Text {
                                anchors.left: glyph.right
                                anchors.leftMargin: 8
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: action.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                color: Theme.text
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
            }
        }
    }
}
