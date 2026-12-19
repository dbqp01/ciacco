import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Rectangle {
    id: root

    required property var store
    required property string pluginId
    objectName: "pluginAccountPanel-" + pluginId
    property bool compact: false
    property bool primarySessionAction: true
    property alias collectionActions: collectionActions.data
    property string heading: qsTr("Cuenta de %1").arg(providerName)

    readonly property var info: typeof store.pluginById === "function" ? store.pluginById(pluginId) : null
    readonly property var manifest: info?.manifest || null
    readonly property bool connected: !!(info && typeof store.pluginServiceConnected === "function"
                                         && store.pluginServiceConnected(info))
    readonly property bool supportsAuth: !!(manifest && (manifest.capabilities || []).includes("auth"))
    readonly property var auth: typeof store.pluginAuthFor === "function"
        ? (store.pluginAuthFor(pluginId) || ({})) : ({})
    readonly property var authBusy: store.pluginAuthBusy || ({})
    readonly property bool busy: authBusy[pluginId] === true
    readonly property bool signedIn: auth.authenticated === true
    readonly property bool guestOnly: auth.method === "guest"
    readonly property bool libraryImportAvailable: signedIn
        && (typeof store.pluginLibraryImportAvailable === "function"
            ? store.pluginLibraryImportAvailable(pluginId)
            : auth.libraryImportAvailable !== false)
    readonly property bool pending: connected && !signedIn && auth.state === "pending"
    readonly property string code: auth.userCode || ""
    readonly property string verifyUrl: auth.verificationUrl || ""
    readonly property bool canOpenUrl: verifyUrl.indexOf("https://") === 0
    readonly property string providerName: manifest?.name || pluginId
    readonly property string signInLabel: guestOnly ? qsTr("Modo invitado")
        : pending ? qsTr("Esperando autorización")
        : busy ? qsTr("Comprobando…")
        : signedIn ? qsTr("Cuenta conectada")
        : qsTr("Sin cuenta")

    visible: supportsAuth && connected
    width: parent ? parent.width : 0
    implicitHeight: visible ? accountColumn.implicitHeight + (compact ? 16 : 36) : 0
    height: implicitHeight
    radius: Theme.radiusSm
    color: Theme.glassInput
    border.width: 1
    border.color: pending || signedIn
        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.32)
        : Theme.border

    function checkStatus() {
        if (connected && typeof store.checkPluginAuth === "function")
            store.checkPluginAuth(pluginId, false);
    }

    function beginAuth() {
        if (typeof store.beginPluginAuth === "function") store.beginPluginAuth(pluginId);
    }

    function logoutAuth() {
        if (typeof store.logoutPluginAuth === "function") store.logoutPluginAuth(pluginId);
    }

    function refreshAuth() {
        if (typeof store.refreshPluginAuth === "function") store.refreshPluginAuth(pluginId);
    }

    onConnectedChanged: if (connected) Qt.callLater(checkStatus)
    Component.onCompleted: Qt.callLater(checkStatus)

    Column {
        id: accountColumn
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: compact ? 8 : 18
        spacing: root.compact ? 7 : 12

        Row {
            width: parent.width
            spacing: 8

            Rectangle {
                width: 7
                height: 7
                radius: 4
                anchors.verticalCenter: parent.verticalCenter
                color: signedIn ? Theme.success : pending ? Theme.accent : Theme.muted
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - statusLabel.width - 22
                text: root.heading
                textFormat: Text.PlainText
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: root.compact ? 12 : 16
                font.weight: 600
                elide: Text.ElideRight
            }
            Text {
                id: statusLabel
                anchors.verticalCenter: parent.verticalCenter
                text: root.signInLabel
                color: root.signedIn ? Theme.success : root.pending ? Theme.accent : Theme.muted
                font.family: Theme.font
                font.pixelSize: root.compact ? 11 : 13
                font.weight: 600
            }
        }

        Text {
            width: parent.width
            visible: root.signedIn
            text: root.libraryImportAvailable
                ? (root.compact || collectionActions.implicitHeight <= 0
                    ? qsTr("Sesión iniciada. Ciacco puede usar tu cuenta y las funciones de importación disponibles en este plugin.")
                    : qsTr("Elige qué quieres traer a tu biblioteca."))
                : qsTr("Cuenta conectada. La sesión queda guardada en el servicio local y se usará para las funciones que requieran cuenta.")
            textFormat: Text.PlainText
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: root.compact ? 11 : 13
            lineHeight: 1.2
            wrapMode: Text.WordWrap
        }

        Text {
            width: parent.width
            visible: !root.signedIn && !root.pending && root.auth.error !== ""
            text: root.auth.error || ""
            textFormat: Text.PlainText
            color: Theme.warning
            font.family: Theme.font
            font.pixelSize: root.compact ? 11 : 13
            wrapMode: Text.WordWrap
        }

        Column {
            width: parent.width
            visible: root.pending
            spacing: 7

            Text {
                width: parent.width
                visible: root.code.length > 0
                text: qsTr("Abre la página de verificación de %1 e introduce este código. Ciacco comprobará la sesión automáticamente.").arg(root.providerName)
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: root.compact ? 11 : 13
                lineHeight: 1.2
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width
                visible: root.code.length === 0
                text: qsTr("Completa el inicio de sesión de %1 en la ventana de tu navegador. Ciacco comprobará la sesión automáticamente.").arg(root.providerName)
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: root.compact ? 11 : 13
                lineHeight: 1.2
                wrapMode: Text.WordWrap
            }

            Rectangle {
                visible: root.code.length > 0
                width: parent.width
                height: 44
                radius: Theme.radiusSm
                color: Theme.searchBg
                border.width: 1
                border.color: Theme.borderStrong

                Text {
                    objectName: "pluginAuthCode-" + root.pluginId
                    anchors.centerIn: parent
                    text: root.code.length > 0 ? root.code : "…"
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.mono
                    font.pixelSize: 20
                    font.weight: 700
                    font.letterSpacing: 2
                }
            }

            Flow {
                width: parent.width
                spacing: 6

                ActionButton {
                    objectName: "pluginAuthOpen-" + root.pluginId
                    visible: root.canOpenUrl && root.code.length > 0
                    text: qsTr("Abrir página de verificación")
                    icon: "external"
                    primary: true
                    small: root.compact
                    onClicked: shell.openExternal(root.verifyUrl)
                }
                ActionButton {
                    objectName: "pluginAuthCopy-" + root.pluginId
                    visible: root.code.length > 0
                    text: qsTr("Copiar código")
                    icon: "check"
                    small: root.compact
                    onClicked: {
                        if (core.copyToClipboard(root.code)) root.store.showToast(qsTr("Código copiado."));
                    }
                }
                ActionButton {
                    objectName: "pluginAuthCancel-" + root.pluginId
                    text: qsTr("Cancelar")
                    small: root.compact
                    enabled: !root.busy
                    onClicked: root.logoutAuth()
                }
            }
        }

        Item {
            width: parent.width
            visible: !root.pending
            readonly property bool stacked: width < 540 && collectionActions.implicitHeight > 0
            height: stacked ? collectionActions.implicitHeight + sessionActions.implicitHeight + 10
                            : Math.max(collectionActions.implicitHeight, sessionActions.implicitHeight)

            Flow {
                id: collectionActions
                anchors.left: parent.left
                anchors.right: parent.stacked ? parent.right : sessionActions.left
                anchors.rightMargin: parent.stacked ? 0 : 12
                spacing: 8
            }

            Flow {
                id: sessionActions
                anchors.left: root.compact ? parent.left : undefined
                anchors.right: root.compact ? undefined : parent.right
                y: parent.stacked ? collectionActions.implicitHeight + 10 : 0
                width: implicitWidth
                spacing: 6

                ActionButton {
                    objectName: "pluginAuthStart-" + root.pluginId
                    visible: !root.signedIn && !root.guestOnly
                    text: root.busy ? qsTr("Iniciando sesión…") : qsTr("Conectar cuenta")
                    icon: "external"
                    primary: root.primarySessionAction
                    small: root.compact
                    enabled: !root.busy
                    onClicked: root.beginAuth()
                }
                ActionButton {
                    objectName: "pluginAuthLogout-" + root.pluginId
                    visible: root.signedIn
                    text: root.busy ? qsTr("Cerrando sesión…") : qsTr("Cerrar sesión")
                    icon: "close"
                    destructive: root.compact
                    small: root.compact
                    enabled: !root.busy
                    onClicked: root.logoutAuth()
                }
                ActionButton {
                    objectName: "pluginAuthRefresh-" + root.pluginId
                    visible: root.auth.state === "failed" && !root.signedIn
                    text: qsTr("Comprobar de nuevo")
                    icon: "refresh"
                    small: root.compact
                    enabled: !root.busy
                    onClicked: root.refreshAuth()
                }
            }
        }
    }
}
