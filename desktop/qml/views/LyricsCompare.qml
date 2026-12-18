pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Ciacco.Desktop

Dialog {
    id: root
    objectName: "lyricsCompare"
    required property var store
    readonly property var versions: store.lyricComparisonVersions || []
    readonly property var candidate: versions[picker.currentIndex] || null
    title: qsTr("Buscar letras en línea")
    width: Math.min(880, parent.width - 48)
    height: Math.min(610, parent.height - 48)
    anchors.centerIn: parent
    focus: true
    modal: true
    closePolicy: Popup.CloseOnEscape
    Component.onCompleted: open()
    onClosed: store.lyricComparisonOpen = false

    Dialog {
        id: confirmUse
        objectName: "confirmUseLyric"
        property var version
        property int trackId: -1
        title: qsTr("¿Usar esta letra?")
        anchors.centerIn: parent
        width: Math.min(root.width - 32, 420)
        modal: true
        standardButtons: Dialog.Ok | Dialog.Cancel
        contentItem: Label {
            wrapMode: Text.WordWrap
            text: root.store.currentTrack?.id === 0
                ? qsTr("Será la letra activa para esta pista remota en Ciacco. La versión anterior queda respaldada y podrás restaurarla desde el asistente.")
                : qsTr("Será la letra activa en Ciacco. La anterior queda respaldada y los archivos de tu música no cambian.")
        }
        onAccepted: root.store.useLyricVersion(version, trackId)
    }

    function timing(lyrics) {
        return lyrics?.hasWordTiming ? qsTr("Por palabra") : lyrics?.isSynced ? qsTr("Por línea") : qsTr("Sin marcas")
    }

    header: Label {
        text: root.title
        padding: 18
        color: Theme.text
        font.pixelSize: 20
        font.bold: true
    }
    background: Rectangle { color: Theme.elevated; border.color: Theme.borderStrong; radius: 14 }
    contentItem: ColumnLayout {
        spacing: 10
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: root.store.lyricComparisonRequest > 0 ? qsTr("Buscando versiones de esta grabación…")
                : root.store.lyricComparisonError || (root.versions.length
                  ? qsTr("Escoge una versión para revisar. Tu letra guardada no cambia.") : qsTr("No hay una versión compatible con esta grabación. Las versiones de otras duraciones no se ofrecen como sincronizadas."))
            color: Theme.textSecondary
            HoverHandler { id: details }
            ToolTip.visible: details.hovered && !!root.store.lyricComparisonDetail
            ToolTip.text: root.store.lyricComparisonDetail || ""
        }
        ComboBox {
            id: picker
            objectName: "lyricsVersionPicker"
            Layout.fillWidth: true
            visible: root.versions.length > 0
            Accessible.name: qsTr("Versión de LRCLIB")
            palette.base: Theme.elevated
            palette.button: Theme.hover
            palette.buttonText: Theme.text
            palette.text: Theme.text
            palette.highlight: Theme.accentSoft
            palette.highlightedText: Theme.text
            background: Rectangle {
                implicitHeight: 38
                radius: 8
                color: Theme.bg
                border.color: picker.visualFocus ? Theme.focusRing : Theme.borderStrong
            }
            contentItem: Label {
                leftPadding: 12
                rightPadding: 36
                verticalAlignment: Text.AlignVCenter
                text: picker.displayText
                color: Theme.text
                elide: Text.ElideRight
            }
            indicator: AppIcon {
                anchors.right: parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                width: 16
                height: 16
                name: "chevron-down"
                color: Theme.textSecondary
            }
            model: Array.from(root.versions).map((version, i) => {
                const parts = [qsTr("Versión %1").arg(i + 1), version.album || version.title, root.timing(version.lyrics)];
                if (version.durationMs > 0) parts.push(root.store.formatTime(version.durationMs));
                return parts.join(" · ");
            })
        }
        Label {
            Layout.fillWidth: true
            visible: !!root.candidate
            text: root.candidate ? qsTr("%1 · %2 · LRCLIB").arg(root.candidate.title).arg(root.candidate.artist) : ""
            elide: Text.ElideRight
            color: Theme.textSecondary
        }
        GridLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            columns: root.width >= 660 ? 2 : 1
            columnSpacing: 12
            rowSpacing: 6
            Preview {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: (root.availableWidth - 12) / 2
                Layout.minimumWidth: 0
                title: qsTr("Letra actual · %1").arg(root.timing(root.store.lyricsData))
                text: root.store.lyricsData?.text || qsTr("Esta pista no tiene letra guardada.")
            }
            Preview {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: (root.availableWidth - 12) / 2
                Layout.minimumWidth: 0
                title: qsTr("Versión de LRCLIB")
                text: root.candidate?.lyrics?.text || ""
            }
        }
    }

    component Preview: ColumnLayout {
        id: preview
        required property string title
        required property string text
        Label { text: preview.title; color: Theme.text; font.bold: true }
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            background: Rectangle { color: Theme.bg; border.color: Theme.border; radius: 8 }
            TextArea {
                text: preview.text
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.Wrap
                textFormat: TextEdit.PlainText
                Accessible.name: preview.title
                color: Theme.text
            }
        }
    }

    footer: Flow {
        spacing: 7
        padding: 8
        ActionButton {
            objectName: "lyricsComparisonRetry"
            visible: !!root.store.lyricComparisonError && root.store.internetEnabled === true
            text: qsTr("Reintentar")
            onClicked: root.store.compareCurrentLyrics()
        }
        ActionButton {
            Layout.topMargin: 8
            Layout.bottomMargin: 10
            text: qsTr("Cerrar")
            onClicked: root.close()
        }
        ActionButton {
            objectName: "lyricsVersionToStudio"
            visible: !!root.store.currentTrack
            text: qsTr("Editar en Studio")
            icon: "edit"
            Layout.topMargin: 8
            Layout.bottomMargin: 10
            Layout.rightMargin: 12
            enabled: root.candidate?.lyrics?.isSynced === true
            onClicked: root.store.stageLyricVersion(root.candidate)
        }
        ActionButton {
            objectName: "lyricsUseVersion"
            text: qsTr("Usar esta letra")
            primary: true
            Layout.rightMargin: 12
            enabled: root.candidate?.lyrics?.isSynced === true && !!root.candidate?.lrc
            onClicked: {
                confirmUse.version = root.candidate;
                confirmUse.trackId = root.store.currentId;
                confirmUse.open();
            }
        }
    }
}
