import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Dedicated Lyrics & Local AI view inspired by v4.6.2 "Letras a tiempo" + v5 CLAP mood models.
Item {
    id: root

    required property var store

    readonly property var settings: store.settings || ({})
    readonly property string activePlan: settings.localSyncPlan || "auto"

    readonly property var engines: [
        {
            id: "lite",
            num: "01",
            name: qsTr("Lite"),
            profile: qsTr("LIGERO · CPU"),
            flow: qsTr("Letra existente → tiempos"),
            specs: "wav2vec2 int8 · ~380 MB"
        },
        {
            id: "basic",
            num: "02",
            name: qsTr("Turbo"),
            profile: qsTr("ESCRITORIO · GPU OPCIONAL"),
            flow: qsTr("Audio → transcribe y alinea"),
            specs: "Whisper turbo q8 + wav2vec2 · ~1.1 GB"
        },
        {
            id: "medium",
            num: "03",
            name: qsTr("Studio"),
            profile: qsTr("PC POTENTE · NVIDIA 5 GB"),
            flow: qsTr("Audio complejo → máxima precisión"),
            specs: "Whisper large-v3 f16 + wav2vec2 · ~3.4 GB"
        },
        {
            id: "auto",
            num: "04",
            name: qsTr("Smart"),
            profile: qsTr("AUTOMÁTICO"),
            flow: qsTr("Lite si hay letra · Whisper si falta"),
            specs: "Lite · Turbo · Studio si hace falta"
        }
    ]

    function planDisplayName(id) {
        for (let i = 0; i < engines.length; ++i) {
            if (engines[i].id === id) return engines[i].name;
        }
        return "Smart";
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
            spacing: 26

            // ----- Editorial Masthead -----
            Item {
                width: parent.width
                height: 82

                Column {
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
                        width: parent.width
                        text: qsTr("Alinea una letra existente, transcribe desde el audio o analiza el ánimo de tu biblioteca sin salir de la app.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }
                }

                Column {
                    id: statusCol
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3

                    Text {
                        anchors.right: parent.right
                        text: qsTr("MOTOR ACTIVO")
                        color: Theme.muted
                        font.family: Theme.font
                        font.pixelSize: 10
                        font.weight: 600
                        font.letterSpacing: 1.1
                    }

                    Text {
                        anchors.right: parent.right
                        text: root.store.lyricsAligning
                              ? qsTr("Alineando…")
                              : qsTr("%1 · Listo").arg(root.planDisplayName(root.activePlan))
                        color: root.store.lyricsAligning ? Theme.accent : Theme.success
                        font.family: Theme.editorial
                        font.pixelSize: 18
                        font.italic: true
                    }
                }
            }

            // ----- 2x2 Engine Selector Grid -----
            Column {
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
                            required property var modelData
                            readonly property bool selected: root.activePlan === modelData.id

                            width: parent.columns === 2 ? (parent.width - 14) / 2 : parent.width
                            height: 152
                            radius: Theme.radiusLg
                            color: selected ? Theme.accentSoft : (cardMouse.containsMouse ? Theme.glassCardHover : Theme.glassCard)
                            border.width: selected ? 1.5 : 1
                            border.color: selected ? Theme.accent : (cardMouse.containsMouse ? Theme.glassBorderStrong : Theme.glassBorder)
                            scale: cardMouse.pressed ? 0.99 : 1.0

                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
                            Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }

                            Item {
                                anchors.fill: parent
                                anchors.margins: 18

                                Text {
                                    id: numLabel
                                    text: modelData.num
                                    color: selected ? Theme.accent : Theme.muted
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
                                        color: Theme.accent
                                    }

                                    Text {
                                        visible: selected
                                        text: qsTr("Activo")
                                        color: Theme.accent
                                        font.family: Theme.font
                                        font.pixelSize: 12
                                        font.weight: 600
                                    }

                                    Rectangle {
                                        visible: !selected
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
                                    color: Theme.muted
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
                                    color: selected ? Theme.accent : Theme.text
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
                                    color: Theme.muted
                                    font.family: Theme.mono
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                }
                            }

                            MouseArea {
                                id: cardMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.store.setSetting("localSyncPlan", modelData.id)
                            }
                        }
                    }
                }
            }

            // ----- Lyrics Actions & Options -----
            Rectangle {
                width: parent.width
                implicitHeight: lyricsOptCol.implicitHeight + 36
                radius: Theme.radiusLg
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder

                Column {
                    id: lyricsOptCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 18
                    spacing: 12

                    Column {
                        width: parent.width
                        spacing: 2
                        Text {
                            text: qsTr("Ajustes de sincronización y estudio")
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
                        subtitle: qsTr("Corrige desfases y huecos en las letras alineadas.")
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
                            enabled: root.store.currentTrack !== null && !root.store.remoteLyricsUnavailable && !root.store.lyricsAligning
                            onClicked: root.store.requestAlignment()
                        }

                        ActionButton {
                            text: qsTr("Abrir Lyrics Studio")
                            icon: "edit"
                            enabled: root.store.currentTrack !== null && !root.store.remoteLyricsUnavailable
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
