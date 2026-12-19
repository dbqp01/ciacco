pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs as Dialogs
import Ciacco.Desktop

// Browsing installed sources is local. Entering Discover can read catalogue indexes.
Item {
    id: root

    required property var store
    required property string appDataDir
    objectName: "sourcesView"
    property real chromeClearance: 0
    // Keep each service name and action together instead of adding columns
    // as the desktop grows. The header and detail share the inventory rail.
    readonly property real readingWidth: Math.max(1, Math.min(960, width - Theme.pagePadding * 2))
    property string pane: "installed"
    property int requestedPage: 0
    property string detailId: ""
    readonly property var inventory: extraInstalled().map(info => ({ manifest: info.manifest, info: info }))
        .concat(bundled.map(manifest => ({ manifest: manifest, info: findPlugin(manifest.id) })))
    readonly property var activeSources: inventory.filter(entry => {
        if (!internetEnabled || entry.info?.enabled !== true) return false;
        if (entry.manifest.service && entry.info.service?.state !== "running") return false;
        const feed = (entry.manifest.capabilities || []).includes("home") && typeof store.pluginHomeFor === "function"
            ? store.pluginHomeFor(entry.manifest.id) : null;
        return !feed?.loading && !feed?.error;
    })
    readonly property var detailEntry: detailId ? (inventory.find(entry => entry.manifest.id === detailId) || null) : null
    readonly property int page: Math.max(0, Math.min(requestedPage, inventoryPane.pageCount - 1))
    signal pageRequested(int page)

    // An uninstall can remove the selected card. Recover focus after the new inventory binds.
    onInventoryChanged: if (detailId) Qt.callLater(checkDetailSelection)
    function checkDetailSelection() {
        if (!detailId || detailEntry) return;
        detailId = "";
        installedTab.forceActiveFocus(Qt.TabFocusReason);
    }

    function showDetails(pluginId, reason) {
        detailId = pluginId;
        sourcesScroll.contentY = sourcesScroll.originY;
        detailBack.forceActiveFocus(reason);
    }

    function closeDetails() {
        if (!detailEntry) return false;
        const pluginId = detailId;
        detailId = "";
        focusTile(pluginId, Qt.TabFocusReason, true);
        return true;
    }

    function focusTile(pluginId, reason, useDetails) {
        const index = inventory.findIndex(entry => entry.manifest.id === pluginId);
        if (index >= 0) pageRequested(Math.floor(index / inventoryPane.capacity));
        Qt.callLater(function () {
            const card = inventoryCards.itemAt(index - root.page * inventoryPane.capacity);
            const target = useDetails ? card?.detailsAction : card?.primaryAction;
            if (target?.visible && target.enabled)
                target.forceActiveFocus(reason);
            else
                installedTab.forceActiveFocus(reason);
        });
    }
    readonly property bool internetEnabled: settings.internetEnabled !== false
    readonly property bool catalogueOnline: internetEnabled && settings.pluginCatalogueOnline !== false

    function selectPane(next) {
        if (pane === next) return;
        detailId = "";
        pane = next;
        sourcesScroll.contentY = sourcesScroll.originY;
        if (next === "discover" && typeof store.openPluginCatalog === "function")
            store.openPluginCatalog();
    }

    // appDataDir is the same profile root passed to the core (AppPaths::downloads_dir).
    readonly property string pluginDownloadsPath: {
        if (!appDataDir) return "";
        const path = appDataDir.replace(/[\\/]+$/, "") + "/downloads";
        return Qt.platform.os === "windows" ? path.replace(/\//g, "\\") : path;
    }

    readonly property var settings: store.settings || ({})
    readonly property var installedPlugins: store.plugins || []
    readonly property var bundled: store.bundledPlugins || []
    readonly property var registries: settings.pluginRegistries || []
    readonly property var marketplace: store.marketplacePlugins || []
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
        return installedPlugins.filter(p => p.manifest && !isBundled(p.manifest.id));
    }

    function catalogueEntryFor(pluginId) {
        const list = root.marketplace || [];
        for (let i = 0; i < list.length; ++i) {
            if (list[i] && list[i].id === pluginId) return list[i];
        }
        return null;
    }

    readonly property int updateCount: {
        let count = 0;
        const rows = extraInstalled();
        for (let i = 0; i < rows.length; ++i) {
            const info = rows[i];
            const entry = info?.manifest?.id ? catalogueEntryFor(info.manifest.id) : null;
            if (entry && entry.version && info.manifest.version !== entry.version)
                ++count;
        }
        return count;
    }

    // Product-authored local marks, never URLs or logos supplied by a manifest.
    function pluginMark(pluginId) {
        if (pluginId === "internet-radio") return Qt.resolvedUrl("../marks/internet-radio.svg");
        if (pluginId === "ytm-bridge") return Qt.resolvedUrl("../marks/community-bridge.svg");
        return "";
    }

    component PluginMark: Item {
        id: mark
        required property var manifest
        width: 36
        height: 36

        Image {
            id: artwork
            objectName: "sourceMarkImage-" + mark.manifest.id
            anchors.fill: parent
            source: root.pluginMark(mark.manifest.id)
            fillMode: Image.PreserveAspectFit
            visible: status === Image.Ready
        }
        Rectangle {
            objectName: "sourceMarkFallback-" + mark.manifest.id
            anchors.fill: parent
            visible: artwork.status !== Image.Ready
            radius: 8
            color: Theme.hover

            Text {
                anchors.centerIn: parent
                text: root.store.pluginMonogram(mark.manifest.name || mark.manifest.id || "")
                textFormat: Text.PlainText
                font.family: Theme.display
                font.weight: 700
                font.pixelSize: 13
                color: Theme.textSecondary
            }
        }
    }

    component QuietButton: Button {
        id: quiet
        property bool primary: false
        property bool selected: false
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        HoverHandler {
            enabled: quiet.enabled
            cursorShape: Qt.PointingHandCursor
        }
        leftPadding: 9
        rightPadding: 9
        implicitHeight: 32

        contentItem: Text {
            text: quiet.text
            textFormat: Text.PlainText
            font.family: Theme.font
            font.pixelSize: 13
            font.weight: quiet.primary || quiet.selected ? 650 : 500
            color: !quiet.enabled ? Theme.muted : quiet.primary || quiet.selected || quiet.hovered
                ? Theme.text : Theme.textSecondary
            opacity: quiet.enabled ? 1 : 0.65
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            radius: 5
            color: quiet.down || quiet.hovered ? Theme.hover : "transparent"
            border.width: quiet.visualFocus ? 1 : 0
            border.color: Theme.focusRing
            Rectangle {
                anchors.bottom: parent.bottom
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.max(0, parent.width - 18)
                height: 2
                color: Theme.text
                visible: quiet.selected
            }
        }
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                if (!event.isAutoRepeat) quiet.clicked();
                event.accepted = true;
            }
        }
    }

    function domainSummary(manifest) {
        const domains = manifest.allowedDomains || [];
        if (manifest.allowLocalhost === true) {
            const local = qsTr("Usa un servicio local que puede conectarse a Internet.");
            return domains.length ? local + " " + qsTr("Dominios declarados: %1.").arg(domains.join(", ")) : local;
        }
        if (domains.length === 0) return qsTr("No se conecta a ningún servidor externo.");
        return qsTr("Dominios permitidos: %1.").arg(domains.join(", "));
    }

    function capabilityList(capabilities) {
        if (typeof store.pluginCapabilityLabels === "function")
            return store.pluginCapabilityLabels(capabilities);
        return capabilities || [];
    }

    signal catalogueRequested(string pluginId, bool browse, bool keyboard)
    property var pendingReturn: null

    function rememberBrowsing(pluginId, keyboard) {
        return { fromSources: true, pane: pane, y: sourcesScroll.contentY, detailId: detailId,
                 pluginId: pluginId || "", keyboard: keyboard === true };
    }

    function resumeBrowsing(location) {
        if (!location?.fromSources) return false;
        pane = location.pane;
        detailId = location.detailId || "";
        if (pane === "installed" && !detailEntry) {
            if (location.pluginId)
                focusTile(location.pluginId, location.keyboard ? Qt.TabFocusReason : Qt.MouseFocusReason, false);
            return !!location.pluginId;
        }
        pendingReturn = location;
        returnTimer.restart();
        Qt.callLater(restoreLocation);
        return !!location.pluginId;
    }

    function restoreLocation(clampToEnd) {
        const location = pendingReturn;
        if (!location) return;
        const bottom = Math.max(sourcesScroll.originY,
            sourcesScroll.originY + sourcesScroll.contentHeight - sourcesScroll.height);
        if (!clampToEnd && location.y > bottom) return;
        pendingReturn = null;
        returnTimer.stop();
        sourcesScroll.contentY = Math.max(sourcesScroll.originY, Math.min(location.y, bottom));
        if (!location.pluginId) return;
        const action = detailLoader.item?.catalogueAction;
        if (action?.enabled && action.visible)
            action.forceActiveFocus(location.keyboard ? Qt.TabFocusReason : Qt.MouseFocusReason);
        else
            detailBack.forceActiveFocus(Qt.TabFocusReason);
    }

    Timer {
        id: returnTimer
        interval: 500
        onTriggered: root.restoreLocation(true)
    }

    function accountRequirementList(requirements) {
        if (!requirements) return [];
        const rows = [];
        if (requirements.catalog)
            rows.push(qsTr("Catálogo: %1").arg(requirements.catalog));
        if (requirements.audio)
            rows.push(qsTr("Audio: %1").arg(requirements.audio));
        if (requirements.lossless)
            rows.push(qsTr("Sin pérdida: %1").arg(requirements.lossless));
        if (requirements.import)
            rows.push(qsTr("Importación: %1").arg(requirements.import));
        return rows;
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
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
                visible: input.text.length === 0
            }
        }
    }

    component AccountRequirements: Column {
        id: requirements
        property var value: null
        readonly property var rows: root.accountRequirementList(value)
        visible: rows.length > 0
        width: parent ? parent.width : 0
        spacing: 2

        Repeater {
            model: requirements.rows
            Text {
                required property var modelData
                width: parent.width
                text: modelData
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
                lineHeight: 1.15
                wrapMode: Text.WordWrap
            }
        }
    }

    component PluginState: Rectangle {
        required property var manifest
        property var info: null
        readonly property bool installed: !!info
        readonly property bool isActive: installed && info.enabled === true
        readonly property bool managedService: manifest.service != null
        readonly property var serviceStatus: managedService && info ? (info.service || null) : null
        readonly property bool serviceConnected: managedService
            ? (installed && info.enabled === true && serviceStatus?.state === "running")
            : isActive
        readonly property bool serviceInstalled: !managedService || serviceStatus?.installed === true
        readonly property bool installingThis: root.store.pluginInstalling === true
                                                && root.store.pluginInstallingId === manifest.id
        readonly property bool busy: installingThis
            || (root.store.pluginConnecting === true && root.store.pluginConnectingId === manifest.id)
        readonly property var capabilities: manifest.capabilities || []
        readonly property var domains: manifest.allowedDomains || []
        readonly property var configSchema: manifest.configSchema || []
        readonly property var currentConfig: info ? (info.config || ({})) : ({})
        readonly property var feedState: installed && serviceConnected && capabilities.includes("home")
            && typeof root.store.pluginHomeFor === "function" ? root.store.pluginHomeFor(manifest.id) : null
        readonly property string connectionLabel: {
            if (busy) return installed ? qsTr("Conectando…") : qsTr("Instalando…");
            if (!installed) return qsTr("No instalada");
            if (!isActive && !managedService) return qsTr("Desactivada");
            if (!root.internetEnabled) return qsTr("Sin Internet");
            if (managedService && !serviceConnected) return root.store.pluginStateLabel(info);
            if (feedState?.loading) return qsTr("Comprobando…");
            if (feedState?.error) return qsTr("Sin respuesta");
            if (feedState?.health === "degraded") return qsTr("Conexión limitada");
            return serviceConnected ? qsTr("Activa") : qsTr("Desactivada");
        }
        readonly property var updateEntry: root.catalogueEntryFor(manifest.id)
        readonly property string updateVersion: updateEntry?.version || ""
        readonly property bool catalogueUpdate: installed && !!updateEntry
            && !!updateEntry.version && updateEntry.version !== (manifest.version || "0.1.0")
        readonly property bool canUpdate: catalogueUpdate && root.catalogueOnline
            && typeof root.store.hasPinnedCataloguePackage === "function"
            && root.store.hasPinnedCataloguePackage(updateEntry)
        readonly property bool updateConsentRequired: catalogueUpdate && managedService
        readonly property bool requiresConsent: (!installed && (manifest.sessionOnly === true || managedService))
                                                || updateConsentRequired
        readonly property bool browseAllowed: installed && serviceConnected && root.internetEnabled
            && !root.store.pluginSearching && (capabilities.includes("home") || capabilities.includes("search"))
        readonly property color statusInk: !root.internetEnabled ? Theme.muted
            : feedState?.error || serviceStatus?.state === "failed" ? Theme.warning
            : busy || feedState?.loading ? Theme.accentInk
            : serviceConnected ? Theme.success : Theme.muted
        radius: Theme.radiusLg
        color: Theme.glassCard
        border.width: 1
        border.color: Theme.glassBorder
    }

    component PluginTile: PluginState {
        id: tile
        readonly property bool canRetry: !!feedState?.error
        readonly property bool offersBrowse: browseAllowed && !canRetry
        readonly property bool hasDetailsLink: offersBrowse || canRetry
        readonly property alias primaryAction: tileAction
        readonly property Item detailsAction: hasDetailsLink ? labelAction : tileAction
        readonly property var auth: serviceConnected && root.internetEnabled && capabilities.includes("auth")
            ? root.store.pluginAuthFor(manifest.id) : null
        readonly property string briefStatus: {
            if (busy || !root.internetEnabled || !serviceConnected || feedState?.error
                    || feedState?.loading || feedState?.health === "degraded") return !installed && !busy
                        ? qsTr("No instalado") : connectionLabel;
            if (auth?.method === "guest") return qsTr("Invitado");
            if (auth?.authenticated === true) return qsTr("Conectado");
            return manifest.sessionOnly === true ? qsTr("Solo esta sesión") : connectionLabel;
        }
        objectName: "sourceTile-" + manifest.id
        height: inventoryPane.tileHeight
        color: rowHover.hovered ? Theme.hover : "transparent"
        border.width: 0
        radius: 5
        HoverHandler { id: rowHover }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.glassBorder
        }

        AbstractButton {
            id: labelAction
            objectName: tile.hasDetailsLink ? "sourceDetails-" + tile.manifest.id : ""
            // Clicking the name always opens details. Tabbing has no duplicate
            // stop when the right-hand action already opens the same screen.
            focusPolicy: tile.hasDetailsLink ? Qt.StrongFocus : Qt.NoFocus
            hoverEnabled: true
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            anchors.left: parent.left
            anchors.right: tileAction.left
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            height: parent.height - 7
            Accessible.ignored: !tile.hasDetailsLink
            Accessible.name: qsTr("Detalles y permisos de %1").arg(tileTitle.text)
            ToolTip.visible: hovered
            ToolTip.delay: 520
            ToolTip.text: tileTitle.truncated ? tileTitle.text : Accessible.name
            background: Rectangle {
                color: "transparent"
                radius: 5
                border.width: labelAction.visualFocus ? 1 : 0
                border.color: Theme.focusRing
            }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    if (!event.isAutoRepeat) labelAction.clicked();
                    event.accepted = true;
                }
            }
            onClicked: root.showDetails(tile.manifest.id, visualFocus ? Qt.TabFocusReason : Qt.MouseFocusReason)

            contentItem: Item {
                PluginMark {
                    id: mark
                    x: 6
                    anchors.verticalCenter: parent.verticalCenter
                    manifest: tile.manifest
                }
                Column {
                    anchors.left: mark.right
                    anchors.leftMargin: 12
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2
                    Text {
                        id: tileTitle
                        objectName: "sourceTileTitle-" + tile.manifest.id
                        width: parent.width
                        text: tile.manifest.name || tile.manifest.id
                        textFormat: Text.PlainText
                        font.family: Theme.display
                        font.pixelSize: 15
                        font.weight: 650
                        font.underline: labelAction.hovered
                        color: Theme.text
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                    }
                    Text {
                        objectName: "sourceStatus-" + tile.manifest.id
                        width: parent.width
                        text: tile.briefStatus
                        textFormat: Text.PlainText
                        font.family: Theme.font
                        font.pixelSize: 12
                        color: !root.internetEnabled || !tile.serviceConnected ? Theme.textSecondary : tile.statusInk
                        elide: Text.ElideRight
                    }
                }
            }
        }

        QuietButton {
            id: tileAction
            objectName: tile.offersBrowse ? "pluginExplore-" + tile.manifest.id
                : tile.canRetry ? "sourceRetry-" + tile.manifest.id : "sourceDetails-" + tile.manifest.id
            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            text: tile.offersBrowse
                ? (tile.capabilities.includes("home") ? qsTr("Explorar") : qsTr("Buscar"))
                : tile.canRetry ? qsTr("Reintentar") : !tile.installed ? qsTr("Revisar") : qsTr("Detalles")
            primary: tile.offersBrowse
            enabled: !tile.canRetry || (root.internetEnabled && !tile.feedState?.loading)
            Accessible.name: qsTr("%1: %2").arg(tileTitle.text).arg(text)
            onClicked: {
                if (tile.offersBrowse)
                    root.catalogueRequested(tile.manifest.id, tile.capabilities.includes("home"), visualFocus);
                else if (tile.canRetry)
                    root.store.refreshPluginHome(true, false, tile.manifest.id);
                else
                    root.showDetails(tile.manifest.id, visualFocus ? Qt.TabFocusReason : Qt.MouseFocusReason);
            }
        }
    }

    component PluginCard: PluginState {
        id: card
        readonly property alias catalogueAction: browseAction
        objectName: "sourceCard-" + manifest.id
        property bool consent: false
        property bool armedUninstall: false
        property bool editingConfig: false
        property var drafts: ({})

        width: parent?.width ?? 0
        height: cardCol.implicitHeight + 28

        onInstalledChanged: {
            editingConfig = false;
            armedUninstall = false;
            consent = false;
        }
        onCatalogueUpdateChanged: consent = false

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
            anchors.margins: 14
            spacing: 8

            Item {
                width: parent.width
                height: Math.max(headRow.height, stateText.implicitHeight)

                Row {
                    id: headRow
                    anchors.left: parent.left
                    anchors.right: stateText.left
                    anchors.rightMargin: 12
                    spacing: 10

                    PluginMark {
                        manifest: card.manifest
                        width: 38
                        height: 38
                    }

                    Column {
                        width: parent.width - 48
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 1

                        Text {
                            width: parent.width
                            text: card.manifest.name || card.manifest.id
                            color: Theme.text
                            font.family: Theme.display
                            font.pixelSize: 17
                            font.weight: 700
                            textFormat: Text.PlainText
                            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                        }

                        Text {
                            width: parent.width
                            text: {
                                const parts = ["v" + (card.manifest.version || "0.1.0")];
                                if (card.manifest.author) parts.push(card.manifest.author);
                                if (card.catalogueUpdate)
                                    parts.push(qsTr("Catálogo v%1").arg(card.updateVersion));
                                return parts.join(" · ");
                            }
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
                    objectName: "sourceDetailStatus-" + card.manifest.id
                    text: card.connectionLabel
                    color: card.statusInk
                    Behavior on color { ColorAnimation { duration: Theme.durFast } }
                    font.family: Theme.font
                    font.pixelSize: 11
                    font.weight: 600
                }
            }

            Text {
                objectName: "sourceCommunity-" + card.manifest.id
                visible: card.manifest.id === "ytm-bridge"
                width: parent.width
                text: qsTr("Conector comunitario para YouTube Music. No es una integración oficial.")
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
            }

            // Consent for session-only external catalogs and managed services.
            Rectangle {
                width: parent.width
                visible: card.requiresConsent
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
                        label: card.updateConsentRequired
                            ? qsTr("Acepto descargar y ejecutar la actualización de ")
                              + (card.manifest.name || card.manifest.id)
                            : card.managedService
                                ? qsTr("Acepto descargar y ejecutar el servicio de ")
                                  + (card.manifest.name || card.manifest.id)
                                : qsTr("Acepto usar el catálogo externo de ")
                                  + (card.manifest.name || card.manifest.id)
                        onToggled: function (value) { card.consent = value; }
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
                            wrapMode: Text.WordWrap
                            text: (card.updateConsentRequired ? qsTr("Antes de actualizar ")
                                                              : qsTr("Antes de activar "))
                                  + (card.manifest.name || card.manifest.id)
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 12
                            font.weight: 600
                        }
                        Text {
                            width: parent.width
                            text: card.updateConsentRequired
                                ? qsTr("Se descargarán los artefactos de la nueva versión, se verificará su SHA-256 y se reiniciará el servicio local supervisado. Tu configuración y sesión se conservan.")
                                : card.managedService
                                    ? qsTr("Se descargarán los artefactos declarados por el proveedor, se verificará su SHA-256 y se ejecutará un proceso local supervisado. Solo continúa si aceptas su licencia y origen.")
                                    : qsTr("Es un catálogo público externo. Se busca en línea y solo se reproduce durante esta sesión: no se descarga, importa ni guarda nada al cerrar Ciacco.")
                            textFormat: Text.PlainText
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: root.domainSummary(card.manifest)
                            textFormat: Text.PlainText
                            wrapMode: Text.WordWrap
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                        }
                    }
                }
            }

            Row {
                visible: card.installed
                spacing: 8

                ToggleSwitch {
                    objectName: "sourceEnable-" + card.manifest.id
                    anchors.verticalCenter: parent.verticalCenter
                    checked: card.managedService ? card.serviceConnected : card.isActive
                    enabled: !card.busy && (!card.managedService || root.internetEnabled || checked)
                    label: card.manifest.name || card.manifest.id
                    onToggled: function (value) {
                        if (card.managedService && !value) {
                            root.store.disconnectPlugin(card.manifest.id);
                        } else if (card.managedService) {
                            root.store.connectPlugin(card.manifest.id);
                        } else {
                            root.store.setPluginEnabled(card.manifest.id, value);
                        }
                    }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: card.managedService ? qsTr("Servicio de la fuente") : qsTr("Usar esta fuente")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                }
            }

            Flow {
                width: parent.width
                spacing: 8

                ActionButton {
                    objectName: "pluginUpdate-" + card.manifest.id
                    visible: card.catalogueUpdate
                    text: card.busy ? qsTr("Actualizando…")
                        : qsTr("Actualizar a v%1").arg(card.updateVersion)
                    icon: "refresh"
                    primary: true
                    small: true
                    enabled: card.canUpdate && !card.busy && !root.store.pluginInstalling
                        && (!card.updateConsentRequired || card.consent)
                    onClicked: {
                        const started = card.managedService
                            && typeof root.store.installCatalogueAndConnect === "function"
                            ? root.store.installCatalogueAndConnect(card.updateEntry)
                            : root.store.installMarketplacePlugin(card.updateEntry);
                        if (!started)
                            root.store.showToast(qsTr("No se pudo iniciar la actualización."));
                    }
                }

                ActionButton {
                    objectName: "sourceServiceStop-" + card.manifest.id
                    visible: card.installed && card.managedService && card.serviceConnected
                    text: qsTr("Detener")
                    icon: "pause"
                    small: true
                    enabled: !card.busy
                    onClicked: root.store.disconnectPlugin(card.manifest.id)
                }

                ActionButton {
                    objectName: "sourceServiceConnect-" + card.manifest.id
                    visible: card.installed && card.managedService && !card.serviceConnected
                    text: card.busy ? qsTr("Conectando…")
                        : card.serviceStatus?.state === "failed" ? qsTr("Reintentar") : qsTr("Conectar")
                    icon: card.serviceStatus?.state === "failed" ? "refresh" : "play"
                    primary: true
                    small: true
                    enabled: root.internetEnabled && !card.busy
                    onClicked: root.store.connectPlugin(card.manifest.id)
                }

                ActionButton {
                    objectName: "pluginInstall-" + card.manifest.id
                    visible: !card.installed
                    text: card.installingThis ? qsTr("Instalando…") : qsTr("Instalar")
                    icon: "plus"
                    primary: true
                    enabled: !root.store.pluginInstalling
                             && !card.busy
                             && (!card.managedService || root.internetEnabled)
                             && ((card.manifest.sessionOnly !== true && !card.managedService)
                                 || card.consent)
                    onClicked: {
                        if (card.managedService) {
                            root.store.connectStreamingProvider({
                                id: card.manifest.id,
                                origin: "bundled",
                                manifest: card.manifest
                            });
                        } else {
                            root.store.installBundledPlugin(card.manifest.id);
                        }
                    }
                }

                ActionButton {
                    id: browseAction
                    objectName: "pluginExplore-" + card.manifest.id
                    readonly property bool hasHome: card.capabilities.includes("home")
                    visible: card.installed && (hasHome || card.capabilities.includes("search"))
                    text: hasHome ? qsTr("Explorar") : qsTr("Buscar")
                    icon: "search"
                    small: true
                    enabled: card.browseAllowed
                    primary: enabled && !card.editingConfig
                    onClicked: root.catalogueRequested(card.manifest.id, hasHome, visualFocus)
                }

                ActionButton {
                    visible: card.installed && card.configSchema.length > 0
                    text: card.editingConfig ? qsTr("Cerrar") : qsTr("Configurar")
                    panelOpen: card.editingConfig
                    small: true
                    onClicked: {
                        if (!card.editingConfig) card.resetDrafts();
                        card.editingConfig = !card.editingConfig;
                    }
                }

                ActionButton {
                    visible: card.installed && card.capabilities.indexOf("import_likes") >= 0
                    text: qsTr("Importar Me gustos")
                    icon: "heart"
                    small: true
                    enabled: card.serviceConnected
                        && root.store.pluginLibraryImportAvailable(card.manifest.id)
                    onClicked: root.store.importPluginLikes(card.manifest.id)
                }

                ActionButton {
                    visible: card.installed && card.capabilities.indexOf("import_subscriptions") >= 0
                    text: qsTr("Importar suscripciones")
                    small: true
                    enabled: card.serviceConnected
                        && root.store.pluginLibraryImportAvailable(card.manifest.id)
                    onClicked: root.store.importPluginSubscriptions(card.manifest.id)
                }

                ActionButton {
                    visible: card.installed
                    objectName: "sourceUninstall-" + card.manifest.id
                    text: card.armedUninstall ? qsTr("¿Desinstalar?") : qsTr("Desinstalar")
                    icon: "trash"
                    destructive: true
                    small: true
                    onClicked: card.requestUninstall()
                }

            }

            Row {
                width: parent.width
                spacing: 8
                visible: !!card.feedState?.error
                Text {
                    objectName: "sourceProblem-" + card.manifest.id
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(1, parent.width - sourceRetry.width - parent.spacing)
                    text: card.feedState?.error || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                }
                ActionButton {
                    id: sourceRetry
                    anchors.verticalCenter: parent.verticalCenter
                    objectName: "sourceRetry-" + card.manifest.id
                    text: qsTr("Reintentar")
                    small: true
                    enabled: root.internetEnabled && !card.feedState?.loading
                    onClicked: root.store.refreshPluginHome(true, false, card.manifest.id)
                }
            }

            PluginAccountPanel {
                width: parent.width
                store: root.store
                pluginId: card.manifest.id
                compact: true
            }

            Rectangle {
                objectName: "pluginUpdateNotice-" + card.manifest.id
                visible: card.catalogueUpdate
                width: parent.width
                height: updateNoticeText.implicitHeight + 16
                radius: Theme.radiusSm
                color: Theme.accentSoft
                border.width: 1
                border.color: Theme.accentRing

                Text {
                    id: updateNoticeText
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    text: card.managedService
                          ? qsTr("Nueva versión v%1 disponible. Se verificará su SHA-256 y se reiniciará el servicio conservando tu configuración y sesión.").arg(card.updateVersion)
                          : qsTr("Nueva versión v%1 disponible en el catálogo.").arg(card.updateVersion)
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
            }

            Text {
                objectName: "sourceDescription-" + card.manifest.id
                width: parent.width
                visible: (card.manifest.description || "").length > 0
                text: card.manifest.description || ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                textFormat: Text.PlainText
                lineHeight: 1.15
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            }

            Text {
                objectName: "sourceLicense-" + card.manifest.id
                width: parent.width
                visible: !!card.manifest.license
                text: qsTr("Licencia: %1").arg(card.manifest.license || "")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
            }

            AccountRequirements {
                value: card.manifest.accountRequirements || null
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

                    Text {
                        objectName: "sourcePermissionsHeading-" + card.manifest.id
                        width: parent.width
                        text: qsTr("Permisos de conexión")
                        font.family: Theme.font
                        font.pixelSize: 11
                        font.weight: 600
                        color: Theme.text
                        wrapMode: Text.WordWrap
                    }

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
                            objectName: "sourcePermissions-" + card.manifest.id
                            width: parent.width - 18
                            text: {
                                let lines = root.domainSummary(card.manifest);
                                if (card.manifest.sessionOnly === true) {
                                    lines += " " + qsTr("Lo reproducido con esta fuente no se conserva al cerrar Ciacco.");
                                }
                                return lines;
                            }
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }

                    Flow {
                        width: parent.width
                        spacing: 6
                        visible: card.domains.indexOf("api.audius.co") >= 0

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

            // Managed sidecars are downloaded only after explicit consent and
            // run under the host's process supervisor with a verifiable hash.
            Rectangle {
                visible: card.managedService
                width: parent.width
                height: serviceCol.implicitHeight + 20
                radius: Theme.radiusSm
                color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.10)
                border.width: 1
                border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.32)

                Column {
                    id: serviceCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 4

                    Text {
                        width: parent.width
                        text: qsTr("Servicio externo gestionado") + (card.manifest.license
                              ? " · " + card.manifest.license : "")
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 12
                        font.weight: 600
                        wrapMode: Text.WordWrap
                    }
                    Text {
                        width: parent.width
                        text: qsTr("El host descarga los artefactos declarados, verifica su SHA-256, los instala aparte del núcleo MIT y supervisa el proceso local.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                    Text {
                        visible: !!card.serviceStatus
                        width: parent.width
                        text: card.serviceStatus
                              ? (qsTr("Estado: ") + root.store.pluginStateLabel(card.info)
                                 + (card.serviceStatus.health ? " · " + card.serviceStatus.health : "")
                                 + (card.serviceStatus.artifactCount ? " · "
                                    + qsTr("%1 artefactos").arg(card.serviceStatus.artifactCount) : ""))
                              : ""
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                    Text {
                        objectName: "sourceServiceError-" + card.manifest.id
                        visible: !!card.serviceStatus?.error
                        width: parent.width
                        text: card.serviceStatus?.error || ""
                        textFormat: Text.PlainText
                        color: Theme.warning
                        font.family: Theme.font
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                }
            }

            Column {
                id: configFields
                width: parent?.width ?? 0
                spacing: 8
                visible: card.editingConfig

                Repeater {
                    model: card.configSchema

                    Column {
                        required property var modelData
                        width: configFields.width
                        spacing: 3

                        Text {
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
                                    color: Theme.muted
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

    component CatalogueCard: Rectangle {
        id: listing

        required property var entry
        readonly property var installed: root.findPlugin(entry.id)
        readonly property bool outdated: !!installed && installed.manifest.version !== entry.version
        readonly property bool canInstall: !installed || outdated
        readonly property bool pinned: typeof root.store.hasPinnedCataloguePackage === "function"
            && root.store.hasPinnedCataloguePackage(entry)
        readonly property bool requiresService: typeof root.store.catalogueRequiresService === "function"
            && root.store.catalogueRequiresService(entry)
        readonly property bool needsConsent: requiresService || entry.sessionOnly === true
        readonly property bool installing: root.store.pluginInstalling && root.store.pluginInstallingId === entry.id
        property bool consent: false

        objectName: "sourcesCatalogueCard-" + entry.id
        width: root.cardWidth
        height: listingContent.implicitHeight + 32
        radius: Theme.radiusLg
        color: listingHover.hovered ? Theme.glassCardHover : Theme.glassCard
        border.width: 1
        border.color: listingHover.hovered ? Theme.glassBorderStrong : Theme.glassBorder
        HoverHandler { id: listingHover }
        transform: Translate {
            y: Theme.motion && listingHover.hovered ? -2 : 0
            Behavior on y { NumberAnimation { duration: Theme.motion ? 240 : 0; easing.type: Easing.OutBack; easing.overshoot: 1.35 } }
        }
        Behavior on color { ColorAnimation { duration: Theme.durFast } }
        Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
        onEntryChanged: consent = false
        onInstalledChanged: consent = false
        onOutdatedChanged: consent = false

        Column {
            id: listingContent
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 16
            spacing: 8

            Row {
                width: parent.width
                spacing: 10
                PluginMark {
                    manifest: listing.entry
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    width: parent.width - 46
                    anchors.verticalCenter: parent.verticalCenter
                    text: listing.entry.name || listing.entry.id
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 18
                    font.weight: 700
                    elide: Text.ElideRight
                }
            }
            Text {
                visible: listing.entry.id === "ytm-bridge"
                width: parent.width
                text: qsTr("Conector comunitario para YouTube Music. No es una integración oficial.")
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
            }

            Text {
                width: parent.width
                text: !listing.installed ? "v" + listing.entry.version
                    : qsTr("Instalada v%1 · %2")
                        .arg(listing.installed.manifest.version)
                        .arg(typeof root.store.pluginStateLabel === "function"
                             ? root.store.pluginStateLabel(listing.installed)
                             : (listing.installed.enabled ? qsTr("Activada") : qsTr("Desactivada")))
                        + (listing.entry.version !== listing.installed.manifest.version
                            ? qsTr(" · Catálogo v%1").arg(listing.entry.version) : "")
                textFormat: Text.PlainText
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 11
                elide: Text.ElideRight
            }

            Text {
                objectName: "sourcesCatalogueService-" + listing.entry.id
                visible: listing.requiresService
                width: parent.width
                text: qsTr("Incluye un servicio local gestionado")
                color: Theme.warning
                font.family: Theme.font
                font.pixelSize: 12
                font.weight: 600
                wrapMode: Text.WordWrap
            }

            Text {
                visible: text.length > 0
                width: parent.width
                text: listing.entry.description || ""
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            AccountRequirements {
                value: listing.entry.accountRequirements || null
            }

            Flow {
                width: parent.width
                spacing: 6
                Repeater {
                    model: root.capabilityList(listing.entry.capabilities)
                    Badge { required property var modelData; label: modelData }
                }
            }

            Text {
                width: parent.width
                text: root.domainSummary(listing.entry)
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 11
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width
                visible: listing.canInstall && !listing.pinned
                text: qsTr("Este catálogo no publica una verificación de integridad; no se puede instalar.")
                color: Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Rectangle {
                visible: listing.canInstall && listing.needsConsent
                width: parent.width
                height: listingConsent.height + 20
                radius: Theme.radiusSm
                color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.10)
                border.width: 1
                border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.32)

                Item {
                    id: listingConsent
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    height: Math.max(listingConsentSwitch.height, listingConsentCopy.implicitHeight)

                    ToggleSwitch {
                        id: listingConsentSwitch
                        objectName: "sourcesCatalogueConsent-" + listing.entry.id
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        checked: listing.consent
                        label: (listing.outdated ? qsTr("Acepto actualizar ") : qsTr("Acepto instalar "))
                            + (listing.entry.name || listing.entry.id)
                        onToggled: function (value) { listing.consent = value; }
                    }

                    Column {
                        id: listingConsentCopy
                        anchors.left: listingConsentSwitch.right
                        anchors.leftMargin: 10
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 2

                        Text {
                            width: parent.width
                            text: listing.outdated && listing.requiresService
                                ? qsTr("Se conserva tu configuración y sesión.")
                                : listing.requiresService
                                    ? qsTr("Ciacco descargará y supervisará un servicio local verificado.")
                                    : listing.outdated
                                        ? qsTr("Se instalará la nueva versión de este plugin.")
                                        : qsTr("Funciona solo durante esta sesión.")
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 12
                            font.weight: 600
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: listing.outdated && listing.requiresService
                                ? qsTr("Se instalará la nueva versión y se reiniciará el servicio local. Puedes detenerlo o desinstalarlo cuando quieras.")
                                : listing.requiresService
                                    ? qsTr("Puedes detenerlo o desinstalarlo cuando quieras; no se ejecuta nada sin tu permiso.")
                                    : qsTr("No guarda pistas ni listas al cerrar Ciacco.")
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

            Row {
                spacing: 8
                ActionButton {
                    objectName: "sourcesCatalogueInstall-" + listing.entry.id
                    visible: listing.canInstall
                    text: listing.installing ? qsTr("Instalando…")
                        : listing.outdated
                            ? (listing.requiresService ? qsTr("Actualizar y conectar") : qsTr("Actualizar"))
                            : (listing.requiresService ? qsTr("Instalar y conectar") : qsTr("Instalar"))
                    icon: listing.outdated ? "refresh" : "plus"
                    primary: true
                    small: true
                    enabled: root.catalogueOnline && listing.pinned && !root.store.pluginInstalling
                        && (!listing.needsConsent || listing.consent)
                    onClicked: {
                        const started = listing.requiresService
                            && typeof root.store.installCatalogueAndConnect === "function"
                            ? root.store.installCatalogueAndConnect(listing.entry)
                            : root.store.installMarketplacePlugin(listing.entry);
                        if (!started)
                            root.store.showToast(qsTr("No se pudo iniciar la instalación."));
                    }
                }
                ActionButton {
                    visible: !!listing.installed && !listing.outdated
                    text: qsTr("Ver instaladas")
                    small: true
                    onClicked: root.selectPane("installed")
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

    Column {
        id: header
        anchors.top: parent.top
        anchors.topMargin: Math.max(22, root.chromeClearance + 5)
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.readingWidth
        spacing: 10

        Text {
            objectName: "sourcesTitle"
            text: qsTr("Plugins")
            color: Theme.text
            font.family: Theme.display
            font.pixelSize: 28
            font.weight: 750
            font.letterSpacing: -0.6
        }

        Text {
            id: introduction
            objectName: "sourcesIntroduction"
            width: parent.width
            text: {
                if (root.pane !== "installed" || root.detailEntry || root.activeSources.length === 0)
                    return root.pane === "installed" && !root.detailEntry
                        ? qsTr("Plugins instalados e incluidos con Ciacco.")
                        : qsTr("Gestiona tus fuentes de música.");
                if (root.activeSources.length > 1)
                    return qsTr("%1 fuentes activas").arg(root.activeSources.length);
                const manifest = root.activeSources[0].manifest;
                return qsTr("Fuente activa: %1").arg(manifest.name || manifest.id);
            }
            textFormat: Text.PlainText
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 13
            elide: Text.ElideRight
            ToolTip.text: text
            ToolTip.visible: help.hovered && introduction.truncated
            HoverHandler { id: help }
        }

        Row {
            visible: !root.detailEntry
            width: parent.width
            spacing: 12
            Accessible.role: Accessible.PageTabList

            QuietButton {
                id: installedTab
                objectName: "sourcesInstalledTab"
                text: qsTr("Servicios")
                selected: root.pane === "installed"
                Accessible.role: Accessible.PageTab
                Accessible.selected: selected
                onClicked: root.selectPane("installed")
            }
            QuietButton {
                objectName: "sourcesDiscoverTab"
                text: qsTr("Descubrir")
                selected: root.pane === "discover"
                Accessible.role: Accessible.PageTab
                Accessible.selected: selected
                onClicked: root.selectPane("discover")
            }
            QuietButton {
                objectName: "sourcesAdvancedTab"
                text: qsTr("Avanzado")
                selected: root.pane === "advanced"
                Accessible.role: Accessible.PageTab
                Accessible.selected: selected
                onClicked: root.selectPane("advanced")
            }
        }

        ActionButton {
            id: detailBack
            objectName: "sourceDetailBack"
            visible: !!root.detailEntry
            text: qsTr("Volver a tus plugins")
            icon: "chevron-left"
            small: true
            onClicked: root.closeDetails()
        }
    }

    component OfflineNotice: Item {
        width: parent?.width ?? 0
        height: Math.max(offlineText.implicitHeight, offlineAction.height)
        objectName: "sourcesOfflineHint"
        Text {
            id: offlineText
            anchors.left: parent.left
            anchors.right: offlineAction.left
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Internet está desactivado. Tu música local sigue disponible.")
            font.family: Theme.font
            font.pixelSize: 12
            color: Theme.textSecondary
            wrapMode: Text.WordWrap
        }
        ActionButton {
            id: offlineAction
            objectName: "sourcesInternetSettings"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Ajustes de conexión")
            icon: "settings"
            small: true
            onClicked: root.store.openSettings(6)
        }
    }

    Item {
        id: inventoryPane
        objectName: "pluginInventory"
        visible: root.pane === "installed" && !root.detailEntry
        anchors.top: header.bottom
        anchors.topMargin: 12
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 12
        anchors.left: header.left
        anchors.right: header.right
        readonly property int gap: 4
        readonly property int columnGap: 28
        readonly property int tileHeight: 59
        readonly property int columns: Math.max(1, Math.min(2, Math.floor((width + columnGap) / (349 + columnGap))))
        readonly property real spaceForTiles: height - inventoryTop.height - gap
        readonly property int capacity: columns * Math.max(1, Math.floor((spaceForTiles + gap) / (tileHeight + gap)))
        readonly property int pageCount: Math.max(1, Math.ceil(root.inventory.length / capacity))

        Column {
            id: inventoryTop
            width: parent.width
            spacing: 8

            Item {
                id: checkRow
                objectName: "sourcesInstalledUpdates"
                width: parent.width
                readonly property bool compactToolbar: width < 570
                height: checkUpdates.height + (compactToolbar ? pager.height + 8 : 0)

                Text {
                    id: updateSummary
                    anchors.left: parent.left
                    anchors.right: pager.visible && !checkRow.compactToolbar ? pager.left : checkUpdates.left
                    anchors.rightMargin: 9
                    anchors.verticalCenter: checkUpdates.verticalCenter
                    text: root.store.marketplaceError || (root.updateCount > 0
                        ? qsTr("Actualizaciones disponibles: %1").arg(root.updateCount)
                        : !root.catalogueOnline ? qsTr("Catálogo en línea desactivado")
                        : root.marketplace.length > 0 ? qsTr("Tus plugins están al día.") : "")
                    textFormat: Text.PlainText
                    color: root.store.marketplaceError ? Theme.warning : Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    elide: Text.ElideRight
                    ToolTip.visible: updateHover.hovered && updateSummary.truncated
                    ToolTip.text: updateSummary.text
                    HoverHandler { id: updateHover }
                }
                QuietButton {
                    id: checkUpdates
                    objectName: "sourcesCheckUpdates"
                    anchors.right: parent.right
                    text: root.store.marketplaceLoading ? qsTr("Consultando…") : qsTr("Buscar actualizaciones")
                    enabled: root.catalogueOnline && !root.store.marketplaceLoading
                    onClicked: root.store.fetchMarketplace()
                }

                Row {
                    id: pager
                    objectName: "pluginInventoryPager"
                    visible: inventoryPane.pageCount > 1
                    anchors.top: parent.top
                    anchors.topMargin: checkRow.compactToolbar ? checkUpdates.height + 8 : 0
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 12

                    QuietButton {
                        id: previousPage
                        objectName: "pluginInventoryPrevious"
                        text: qsTr("Anterior")
                        enabled: root.page > 0
                        onClicked: {
                            root.pageRequested(root.page - 1);
                            if (!enabled) nextPage.forceActiveFocus(Qt.TabFocusReason);
                        }
                    }
                    Text {
                        objectName: "pluginInventoryPage"
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Página %1 de %2").arg(root.page + 1).arg(inventoryPane.pageCount)
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 12
                        Accessible.role: Accessible.StaticText
                        Accessible.name: text
                    }
                    QuietButton {
                        id: nextPage
                        objectName: "pluginInventoryNext"
                        text: qsTr("Siguiente")
                        enabled: root.page + 1 < inventoryPane.pageCount
                        onClicked: {
                            root.pageRequested(root.page + 1);
                            if (!enabled) previousPage.forceActiveFocus(Qt.TabFocusReason);
                        }
                    }
                }
            }
            OfflineNotice { visible: !root.internetEnabled }
            Item {
                objectName: "sourcesEmptyInstalled"
                width: parent.width
                height: Math.max(emptyText.implicitHeight, emptyDiscover.height)
                visible: root.installedPlugins.length === 0
                Text {
                    id: emptyText
                    anchors.left: parent.left
                    anchors.right: emptyDiscover.left
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Aún no hay plugins instalados. Puedes revisar los incluidos sin instalarlos.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
                ActionButton {
                    id: emptyDiscover
                    objectName: "sourcesEmptyDiscover"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Descubrir plugins")
                    icon: "sparkle"
                    small: true
                    onClicked: root.selectPane("discover")
                }
            }
        }

        Grid {
            id: inventoryGrid
            objectName: "pluginInventoryGrid"
            anchors.top: inventoryTop.bottom
            anchors.topMargin: inventoryPane.gap
            width: parent.width
            columns: inventoryPane.columns
            columnSpacing: inventoryPane.columnGap
            rowSpacing: inventoryPane.gap
            Repeater {
                id: inventoryCards
                model: inventoryPane.visible ? root.inventory.slice(root.page * inventoryPane.capacity,
                    (root.page + 1) * inventoryPane.capacity) : []
                PluginTile {
                    required property var modelData
                    manifest: modelData.manifest
                    info: modelData.info
                    width: (inventoryGrid.width - (inventoryGrid.columns - 1) * inventoryGrid.columnSpacing)
                        / inventoryGrid.columns
                }
            }
        }


    }

    Flickable {
        id: sourcesScroll
        objectName: "sourcesScroll"
        WheelFlow {
            view: sourcesScroll
            pixelsPerLine: 40
            onStepped: root.pendingReturn = null
        }
        visible: root.pane !== "installed" || !!root.detailEntry
        anchors.top: header.bottom
        anchors.topMargin: 12
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        onContentHeightChanged: if (root.pendingReturn) Qt.callLater(root.restoreLocation)
        onMovementStarted: root.pendingReturn = null
        contentWidth: width
        contentHeight: body.y + body.height + 26
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: body
            anchors.horizontalCenter: parent.horizontalCenter
            y: 0
            width: root.readingWidth
            spacing: 24

            Loader {
                id: detailLoader
                width: parent.width
                active: !!root.detailEntry && root.pane === "installed"
                sourceComponent: PluginCard {
                    manifest: root.detailEntry?.manifest || ({})
                    info: root.detailEntry?.info || null
                }
            }

            Column {
                objectName: "sourcesDiscoverPane"
                visible: root.pane === "discover"
                width: parent.width
                spacing: 12

                Row {
                    width: parent.width
                    spacing: 8

                    ToggleSwitch {
                        objectName: "sourcesCatalogueOnline"
                        anchors.verticalCenter: parent.verticalCenter
                        checked: root.settings.pluginCatalogueOnline !== false
                        enabled: root.internetEnabled
                        label: qsTr("Consultar el catálogo en línea")
                        onToggled: value => {
                            if (typeof root.store.setPluginCatalogueOnline === "function")
                                root.store.setPluginCatalogueOnline(value, true);
                        }
                    }

                    Text {
                        width: parent.width - 55
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Consultar el catálogo en línea")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }
                }

                Text {
                    width: parent.width
                    text: qsTr("El catálogo de Ciacco y tus repositorios añadidos. Consultar no instala ni activa nada.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Text {
                    visible: text.length > 0
                    width: parent.width
                    text: root.store.marketplaceError || root.store.marketplaceNotice
                        || (root.store.marketplaceLoading ? qsTr("Buscando plugins…") : "")
                    textFormat: Text.PlainText
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Flow {
                    width: parent.width
                    spacing: 16
                    Repeater {
                        model: root.pane === "discover" ? root.marketplace : []
                        CatalogueCard {
                            required property var modelData
                            entry: modelData
                        }
                    }
                }

                Text {
                    visible: root.catalogueOnline && !root.store.marketplaceLoading
                        && !root.store.marketplaceError && !root.store.marketplaceNotice
                        && root.marketplace.length === 0
                    width: parent.width
                    text: qsTr("Por ahora el catálogo no tiene plugins publicados.")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                ActionButton {
                    text: qsTr("Actualizar catálogo")
                    icon: "refresh"
                    small: true
                    enabled: root.catalogueOnline && !root.store.marketplaceLoading
                    onClicked: root.store.fetchMarketplace()
                }
            }

            OfflineNotice { visible: !root.internetEnabled && root.pane !== "installed" }

            Column {
                objectName: "pluginDownloadsNotice"
                width: parent.width
                spacing: 4
                visible: root.pane === "advanced" && root.pluginDownloadsPath.length > 0

                Text {
                    width: parent.width
                    text: qsTr("Las fuentes que permiten descargas guardan aquí, en subcarpetas por fuente. Ciacco añade cada pista a la biblioteca al terminar.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                }

                Text {
                    objectName: "pluginDownloadsPath"
                    width: parent.width
                    text: root.pluginDownloadsPath
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.mono
                    font.pixelSize: 12
                    wrapMode: Text.WrapAnywhere
                }
            }

            // ----- Advanced -----
            Rectangle {
                visible: root.pane === "advanced"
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
                            text: qsTr("Instala plugins desde un archivo o URL, o añade catálogos de la comunidad.")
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
                            panelOpen: pluginFileDialog.visible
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
                            placeholder: qsTr("URL a paquete .zip o manifest.json")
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
                            text: qsTr("Instalar")
                            primary: true
                            small: true
                            enabled: root.catalogueOnline && root.urlDraft.trim().length > 0 && !root.store.pluginInstalling
                            onClicked: {
                                root.store.installPlugin(root.urlDraft, root.shaDraft);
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
                            text: qsTr("Puedes añadir otros catálogos. El de Ciacco ya aparece en Descubrir.")
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }

                        Repeater {
                            model: root.pane === "advanced" ? root.registries : []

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
                            width: Math.max(140, parent.width - addRegistryBtn.width - 8)
                            placeholder: qsTr("https://github.com/autor/repo o URL del JSON")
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

                    }
                }
            }
        }
    }
}
