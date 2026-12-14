pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs as Dialogs
import Ciacco.Desktop

// "Fuentes" hub: included sources, installed plugins and advanced installs.
// Every action here is local; only explicit buttons reach the network.
Item {
    id: root

    required property var store
    objectName: "sourcesView"

    readonly property var settings: store.settings || ({})
    readonly property var installedPlugins: store.plugins || []
    readonly property var bundled: store.bundledPlugins || []
    // Group by the payload installed on disk, not the embedded ID alone.
    readonly property var included: bundled.filter(function (entry) {
        const info = root.findPlugin(entry.id);
        return !info || info.matchesBundled === true;
    })
    readonly property var registries: settings.pluginRegistries || []
    readonly property var marketplace: store.marketplacePlugins || []
    readonly property int activeCount: installedPlugins.filter(p => p.enabled === true).length
    readonly property real cardWidth: body.width >= 720 ? (body.width - 16) / 2 : body.width

    property string urlDraft: ""
    property string shaDraft: ""
    property string registryDraft: ""

    function isBundled(pluginId) {
        return bundled.some(m => m.id === pluginId);
    }

    function findPlugin(pluginId) {
        if (typeof store.pluginById === "function") return store.pluginById(pluginId);
        const list = store.plugins || [];
        for (let i = 0; i < list.length; ++i) {
            if (list[i].manifest && list[i].manifest.id === pluginId) return list[i];
        }
        return null;
    }

    function extraInstalled() {
        return installedPlugins.filter(p => p.manifest && (!isBundled(p.manifest.id) || p.matchesBundled !== true));
    }

    function iconFor(manifest) {
        if (manifest.id === "internet-radio") return "radio";
        if (manifest.id === "audius") return "sparkle";
        return "external";
    }

    function domainSummary(manifest) {
        const domains = (manifest.allowedDomains || []).slice();
        if (manifest.allowLocalhost === true) domains.push("localhost");
        if (domains.length === 0) return qsTr("Sin dominios externos declarados.");
        return qsTr("Acceso a %1.").arg(domains.join(", "));
    }

    function capabilityList(capabilities) {
        if (typeof store.pluginCapabilityLabels === "function")
            return store.pluginCapabilityLabels(capabilities);
        return capabilities || [];
    }

    function openSearchFor(pluginId) {
        const app = root.store;
        app.searchQuery = "";
        app.openSearch();
        app.searchPlugin(pluginId, "", "track", 0);
    }

    component Badge: Rectangle {
        id: badge
        property string label: ""
        width: badgeText.implicitWidth + 14
        height: 20
        radius: 4
        color: Theme.hover
        border.width: 1
        border.color: Theme.border
        Text {
            id: badgeText
            anchors.centerIn: parent
            text: badge.label
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 10
            font.weight: 600
        }
    }

    component FieldInput: Rectangle {
        id: field
        property alias text: input.text
        property string placeholder: ""
        property int echo: TextInput.Normal
        property var edited: null
        signal accepted()
        function clear() { input.text = ""; }
        width: parent.width
        height: 32
        radius: Theme.radiusSm
        color: Theme.searchBg
        border.width: 1
        border.color: input.activeFocus ? Theme.accentRing : Theme.borderStrong

        TextInput {
            id: input
            anchors.fill: parent
            anchors.leftMargin: 9
            anchors.rightMargin: 9
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            color: Theme.text
            font.family: Theme.mono
            font.pixelSize: 11
            selectByMouse: true
            echoMode: field.echo
            onTextEdited: if (field.edited) field.edited(text)
            onAccepted: field.accepted()
            Keys.onReturnPressed: function (event) {
                field.accepted();
                event.accepted = true;
            }

            Text {
                anchors.fill: parent
                verticalAlignment: Text.AlignVCenter
                text: field.placeholder
                color: Theme.faint
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
                visible: input.text.length === 0
            }
        }
    }

    component PluginCard: Rectangle {
        id: card
        required property var manifest
        property var info: null
        readonly property bool installed: !!info
        readonly property bool isActive: installed && info.enabled === true
        readonly property bool installingThis: root.store.pluginInstalling === true
                                                && root.store.pluginInstallingId === manifest.id
        objectName: "pluginCard-" + manifest.id
        readonly property bool replacement: installed && info.matchesBundled !== true && root.isBundled(manifest.id)
        readonly property bool needsConsent: manifest.sessionOnly === true && !isActive
        readonly property var capabilities: (manifest.capabilities || []).filter(function (cap) {
            return card.manifest.sessionOnly !== true || !["download", "import_playlists", "import_likes"].includes(cap);
        })
        readonly property var domains: manifest.allowedDomains || []
        readonly property var configSchema: manifest.configSchema || []
        readonly property var currentConfig: info ? (info.config || ({})) : ({})

        property bool consent: false
        property bool armedUninstall: false
        property bool editingConfig: false
        property var drafts: ({})

        width: root.cardWidth
        height: cardCol.implicitHeight + 36
        radius: Theme.radiusLg
        color: Theme.glassCard
        border.width: 1
        border.color: isActive ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.34)
                              : Theme.glassBorder

        // Never carry a prior checkmark or draft to another package.
        onInfoChanged: {
            editingConfig = false;
            armedUninstall = false;
            consent = false;
        }

        function resetDrafts() {
            const next = {};
            for (let i = 0; i < configSchema.length; ++i) {
                const field = configSchema[i];
                const existing = currentConfig[field.key];
                if (field.secret === true) {
                    next[field.key] = "";
                } else if (existing === undefined || existing === null) {
                    next[field.key] = "";
                } else if (typeof existing === "string") {
                    next[field.key] = existing;
                } else {
                    next[field.key] = JSON.stringify(existing);
                }
            }
            drafts = next;
        }

        function saveConfig() {
            const patch = {};
            for (let i = 0; i < configSchema.length; ++i) {
                const field = configSchema[i];
                const rawVal = String(drafts[field.key] || "");
                if (field.secret === true && rawVal.length === 0) continue;
                if (field.type === "json" && rawVal.trim().length > 0) {
                    try {
                        patch[field.key] = JSON.parse(rawVal);
                    } catch (e) {
                        root.store.showToast(qsTr("JSON inválido en ") + field.label);
                        return;
                    }
                } else if (field.type === "json") {
                    patch[field.key] = null;
                } else {
                    patch[field.key] = rawVal;
                }
            }
            if (root.store.setPluginConfig(card.manifest.id, card.isActive, patch)) {
                card.editingConfig = false;
            }
        }

        function requestUninstall() {
            if (card.armedUninstall) {
                disengage.stop();
                card.armedUninstall = false;
                root.store.uninstallPlugin(card.manifest.id);
            } else {
                card.armedUninstall = true;
                disengage.restart();
            }
        }

        Timer {
            id: disengage
            interval: 4000
            onTriggered: card.armedUninstall = false
        }

        Column {
            id: cardCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 18
            spacing: 10

            Item {
                width: parent.width
                height: Math.max(headRow.height, stateText.implicitHeight)

                Row {
                    id: headRow
                    anchors.left: parent.left
                    anchors.right: stateText.left
                    anchors.rightMargin: 12
                    spacing: 10

                    Rectangle {
                        width: 38
                        height: 38
                        radius: 8
                        color: Theme.hover
                        border.width: 1
                        border.color: Theme.border
                        AppIcon {
                            anchors.centerIn: parent
                            width: 18
                            height: 18
                            name: card.replacement ? "external" : root.iconFor(card.manifest)
                            color: Theme.textSecondary
                        }
                    }

                    Column {
                        width: parent.width - 48
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 1

                        Text {
                            width: parent.width
                            textFormat: Text.PlainText
                            text: card.manifest.name || card.manifest.id
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 17
                            font.weight: 700
                            elide: Text.ElideRight
                        }

                        Text {
                            width: parent.width
                            text: {
                                const parts = ["v" + card.manifest.version];
                                if (card.manifest.author) parts.push(card.manifest.author);
                                if (card.manifest.license) parts.push(card.manifest.license);
                                return parts.join(" · ");
                            }
                            textFormat: Text.PlainText
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }
                }

                Text {
                    id: stateText
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: card.installed
                          ? (card.isActive ? qsTr("Activa") : qsTr("Desactivada"))
                          : (card.installingThis ? qsTr("Instalando…") : qsTr("No instalada"))
                    color: card.installed && card.isActive ? Theme.success
                           : (card.installingThis ? Theme.accent : Theme.muted)
                    font.family: Theme.font
                    font.pixelSize: 11
                    font.weight: 600
                }
            }

            Text {
                width: parent.width
                visible: card.replacement
                text: qsTr("Paquete instalado en lugar de la copia incluida (%1).").arg(card.manifest.id)
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }

            Text {
                width: parent.width
                textFormat: Text.PlainText
                visible: (card.manifest.description || "").length > 0
                text: card.manifest.description || ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                lineHeight: 1.25
                wrapMode: Text.Wrap
            }

            Flow {
                width: parent.width
                spacing: 6
                Repeater {
                    model: root.capabilityList(card.capabilities)
                    Badge { required property var modelData; label: modelData }
                }
                Badge {
                    visible: card.manifest.sessionOnly === true
                    label: qsTr("Solo esta sesión")
                }
            }

            Rectangle {
                width: parent.width
                height: permCol.implicitHeight + 20
                radius: Theme.radiusSm
                color: Theme.glassInput
                border.width: 1
                border.color: Theme.border

                Column {
                    id: permCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 4

                    Row {
                        width: parent.width
                        spacing: 6

                        AppIcon {
                            width: 12
                            height: 12
                            anchors.verticalCenter: parent.verticalCenter
                            name: card.manifest.sessionOnly === true ? "info" : "wifi"
                            color: Theme.muted
                        }
                        Text {
                            width: parent.width - 18
                            text: {
                                let lines = root.domainSummary(card.manifest);
                                if (card.manifest.sessionOnly === true) {
                                    lines += " " + qsTr("Sin descargas ni importaciones. Las pistas no se guardan al cerrar.");
                                }
                                return lines;
                            }
                            textFormat: Text.PlainText
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.Wrap
                        }
                    }

                    Flow {
                        width: parent.width
                        spacing: 6
                        visible: !card.replacement && card.manifest.id === "audius"
                                 && card.domains.indexOf("api.audius.co") >= 0

                        ActionButton {
                            small: true
                            text: qsTr("Términos de la API")
                            onClicked: shell.openExternal("https://audius.co/documents/ApiTerms.pdf")
                        }
                        ActionButton {
                            small: true
                            text: qsTr("Privacidad")
                            onClicked: shell.openExternal("https://audius.co/documents/PrivacyPolicy.pdf")
                        }
                        ActionButton {
                            small: true
                            text: qsTr("Licencia OML")
                            onClicked: shell.openExternal("https://openaudiofoundation.org/open-music-license.pdf")
                        }
                    }
                }
            }

            // Consent for session-only external catalogs (Audius).
            Rectangle {
                width: parent.width
                visible: card.needsConsent
                height: consentItem.height + 20
                radius: Theme.radiusSm
                color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.10)
                border.width: 1
                border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.32)

                Item {
                    id: consentItem
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    height: Math.max(consentSwitch.height, consentCopy.implicitHeight)

                    ToggleSwitch {
                        id: consentSwitch
                        objectName: "pluginConsent-" + card.manifest.id
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        checked: card.consent
                        label: qsTr("Acepto usar el catálogo externo de ") + (card.manifest.name || card.manifest.id)
                        enabled: !root.store.pluginInstalling
                        onToggled: function (value) {
                            card.consent = value;
                            checked = Qt.binding(function () { return card.consent; });
                        }
                    }

                    Column {
                        id: consentCopy
                        anchors.left: consentSwitch.right
                        anchors.leftMargin: 10
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 2

                        Text {
                            width: parent.width
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            text: qsTr("Acepto usar %1").arg(card.manifest.name || card.manifest.id)
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 12
                            font.weight: 600
                        }
                        Text {
                            width: parent.width
                            text: qsTr("Al activarla, esta fuente podrá consultar los servidores indicados.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

            Row {
                visible: card.installed
                spacing: 8

                ToggleSwitch {
                    anchors.verticalCenter: parent.verticalCenter
                    objectName: "pluginEnabled-" + card.manifest.id
                    enabled: !root.store.pluginInstalling && (!card.needsConsent || card.consent)
                    checked: card.isActive
                    label: card.manifest.name || card.manifest.id
                    onToggled: function (value) {
                        const accepted = card.consent;
                        card.consent = false;
                        checked = Qt.binding(function () { return card.isActive; });
                        root.store.setPluginEnabled(card.manifest.id, value, accepted);
                    }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: card.isActive ? qsTr("Activada") : qsTr("Desactivada")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                }
            }

            Flow {
                width: parent.width
                spacing: 8

                ActionButton {
                    objectName: "pluginInstall-" + card.manifest.id
                    visible: !card.installed
                    text: card.installingThis ? qsTr("Instalando…")
                          : card.needsConsent ? qsTr("Instalar y activar") : qsTr("Instalar")
                    icon: "plus"
                    primary: true
                    enabled: !root.store.pluginInstalling
                             && (card.manifest.sessionOnly !== true || card.consent)
                    onClicked: {
                        const accepted = card.consent;
                        card.consent = false;
                        root.store.installBundledPlugin(card.manifest.id, accepted);
                    }
                }

                ActionButton {
                    visible: card.installed && card.configSchema.length > 0
                    text: card.editingConfig ? qsTr("Cerrar") : qsTr("Configurar")
                    small: true
                    onClicked: {
                        if (!card.editingConfig) card.resetDrafts();
                        card.editingConfig = !card.editingConfig;
                    }
                }

                ActionButton {
                    visible: card.installed && card.capabilities.indexOf("search") >= 0
                    text: qsTr("Buscar")
                    icon: "search"
                    small: true
                    enabled: card.isActive && !root.store.pluginSearching
                    onClicked: root.openSearchFor(card.manifest.id)
                }

                ActionButton {
                    visible: card.installed && card.capabilities.indexOf("import_likes") >= 0
                    text: qsTr("Importar Me gusta")
                    icon: "heart"
                    small: true
                    enabled: card.isActive
                    onClicked: root.store.importPluginLikes(card.manifest.id)
                }

                ActionButton {
                    visible: card.installed
                    text: card.armedUninstall ? qsTr("¿Desinstalar?") : qsTr("Desinstalar")
                    icon: "trash"
                    destructive: true
                    small: true
                    enabled: !root.store.pluginInstalling
                    onClicked: card.requestUninstall()
                }
            }

            Column {
                id: configForm
                width: parent.width
                spacing: 8
                visible: card.editingConfig

                Repeater {
                    model: card.configSchema

                    Column {
                        required property var modelData
                        width: configForm.width
                        spacing: 3

                        Text {
                            width: parent.width
                            wrapMode: Text.Wrap
                            textFormat: Text.PlainText
                            text: modelData.label + (modelData.required ? " *" : "")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                        }

                        Rectangle {
                            width: parent.width
                            height: 30
                            radius: Theme.radiusSm
                            color: Theme.searchBg
                            border.width: 1
                            border.color: cfgInput.activeFocus ? Theme.accentRing : Theme.borderStrong

                            TextInput {
                                id: cfgInput
                                anchors.fill: parent
                                anchors.leftMargin: 9
                                anchors.rightMargin: 9
                                verticalAlignment: TextInput.AlignVCenter
                                clip: true
                                echoMode: modelData.secret === true ? TextInput.Password : TextInput.Normal
                                color: Theme.text
                                font.family: Theme.mono
                                font.pixelSize: 11
                                selectByMouse: true
                                onTextEdited: card.drafts[modelData.key] = text

                                Connections {
                                    target: card
                                    function onEditingConfigChanged() {
                                        if (card.editingConfig) {
                                            cfgInput.text = card.drafts[modelData.key] || "";
                                        }
                                    }
                                }

                                Text {
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    text: modelData.secret === true
                                          ? (card.currentConfig[modelData.key] === "********"
                                             ? qsTr("Guardado (dejar vacío para mantener)")
                                             : qsTr("Introducir secreto"))
                                          : (modelData.type === "json" ? qsTr("JSON") : "")
                                    color: Theme.faint
                                    font.family: Theme.font
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                    visible: cfgInput.text.length === 0
                                }
                            }
                        }
                    }
                }

                ActionButton {
                    text: qsTr("Guardar configuración")
                    primary: true
                    small: true
                    onClicked: card.saveConfig()
                }
            }
        }
    }

    Dialogs.FileDialog {
        id: pluginFileDialog
        objectName: "sourcesPluginFileDialog"
        parentWindow: root.Window.window
        title: qsTr("Elegir plugin (.zip)")
        fileMode: Dialogs.FileDialog.OpenFile
        nameFilters: [qsTr("Plugins de Ciacco (*.zip)"), qsTr("Todos los archivos (*)")]
        acceptLabel: qsTr("Instalar")
        rejectLabel: qsTr("Cancelar")
        onAccepted: {
            const path = shell.localFolderPath(selectedFile);
            if (path.length > 0) {
                root.store.installPluginPath(path);
            } else {
                root.store.showToast(qsTr("No se pudo leer la ruta del archivo."));
            }
        }
    }

    Flickable {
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

            // ----- Masthead -----
            Item {
                width: parent.width
                height: 82

                Column {
                    anchors.left: parent.left
                    anchors.right: summaryCol.left
                    anchors.rightMargin: 16
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4

                    Text {
                        text: qsTr("TU MÚSICA · CONECTADA")
                        color: Theme.accent
                        font.family: Theme.font
                        font.pixelSize: 11
                        font.weight: 700
                        font.letterSpacing: 1.4
                    }

                    Text {
                        text: qsTr("Fuentes")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 34
                        font.weight: 800
                        font.letterSpacing: -0.9
                    }

                    Text {
                        width: parent.width
                        text: qsTr("Radio por internet, Audius y plugins para buscar, escuchar en streaming o importar tus listas.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }
                }

                Column {
                    id: summaryCol
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3

                    Text {
                        anchors.right: parent.right
                        text: qsTr("ACTIVAS")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 600
                        font.letterSpacing: 1.1
                    }

                    Text {
                        anchors.right: parent.right
                        text: root.activeCount + " / " + root.installedPlugins.length
                        color: root.activeCount > 0 ? Theme.success : Theme.muted
                        font.family: Theme.editorial
                        font.pixelSize: 18
                        font.italic: true
                    }
                }
            }

            // ----- Included sources -----
            Column {
                width: parent.width
                spacing: 12

                Column {
                    width: parent.width
                    spacing: 2

                    Text {
                        text: qsTr("Incluidas en Ciacco")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 18
                        font.weight: 700
                    }

                    Text {
                        width: parent.width
                        text: qsTr("Revisa los permisos y elige qué fuentes activar.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }

                Flow {
                    width: parent.width
                    spacing: 16

                    Repeater {
                        model: root.included

                        PluginCard {
                            required property var modelData
                            manifest: info ? info.manifest : modelData
                            info: root.findPlugin(modelData.id)
                        }
                    }
                }

                Text {
                    visible: root.included.length === 0
                    width: parent.width
                    text: qsTr("No hay más fuentes incluidas disponibles.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                }
            }

            // ----- Other installed sources -----
            Column {
                width: parent.width
                spacing: 12
                visible: root.extraInstalled().length > 0

                Text {
                    text: qsTr("Otras fuentes instaladas")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 18
                    font.weight: 700
                }

                Flow {
                    width: parent.width
                    spacing: 16

                    Repeater {
                        model: root.extraInstalled()

                        PluginCard {
                            required property var modelData
                            manifest: modelData.manifest || ({})
                            info: modelData
                        }
                    }
                }
            }

            // ----- Advanced -----
            Rectangle {
                width: parent.width
                implicitHeight: advancedCol.implicitHeight + 36
                radius: Theme.radiusLg
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder

                Column {
                    id: advancedCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 18
                    spacing: 12

                    Column {
                        width: parent.width
                        spacing: 2

                        Text {
                            text: qsTr("Avanzado")
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 16
                            font.weight: 700
                        }

                        Text {
                            width: parent.width
                            text: qsTr("Instala fuentes desde un archivo o URL, o añade catálogos de la comunidad.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }

                    SectionLabel { text: qsTr("Instalar desde archivo (.zip)") }

                    Row {
                        spacing: 8

                        ActionButton {
                            text: root.store.pluginInstalling ? qsTr("Instalando…") : qsTr("Elegir archivo…")
                            icon: "upload"
                            small: true
                            enabled: !root.store.pluginInstalling
                            onClicked: pluginFileDialog.open()
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: qsTr("Paquete .zip con manifest.json")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                        }
                    }

                    SectionLabel { text: qsTr("Instalar por URL directa") }

                    Row {
                        width: parent.width
                        spacing: 8

                        FieldInput {
                            id: urlInput
                            width: Math.max(140, parent.width - installUrlBtn.width - shaInput.width - 16)
                            objectName: "pluginPackageUrl"
                            placeholder: qsTr("URL de un paquete .zip")
                            edited: function (value) { root.urlDraft = value; }
                        }

                        FieldInput {
                            id: shaInput
                            width: 150
                            placeholder: qsTr("SHA-256 (opcional)")
                            edited: function (value) { root.shaDraft = value; }
                        }

                        ActionButton {
                            id: installUrlBtn
                            objectName: "pluginInstallUrl"
                            text: qsTr("Instalar")
                            primary: true
                            small: true
                            enabled: root.urlDraft.trim().length > 0 && !root.store.pluginInstalling
                            onClicked: {
                                if (!root.store.installPlugin(root.urlDraft, root.shaDraft)) return;
                                urlInput.clear();
                                shaInput.clear();
                                root.urlDraft = "";
                                root.shaDraft = "";
                            }
                        }
                    }

                    SectionLabel { text: qsTr("Catálogos de la comunidad") }

                    Column {
                        width: parent.width
                        spacing: 6

                        Text {
                            visible: root.registries.length === 0
                            width: parent.width
                            text: qsTr("No hay catálogos configurados. Añade la URL de un archivo registry.json.")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }

                        Repeater {
                            model: root.registries

                            Rectangle {
                                required property var modelData
                                width: parent.width
                                height: 34
                                radius: Theme.radiusSm
                                color: Theme.hover
                                border.width: 1
                                border.color: Theme.border

                                Text {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 10
                                    anchors.right: removeRegistry.left
                                    anchors.rightMargin: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData
                                    color: Theme.textSecondary
                                    font.family: Theme.mono
                                    font.pixelSize: 11
                                    elide: Text.ElideMiddle
                                }

                                ActionButton {
                                    id: removeRegistry
                                    anchors.right: parent.right
                                    anchors.rightMargin: 6
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr("Quitar")
                                    destructive: true
                                    small: true
                                    onClicked: root.store.removePluginRegistry(modelData)
                                }
                            }
                        }
                    }

                    Row {
                        width: parent.width
                        spacing: 8

                        FieldInput {
                            id: registryInput
                            width: Math.max(140, parent.width - addRegistryBtn.width - refreshMarketBtn.width - 16)
                            placeholder: qsTr("https://…/registry.json")
                            edited: function (value) { root.registryDraft = value; }
                            onAccepted: {
                                if (root.store.addPluginRegistry(root.registryDraft)) {
                                    registryInput.clear();
                                    root.registryDraft = "";
                                }
                            }
                        }

                        ActionButton {
                            id: addRegistryBtn
                            text: qsTr("Añadir")
                            small: true
                            enabled: root.registryDraft.trim().length > 0
                            onClicked: {
                                if (root.store.addPluginRegistry(root.registryDraft)) {
                                    registryInput.clear();
                                    root.registryDraft = "";
                                }
                            }
                        }

                        ActionButton {
                            id: refreshMarketBtn
                            text: root.store.marketplaceLoading ? qsTr("Cargando…") : qsTr("Actualizar")
                            icon: "refresh"
                            small: true
                            enabled: !root.store.marketplaceLoading
                            onClicked: root.store.fetchMarketplace()
                        }
                    }

                    Text {
                        visible: root.store.marketplaceLoading
                        width: parent.width
                        text: qsTr("Descargando índices de plugins…")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                    }

                    Text {
                        visible: !root.store.marketplaceLoading && root.store.marketplaceError.length > 0
                        width: parent.width
                        text: root.store.marketplaceError
                        color: Theme.danger
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        visible: !root.store.marketplaceLoading && root.store.marketplaceError.length === 0
                                 && root.marketplace.length === 0
                        width: parent.width
                        text: qsTr("Sin entradas. Añade un catálogo y pulsa Actualizar.")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 12
                    }

                    Repeater {
                        model: root.marketplace

                        Rectangle {
                            required property var modelData
                            readonly property bool installed: root.findPlugin(modelData.id) !== null
                            width: parent.width
                            height: marketItem.implicitHeight + 16
                            radius: Theme.radiusSm
                            color: Theme.hover
                            border.width: 1
                            border.color: Theme.border

                            Item {
                                id: marketItem
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                implicitHeight: Math.max(marketMeta.implicitHeight, marketInstall.height)

                                Column {
                                    id: marketMeta
                                    anchors.left: parent.left
                                    anchors.right: marketInstall.left
                                    anchors.rightMargin: 10
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 2

                                    Text {
                                        width: parent.width
                                        textFormat: Text.PlainText
                                        text: (modelData.name || modelData.id) + "  ·  v" + (modelData.version || "")
                                        color: Theme.text
                                        font.family: Theme.font
                                        font.pixelSize: 12
                                        font.weight: 600
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        visible: (modelData.description || "").length > 0
                                        width: parent.width
                                        textFormat: Text.PlainText
                                        text: modelData.description || ""
                                        color: Theme.textSecondary
                                        font.family: Theme.font
                                        font.pixelSize: 11
                                        wrapMode: Text.WordWrap
                                    }

                                    Text {
                                        width: parent.width
                                        textFormat: Text.PlainText
                                        text: root.capabilityList(modelData.capabilities).join(" · ")
                                              + ((modelData.allowedDomains || []).length > 0
                                                 ? (" · " + modelData.allowedDomains.join(", ")) : "")
                                        color: Theme.muted
                                        font.family: Theme.font
                                        font.pixelSize: 10
                                        elide: Text.ElideRight
                                    }
                                }

                                ActionButton {
                                    id: marketInstall
                                    objectName: "pluginInstallCatalog-" + modelData.id
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    small: true
                                    text: installed ? qsTr("Instalado") : qsTr("Instalar")
                                    primary: !installed
                                    enabled: !installed && !root.store.pluginInstalling
                                    onClicked: root.store.installPlugin(modelData.downloadUrl, modelData.sha256 || "")
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
