import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Dedicated Lyrics & Local AI view: engine picker, real local model state,
// library pass and CLAP mood analysis. Mirrors v4.6.2 "Letras a tiempo".
Item {
    id: root

    required property var store

    readonly property var settings: store.settings || ({})
    readonly property string activePlan: settings.localSyncPlan || "lite"
    readonly property var status: store.localAlignStatus || ({})
    readonly property bool availabilityKnown: typeof status.supported === "boolean"
    readonly property bool supported: status.supported === true
    property bool showModelRequirements: false
    readonly property bool ready: status.ready === true
    readonly property bool removeBusy: store.localAlignRemoving === true
    readonly property bool busy: store.localAlignBusy === true || store.localAlignPreparing === true
    readonly property string state: status.state || "idle"
    readonly property bool mediumReady: status.mediumSupported === true
    readonly property var models: status.whisperModels || []
    readonly property var effectiveModel: Array.from(models).find(model => model.selected) || null
    readonly property string backend: status.whisperBackend || ""
    readonly property var modelChoices: {
        const all = Array.from(models || []);
        if (activePlan !== "lite") return all;
        const compact = ["ggml-tiny-q8_0.bin", "ggml-base-q8_0.bin", "ggml-small-q8_0.bin"];
        return all.filter(model => compact.includes(model.id));
    }

    property bool removeArmed: false
    property bool libraryArmed: false

    readonly property var engines: [
        {
            id: "lite",
            num: "01",
            name: qsTr("Lite"),
            profile: qsTr("LIGERO · CPU"),
            flow: qsTr("Letra existente → tiempos · Audio → letra"),
            specs: qsTr("Whisper compacto + ajuste de tiempos")
        },
        {
            id: "basic",
            num: "02",
            name: qsTr("Turbo"),
            profile: qsTr("ESCRITORIO · GPU OPCIONAL"),
            flow: qsTr("Audio → transcribe y alinea"),
            specs: qsTr("Modelo de voz configurable")
        },
        {
            id: "medium",
            num: "03",
            name: qsTr("Studio"),
            profile: qsTr("GPU NVIDIA · CUDA"),
            flow: qsTr("Audio → transcribe con Large v3 y ajusta los tiempos"),
            specs: qsTr("Requiere 5 GiB de memoria de vídeo")
        },
        {
            id: "auto",
            num: "04",
            name: qsTr("Smart"),
            profile: qsTr("AUTOMÁTICO"),
            flow: qsTr("Lite si hay letra · Whisper si falta"),
            specs: qsTr("Elige el método según la letra disponible")
        }
    ]

    function planDisplayName(id) {
        for (let i = 0; i < engines.length; ++i) {
            if (engines[i].id === id) return engines[i].name;
        }
        return "Smart";
    }

    readonly property bool internetBlocked: store.internetEnabled === false && !ready && !busy
    readonly property string stateLabel: {
        if (!availabilityKnown) return qsTr("Comprobando el motor…");
        if (!supported) return qsTr("Solo disponible en Windows");
        if (busy && state === "extracting") return qsTr("Instalando motor");
        if (busy) return qsTr("Descargando motor");
        if (internetBlocked) return qsTr("Internet desactivado en Ciacco");
        if (state === "error") return qsTr("La instalación falló");
        if (ready) return qsTr("Motor listo");
        return qsTr("Motor sin instalar");
    }

    readonly property string stateHint: {
        if (!supported) return qsTr("Solo disponible en Windows PC. En móvil, alinea en PC y envía con Sincronización LAN.");
        if (busy) return qsTr("Puedes seguir usando Ciacco mientras termina.");
        if (internetBlocked)
            return qsTr("Es un ajuste de Ciacco, independiente de si Windows marca la conexión como medida. Los modelos instalados siguen disponibles.");
        if (state === "error") return qsTr("Revisa el detalle antes de volver a intentarlo.");
        if (ready) return qsTr("Todo corre en tu equipo, sin subir el audio.");
        return qsTr("Descarga el modelo y los archivos de apoyo una vez. Después puedes trabajar con tus archivos sin conexión.");
    }

    function modelRecommendation(model) {
        if (model.allowed !== true) return "";
        if (model.id === "ggml-base-q8_0.bin" && activePlan === "lite") return qsTr("Recomendado para Lite");
        if (model.id === "ggml-large-v3-turbo-q8_0.bin" && activePlan === "basic") return qsTr("Recomendado para Turbo");
        if (model.id === "ggml-large-v3-turbo-q8_0.bin" && activePlan === "auto") return qsTr("Recomendado al transcribir");
        return "";
    }

    function modelExactSize(model) {
        const bytes = Number(model?.sizeBytes || 0);
        return bytes > 0 && isFinite(bytes)
            ? qsTr("%1 bytes").arg(bytes.toLocaleString(Qt.locale(), "f", 0)) : "";
    }

    function modelSize(model) {
        const bytes = Number(model?.sizeBytes || 0);
        if (bytes <= 0 || !isFinite(bytes)) return qsTr("Tamaño sin dato");
        const mb = (bytes / 1000000).toLocaleString(Qt.locale(), "f", 1);
        return model.downloaded ? qsTr("%1 MB en disco").arg(mb) : qsTr("%1 MB de descarga").arg(mb);
    }

    readonly property real downloadPercent: status.totalBytes > 0
        ? Math.max(0, Math.min(100, (status.downloadedBytes || 0) / status.totalBytes * 100)) : -1

    function formatBytes(bytes) {
        if (!isFinite(bytes) || bytes <= 0) return "0 MB";
        const mb = bytes / (1024 * 1024);
        return mb >= 1024 ? (mb / 1024).toFixed(1) + " GB" : Math.round(mb) + " MB";
    }

    function selectEngine(id) {
        if (!supported || busy || id === activePlan) return;
        if (id === "medium" && !mediumReady) {
            store.showToast(qsTr("Studio necesita una GPU NVIDIA dedicada de 5 GB o más"));
            return;
        }
        store.setSetting("localSyncPlan", id);
    }

    function selectModel(id) {
        if (!supported || busy) return;
        for (let i = 0; i < modelChoices.length; ++i) {
            const option = modelChoices[i];
            if (option.id === id) {
                if (!option.allowed || option.selected) return;
                store.setWhisperModel(id);
                return;
            }
        }
    }

    function armRemove() {
        if (removeArmed) {
            removeArmed = false;
            removeTimer.stop();
            store.removeLocalAlignModel();
            return;
        }
        removeArmed = true;
        removeTimer.restart();
    }

    function armLibrary() {
        if (!libraryArmed) {
            libraryArmed = true;
            libraryTimer.restart();
            return;
        }
        libraryArmed = false;
        libraryTimer.stop();
        store.startLibraryAlign();
    }

    Timer {
        id: removeTimer
        interval: 5000
        onTriggered: root.removeArmed = false
    }

    Timer {
        id: libraryTimer
        interval: 5000
        onTriggered: root.libraryArmed = false
    }

    Flickable {
        id: viewport
        objectName: "lyricsHubViewport"
        anchors.fill: parent
        contentWidth: width
        contentHeight: body.height + 48
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: body
            x: Theme.pagePadding
            y: 22
            width: parent.width - Theme.pagePadding * 2
            spacing: 24

            // ----- Editorial Masthead -----
            Item {
                width: parent.width
                height: Math.max(82, masthead.height + 14)

                Column {
                    id: masthead
                    anchors.left: parent.left
                    anchors.right: statusCol.left
                    anchors.rightMargin: 16
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4

                    Text {
                        text: qsTr("TU MÚSICA · IA LOCAL")
                        color: Theme.accent
                        font.family: Theme.font
                        font.pixelSize: 11
                        font.weight: 700
                        font.letterSpacing: 1.4
                    }

                    Text {
                        text: qsTr("Letras a tiempo")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 34
                        font.weight: 800
                        font.letterSpacing: -0.9
                    }

                    Text {
                        objectName: "lyricsHubIntro"
                        width: parent.width
                        text: qsTr("Lee la letra de la canción que suena o usa las herramientas de sincronización y edición.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                    }
                }

                Column {
                    id: statusCol
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3

                    Text {
                        anchors.right: parent.right
                        text: qsTr("MOTOR")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 600
                        font.letterSpacing: 1.1
                    }

                    Text {
                        anchors.right: parent.right
                        text: {
                            if (root.store.lyricsAligning) return qsTr("Alineando…");
                            if (root.busy) return qsTr("Instalando…");
                            if (!root.availabilityKnown) return qsTr("Comprobando…");
                            if (!root.supported) return qsTr("No disponible");
                            if (root.ready) return qsTr("%1 · Listo").arg(root.planDisplayName(root.activePlan));
                            return qsTr("Sin instalar");
                        }
                        color: root.store.lyricsAligning || root.busy
                               ? Theme.accent
                               : (root.ready ? Theme.success : Theme.muted)
                        font.family: Theme.editorial
                        font.pixelSize: 18
                        font.italic: true
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 8
                ActionButton {
                    objectName: "lyricsHubRead"
                    visible: !!root.store.currentTrack
                    text: qsTr("Ver letra de la canción actual")
                    icon: "lyrics"
                    primary: true
                    onClicked: root.store.openNowPlayingLyrics()
                }
                Text {
                    objectName: "lyricsHubNoTrack"
                    width: parent.width
                    visible: !root.store.currentTrack
                    text: qsTr("Reproduce una canción para leer su letra aquí, si está disponible.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    wrapMode: Text.Wrap
                }
                CollectionDiscoveryButton {
                    id: discovery
                    store: root.store
                    allowed: !root.store.currentTrack
                }
                ActionButton {
                    objectName: "lyricsHubSources"
                    visible: !root.store.currentTrack && !discovery.available
                    text: qsTr("Ver fuentes")
                    icon: "cloud"
                    onClicked: root.store.go("sources")
                }
            }

            // ----- Unsupported notice -----
            Rectangle {
                width: parent.width
                visible: root.availabilityKnown && !root.supported
                height: unsupportedCol.implicitHeight + 28
                radius: Theme.radiusMd
                color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.10)
                border.width: 1
                border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.32)

                Row {
                    id: unsupportedCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10

                    AppIcon {
                        width: 18
                        height: 18
                        anchors.verticalCenter: parent.verticalCenter
                        name: "warning"
                        color: Theme.warning
                    }

                    Column {
                        width: parent.width - 28
                        spacing: 8
                        Text {
                            width: parent.width
                            text: qsTr("La generación automática solo está disponible en Windows.")
                            wrapMode: Text.Wrap
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 13
                            font.weight: 600
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Puedes leer letras y corregir sus tiempos manualmente sin instalar el motor.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                        ActionButton {
                            objectName: "lyricsHubModelRequirements"
                            text: root.showModelRequirements ? qsTr("Ocultar modelos de Windows") : qsTr("Ver modelos de Windows")
                            icon: "info"
                            small: true
                            onClicked: root.showModelRequirements = !root.showModelRequirements
                        }
                        Column {
                            objectName: "lyricsHubModelProfiles"
                            width: parent.width
                            spacing: 4
                            visible: root.showModelRequirements
                            Repeater {
                                model: root.engines
                                Text {
                                    required property var modelData
                                    width: parent.width
                                    text: modelData.name + " · " + modelData.profile
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                }
                            }
                        }
                    }
                }
            }

            // ----- 2x2 Engine Selector Grid -----
            Column {
                objectName: "lyricsHubEngineChoices"
                visible: root.supported
                width: parent.width
                spacing: 12

                Column {
                    spacing: 2
                    Text {
                        text: qsTr("MOTOR DE LETRA")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 11
                        font.weight: 700
                        font.letterSpacing: 1.2
                    }
                    Text {
                        text: qsTr("Define qué modelo se usa al sincronizar o transcribir cada canción.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                    }
                }

                Grid {
                    width: parent.width
                    columns: width >= 660 ? 2 : 1
                    columnSpacing: 14
                    rowSpacing: 14

                    Repeater {
                        model: root.engines

                        Rectangle {
                            id: engineCard
                            ButtonGesture {
                                id: engineScore
                                hovered: cardMouse.containsMouse && !engineCard.disabled
                                held: cardMouse.pressed && !engineCard.disabled
                            }
                            activeFocusOnTab: !disabled
                            Accessible.role: Accessible.RadioButton
                            Accessible.checkable: true
                            Accessible.checked: selected
                            Accessible.name: modelData.name || modelData.id
                            Accessible.onPressAction: chooseEngine()
                            Keys.onSpacePressed: chooseEngine()
                            Keys.onReturnPressed: chooseEngine()
                            Keys.onEnterPressed: chooseEngine()
                            function chooseEngine() {
                                if (disabled) return;
                                engineScore.activate();
                                root.selectEngine(modelData.id);
                            }
                            required property var modelData
                            readonly property bool selected: root.activePlan === modelData.id
                            readonly property bool locked: modelData.id === "medium" && !root.mediumReady
                            readonly property bool disabled: !root.supported || root.busy || engineCard.locked

                            width: parent.columns === 2 ? (parent.width - 14) / 2 : parent.width
                            height: 152
                            radius: Theme.radiusLg
                            opacity: root.supported && !engineCard.locked ? 1 : 0.64
                            color: selected ? Theme.accentSoft : (cardMouse.containsMouse && !disabled ? Theme.glassCardHover : Theme.glassCard)
                            readonly property var cardSurface: Theme.surfaceOver(color,
                                Theme.uniteSurfaces([Theme.bg, Theme.bg], [Theme.ambient2Color, Theme.ambient2Color]))
                            readonly property color selectedInk: Theme.foregroundOn(Theme.accent,
                                cardSurface, 4.6, Theme.text)
                            readonly property color secondaryInk: Theme.foregroundOn(Theme.textSecondary,
                                cardSurface, 4.6, Theme.text)
                            border.width: selected ? 1.5 : 1
                            border.color: activeFocus ? Theme.focusRing : selected ? Theme.accent
                                                  : (cardMouse.containsMouse && !disabled ? Theme.glassBorderStrong : Theme.glassBorder)

                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Behavior on border.color { ColorAnimation { duration: Theme.durFast } }

                            Item {
                                anchors.fill: parent
                                anchors.margins: 18

                                Text {
                                    id: numLabel
                                    transform: Translate { y: -3 * engineScore.approach + 2 * engineScore.press }
                                    text: modelData.num
                                    color: selected ? engineCard.selectedInk : engineCard.secondaryInk
                                    font.family: Theme.editorial
                                    font.pixelSize: 20
                                    font.italic: true
                                }

                                Row {
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    spacing: 6

                                    AppIcon {
                                        visible: selected
                                        width: 14
                                        height: 14
                                        anchors.verticalCenter: parent.verticalCenter
                                        name: "check"
                                        gesture: engineScore
                                        color: Theme.accent
                                    }

                                    Text {
                                        visible: selected
                                        text: qsTr("Activo")
                                        color: engineCard.selectedInk
                                        font.family: Theme.font
                                        font.pixelSize: 12
                                        font.weight: 600
                                    }

                                    Text {
                                        visible: !selected && engineCard.locked
                                        text: qsTr("Requiere GPU")
                                        color: Theme.warning
                                        font.family: Theme.font
                                        font.pixelSize: 12
                                        font.weight: 600
                                    }

                                    Rectangle {
                                        visible: !selected && !engineCard.locked
                                        width: 14
                                        height: 14
                                        radius: 7
                                        color: "transparent"
                                        border.width: 1.5
                                        border.color: Theme.borderStrong
                                    }
                                }

                                Text {
                                    id: engineTitle
                                    anchors.top: numLabel.bottom
                                    anchors.topMargin: 4
                                    text: modelData.name
                                    color: Theme.text
                                    font.family: Theme.display
                                    font.pixelSize: 19
                                    font.weight: 700
                                }

                                Text {
                                    id: engineProfile
                                    anchors.top: engineTitle.bottom
                                    anchors.topMargin: 2
                                    text: modelData.profile
                                    color: engineCard.secondaryInk
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    font.weight: 600
                                    font.letterSpacing: 0.9
                                }

                                Text {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: engineSpecs.top
                                    anchors.bottomMargin: 3
                                    text: modelData.flow
                                    color: selected ? engineCard.selectedInk : Theme.text
                                    font.family: Theme.font
                                    font.pixelSize: 13
                                    font.weight: 500
                                    elide: Text.ElideRight
                                }

                                Text {
                                    id: engineSpecs
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    text: modelData.specs
                                    color: engineCard.secondaryInk
                                    font.family: Theme.mono
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                }
                            }

                            MouseArea {
                                id: cardMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: engineCard.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor
                                onClicked: engineCard.chooseEngine()
                            }
                        }
                    }
                }

                Text {
                    width: parent.width
                    text: qsTr("La separación de voz para mezclas densas sigue en desarrollo.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 11
                }
            }

            // ----- Engine & installation card -----
            Rectangle {
                visible: root.supported
                width: parent.width
                implicitHeight: installCol.implicitHeight + 36
                radius: Theme.radiusLg
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder

                Column {
                    id: installCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 18
                    spacing: 12

                    Column {
                        width: parent.width
                        spacing: 2
                        Text {
                            text: qsTr("Motor e instalación")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 16
                            font.weight: 700
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Perfil: %1").arg(root.planDisplayName(root.activePlan))
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }

                    Item {
                        width: parent.width
                        height: Math.max(stateCopy.implicitHeight, stateActions.height)

                        Column {
                            id: stateCopy
                            anchors.left: parent.left
                            anchors.right: stateActions.left
                            anchors.rightMargin: 16
                            spacing: 4

                            Row {
                                spacing: 8
                                Rectangle {
                                    width: 8
                                    height: 8
                                    radius: 4
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: root.busy ? Theme.accent
                                                     : (root.ready ? Theme.success
                                                                   : (root.state === "error" && !root.internetBlocked ? Theme.danger : Theme.muted))
                                }
                                Text {
                                    text: root.stateLabel
                                    color: Theme.text
                                    font.family: Theme.font
                                    font.pixelSize: 14
                                    font.weight: 600
                                }
                            }

                            Text {
                                width: parent.width
                                text: root.stateHint
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }

                        Row {
                            id: stateActions
                            anchors.right: parent.right
                            anchors.top: parent.top
                            spacing: 8
                            visible: root.supported

                            ActionButton {
                                visible: root.busy
                                text: qsTr("Cancelar")
                                icon: "close"
                                onClicked: root.store.cancelLocalAlignDownload()
                            }

                            ActionButton {
                                visible: !root.busy && root.ready
                                text: root.removeArmed ? qsTr("¿Borrar el modelo?") : qsTr("Borrar modelo")
                                icon: "trash"
                                destructive: root.removeArmed
                                enabled: !root.store.lyricsAligning && !root.store.aligningLibrary && !root.removeBusy
                                onClicked: root.armRemove()
                            }

                            ActionButton {
                                objectName: "downloadLyricsEngine"
                                visible: !root.busy && !root.ready && !root.internetBlocked
                                text: root.store.localAlignPreparing ? qsTr("Preparando…") : qsTr("Descargar motor")
                                icon: "download"
                                primary: true
                                enabled: !root.store.localAlignPreparing && !root.removeBusy
                                onClicked: root.store.prepareLocalAlignModel()
                            }

                            ActionButton {
                                objectName: "openLyricsInternetSettings"
                                visible: root.internetBlocked
                                text: qsTr("Ir a Ajustes")
                                icon: "settings"
                                onClicked: root.store.openInternetSettings()
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 6
                        visible: root.busy

                        Rectangle {
                            width: parent.width
                            height: 6
                            radius: 3
                            color: Theme.active

                            Rectangle {
                                width: parent.width * (root.downloadPercent >= 0 ? root.downloadPercent / 100 : 0)
                                height: parent.height
                                radius: 3
                                color: Theme.accent
                                visible: root.downloadPercent >= 0
                            }
                        }

                        Text {
                            width: parent.width
                            text: {
                                if (root.downloadPercent >= 0) {
                                    return qsTr("%1% · %2 de %3")
                                        .arg(Math.round(root.downloadPercent))
                                        .arg(root.formatBytes(root.status.downloadedBytes || 0))
                                        .arg(root.formatBytes(root.status.totalBytes || 0));
                                }
                                if ((root.status.downloadedBytes || 0) > 0) {
                                    return qsTr("%1 descargados").arg(root.formatBytes(root.status.downloadedBytes || 0));
                                }
                                return qsTr("Preparando descarga…");
                            }
                            color: Theme.textSecondary
                            font.family: Theme.mono
                            font.pixelSize: 12
                        }
                    }

                    Text {
                        width: parent.width
                        visible: text.length > 0
                        text: {
                            if (root.internetBlocked) return "";
                            const detail = String(root.state === "error" && root.status.error
                                ? root.status.error : root.store.localAlignActionError || "");
                            return detail.startsWith("conflict: ") ? detail.slice(10) : detail;
                        }
                        textFormat: Text.PlainText
                        color: Theme.danger
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    // Unfold the machine-specific selector only in the tools view.
                    Column {
                        width: parent.width
                        spacing: 8
                        visible: root.supported

                        Column {
                            width: parent.width
                            spacing: 4

                            Text {
                                width: parent.width
                                text: qsTr("Modelo de transcripción")
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }
                            Text {
                                width: parent.width
                                wrapMode: Text.Wrap
                                text: root.activePlan === "medium"
                                      ? qsTr("Studio usa un único modelo de voz.")
                                      : qsTr("Whisper crea una letra a partir del audio. Elegir un modelo no inicia una descarga.")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                            }
                        }

                        Text {
                            objectName: "lyricsHubSelectedModel"
                            width: parent.width
                            visible: !!root.effectiveModel
                            text: qsTr("Seleccionado: %1").arg(root.effectiveModel?.label || root.effectiveModel?.id || "")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.Wrap
                            textFormat: Text.PlainText
                        }
                        Text {
                            width: parent.width
                            visible: root.activePlan === "medium"
                            text: qsTr("%1. Large v3 f16 requiere una GPU NVIDIA con CUDA y al menos 5 GiB de memoria de vídeo. Cambia de perfil si quieres elegir otro modelo.")
                                .arg(root.modelSize(root.effectiveModel))
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }

                        Column {
                            width: parent.width
                            spacing: 6
                            visible: root.activePlan !== "medium"

                            Repeater {
                                model: root.modelChoices

                                Rectangle {
                                    id: modelRow
                                    objectName: "lyricsModel-" + modelData.id
                                    activeFocusOnTab: focusable
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.checkable: true
                                    Accessible.checked: active
                                    Accessible.name: modelData.label || modelData.id
                                    Accessible.description: [modelStatus.text, modelMeta.text, root.modelExactSize(modelData)].filter(Boolean).join(". ")
                                    Accessible.onPressAction: chooseModel()
                                    onActiveFocusChanged: if (activeFocus) {
                                        const y = mapToItem(viewport.contentItem, 0, 0).y;
                                        const next = y < viewport.contentY ? y - 8
                                            : y + height > viewport.contentY + viewport.height
                                                ? y + height - viewport.height + 8 : viewport.contentY;
                                        viewport.contentY = Math.max(0, Math.min(next, viewport.contentHeight - viewport.height));
                                    }
                                    Keys.onSpacePressed: chooseModel()
                                    Keys.onReturnPressed: chooseModel()
                                    Keys.onEnterPressed: chooseModel()
                                    function chooseModel() {
                                        if (!interactive) return;
                                        modelScore.activate();
                                        root.selectModel(modelData.id);
                                    }
                                    ButtonGesture {
                                        id: modelScore
                                        anchors.fill: parent
                                        cue: true
                                        hovered: modelMouse.containsMouse && modelRow.interactive
                                        held: modelMouse.pressed && modelRow.interactive
                                    }
                                    required property var modelData
                                    readonly property bool active: modelData.selected === true
                                    readonly property bool blocked: modelData.allowed !== true
                                    readonly property bool focusable: !blocked && !root.busy && root.supported
                                    readonly property bool interactive: focusable && !active

                                    width: parent.width
                                    height: Math.max(46, modelLabels.height + 16, modelMeta.height + 16)
                                    radius: Theme.radiusSm
                                    color: active ? Theme.accentSoft
                                                  : (modelMouse.containsMouse && interactive ? Theme.glassCardHover : Theme.glassInput)
                                    border.width: 1
                                    border.color: activeFocus ? Theme.focusRing : active ? Theme.accent : Theme.glassBorder

                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.leftMargin: 12
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 16
                                        height: 16
                                        radius: 8
                                        color: "transparent"
                                        border.width: 1.5
                                        border.color: modelRow.active ? Theme.accent : Theme.borderStrong

                                        Rectangle {
                                            visible: modelRow.active
                                            anchors.centerIn: parent
                                            width: 8
                                            height: 8
                                            radius: 4
                                            color: Theme.accent
                                        }
                                    }

                                    Column {
                                        id: modelLabels
                                        anchors.left: parent.left
                                        anchors.leftMargin: 40
                                        anchors.right: modelMeta.left
                                        anchors.rightMargin: 12
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 1

                                        Text {
                                            objectName: "lyricsModelName"
                                            width: parent.width
                                            text: modelRow.modelData.label || modelRow.modelData.id
                                            color: modelRow.blocked ? Theme.textSecondary : Theme.text
                                            font.family: Theme.font
                                            font.pixelSize: 13
                                            font.weight: 600
                                            wrapMode: Text.Wrap
                                            textFormat: Text.PlainText
                                        }
                                        Text {
                                            id: modelStatus
                                            objectName: "lyricsModelStatus"
                                            width: parent.width
                                            wrapMode: Text.Wrap
                                            textFormat: Text.PlainText
                                            text: {
                                                if (!modelRow.modelData.allowed)
                                                    return modelRow.modelData.reason || qsTr("No compatible con este equipo");
                                                const availability = modelRow.modelData.downloaded
                                                    ? qsTr("Descargado") : qsTr("Sin descargar");
                                                return [root.modelRecommendation(modelRow.modelData), availability]
                                                    .filter(Boolean).join(" · ");
                                            }
                                            color: modelRow.active ? Theme.accent
                                                                   : (!modelRow.modelData.allowed ? Theme.warning : Theme.muted)
                                            font.family: Theme.font
                                            font.pixelSize: 11
                                        }
                                    }

                                    Text {
                                        id: modelMeta
                                        objectName: "lyricsModelBytes"
                                        anchors.right: parent.right
                                        anchors.rightMargin: 12
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(implicitWidth, parent.width * 0.45)
                                        horizontalAlignment: Text.AlignRight
                                        text: root.modelSize(modelRow.modelData)
                                        ToolTip.visible: modelMetaHover.hovered && !!ToolTip.text
                                        ToolTip.text: root.modelExactSize(modelRow.modelData)
                                        HoverHandler { id: modelMetaHover }
                                        color: Theme.muted
                                        font.family: Theme.mono
                                        font.pixelSize: 11
                                        wrapMode: Text.Wrap
                                    }

                                    MouseArea {
                                        id: modelMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: modelRow.interactive ? Qt.PointingHandCursor : Qt.ArrowCursor
                                        onClicked: modelRow.chooseModel()
                                    }
                                }
                            }
                        }

                        Text {
                            width: parent.width
                            visible: root.activePlan !== "medium"
                            text: qsTr("Los modelos grandes sin Turbo o de precisión completa requieren una GPU NVIDIA con CUDA y 5 GiB de memoria de vídeo o más. Ciacco muestra qué modelos admite tu equipo.")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }

                    // Hardware & disk facts
                    Rectangle {
                        width: parent.width
                        visible: root.supported
                        height: hardwareCol.implicitHeight + 24
                        radius: Theme.radiusMd
                        color: Theme.glassInput
                        border.width: 1
                        border.color: Theme.glassBorder

                        Column {
                            id: hardwareCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.margins: 12
                            spacing: 2

                            Text {
                                text: root.status.gpuName
                                      ? root.status.gpuName
                                      : (root.status.gpuIntegrated || qsTr("Sin GPU dedicada"))
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }

                            Text {
                                width: parent.width
                                text: {
                                    const parts = [];
                                    if (root.status.gpuName) {
                                        if (root.status.gpuVramBytes > 0)
                                            parts.push(root.formatBytes(root.status.gpuVramBytes));
                                        if (root.status.gpuCuda) parts.push("CUDA");
                                    } else {
                                        if (root.status.gpuIntegrated) parts.push(qsTr("Gráfica integrada"));
                                        if (root.status.systemRamBytes > 0)
                                            parts.push(qsTr("%1 de RAM").arg(root.formatBytes(root.status.systemRamBytes)));
                                    }
                                    return parts.join(" · ");
                                }
                                visible: text.length > 0
                                color: Theme.muted
                                font.family: Theme.mono
                                font.pixelSize: 11
                            }

                            Text {
                                width: parent.width
                                text: {
                                    if (root.status.gpuName) {
                                        return root.backend === "cuda"
                                            ? qsTr("Whisper, wav2vec2 y el separador vocal usan la GPU.")
                                            : qsTr("Whisper usará CPU; wav2vec2 y el separador vocal usan la GPU vía DirectML.");
                                    }
                                    if (root.status.gpuIntegrated) {
                                        return qsTr("Whisper usará CPU; el separador y wav2vec2 usan la gráfica integrada (DirectML), más lenta.");
                                    }
                                    return qsTr("Sin GPU compatible, todo se procesa en CPU y puede tardar bastante más.");
                                }
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }
                    }

                    Row {
                        width: parent.width
                        visible: root.supported

                        Text {
                            width: parent.width - diskFree.implicitWidth - 12
                            text: qsTr("Windows 10/11 (64 bits), sin dependencias externas")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }

                        Text {
                            id: diskFree
                            visible: (root.status.freeDiskBytes || 0) > 0
                            text: qsTr("%1 libres").arg(root.formatBytes(root.status.freeDiskBytes || 0))
                            color: Theme.muted
                            font.family: Theme.mono
                            font.pixelSize: 11
                        }
                    }
                }
            }

            // ----- Repair + Library (two columns on wide layouts) -----
            Row {
                id: actionsRow
                width: parent.width
                spacing: 16
                readonly property bool twoColumns: width >= 720

                // Repair & current track
                Rectangle {
                    width: actionsRow.twoColumns ? (actionsRow.width - actionsRow.spacing) / 2 : actionsRow.width
                    height: repairCol.implicitHeight + 36
                    radius: Theme.radiusLg
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder

                    Column {
                        id: repairCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 18
                        spacing: 10

                        Column {
                            width: parent.width
                            spacing: 2
                            Text {
                                text: qsTr("Sincronización y estudio")
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 16
                                font.weight: 700
                            }
                            Text {
                                width: parent.width
                                text: qsTr("Alinea la pista que suena o edita los tiempos manualmente en Lyrics Studio.")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }

                        SettingRow {
                            width: parent.width
                            title: qsTr("Reparar tiempos automáticamente")
                            subtitle: qsTr("Si la primera pasada ancla pocas palabras, realinea el mismo texto sin usar los tiempos del .lrc.")
                            ToggleSwitch {
                                checked: root.settings.localLyricsRepair !== false
                                onToggled: function (value) { root.store.setSetting("localLyricsRepair", value); }
                            }
                        }

                        SettingRow {
                            width: parent.width
                            title: qsTr("Heurística karaoke")
                            subtitle: qsTr("Resaltado palabra por palabra cuando hay tiempos; línea a línea si no.")
                            ToggleSwitch {
                                checked: root.settings.karaokeHeuristic !== false
                                onToggled: function (value) { root.store.setSetting("karaokeHeuristic", value); }
                            }
                        }

                        Flow {
                            width: parent.width
                            spacing: 10

                            ActionButton {
                                text: root.store.lyricsAligning ? qsTr("Alineando pista…") : qsTr("Alinear pista actual")
                                icon: "sparkle"
                                primary: true
                                enabled: root.ready && root.store.currentTrack !== null && !root.store.lyricsAligning
                                onClicked: root.store.requestAlignment()
                            }

                            ActionButton {
                                text: qsTr("Abrir Lyrics Studio")
                                icon: "edit"
                                enabled: root.store.currentTrack !== null
                                onClicked: root.store.studioOpen = true
                            }
                        }

                        Text {
                            width: parent.width
                            visible: text.length > 0
                            text: root.store.lyricsAlignmentStatus
                            textFormat: Text.PlainText
                            color: root.store.lyricsAlignmentState === "failed" ? Theme.danger : Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                // Library pass
                Rectangle {
                    width: actionsRow.twoColumns ? (actionsRow.width - actionsRow.spacing) / 2 : actionsRow.width
                    height: libraryCol.implicitHeight + 36
                    radius: Theme.radiusLg
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder

                    Column {
                        id: libraryCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 18
                        spacing: 10

                        Column {
                            width: parent.width
                            spacing: 2
                            Text {
                                text: qsTr("Biblioteca")
                                color: Theme.text
                                font.family: Theme.display
                                font.pixelSize: 16
                                font.weight: 700
                            }
                            Text {
                                width: parent.width
                                text: qsTr("Una canción a la vez, sin bloquear la reproducción.")
                                color: Theme.textSecondary
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }

                        JobProgress {
                            width: parent.width
                            visible: root.store.aligningLibrary
                            store: root.store
                            job: root.store.alignLibraryJob
                            fallbackLabel: qsTr("Analizando letras")
                        }

                        Text {
                            width: parent.width
                            visible: root.store.alignLibraryJob !== null && !root.store.aligningLibrary
                                     && text.length > 0
                            text: {
                                const job = root.store.alignLibraryJob;
                                if (!job) return "";
                                if (job.state === "failed") return job.error || qsTr("El análisis de letras falló.");
                                return job.message || "";
                            }
                            color: root.store.alignLibraryJob && root.store.alignLibraryJob.state === "failed"
                                   ? Theme.danger : Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }

                        Text {
                            width: parent.width
                            text: qsTr("Recorre la biblioteca canción por canción y se detiene cuando tú quieras. Puede tardar horas.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }

                        Text {
                            width: parent.width
                            text: root.activePlan === "lite"
                                  ? qsTr("Lite usa Whisper compacto para crear la letra cuando falta y ahorra recursos al alinear.")
                                  : qsTr("%1 también crea la letra de las canciones que no tienen ninguna.").arg(root.planDisplayName(root.activePlan))
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }

                        ActionButton {
                            width: parent.width
                            primary: !root.libraryArmed
                            destructive: root.libraryArmed
                            icon: "refresh"
                            enabled: root.store.trackCount > 0 && root.supported
                                     && !root.store.aligningLibrary && !root.busy
                            text: {
                                if (root.store.trackCount === 0) return qsTr("La biblioteca está vacía");
                                if (root.libraryArmed) return qsTr("Confirmar análisis de %1 canciones").arg(root.store.trackCount);
                                if (root.store.aligningLibrary) return qsTr("Analizando letras…");
                                return qsTr("Analizar toda la biblioteca (%1)").arg(root.store.trackCount);
                            }
                            onClicked: root.armLibrary()
                        }

                        Text {
                            width: parent.width
                            visible: root.libraryArmed
                            text: qsTr("Pulsa otra vez para empezar. Se procesarán %1 canciones.").arg(root.store.trackCount)
                            color: Theme.warning
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

            // ----- Local AI: Mood CLAP -----
            Rectangle {
                width: parent.width
                implicitHeight: moodCol.implicitHeight + 36
                radius: Theme.radiusLg
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder

                Column {
                    id: moodCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 18
                    spacing: 12

                    Column {
                        width: parent.width
                        spacing: 2
                        Text {
                            text: qsTr("IA local · Análisis de ánimo (CLAP)")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 16
                            font.weight: 700
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Clasifica el ambiente y encuentra pistas similares sin subir tu música a la nube.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }

                    Row {
                        spacing: 12
                        Text {
                            text: qsTr("Cobertura:")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                        }
                        Text {
                            text: qsTr("%1 de %2 canciones analizadas").arg(root.store.moodTrackCount).arg(root.store.trackCount)
                            color: Theme.text
                            font.family: Theme.mono
                            font.pixelSize: 13
                            font.weight: 600
                        }
                    }

                    JobProgress {
                        width: parent.width
                        store: root.store
                        visible: root.store.moodJob !== null && root.store.isActive(root.store.moodJob)
                        job: root.store.moodJob
                        fallbackLabel: qsTr("Instalando modelo CLAP")
                    }

                    JobProgress {
                        width: parent.width
                        store: root.store
                        visible: root.store.analysisJob !== null && root.store.isActive(root.store.analysisJob)
                        job: root.store.analysisJob
                        fallbackLabel: qsTr("Analizando biblioteca")
                    }

                    Flow {
                        width: parent.width
                        spacing: 10

                        ActionButton {
                            text: root.store.analyzing ? qsTr("Analizando…") : qsTr("Analizar biblioteca")
                            icon: "mood"
                            primary: true
                            enabled: root.store.trackCount > 0 && !root.store.analyzing && !root.store.installingMood
                            onClicked: root.store.analyzeLibrary(false)
                        }

                        ActionButton {
                            text: root.store.installingMood ? qsTr("Instalando modelo…") : qsTr("Instalar / actualizar modelo CLAP")
                            icon: "download"
                            enabled: !root.store.installingMood && !root.store.analyzing
                            onClicked: root.store.installMoodModel()
                        }
                    }
                }
            }
        }
    }
}
