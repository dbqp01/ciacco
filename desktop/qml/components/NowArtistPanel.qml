pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Ciacco.Desktop

Flickable {
    id: panel
    objectName: "nowArtistPanel"

    required property var store
    required property var track
    required property bool temporarySource

    readonly property var credits: {
        const source = track?.artists || [];
        const names = [];
        const seen = new Set();
        for (let i = 0; i < source.length; ++i) {
            const name = String(source[i] || "");
            const key = name.trim().toLowerCase();
            if (key && !seen.has(key)) {
                seen.add(key);
                names.push(name);
            }
        }
        return names;
    }
    readonly property string creditKey: JSON.stringify(credits)
    property string selectedCredit: ""
    property bool expanded: false
    readonly property string artistName: credits.includes(selectedCredit) ? selectedCredit : (credits[0] || "")
    readonly property var artistInfo: !temporarySource && artistName ? store.artistInfoFor(artistName) : null
    readonly property bool loading: !!artistName && !temporarySource
                                    && store.artistInfoLoading.toLowerCase() === artistName.toLowerCase()
    readonly property string biography: String(artistInfo?.biography || "").trim()
    readonly property var related: (artistInfo?.similarArtists || []).filter(artist => !!artist?.name?.trim())
    readonly property int relatedColumns: article.width >= 486 ? 2 : 1

    contentWidth: width
    contentHeight: article.height + 16
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

    onCreditKeyChanged: {
        selectedCredit = "";
        cancelFlick();
        contentY = 0;
    }
    onArtistNameChanged: {
        expanded = false;
        cancelFlick();
    }

    function enter() {
        // Same cached/opt-in route as the library, never a forced refresh.
        if (artistName && !temporarySource) store.loadArtistInfo(artistName, false);
    }

    function showFocus(target) {
        if (!visible || !target?.activeFocus) return;
        const y = target.mapToItem(contentItem, 0, 0).y;
        const top = y - 8;
        const bottom = y + target.height + 8;
        const destination = top < contentY ? top : bottom > contentY + height ? bottom - height : contentY;
        cancelFlick();
        contentY = Math.max(0, Math.min(contentHeight - height, destination));
    }

    component PaperLabel: Text {
        color: Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 11
        font.weight: Font.DemiBold
        font.letterSpacing: 0.8
    }

    component QuietAction: Button {
        id: button
        property string glyph: ""
        property bool marked: false
        property bool arrow: false
        property bool divider: false

        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        leftPadding: 8
        rightPadding: 8
        spacing: 6
        height: 32
        opacity: enabled ? 1 : 0.58
        Accessible.name: text
        onActiveFocusChanged: if (activeFocus) Qt.callLater(panel.showFocus, button)
        Keys.onReturnPressed: triggerAction()
        Keys.onEnterPressed: triggerAction()
        function triggerAction() { if (visible && enabled) clicked(); }

        contentItem: RowLayout {
            spacing: button.spacing

            AppIcon {
                visible: button.glyph.length > 0
                name: button.glyph
                color: Theme.textSecondary
                rotation: button.marked && button.glyph === "chevron-down" ? 180 : 0
                Layout.preferredWidth: 13
                Layout.preferredHeight: 13
            }

            Text {
                Layout.fillWidth: true
                text: button.text
                textFormat: Text.PlainText
                color: button.marked || button.arrow ? Theme.text : Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: button.arrow ? 13 : 12
                font.weight: button.marked || button.arrow ? Font.DemiBold : Font.Medium
                elide: Text.ElideRight
                Accessible.ignored: true
            }

            AppIcon {
                visible: button.arrow
                name: "chevron-right"
                color: Theme.textSecondary
                Layout.preferredWidth: 12
                Layout.preferredHeight: 12
            }
        }

        background: Rectangle {
            radius: Theme.radiusSm
            color: button.down || button.hovered ? Theme.hover
                   : button.marked ? Theme.glassCard : "transparent"
            border.width: button.activeFocus ? 2 : button.marked ? 1 : 0
            border.color: button.activeFocus ? Theme.focusRing : Theme.borderStrong

            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: Theme.border
                visible: button.divider && !button.activeFocus
            }
        }
    }

    ColumnLayout {
        id: article
        x: 4
        y: 6
        width: Math.max(0, Math.min(panel.width - 18, 560))
        spacing: 14

        RowLayout {
            Layout.fillWidth: true
            spacing: 15

            ArtistPortrait {
                id: artistImage
                Layout.preferredWidth: article.width >= 380 ? 86 : 64
                Layout.preferredHeight: Layout.preferredWidth
                store: panel.temporarySource ? null : panel.store
                artist: panel.artistName
                accent: Theme.accent
                Accessible.ignored: true
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3

                PaperLabel {
                    text: qsTr("ARTISTA")
                }

                Text {
                    objectName: "nowArtistName"
                    Layout.fillWidth: true
                    text: panel.artistName || qsTr("Artista sin identificar")
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: article.width >= 380 ? 29 : 23
                    font.weight: Font.DemiBold
                    font.letterSpacing: -0.65
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }

                QuietAction {
                    id: refresh
                    objectName: "nowArtistRefresh"
                    visible: !panel.temporarySource && !!panel.artistName
                    enabled: visible
                    opacity: panel.loading ? 0.65 : 1
                    text: panel.loading ? qsTr("Consultando…") : qsTr("Actualizar")
                    glyph: "refresh"
                    Accessible.description: qsTr("Consultar información de %1 en línea").arg(panel.artistName)
                    onClicked: if (!panel.loading) panel.store.loadArtistInfo(panel.artistName, true)
                }
            }
        }

        ColumnLayout {
            id: chooseCredit
            Layout.fillWidth: true
            spacing: 5
            visible: panel.credits.length > 1

            PaperLabel { text: qsTr("EN ESTA PISTA") }

            Flow {
                id: creditButtons
                Layout.fillWidth: true
                Layout.preferredHeight: childrenRect.height
                spacing: 5

                Repeater {
                    model: panel.credits
                    delegate: QuietAction {
                        id: credit
                        required property string modelData
                        required property int index
                        objectName: "nowArtistCredit-" + index
                        width: Math.min(creditButtons.width, implicitWidth)
                        height: 28
                        text: modelData
                        marked: panel.artistName === modelData
                        Accessible.selected: marked
                        onClicked: {
                            if (marked) return;
                            panel.selectedCredit = modelData;
                            panel.enter();
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            height: 1
            color: Theme.borderStrong
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 7

            RowLayout {
                Layout.fillWidth: true

                PaperLabel {
                    Layout.fillWidth: true
                    text: qsTr("BIOGRAFÍA")
                }

                QuietAction {
                    objectName: "nowArtistReadMore"
                    visible: !!panel.biography && (panel.expanded || bio.truncated)
                    marked: panel.expanded
                    text: panel.expanded ? qsTr("Leer menos") : qsTr("Leer más")
                    Accessible.description: qsTr("Mostrar u ocultar la biografía completa")
                    glyph: "chevron-down"
                    onClicked: panel.expanded = !panel.expanded
                }
            }

            Text {
                id: bio
                objectName: "nowArtistBiography"
                Layout.preferredWidth: Math.min(article.width, 512)
                Layout.maximumWidth: Layout.preferredWidth
                text: panel.temporarySource
                      ? qsTr("Para esta fuente, Ciacco no consulta biografías en otros servicios.")
                      : panel.biography ? panel.biography
                      : panel.loading ? qsTr("Buscando una biografía…")
                      : panel.artistName ? qsTr("No hay una biografía guardada. Actualizar permite consultarla en línea.")
                      : qsTr("Esta pista no incluye un crédito de artista.")
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 14
                lineHeight: 1.26
                wrapMode: Text.Wrap
                maximumLineCount: panel.expanded ? 2147483647 : 6
                elide: panel.expanded ? Text.ElideNone : Text.ElideRight
                textFormat: Text.PlainText
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 5
            visible: panel.related.length > 0

            PaperLabel { text: qsTr("ARTISTAS SIMILARES") }

            Grid {
                id: relatedGrid
                Layout.fillWidth: true
                Layout.preferredHeight: childrenRect.height
                columns: panel.relatedColumns
                columnSpacing: 12
                rowSpacing: 0

                Repeater {
                    model: panel.related
                    delegate: QuietAction {
                        required property var modelData
                        required property int index
                        objectName: "nowArtistRelated-" + index
                        width: (relatedGrid.width - (relatedGrid.columns - 1) * relatedGrid.columnSpacing) / relatedGrid.columns
                        text: String(modelData.name)
                        arrow: true
                        divider: true
                        onClicked: panel.store.openArtist(modelData.name)
                    }
                }
            }
        }
    }
}
