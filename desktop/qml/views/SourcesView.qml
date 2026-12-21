pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs as Dialogs
import Ciacco.Desktop

// The inventory shows local and already-known catalogue entries. Opening an
// installed detail can consult the catalogue; it never installs or connects.
Item {
    id: root

    required property var store
    required property string appDataDir
    objectName: "sourcesView"
    property real chromeClearance: 0
    // Match the reading measure and page padding of Home, Albums, and Artists
    // so Plugins feels integrated into the same desktop shell.
    readonly property real readingWidth: Math.max(1, Math.min(1240, width - Theme.pagePadding * 2))
    property string pane: "installed"
    property int requestedPage: 0
    property string detailId: ""
    property string checkedDetailId: ""
    onDetailIdChanged: {
        checkedDetailId = "";
        if (detailId) Qt.callLater(checkDetailUpdate);
    }
    onDetailEntryChanged: if (detailEntry?.info) Qt.callLater(checkDetailUpdate)
    onCatalogueOnlineChanged: if (catalogueOnline && detailId) Qt.callLater(checkDetailUpdate)

    function checkDetailUpdate() {
        if (!detailEntry?.info || !catalogueOnline || checkedDetailId === detailId) return;
        checkedDetailId = detailId;
        // "Open" shares the ordinary registry cache and refresh policy.
        if (!store.marketplaceLoading) store.openPluginCatalog();
    }
    readonly property var localInventory: extraInstalled().map(info => ({ manifest: info.manifest, info: info }))
        .concat(bundled.map(manifest => ({ manifest: manifest, info: findPlugin(manifest.id) })))
    readonly property var inventory: {
        const seen = new Set(localInventory.map(row => row.manifest.id));
        const result = localInventory.slice();
        for (const listing of marketplace) {
            if (!listing?.id || seen.has(listing.id)) continue;
            seen.add(listing.id);
            result.push({manifest: listing, info: null, listing});
        }
        // Keep active and installed services together; catalogues cannot replace local entries.
        return result.filter(row => !!row.info).concat(result.filter(row => !row.info));
    }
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
        returnFocus = null;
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

    property var returnFocus: null
    function focusTile(pluginId, reason, useDetails) {
        returnFocus = {pluginId, reason, useDetails};
        Qt.callLater(restoreTileFocus);
    }
    function restoreTileFocus() {
        const task = returnFocus;
        if (!task || detailId || pane !== "installed") return;
        const n = inventoryPane.pages.findIndex(rows => rows.some(row => row.manifest.id === task.pluginId));
        if (n >= 0 && n !== page) {
            pageRequested(n);
            return;
        }
        const card = inventoryGrid.tileFor(task.pluginId);
        const target = task.useDetails ? card?.detailsAction : card?.primaryAction;
        if (!target && n >= 0) return;  // The new page's Repeater will notify us.
        returnFocus = null;
        if (target?.visible && target.enabled) target.forceActiveFocus(task.reason);
        else installedTab.forceActiveFocus(task.reason);
    }
    onPageChanged: if (returnFocus) Qt.callLater(restoreTileFocus)
    readonly property bool internetEnabled: settings.internetEnabled !== false
    readonly property bool catalogueOnline: internetEnabled && settings.pluginCatalogueOnline !== false

    function selectPane(next) {
        if (pane === next) return;
        detailId = "";
        pane = next;
        sourcesScroll.contentY = sourcesScroll.originY;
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
    readonly property real detailWidth: Math.min(800, readingWidth)
    function consultCatalogue() {
        if (!catalogueOnline || store.marketplaceLoading) return;
        if (marketplace.length === 0) store.openPluginCatalog();
        else store.fetchMarketplace();
    }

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

    // An older registry or stale cache must never offer a downgrade.
    function isNewerVersion(available, installed) {
        const parse = value => {
            const match = String(value || "").trim().match(/^v?(\d+(?:\.\d+){0,2})(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/);
            return match ? { number: match[1].split(".").map(Number), pre: match[2]?.split(".") || [] } : null;
        };
        const a = parse(available), b = parse(installed);
        if (!a || !b) return false;
        for (let i = 0; i < 3; ++i) {
            const delta = (a.number[i] || 0) - (b.number[i] || 0);
            if (delta) return delta > 0;
        }
        if (a.pre.length === 0 || b.pre.length === 0)
            return a.pre.length === 0 && b.pre.length > 0;
        for (let i = 0; i < Math.min(a.pre.length, b.pre.length); ++i) {
            const x = a.pre[i], y = b.pre[i];
            if (x === y) continue;
            const nx = /^\d+$/.test(x), ny = /^\d+$/.test(y);
            if (nx && ny) return Number(x) > Number(y);
            if (nx !== ny) return !nx;
            return x > y;
        }
        return a.pre.length > b.pre.length;
    }

    readonly property int updateCount: {
        let count = 0;
        const rows = extraInstalled();
        for (let i = 0; i < rows.length; ++i) {
            const info = rows[i];
            const entry = info?.manifest?.id ? catalogueEntryFor(info.manifest.id) : null;
            if (entry && isNewerVersion(entry.version, info.manifest.version))
                ++count;
        }
        return count;
    }

    // Product-authored local marks, never URLs or logos supplied by a manifest.
    function pluginMark(pluginId) {
        if (pluginId === "internet-radio") return Qt.resolvedUrl("../marks/internet-radio.svg");
        if (pluginId === "yt-music") return Qt.resolvedUrl("../marks/community-bridge.svg");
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
        property bool actionStyle: false
        property bool filled: false
        readonly property color fillColor: quiet.down ? Qt.darker(Theme.accent, 1.08)
            : quiet.hovered ? Qt.lighter(Theme.accent, 1.08) : Theme.accent
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        HoverHandler {
            enabled: quiet.enabled
            cursorShape: Qt.PointingHandCursor
        }
        leftPadding: 9
        rightPadding: 12
        implicitHeight: 36

        contentItem: Text {
            text: quiet.text
            textFormat: Text.PlainText
            font.family: Theme.font
            font.pixelSize: 14
            font.weight: quiet.primary || quiet.selected ? 650 : 500
            color: quiet.filled ? Theme.readableInk(quiet.fillColor)
                : !quiet.enabled ? Theme.muted
                : quiet.primary || quiet.selected || quiet.hovered ? Theme.text : Theme.textSecondary
            opacity: quiet.enabled ? 1 : 0.65
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            radius: 5
            color: quiet.filled ? quiet.fillColor : quiet.down || quiet.hovered ? Theme.hover : "transparent"
            border.width: quiet.actionStyle ? 1 : 0
            border.color: Theme.glassBorderStrong
            Rectangle {
                anchors.fill: parent
                anchors.margins: -2
                visible: quiet.visualFocus
                color: "transparent"
                border.width: 2
                border.color: Theme.focusRing
                radius: 7
            }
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
        pane = location.pane === "advanced" ? "advanced" : "installed";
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

    function packageHost(address) {
        const parsed = /^https?:\/\/([^\s\/@?#]+)(?:[\/?#]|$)/i.exec(String(address || ""));
        return parsed ? parsed[1] : "";
    }

    function serviceSummary(manifest) {
        const caps = manifest.capabilities || [];
        if (manifest.id === "internet-radio") return qsTr("Busca emisoras y escucha radio en directo.");
        if (caps.includes("home") && caps.includes("search") && !caps.includes("stream"))
            return qsTr("Explora el catálogo y busca música.");

        const verbs = [];
        if (caps.includes("search")) verbs.push(qsTr("buscar"));
        if (caps.includes("stream")) verbs.push(qsTr("escuchar"));
        if (caps.includes("download")) verbs.push(qsTr("descargar"));
        if (verbs.length > 1) return qsTr("Puedes %1 y %2 música.").arg(verbs.slice(0, -1).join(", ")).arg(verbs[verbs.length - 1]);
        if (verbs.length) return qsTr("Puedes %1 música.").arg(verbs[0]);
        if (caps.includes("home")) return qsTr("Explora el catálogo de este servicio.");
        return "";
    }

    component SectionLine: Rectangle {
        width: parent?.width ?? 0
        height: 1
        color: Theme.glassBorder
    }

    component DetailCopy: Text {
        width: parent?.width ?? 0
        visible: text.length > 0
        color: Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 14
        lineHeight: 1.2
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        textFormat: Text.PlainText
    }

    // Like an album heading, the mark and name set the rhythm in both kinds
    // of detail. The static grooves don't participate in audio or animation.
    component PluginLead: Item {
        id: lead
        required property var manifest
        objectName: "sourceDetailLead-" + manifest.id
        property string status: ""
        property color statusColor: Theme.textSecondary
        property string description: ""
        property alias actions: actionFlow.data
        readonly property bool wide: width >= 590 && root.height >= 680
        readonly property int inset: wide ? 15 : 8
        readonly property int recordSize: wide ? 128 : 50

        width: parent.width
        height: Math.max(leadCopy.implicitHeight, recordSize) + inset * 2

        Column {
            id: leadCopy
            anchors.left: record.right
            anchors.leftMargin: lead.wide ? 30 : 12
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: lead.wide ? 10 : 6

            Text {
                width: parent.width
                text: lead.manifest.name || lead.manifest.id || ""
                font.family: Theme.display
                font.pixelSize: lead.wide ? 38 : 25
                font.weight: 750
                font.letterSpacing: -0.7
                lineHeight: 1.05
                textFormat: Text.PlainText
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                color: Theme.text
            }
            Text {
                objectName: "sourceDetailStatus-" + lead.manifest.id
                visible: text.length > 0
                width: parent.width
                text: lead.status
                font.family: Theme.font
                font.pixelSize: 13
                font.weight: 600
                textFormat: Text.PlainText
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                color: lead.statusColor
            }
            DetailCopy {
                text: lead.description
                font.pixelSize: lead.wide ? 15 : 14
            }
            Flow {
                id: actionFlow
                width: parent.width
                spacing: 8
            }
        }

        Item {
            id: record
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            width: lead.recordSize
            height: width

            Repeater {
                model: lead.wide ? 5 : 0
                Rectangle {
                    required property int index
                    anchors.centerIn: parent
                    width: record.width - index * 13
                    height: width
                    radius: width / 2
                    color: index === 0 ? Theme.hero : "transparent"
                    border.width: 1
                    border.color: Theme.accentRing
                    opacity: index % 2 === 0 ? 0.83 : 0.52
                }
            }
            PluginMark {
                anchors.centerIn: parent
                manifest: lead.manifest
                width: lead.wide ? 56 : record.width
                height: width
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
                font.pixelSize: 13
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
            && root.isNewerVersion(updateEntry.version, manifest.version || "0.1.0")
        readonly property bool canUpdate: catalogueUpdate && root.catalogueOnline
            && typeof root.store.hasPinnedCataloguePackage === "function"
            && root.store.hasPinnedCataloguePackage(updateEntry)
        readonly property bool updateRunsService: catalogueUpdate && (managedService ||
            (typeof root.store.catalogueRequiresService === "function" && root.store.catalogueRequiresService(updateEntry)))
        readonly property bool updateConsentRequired: catalogueUpdate && (updateRunsService || updateEntry.sessionOnly === true)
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
        property bool fromCatalogue: false
        readonly property bool canRetry: !!feedState?.error
        readonly property bool offersBrowse: browseAllowed && !canRetry
        readonly property bool offersQuickActivate: installed && !managedService && !isActive
            && !busy && manifest.sessionOnly !== true
        readonly property bool hasDetailsLink: offersBrowse || offersQuickActivate || canRetry
        readonly property alias primaryAction: tileAction
        readonly property Item detailsAction: hasDetailsLink ? labelAction : tileAction
        readonly property var auth: serviceConnected && root.internetEnabled && capabilities.includes("auth")
            ? root.store.pluginAuthFor(manifest.id) : null
        readonly property string briefStatus: {
            if (fromCatalogue && !busy) return qsTr("Disponible en el catálogo");
            if (busy || !root.internetEnabled || !serviceConnected || feedState?.error
                    || feedState?.loading || feedState?.health === "degraded") return !installed && !busy
                        ? qsTr("No instalada") : connectionLabel;
            if (auth?.method === "guest") return qsTr("Invitado");
            if (auth?.authenticated === true) return qsTr("Conectada");
            return manifest.sessionOnly === true ? qsTr("Solo esta sesión") : connectionLabel;
        }
        objectName: "sourceTile-" + manifest.id
        height: inventoryPane.tileHeight
        readonly property bool ready: root.internetEnabled && serviceConnected && !busy
            && !feedState?.loading && !feedState?.error
        color: rowHover.hovered ? Theme.glassCardHover : ready ? Theme.accentSoft
            : installed ? Theme.glassCard : "transparent"
        border.width: ready ? 1 : 0
        border.color: Theme.glassBorderStrong
        radius: Theme.radiusSm + 2
        HoverHandler { id: rowHover }

        // Uninstalled titles are a catalogue list, not another set of panels.
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.glassBorder
            visible: !tile.installed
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
                    x: inventoryPane.roomy ? 16 : 11
                    anchors.verticalCenter: parent.verticalCenter
                    manifest: tile.manifest
                    width: inventoryPane.roomy ? 44 : 36
                    height: width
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
                        text: tile.manifest.name || tile.manifest.id || ""
                        textFormat: Text.PlainText
                        font.family: Theme.display
                        font.pixelSize: inventoryPane.roomy ? 16 : 15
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
                        font.pixelSize: inventoryPane.roomy ? 13 : 12
                        color: !root.internetEnabled || !tile.serviceConnected ? Theme.textSecondary : tile.statusInk
                        elide: Text.ElideRight
                    }
                }
            }
        }

        QuietButton {
            id: tileAction
            // Keep management ("Activar ahora") as the dominant primary action;
            // browsing ("Explorar") stays secondary/outlined so Plugins leads with management.
            filled: tile.offersQuickActivate
            actionStyle: tile.offersBrowse
            objectName: tile.offersBrowse ? "pluginExplore-" + tile.manifest.id
                : tile.offersQuickActivate ? "pluginActivate-" + tile.manifest.id
                : tile.canRetry ? "sourceRetry-" + tile.manifest.id : "sourceDetails-" + tile.manifest.id
            anchors.right: parent.right
            anchors.rightMargin: inventoryPane.roomy ? 16 : 10
            anchors.verticalCenter: parent.verticalCenter
            text: tile.offersBrowse
                ? (tile.capabilities.includes("home") ? qsTr("Explorar") : qsTr("Buscar"))
                : tile.offersQuickActivate ? qsTr("Activar ahora")
                : tile.canRetry ? qsTr("Reintentar") : !tile.installed ? qsTr("Revisar") : qsTr("Detalles")
            primary: tile.offersQuickActivate
            enabled: !tile.canRetry || (root.internetEnabled && !tile.feedState?.loading)
            Accessible.name: qsTr("%1: %2").arg(tileTitle.text).arg(text)
            onClicked: {
                if (tile.offersBrowse)
                    root.catalogueRequested(tile.manifest.id, tile.capabilities.includes("home"), visualFocus);
                else if (tile.offersQuickActivate)
                    root.store.setPluginEnabled(tile.manifest.id, true);
                else if (tile.canRetry)
                    root.store.refreshPluginHome(true, false, tile.manifest.id);
                else
                    root.showDetails(tile.manifest.id, visualFocus ? Qt.TabFocusReason : Qt.MouseFocusReason);
            }
        }
    }

    component ConnectionPermissions: Rectangle {
        id: permission
        required property var manifest
        width: parent.width
        height: permCol.implicitHeight + 28
        radius: Theme.radiusSm
        color: Theme.glassInput
        border.width: 1
        border.color: Theme.border

        Column {
            id: permCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 4

            Text {
                objectName: "sourcePermissionsHeading-" + permission.manifest.id
                width: parent.width
                text: qsTr("Permisos de conexión")
                font.family: Theme.font
                font.pixelSize: 13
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
                    name: permission.manifest.sessionOnly === true ? "info" : "wifi"
                    color: Theme.muted
                }
                Text {
                    objectName: "sourcePermissions-" + permission.manifest.id
                    width: parent.width - 18
                    text: {
                        let lines = root.domainSummary(permission.manifest);
                        if (permission.manifest.sessionOnly === true) {
                            lines += " " + qsTr("Lo reproducido con esta fuente no se conserva al cerrar Ciacco.");
                        }
                        return lines;
                    }
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                }
            }

            Flow {
                width: parent.width
                spacing: 6
                visible: (permission.manifest.allowedDomains || []).indexOf("api.audius.co") >= 0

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

    component PluginCard: PluginState {
        id: card
        objectName: "sourceCard-" + manifest.id
        property bool consent: false
        property bool updateReviewOpen: false
        // ToggleSwitch owns its visual checked state on activation. Restore the
        // declarative binding when Cancel or a changed offer resets the consent.
        onConsentChanged: {
            if (consentSwitch)
                consentSwitch.checked = Qt.binding(() => card.consent);
        }
        readonly property bool verifiedCurrent: installed && root.catalogueOnline
            && !root.store.marketplaceLoading && !root.store.marketplaceError && !root.store.marketplaceNotice
            && !!updateEntry && updateVersion === manifest.version
            && root.store.hasPinnedCataloguePackage(updateEntry)
        property bool armedUninstall: false
        property bool editingConfig: false
        property bool technicalOpen: false
        property bool manageOpen: false
        property var drafts: ({})

        width: parent?.width ?? 0
        height: cardCol.implicitHeight + 12
        color: "transparent"
        border.width: 0

        onInstalledChanged: {
            editingConfig = false;
            armedUninstall = false;
            consent = false;
        }
        // Changed offer = a new review, even when the plugin ID is unchanged.
        readonly property string updateIdentity: catalogueUpdate
            ? [updateEntry.id, updateEntry.version, updateEntry.sha256, updateEntry.downloadUrl].join("|") : ""
        onUpdateIdentityChanged: {
            consent = false;
            updateReviewOpen = false;
        }

        function installUpdate() {
            if (!canUpdate || busy || root.store.pluginInstalling || root.store.pluginConnecting
                    || (updateConsentRequired && !consent)) return;
            const started = updateRunsService && typeof root.store.installCatalogueAndConnect === "function"
                ? root.store.installCatalogueAndConnect(updateEntry)
                : root.store.installMarketplacePlugin(updateEntry);
            if (!started) root.store.showToast(qsTr("No se pudo iniciar la actualización."));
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
            anchors.margins: 0
            spacing: 20

            PluginLead {
                manifest: card.manifest
                status: card.connectionLabel
                statusColor: card.statusInk
                description: root.serviceSummary(card.manifest)
                actions: [
                    ActionButton {
                        objectName: "sourceActivate-" + card.manifest.id
                        visible: card.installed && !card.managedService && !card.isActive
                            && card.manifest.sessionOnly !== true
                        text: card.busy ? qsTr("Activando…") : qsTr("Activar ahora")
                        icon: "check"
                        primary: true
                        small: false
                        enabled: !card.busy
                        onClicked: root.store.setPluginEnabled(card.manifest.id, true)
                    },
                    ActionButton {
                        objectName: "sourceServiceConnect-" + card.manifest.id
                        visible: card.installed && card.managedService && !card.serviceConnected
                        text: card.busy ? qsTr("Conectando…")
                            : card.serviceStatus?.state === "failed" ? qsTr("Reintentar") : qsTr("Conectar")
                        icon: card.serviceStatus?.state === "failed" ? "refresh" : "play"
                        primary: true
                        small: false
                        enabled: root.internetEnabled && !card.busy
                        onClicked: root.store.connectPlugin(card.manifest.id)
                    },
                    ActionButton {
                        objectName: "pluginReviewUpdate-" + card.manifest.id
                        visible: card.installed && !card.updateReviewOpen
                        text: !root.catalogueOnline ? (root.internetEnabled ? qsTr("Catálogo desactivado") : qsTr("Sin Internet"))
                            : card.busy && card.catalogueUpdate ? qsTr("Actualizando…")
                            : root.store.marketplaceLoading ? qsTr("Comprobando…")
                            : card.verifiedCurrent ? qsTr("Actualizado")
                            : card.canUpdate ? (card.updateConsentRequired ? qsTr("Revisar actualización")
                                                                         : qsTr("Actualizar a v%1").arg(card.updateVersion))
                            : qsTr("Buscar actualización")
                        icon: card.verifiedCurrent ? "check" : "refresh"
                        primary: card.canUpdate && enabled
                        enabled: root.catalogueOnline && !root.store.marketplaceLoading && !card.verifiedCurrent
                            && !card.busy && !root.store.pluginInstalling && !root.store.pluginConnecting
                        onClicked: {
                            if (!card.canUpdate) { root.store.fetchMarketplace(); return; }
                            if (!card.updateConsentRequired) { card.installUpdate(); return; }
                            card.updateReviewOpen = true;
                            Qt.callLater(() => consentSwitch.forceActiveFocus(Qt.TabFocusReason));
                        }
                    }
                ]
            }
            Flow {
                visible: card.installed
                width: parent.width
                spacing: 8
                Text {
                    objectName: "pluginUpdateNotice-" + card.manifest.id
                    width: Math.min(parent.width, Math.max(1, implicitWidth))
                    textFormat: Text.PlainText
                    text: qsTr("Versión instalada: %1").arg(card.manifest.version || "0.1.0") + " · " + (
                        !root.catalogueOnline ? (root.internetEnabled ? qsTr("Catálogo en línea desactivado") : qsTr("Sin Internet"))
                        : card.busy && card.catalogueUpdate ? qsTr("Actualizando…")
                        : root.store.marketplaceLoading ? qsTr("Buscando actualizaciones…")
                        : card.catalogueUpdate ? (card.canUpdate ? qsTr("v%1 disponible").arg(card.updateVersion)
                                                               : qsTr("v%1 sin paquete verificado").arg(card.updateVersion))
                        : root.store.marketplaceError || root.store.marketplaceNotice
                            ? qsTr("No se pudo comprobar la última versión")
                        : card.updateEntry ? qsTr("No hay una versión más reciente")
                        : qsTr("Sin versión publicada en el catálogo"))
                    wrapMode: Text.WordWrap
                    font.family: Theme.font
                    font.pixelSize: 13
                    color: card.canUpdate ? Theme.accentInk : Theme.textSecondary
                }
            }
            Text {
                objectName: "sourceCommunity-" + card.manifest.id
                visible: card.manifest.id === "yt-music"
                width: parent.width
                text: qsTr("Conector comunitario para YT Music. No es una integración oficial.")
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
            }

            AccountRequirements {
                visible: rows.length > 0 && (!card.installed || card.updateReviewOpen || card.technicalOpen)
                value: (card.updateReviewOpen ? card.updateEntry.accountRequirements : null)
                    || card.manifest.accountRequirements || null
            }

            ConnectionPermissions {
                manifest: card.updateReviewOpen ? card.updateEntry : card.manifest
                visible: !card.installed || card.updateReviewOpen
            }

            Text {
                objectName: "sourceLicense-" + card.manifest.id
                width: parent.width
                readonly property string reviewedLicense: (card.updateReviewOpen ? card.updateEntry?.license : "")
                    || card.manifest.license || ""
                visible: !!reviewedLicense && (card.updateReviewOpen || !card.installed || card.technicalOpen)
                text: qsTr("Licencia: %1").arg(reviewedLicense)
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
            }

            // Consent for session-only external catalogs and managed services.
            Rectangle {
                width: parent.width
                visible: card.requiresConsent && (!card.updateConsentRequired || card.updateReviewOpen)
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
                        onToggled: function (value) {
                            card.consent = value;
                            consentSwitch.checked = Qt.binding(() => card.consent);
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
                            wrapMode: Text.WordWrap
                            text: (card.updateConsentRequired ? qsTr("Antes de actualizar ")
                                                              : qsTr("Antes de activar "))
                                  + (card.manifest.name || card.manifest.id)
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 14
                            font.weight: 600
                        }
                        Text {
                            width: parent.width
                            text: card.updateConsentRequired
                                ? (card.updateRunsService
                                   ? qsTr("La actualización descargará un paquete verificado y reiniciará el servicio local supervisado. Ciacco conserva la configuración del plugin.")
                                   : qsTr("La nueva versión usará un catálogo externo durante esta sesión."))
                                : card.managedService
                                    ? qsTr("Se descargarán los artefactos declarados por el proveedor, se verificará su SHA-256 y se ejecutará un proceso local supervisado. Solo continúa si aceptas su licencia y origen.")
                                    : qsTr("Es un catálogo público externo. Se busca en línea y solo se reproduce durante esta sesión: no se descarga, importa ni guarda nada al cerrar Ciacco.")
                            textFormat: Text.PlainText
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            width: parent.width
                            text: root.domainSummary(card.updateConsentRequired ? card.updateEntry : card.manifest)
                            textFormat: Text.PlainText
                            wrapMode: Text.WordWrap
                            color: Theme.textSecondary
                            font.family: Theme.font
                            font.pixelSize: 13
                        }
                    }
                }
            }

            Flow {
                width: parent.width
                spacing: 8

                ActionButton {
                    objectName: "pluginUpdate-" + card.manifest.id
                    visible: card.catalogueUpdate && card.updateReviewOpen
                    text: card.busy ? qsTr("Actualizando…")
                        : qsTr("Actualizar a v%1").arg(card.updateVersion)
                    icon: "refresh"
                    primary: true
                    small: false
                    enabled: card.canUpdate && !card.busy && !root.store.pluginInstalling
                        && !root.store.pluginConnecting && card.consent
                    onClicked: card.installUpdate()
                }
                QuietButton {
                    visible: card.catalogueUpdate && card.updateReviewOpen && !card.busy
                    text: qsTr("Cancelar")
                    objectName: "pluginCancelUpdate-" + card.manifest.id
                    onClicked: {
                        card.consent = false;
                        card.updateReviewOpen = false;
                    }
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
                compact: false
                primarySessionAction: !card.browseAllowed
                heading: qsTr("Tu cuenta")
                collectionActions: [
                    ActionButton {
                        objectName: "sourceImportLikes-" + card.manifest.id
                        visible: card.installed && card.capabilities.includes("import_likes")
                            && root.store.pluginLibraryImportAvailable(card.manifest.id)
                        text: qsTr("Importar Me gusta")
                        icon: "heart"
                        small: false
                        enabled: card.serviceConnected
                            && root.store.pluginLibraryImportAvailable(card.manifest.id)
                        onClicked: root.store.importPluginLikes(card.manifest.id)
                    },
                    ActionButton {
                        objectName: "sourceImportSubscriptions-" + card.manifest.id
                        visible: card.installed && card.capabilities.includes("import_subscriptions")
                            && root.store.pluginLibraryImportAvailable(card.manifest.id)
                        text: qsTr("Importar suscripciones")
                        small: false
                        enabled: card.serviceConnected
                            && root.store.pluginLibraryImportAvailable(card.manifest.id)
                        onClicked: root.store.importPluginSubscriptions(card.manifest.id)
                    }
                ]
            }

            Item {
                visible: card.installed && !card.managedService
                width: Math.min(parent.width, 300)
                height: 36

                ToggleSwitch {
                    objectName: "sourceEnable-" + card.manifest.id
                    anchors.right: parent.right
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
                    width: parent.width - 50
                    text: qsTr("Usar este plugin")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 14
                    elide: Text.ElideRight
                }
            }

            ConnectionPermissions {
                manifest: card.manifest
                visible: card.installed && !card.updateReviewOpen
            }

            SectionLine {}
            Flow {
                width: parent.width
                spacing: 8
                QuietButton {
                    visible: card.installed
                    objectName: "sourceManage-" + card.manifest.id
                    selected: card.manageOpen
                    text: card.manageOpen ? qsTr("Cerrar gestión") : qsTr("Gestionar plugin")
                    Accessible.name: text
                    onClicked: {
                        card.manageOpen = !card.manageOpen;
                        if (!card.manageOpen) {
                            card.armedUninstall = false;
                            card.editingConfig = false;
                        }
                    }
                }
                QuietButton {
                    objectName: "sourceTechnical-" + card.manifest.id
                    selected: card.technicalOpen
                    text: card.technicalOpen ? qsTr("Ocultar información técnica") : qsTr("Información técnica")
                    Accessible.name: text
                    onClicked: card.technicalOpen = !card.technicalOpen
                }
            }
            Flow {
                visible: card.manageOpen && card.installed
                width: parent.width
                spacing: 8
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
                    objectName: "sourceServiceStop-" + card.manifest.id
                    visible: card.installed && card.managedService && card.serviceConnected
                    text: qsTr("Detener")
                    icon: "pause"
                    small: true
                    enabled: !card.busy
                    onClicked: root.store.disconnectPlugin(card.manifest.id)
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

            Text {
                width: parent.width
                visible: card.technicalOpen
                text: qsTr("Versión %1").arg(card.manifest.version || "0.1.0")
                    + (card.manifest.author ? " · " + card.manifest.author : "")
                font.family: Theme.font
                font.pixelSize: 13
                color: Theme.textSecondary
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
            }

            Text {
                objectName: "sourceDescription-" + card.manifest.id
                width: parent.width
                visible: card.technicalOpen && (card.manifest.description || "").length > 0
                text: card.manifest.description || ""
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                textFormat: Text.PlainText
                lineHeight: 1.15
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            }

            Flow {
                visible: card.technicalOpen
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

            // Managed sidecars are downloaded only after explicit consent and
            // run under the host's process supervisor with a verifiable hash.
            Rectangle {
                visible: card.managedService && (card.technicalOpen || !!card.serviceStatus?.error)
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
                                Accessible.role: Accessible.EditableText
                                Accessible.name: modelData.label + (modelData.required ? qsTr(" (obligatorio)") : "")
                                Accessible.description: modelData.secret === true
                                    ? (card.currentConfig[modelData.key] === "********"
                                       ? qsTr("Guardado; dejar vacío para mantener")
                                       : qsTr("Introducir secreto"))
                                    : (modelData.type === "json" ? qsTr("JSON") : "")
                                Accessible.passwordEdit: modelData.secret === true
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
        readonly property bool outdated: !!installed && root.isNewerVersion(entry.version, installed.manifest.version)
        readonly property bool canInstall: !installed || outdated
        readonly property bool pinned: typeof root.store.hasPinnedCataloguePackage === "function"
            && root.store.hasPinnedCataloguePackage(entry)
        readonly property bool requiresService: typeof root.store.catalogueRequiresService === "function"
            && root.store.catalogueRequiresService(entry)
        readonly property bool needsConsent: requiresService || entry.sessionOnly === true
        readonly property bool installing: root.store.pluginInstalling && root.store.pluginInstallingId === entry.id
        property bool consent: false

        objectName: "sourcesCatalogueCard-" + entry.id
        width: parent?.width ?? 0
        height: listingContent.implicitHeight + 32
        radius: Theme.radiusLg
        color: "transparent"
        border.width: 0
        property bool technicalOpen: false
        onEntryChanged: consent = false
        onInstalledChanged: consent = false
        onOutdatedChanged: consent = false

        Column {
            id: listingContent
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 0
            spacing: 20

            PluginLead {
                manifest: listing.entry
                status: qsTr("Disponible")
                description: root.serviceSummary(listing.entry)
            }
            DetailCopy {
                readonly property string host: root.packageHost(listing.entry.downloadUrl)
                text: host ? qsTr("Paquete de %1").arg(host) : ""
                font.pixelSize: 12
            }
            Text {
                visible: listing.entry.id === "yt-music"
                width: parent.width
                text: qsTr("Conector comunitario para YT Music. No es una integración oficial.")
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
                font.pixelSize: 13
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

            AccountRequirements {
                value: listing.entry.accountRequirements || null
            }

            Text {
                width: parent.width
                text: root.domainSummary(listing.entry)
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 13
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
                        onToggled: function (value) {
                            listing.consent = value;
                            listingConsentSwitch.checked = Qt.binding(() => listing.consent);
                        }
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
                            font.pixelSize: 13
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
                    small: false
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
                    small: false
                    onClicked: root.selectPane("installed")
                }
            }
            SectionLine {}
            QuietButton {
                objectName: "sourceTechnical-" + listing.entry.id
                selected: listing.technicalOpen
                text: listing.technicalOpen ? qsTr("Ocultar información técnica") : qsTr("Información técnica")
                onClicked: listing.technicalOpen = !listing.technicalOpen
            }
            Text {
                visible: listing.technicalOpen && text.length > 0
                width: parent.width
                text: listing.entry.description || ""
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Flow {
                visible: listing.technicalOpen
                width: parent.width
                spacing: 6
                Repeater {
                    model: root.capabilityList(listing.entry.capabilities)
                    Badge { required property var modelData; label: modelData }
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

    Item {
        id: header
        // Keep inventory geometry stable behind the detail so it returns to the same page.
        visible: !root.detailEntry
        anchors.top: parent.top
        anchors.topMargin: Math.max(22, root.chromeClearance + 5)
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.readingWidth
        readonly property bool wide: width >= 800 && root.height >= 690
        height: wide ? heading.height : heading.height + tabs.height + 7

        Column {
            id: heading
            width: header.wide ? Math.max(1, parent.width - tabs.implicitWidth - 20) : parent.width
            spacing: 4

            Text {
                text: qsTr("SERVICIOS")
                color: Theme.accentInk
                font.family: Theme.font
                font.pixelSize: 10
                font.weight: Font.DemiBold
                font.letterSpacing: 1.6
            }
            Text {
                objectName: "sourcesTitle"
                text: qsTr("Plugins")
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: header.wide ? 34 : 28
                font.weight: 700
                font.letterSpacing: -0.6
            }
            Text {
                objectName: "sourcesIntroduction"
                width: parent.width
                text: qsTr("Instala, activa y gestiona los permisos de los servicios conectados a Ciacco.")
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: header.wide ? 14 : 13
                wrapMode: Text.WordWrap
            }
        }

        Row {
            id: tabs
            x: header.wide ? Math.max(0, parent.width - width) : 0
            anchors.bottom: parent.bottom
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
                objectName: "sourcesAdvancedTab"
                text: qsTr("Avanzado")
                selected: root.pane === "advanced"
                Accessible.role: Accessible.PageTab
                Accessible.selected: selected
                onClicked: root.selectPane("advanced")
            }
        }
    }

    QuietButton {
        id: detailBack
        anchors.left: parent.left
        anchors.leftMargin: (root.width - root.detailWidth) / 2
        anchors.top: parent.top
        anchors.topMargin: header.anchors.topMargin
        objectName: "sourceDetailBack"
        visible: !!root.detailEntry
        text: qsTr("Volver a Plugins")
        primary: true
        leftPadding: 0
        onClicked: root.closeDetails()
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
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.readingWidth
        readonly property bool roomy: height >= 600 && width >= 850
        readonly property int gap: roomy ? 10 : 7
        readonly property int columnGap: roomy ? 18 : 15
        readonly property int tileHeight: roomy ? 76 : 58
        readonly property int headingHeight: roomy ? 34 : 24
        readonly property int groupGap: roomy ? 24 : 12
        readonly property int columns: Math.max(1, Math.min(2, Math.floor((width + columnGap) / (349 + columnGap))))
        // Charge the real heading and row height on each page, including when
        // a new group would otherwise leave an orphan heading at the foot.
        readonly property var pages: {
            const result = [];
            const room = height - inventoryTop.height - gap;
            let pageRows = [], used = 0, groupCount = 0, installed = false;
            for (const row of root.inventory) {
                const state = !!row.info;
                const groupStart = !pageRows.length || state !== installed;
                const cost = groupStart ? (pageRows.length ? groupGap : 0) + headingHeight + tileHeight
                                        : groupCount % columns === 0 ? tileHeight + gap : 0;
                if (pageRows.length && used + cost > room) {
                    result.push(pageRows);
                    pageRows = []; used = 0; groupCount = 0;
                }
                if (!pageRows.length || state !== installed) {
                    used += (pageRows.length ? groupGap : 0) + headingHeight + tileHeight;
                    groupCount = 0;
                } else if (groupCount % columns === 0) used += tileHeight + gap;
                installed = state; pageRows.push(row); ++groupCount;
            }
            if (pageRows.length) result.push(pageRows);
            return result;
        }
        readonly property int pageCount: Math.max(1, pages.length)
        // Keep only this bounded page alive behind details so returning can
        // focus exactly the original tile, including after an install moves it.
        readonly property var currentRows: pages[root.page] || []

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
                    text: root.store.marketplaceError || root.store.marketplaceNotice || (root.updateCount > 0
                        ? qsTr("Actualizaciones disponibles: %1").arg(root.updateCount)
                        : !root.catalogueOnline ? qsTr("Catálogo en línea desactivado")
                        : "")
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
                    actionStyle: root.catalogueOnline && !root.marketplace.length
                    anchors.right: parent.right
                    text: root.store.marketplaceLoading ? qsTr("Consultando…")
                        : !root.catalogueOnline ? qsTr("Opciones del catálogo")
                        : root.marketplace.length ? qsTr("Actualizar catálogo") : qsTr("Ver más plugins")
                    enabled: !root.store.marketplaceLoading
                    onClicked: root.catalogueOnline ? root.consultCatalogue() : root.selectPane("advanced")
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
            Text {
                objectName: "sourcesEmptyInstalled"
                visible: root.installedPlugins.length === 0
                width: parent.width
                text: qsTr("Elige un plugin para ver qué ofrece antes de instalarlo.")
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
        }

        Column {
            id: inventoryGrid
            objectName: "pluginInventoryGrid"
            anchors.top: inventoryTop.bottom
            anchors.topMargin: inventoryPane.gap
            width: parent.width
            spacing: inventoryPane.groupGap

            function tileFor(id) {
                return localGroup.tileFor(id) || availableGroup.tileFor(id);
            }

            component InventoryGroup: Column {
                id: group
                required property string title
                required property var entries
                width: inventoryGrid.width
                visible: entries.length > 0

                function tileFor(id) {
                    const idx = entries.findIndex(row => row.manifest.id === id);
                    return idx < 0 ? null : cards.itemAt(idx);
                }

                Text {
                    width: parent.width
                    height: inventoryPane.headingHeight
                    text: group.title
                    font.family: Theme.font
                    font.pixelSize: inventoryPane.roomy ? 16 : 13
                    font.weight: 650
                    color: Theme.text
                    textFormat: Text.PlainText
                }
                Grid {
                    width: group.width
                    columns: inventoryPane.columns
                    columnSpacing: inventoryPane.columnGap
                    rowSpacing: inventoryPane.gap
                    Repeater {
                        id: cards
                        onItemAdded: if (root.returnFocus) Qt.callLater(root.restoreTileFocus)
                        // A status/health refresh replaces the JS array even if the page
                        // is identical. Keep row controls and their keyboard focus alive.
                        model: group.entries.length
                        PluginTile {
                            required property int index
                            readonly property var row: group.entries[index]
                            manifest: row?.manifest || ({})
                            info: row?.info || null
                            fromCatalogue: !!row?.listing
                            width: (group.width - (inventoryPane.columns - 1) * inventoryPane.columnGap) / inventoryPane.columns
                        }
                    }
                }
            }
            InventoryGroup {
                id: localGroup
                objectName: "installedPluginGroup"
                title: qsTr("Instalados")
                entries: inventoryPane.currentRows.filter(row => !!row.info)
            }
            InventoryGroup {
                id: availableGroup
                objectName: "availablePluginGroup"
                title: qsTr("Disponibles")
                entries: inventoryPane.currentRows.filter(row => !row.info)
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
        visible: root.pane === "advanced" || !!root.detailEntry
        anchors.top: root.detailEntry ? detailBack.bottom : header.bottom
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
                width: root.detailWidth
                anchors.horizontalCenter: parent.horizontalCenter
                active: !!root.detailEntry && root.pane === "installed"
                sourceComponent: root.detailEntry?.listing ? catalogueDetail : localDetail
            }

            Component {
                id: catalogueDetail
                CatalogueCard {
                    entry: root.detailEntry?.listing || ({})
                }
            }
            Component {
                id: localDetail
                PluginCard {
                    manifest: root.detailEntry?.manifest || ({})
                    info: root.detailEntry?.info || null
                }
            }

            Column {
                visible: root.pane === "advanced"
                width: parent.width
                spacing: 8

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
                            text: qsTr("Puedes añadir otros catálogos. El de Ciacco ya está incluido en Servicios.")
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
