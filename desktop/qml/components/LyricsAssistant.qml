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

    width: Math.min(196, Math.max(0, availableWidth))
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
    readonly property color menuTop: glassTint(
        Theme.dark ? Qt.rgba(55 / 255, 48 / 255, 66 / 255, 1) : Qt.rgba(255 / 255, 253 / 255, 253 / 255, 1),
        Theme.dark ? 0.13 : 0.08, glassy ? 0.91 : 1)
    readonly property color menuBase: glassTint(
        Theme.dark ? Qt.rgba(28 / 255, 24 / 255, 37 / 255, 1) : Qt.rgba(238 / 255, 234 / 255, 244 / 255, 1),
        Theme.dark ? 0.15 : 0.06, glassy ? 0.94 : 1)
    readonly property color menuHover: Theme.dark ? Qt.rgba(1, 1, 1, 0.065) : Qt.rgba(0, 0, 0, 0.055)
    readonly property color menuTextInk: Theme.dark ? Qt.rgba(250 / 255, 246 / 255, 255 / 255, 1) : Qt.rgba(33 / 255, 25 / 255, 42 / 255, 1)
    readonly property color menuGlyphInk: Theme.dark ? Qt.rgba(225 / 255, 212 / 255, 235 / 255, 1) : Qt.rgba(84 / 255, 70 / 255, 94 / 255, 1)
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
    readonly property bool remote: store.pluginLyricsTrack === true
    readonly property bool plugin: store.pluginLyricsSupported === true
    readonly property bool remoteComparison: store.canCompareRemoteLyrics === true
    readonly property bool available: sceneOpen && !!store.currentTrack
    readonly property bool online: store.internetEnabled !== false && store.settings.downloadLyricsOnline !== false
    readonly property bool canAlign: !!store.currentTrack
        && ((store.currentTrack.id || 0) > 0
            || (remote && String(store.currentTrack.path || "").startsWith("plugin://")))
    readonly property bool sourceHasAudio: !remote || store.lyricsSourceHasAudio === true
    readonly property bool needsInternetForAudio: remote && store.internetEnabled === false
    readonly property var selectedModel: Array.from(install.whisperModels || []).find(model => model.selected) || null
    readonly property bool canGenerate: canAlign && install.supported === true && sourceHasAudio
        && !needsInternetForAudio && selectedModel?.allowed !== false
    readonly property bool timed: store.hasSyncedLyrics === true
    readonly property bool words: store.lyricsData?.hasWordTiming === true
    readonly property string syncBlockedHint: {
        if (!available || !hasReference || words || canGenerate) return "";
        if (!canAlign) return qsTr("Esta pista no se puede sincronizar automáticamente.");
        if (install.supported === false) return qsTr("La sincronización automática está disponible solo en Windows.");
        if (install.supported !== true) return qsTr("Comprobando si puedes sincronizar esta letra…");
        if (!sourceHasAudio) return qsTr("Ciacco no tiene acceso al audio de esta fuente para sincronizar esta letra.");
        if (needsInternetForAudio) return qsTr("Necesitas Internet para obtener el audio de esta fuente y sincronizar esta letra.");
        if (selectedModel?.allowed === false) return qsTr("El modelo elegido no es compatible con este equipo. Puedes elegir otro en Modelos y ajustes.");
        return "";
    }
    // Keep the bridge's original error for diagnostics; its category is
    // not part of the message a listener needs to act on.
    readonly property string fetchError: String(store.lyricsError || "").replace(/^conflict: /, "")
    readonly property string errorText: alignState === "failed"
        ? (store.lyricsAlignmentError || store.lyricsAlignmentStatus || qsTr("No se pudo procesar la letra."))
        : fetchError
    readonly property var install: store.localAlignStatus || ({})
    readonly property bool installing: store.localAlignPreparing === true || install.state === "downloading" || install.state === "extracting"
    readonly property bool needsModel: install.supported === true && install.ready !== true
    readonly property bool downloadIntent: lastAction?.track === trackKey
        && ["sync", "repair", "generate"].includes(lastAction.id)
    readonly property string modelAction: installing ? "cancel-model"
        : store.internetEnabled === false ? "internet" : "download-model"
    readonly property string installLabel: {
        if (install.state === "extracting") return qsTr("Extrayendo los archivos del modelo.");
        if (install.state !== "downloading") return "";
        if (!(install.totalBytes > 0)) return qsTr("Descargando el modelo.");
        const progress = Math.floor(100 * Math.max(0, Math.min(1, (install.downloadedBytes || 0) / install.totalBytes)));
        return qsTr("Descargando el modelo · %1 %").arg(progress);
    }
    readonly property bool generationRequested: lastAction?.track === trackKey && lastAction.id === "generate"
    readonly property var runningProposal: store.studioProposals?.[store.currentLyricsAlignment?.requestId]
    readonly property string generationState: {
        if (!available || !canAlign) return "";
        if (processing) return generationRequested ? (runningProposal?.discarded ? "discarded" : "running") : "";
        if (install.supported === false) return "unsupported";
        if (install.supported !== true) return "checking";
        if (!sourceHasAudio) return "no-audio";
        if (installing) return "installing";
        if (needsInternetForAudio || (needsModel && store.internetEnabled === false)) return "offline";
        if (selectedModel?.allowed === false) return "incompatible";
        if (needsModel) return (store.localAlignActionError || install.error) ? "install-error" : "install";
        return generationRequested && alignState === "failed" ? "generation-error" : "ready";
    }
    readonly property string generationAction: {
        switch (generationState) {
        case "ready": return qsTr("Generar letra");
        case "generation-error": return qsTr("Reintentar generación");
        case "install": return qsTr("Descargar motor");
        case "install-error": return qsTr("Reintentar descarga");
        case "installing": return qsTr("Cancelar descarga");
        case "offline": return qsTr("Revisar acceso a Internet");
        case "running": return runningProposal ? qsTr("Descartar resultado") : "";
        default: return "";
        }
    }
    readonly property real voiceModelBytes: Number(selectedModel?.sizeBytes || 0)
    readonly property string generationModel: {
        if (!["ready", "install", "install-error", "incompatible", "offline"].includes(generationState)) return "";
        const name = selectedModel?.label || "";
        if (!name) return "";
        return qsTr("Modelo de voz: %1").arg(/^Whisper\b/i.test(name) ? name : qsTr("Whisper %1").arg(name));
    }
    readonly property string generationHint: {
        switch (generationState) {
        case "unsupported": return qsTr("La generación automática está disponible solo en Windows.");
        case "checking": return qsTr("Comprobando si puedes generar la letra…");
        case "no-audio": return qsTr("Ciacco no tiene acceso al audio de esta fuente para generar la letra.");
        case "incompatible": return qsTr("El modelo elegido no es compatible con este equipo. Puedes elegir otro en Modelos y ajustes.");
        case "offline": return needsInternetForAudio
            ? qsTr("Necesitas Internet para obtener el audio de esta fuente.")
            : qsTr("Activa Internet para descargar el motor. Después podrás generar letras de tus archivos sin conexión.");
        case "install": {
            if (selectedModel?.downloaded === true)
                return qsTr("El modelo de voz ya está descargado. Faltan archivos de apoyo para generar letras.");
            return voiceModelBytes > 0
                ? qsTr("Para crear la letra a partir del audio, descarga el modelo de voz (%1 MB). Los archivos de apoyo pueden ocupar más espacio.")
                    .arg((voiceModelBytes / 1000000).toLocaleString(Qt.locale(), "f", 1))
                : qsTr("Descarga el motor una vez para generar letras desde el audio.");
        }
        case "install-error": return qsTr("No se pudo preparar el motor. %1").arg(store.localAlignActionError || install.error);
        case "installing": return installLabel || qsTr("Preparando la descarga…");
        case "running": return phaseLabel || qsTr("Generando un borrador de la letra…");
        case "discarded": return qsTr("No se guardará el resultado. El trabajo puede tardar un poco en terminar.");
        case "generation-error": return errorText;
        case "ready": return qsTr("Crea la letra a partir del audio. Puedes revisar el borrador antes de guardarlo.");
        default: return "";
        }
    }
    function runGenerationAction() {
        switch (generationState) {
        case "ready": case "generation-error": runAction("generate"); break;
        case "install": case "install-error": store.prepareLocalAlignModel(); break;
        case "installing": store.cancelLocalAlignDownload(); break;
        case "offline": store.openInternetSettings(); break;
        case "running": if (runningProposal) store.discardAlignmentProposal(); break;
        }
    }

    readonly property string alignToken: trackKey + ":" + String(store.currentLyricsAlignment?.requestId ?? "")
    readonly property string phaseToken: {
        if (processing) return "align:" + alignToken + ":" + reportedPhase;
        if (searching) {
            const compareId = store.lyricComparisonRequest > 0 ? "c" + store.lyricComparisonRequest : "";
            return "fetch:" + trackKey + ":" + (compareId
                || String(store.lyricsFetches?.[store.currentTrack?.id]?.requestId ?? ""));
        }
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

    // Match Store.openLyricsSearch's effective scope, not merely the
    // global Internet toggle. An enabled source may not provide lyrics.
    readonly property bool searchOnline: online && (remote ? remoteComparison : canAlign)
    readonly property string searchLabel: searchOnline
        ? (hasReference ? qsTr("Buscar mejor letra") : qsTr("Buscar letra en línea"))
        : remote ? (plugin && store.internetEnabled !== false ? qsTr("Actualizar letra de la fuente") : "")
                 : canAlign ? qsTr("Actualizar letra local") : ""
    readonly property string missingHint: !available || hasReference || searchLabel ? ""
        : remote && store.internetEnabled === false
            ? qsTr("Internet está desactivado en Ciacco. Puedes seguir escuchando la pista si ya está cargada.")
        : remote && remoteComparison && !online
            ? qsTr("La búsqueda de letras en línea está desactivada. Puedes activarla en Ajustes → Biblioteca y Letras → Letras.")
        : remote ? (store.pluginLyricsUnavailableMessage || qsTr("La fuente no ofrece letra para esta pista.")) : ""

    readonly property var actions: {
        const result = [];
        if (canGenerate && !words && hasReference)
            result.push({id: "sync", icon: "sparkle", label: qsTr("Sincronizar esta letra"),
                         description: qsTr("Conserva la letra y ajusta cuándo aparece.")});
        if (!words && hasReference && canAlign && !canGenerate && needsInternetForAudio)
            result.push({id: "internet", icon: "settings", label: qsTr("Abrir ajustes de Internet")});
        if (timed)
            result.push({id: "studio", icon: "edit", label: qsTr("Ajustar tiempos en Studio")});
        if (words && canGenerate)
            result.push({id: "repair", icon: "sparkle", label: qsTr("Corregir tiempos"),
                         description: qsTr("El motor ajusta los tiempos sin cambiar la letra.")});
        if (searchLabel) result.push({id: "search", icon: "search", label: searchLabel});
        if (searchOnline)
            result.push({id: "lrclib", icon: "search", label: qsTr("Ver versiones en LRCLIB")});
        if (canGenerate)
            result.push({id: "generate", icon: "sparkle", label: hasReference
                         ? qsTr("Regenerar letra desde el audio") : qsTr("Generar letra desde el audio")});
        if (store.lyricsPreviousAvailable === true && !store.lyricsAligning)
            result.push({id: "restore-source", icon: "refresh", label: qsTr("Restaurar letra anterior")});
        return result;
    }

    readonly property var retry: {
        if (!errorText || !lastAction || lastAction.track !== trackKey) return null;
        return actions.find(item => item.id === lastAction.id) || null;
    }
    readonly property var modelManagement: canAlign && needsModel && downloadIntent
        ? [{id: modelAction, icon: "settings", label: installing ? qsTr("Cancelar descarga")
            : store.internetEnabled === false ? qsTr("Abrir ajustes de Internet")
            : qsTr("Descargar motor")}] : []
    // Highlight one real next step. An unavailable motor does not make
    // repair the recommendation over manual Studio or an available search.
    readonly property string recommendedId: {
        if (modelManagement.length) return modelAction;
        if (phase) return "";
        if (retry) return retry.id;
        const order = hasReference
            ? (canGenerate && !needsModel ? ["repair", "sync", "studio", "search"] : ["studio", "search"])
            : (generationState === "ready" ? ["generate", "search"] : ["search"]);
        return order.find(id => actions.some(item => item.id === id)) || "";
    }
    readonly property var offeredActions: {
        const options = (phase ? [] : (retry
            ? [{id: retry.id, icon: "refresh", label: qsTr("Reintentar: %1").arg(retry.label),
                description: retry.description}].concat(actions.filter(item => item.id !== retry.id))
            : actions)).concat(modelManagement);
        const next = options.find(item => item.id === recommendedId);
        return next ? [next].concat(options.filter(item => item.id !== recommendedId)) : options;
    }

    function runAction(action) {
        if (!available) return;
        if (action === modelAction && modelManagement.length) {
            if (action === "cancel-model") store.cancelLocalAlignDownload();
            else if (action === "internet") store.openInternetSettings();
            else store.prepareLocalAlignModel();
            return;
        }
        if (phase || !actions.some(item => item.id === action)) return;
        if (action === "internet") {
            assistantPanel.close();
            store.openInternetSettings();
            return;
        }
        if (action === "lrclib" || action === "restore-source") {
            assistantPanel.close();
            if (action === "lrclib") store.compareCurrentLyrics();
            else if (typeof store.restoreCurrentLyricsVersion === "function")
                store.restoreCurrentLyricsVersion();
            else store.restoreRemoteLyrics();
            return;
        }
        if (action === "studio") {
            lastAction = null;
            store.studioOpen = true;
            assistantPanel.close();
            return;
        }
        lastAction = {id: action, track: trackKey};
        if (action !== "search" && needsModel && (hasReference || canGenerate)) {
            // The alignment click exposes the download, but never starts it.
            if (assistantPanel.visible)
                panelScroll.forceActiveFocus(Qt.PopupFocusReason);
            return;
        }
        assistantPanel.close();
        const align = (repair, regenerate) => {
            if (typeof store.alignForStudio === "function") store.alignForStudio(repair, regenerate);
            else store.requestAlignment(repair, regenerate);
        };
        switch (action) {
        case "search":
            if (typeof store.openLyricsSearch === "function") store.openLyricsSearch();
            else if (online && typeof store.compareCurrentLyrics === "function") store.compareCurrentLyrics();
            else store.requestLyrics(false);
            break;
        case "sync": align(false, false); break;
        case "repair": align(true, false); break;
        case "generate": align(false, true); break;
        }
    }

    readonly property string fullTitleText: qsTr("Asistente de letras")
    readonly property bool fitsFullTitle: fullTitle.advanceWidth <= Math.max(0, width - 50)
    TextMetrics {
        id: fullTitle
        text: root.fullTitleText
        font.family: Theme.font
        font.pixelSize: 12
        font.weight: 550
    }
    GestureButton {
        id: trigger
        panelOpen: root.panelOpen
        textCue: false
        padding: 0
        objectName: "lyricsAssistantTrigger"
        anchors.fill: parent
        enabled: root.available
        visible: root.available && width > 30 && (!!root.stateLabel || root.offeredActions.length > 0 || !!root.syncBlockedHint)
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        text: root.width <= 164 && root.processing ? qsTr("En curso")
              : root.width <= 164 && root.searching ? qsTr("Buscando…")
              : root.stateLabel || (root.fitsFullTitle ? root.fullTitleText : qsTr("Asistente"))
        Accessible.name: root.fullTitleText
        Accessible.description: root.phaseLabel || root.stateLabel || qsTr("Buscar, generar o ajustar la letra de esta pista")
        ToolTip.visible: hovered && !root.fitsFullTitle && !root.stateLabel
        ToolTip.text: root.stateLabel ? qsTr("Asistente de letras · %1").arg(root.stateLabel) : root.fullTitleText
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
                transform: Translate {
                    y: trigger.hovered && Theme.motion ? -1 : 0
                    Behavior on y { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                }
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
                id: assistantLabel
                objectName: "lyricsAssistantLabel"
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
            readonly property var proposal: root.store.studioProposals?.[root.store.currentLyricsAlignment?.requestId]
            readonly property bool discardable: root.processing && !!proposal && !proposal.discarded
            visible: discardable || (root.phase ? root.modelManagement.length > 0 : !!root.errorText && root.offeredActions.length > 0)
            padding: 4
            text: discardable ? qsTr("Descartar propuesta") : root.phase ? qsTr("Modelo") : qsTr("Opciones")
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
                if (discardable) root.store.discardAlignmentProposal();
                else if (root.phase && root.modelManagement.length) root.runAction(root.modelAction);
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
            focus: true
            clip: true
            contentWidth: width
            contentHeight: body.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            Keys.onDownPressed: assistantPanel.focusAction(1)
            Keys.onUpPressed: assistantPanel.focusAction(-1)
            Keys.onTabPressed: assistantPanel.focusAction(1)
            Keys.onBacktabPressed: assistantPanel.focusAction(-1)
            Keys.onEscapePressed: event => {
                event.accepted = true;
                assistantPanel.close();
            }

            Column {
                id: body
                width: panelScroll.width
                spacing: 2

                Text {
                    width: parent.width - 9
                    visible: root.downloadIntent && (root.needsModel || !!root.store.localAlignActionError)
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    color: root.menuTextInk
                    text: root.installing ? (root.installLabel || qsTr("Preparando la descarga."))
                        : root.store.localAlignActionError || (root.store.internetEnabled === false
                          ? qsTr("El acceso a Internet está apagado.")
                          : qsTr("El motor se guarda en este equipo, en los datos de Ciacco. Puedes editar sin instalarlo."))
                }
                Text {
                    objectName: "lyricsAssistantSyncBlockedHint"
                    width: parent.width - 9
                    visible: !!root.syncBlockedHint && !(root.downloadIntent && (root.needsModel || !!root.store.localAlignActionError))
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    font.family: Theme.font
                    font.pixelSize: 12
                    color: root.menuTextInk
                    text: root.syncBlockedHint
                }
                Repeater {
                    id: rows
                    model: root.offeredActions

                    delegate: GestureButton {
                        id: action
                        textCue: false
                        required property var modelData
                        objectName: "lyricsAssistantAction-" + modelData.id
                        width: body.width - 7
                        height: Math.max(33, actionCopy.implicitHeight + 10)
                        hoverEnabled: true
                        focusPolicy: Qt.StrongFocus
                        text: modelData.label
                        readonly property bool recommended: modelData.id === root.recommendedId
                        Accessible.description: [recommended ? qsTr("Acción recomendada.") : "",
                                                modelData.description || ""].filter(Boolean).join(" ")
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
                            color: action.hovered || action.visualFocus ? root.menuHover
                                : action.recommended ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.19)
                                : "transparent"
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
                            Column {
                                id: actionCopy
                                anchors.left: glyph.right
                                anchors.leftMargin: 8
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 2

                                Text {
                                    objectName: "lyricsAssistantActionLabel"
                                    width: parent.width
                                    text: action.text
                                    font.family: Theme.font
                                    font.pixelSize: 13
                                    color: root.menuTextInk
                                    font.weight: action.recommended ? Font.DemiBold : Font.Normal
                                    elide: Text.ElideRight
                                }
                                Text {
                                    objectName: "lyricsAssistantActionDescription"
                                    width: parent.width
                                    text: action.modelData.description || ""
                                    visible: !!text
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    color: root.menuTextInk
                                    textFormat: Text.PlainText
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }
                }
            }
        }
    }

}
