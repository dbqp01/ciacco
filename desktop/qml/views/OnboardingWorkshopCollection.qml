pragma ComponentBehavior: Bound
import QtQuick
import Ciacco.Desktop

// The first and last scene are two views of the same shelf. Neither the paper
// files nor the station have a URL. Real import requires a separate OS picker.
Item {
    id: shelf
    required property var ui
    required property bool radio
    property int topic: 0
    property int choice: 0
    readonly property var entries: radio ? [
        { key: "radio", name: qsTr("Internet Radio"), title: qsTr("Más allá de tu carpeta."),
          body: qsTr("Internet Radio añade búsqueda y reproducción de emisoras. Compara qué verías al darle acceso y qué queda si la fuente falla."),
          choices: [qsTr("Permisos"), qsTr("Activa"), qsTr("Sin red")] }
    ] : [
        { key: "shelf", name: qsTr("Biblioteca"), title: qsTr("Una canción, dos vistas."),
          body: qsTr("En la carpeta hay un archivo. Ciacco lee sus etiquetas y su portada para mostrarte el disco. Mira cómo aparece sin mover el original."),
          choices: [qsTr("Carpeta"), qsTr("En Ciacco"), qsTr("Sin vincular")] }
    ]
    readonly property var tools: radio ? connections : picker
    readonly property bool motion: ui.motion && visible
    readonly property bool indexed: choice === 1
    readonly property string hint: radio
        ? qsTr("Es una simulación. Para cambiar permisos de verdad, abre Fuentes en el resumen.")
        : ui.scanning ? qsTr("Leyendo tu carpeta. Puedes seguir mientras termina.")
        : ui.folders ? qsTr("Carpetas vinculadas: %1. Puedes revisarlas en el resumen.").arg(ui.folders)
        : qsTr("La muestra es ficticia. Si eliges una carpeta real, Ciacco empezará a indexarla. También puedes hacerlo después.")
    readonly property string liveState: ({
        enabled: qsTr("Activa en tu equipo"), disabled: qsTr("Desactivada en tu equipo"),
        bundled: qsTr("Incluida, sin instalar"), absent: qsTr("No está instalada")
    })[ui.stationState]
    component Note: Text {
        width: parent.width
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        font.family: Theme.font
        font.pixelSize: 14
        horizontalAlignment: Text.AlignHCenter
        color: shelf.ui.quiet
    }
    component Caption: Note {
        color: shelf.ui.ink
        font.pixelSize: shelf.ui.compact ? 20 : 23
        font.weight: 615
    }
    Component {
        id: picker
        OnboardingWorkshopButton {
            objectName: "workshopPickFolder"
            glyph: "folder"
            text: shelf.ui.folders ? qsTr("Elegir otra carpeta…") : qsTr("Elegir mi carpeta…")
            motion: shelf.motion
            enabled: !shelf.ui.scanning
            onClicked: shelf.ui.folderRequested()
        }
    }
    Component {
        id: connections
        Column {
            spacing: 8
            Note {
                horizontalAlignment: Text.AlignLeft
                text: "Internet Radio  ·  " + shelf.liveState
                color: shelf.ui.ink
                font.weight: 535
            }
            OnboardingWorkshopButton {
                objectName: "workshopOptionalLinks"
                motion: shelf.motion
                glyph: "plus"
                text: qsTr("Probar integraciones")
                onClicked: shelf.ui.change(shelf.ui.pages.findIndex(p => p.key === "links"), 0)
            }
        }
    }
    Loader {
        anchors.fill: parent
        sourceComponent: shelf.radio ? broadcast : collection
    }
    Component {
        id: collection
        Item {
            objectName: "workshopFolder"
            id: file
            readonly property real side: Math.min(parent.width * .52, parent.height * .5, 290)
            readonly property real inset: (height - side - 140) / 2
            readonly property real folderWidth: side * 1.14
            readonly property real fold: inset + side * .47
            readonly property color indigo: Theme.light ? "#62419d" : "#593783"
            readonly property color paper: Theme.light ? "#e9dff8" : "#dfc9fc"
            // Animate one object between a sleeve and a library cover. The
            // disclosure of the path below remains stationary in both views.
            Item {
                id: folder
                width: file.folderWidth
                height: file.side * .76
                anchors.horizontalCenter: parent.horizontalCenter
                y: file.fold - file.side * .17
                opacity: shelf.indexed ? 0 : 1
                Behavior on opacity { NumberAnimation { duration: shelf.motion ? 250 : 0 } }
                Rectangle {
                    width: parent.width * .43; height: 36; radius: 12
                    color: file.indigo
                }
                Rectangle {
                    width: parent.width; height: parent.height - 14; radius: 13
                    y: 14
                    color: file.indigo
                }
            }
            OnboardingDemoArt {
                id: cover
                width: shelf.indexed ? file.side : file.side * .69
                height: width
                anchors.horizontalCenter: parent.horizontalCenter
                y: file.inset + (shelf.indexed ? 0 : file.side * .105)
                rotation: shelf.indexed ? 0 : shelf.choice === 2 ? -8 : 6
                motion: shelf.motion
                Behavior on width { NumberAnimation { duration: shelf.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                Behavior on y { NumberAnimation { duration: shelf.motion ? 420 : 0; easing.type: Easing.OutQuart } }
                Behavior on rotation { NumberAnimation { duration: shelf.motion ? 530 : 0; easing.type: Easing.OutBack } }
            }
            Rectangle {
                width: folder.width; height: file.side * .56; radius: 13
                x: folder.x
                y: folder.y + folder.height - height + (shelf.indexed ? height * .48 : 0)
                opacity: folder.opacity
                Behavior on y { NumberAnimation { duration: shelf.motion ? 400 : 0; easing.type: Easing.OutCubic } }
                gradient: Gradient {
                    GradientStop { position: 0; color: file.paper }
                    GradientStop { position: 1; color: "#a991d9" }
                }
                Column {
                    anchors.centerIn: parent
                    width: parent.width - 14
                    spacing: 4
                    AppIcon { anchors.horizontalCenter: parent.horizontalCenter; width: 22; height: width; name: "folder"; color: "#211433" }
                    Note { text: shelf.ui.album; font.weight: 615; color: "#211433" }
                }
            }
            Column {
                width: parent.width
                y: file.inset + file.side + 31
                spacing: 7
                Caption { text: shelf.ui.track + (shelf.indexed ? "" : ".flac") }
                Note {
                    text: shelf.indexed ? shelf.ui.artist + "   ·   " + shelf.ui.album
                        : shelf.choice === 2 ? qsTr("Fuera de la biblioteca. El archivo sigue ahí.") : qsTr("Audio FLAC y letra .lrc en la misma carpeta")
                }
                Note {
                    color: shelf.ui.accent
                    text: shelf.indexed ? qsTr("Una pista indexada  ·  Cero copias") : qsTr("Un archivo de audio  ·  Sin mover")
                }
            }
        }
    }
    Component {
        id: broadcast
        Item {
            id: air
            objectName: "workshopRadio"
            readonly property real side: Math.min(height * .36, width * .38)
            readonly property color tint: shelf.ui.accent
            Column {
                width: parent.width
                anchors.verticalCenter: parent.verticalCenter
                spacing: shelf.ui.compact ? 14 : 20
                Item {
                    width: air.side; height: width
                    anchors.horizontalCenter: parent.horizontalCenter
                    Repeater {
                        model: 4
                        Rectangle {
                            required property int index
                            anchors.centerIn: parent
                            width: parent.width * (.53 + index * (shelf.indexed ? .155 : .093))
                            height: width; radius: width / 2
                            border.width: 1.4
                            border.color: air.tint
                            color: index === 0 ? Qt.alpha(air.tint, .1) : "transparent"
                            opacity: shelf.choice === 2 && index > 0 ? .06 : 1 - .23 * index
                            Behavior on width { NumberAnimation { duration: shelf.motion ? 520 : 0; easing.type: Easing.OutBack } }
                            Behavior on opacity { NumberAnimation { duration: shelf.motion ? 250 : 0 } }
                        }
                    }
                    AppIcon {
                        anchors.centerIn: parent
                        name: shelf.choice === 2 ? "close" : shelf.indexed ? "radio" : "wifi"
                        width: air.side * .26; height: width
                        color: air.tint
                    }
                }
                Caption {
                    text: [qsTr("Internet Radio pide acceso"), qsTr("Radio Nácar  ·  En directo"), qsTr("Emisora no disponible")][shelf.choice]
                }
                Note {
                    text: [qsTr("Buscar emisoras y reproducirlas por internet.\nDirectorio: de1.api.radio-browser.info"),
                           qsTr("Emisora de ejemplo. La señal se escucha en línea, sin importar el audio como una pista."),
                           qsTr("La radio necesita internet. Tu biblioteca local sigue disponible.")][shelf.choice]
                }
                Rectangle { width: parent.width; height: 1; color: Theme.glassBorderStrong }
                Row {
                    width: parent.width
                    spacing: 14
                    OnboardingDemoArt { width: 52; height: width; motion: shelf.motion }
                    Column {
                        width: parent.width - 68
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4
                        Note { horizontalAlignment: Text.AlignLeft; text: shelf.ui.track; font.weight: 595; color: shelf.ui.ink; font.pixelSize: 16 }
                        Note { horizontalAlignment: Text.AlignLeft; text: shelf.ui.artist + qsTr("  ·  Archivo local disponible") }
                    }
                }
            }
        }
    }
}
