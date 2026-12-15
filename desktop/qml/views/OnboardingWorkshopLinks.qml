pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Sample data follows the activity fields in desktop-ffi/discord.rs and
// media_controls.rs. Nothing here publishes an activity or controls a player.
Item {
    id: links
    required property var ui
    property int topic: 0
    property int choice: 0
    property bool cover: true
    property bool technical: true
    property bool buttons: false
    property int song: 0
    property int quality: 0
    function snapshot() { return { cover, technical, buttons, song, quality }; }
    function restore(saved) {
        cover = saved.cover;
        technical = saved.technical;
        buttons = saved.buttons;
        song = saved.song;
        quality = saved.quality;
    }
    readonly property var entries: [
        { key: "discord", name: "Discord", title: qsTr("¿Qué verían tus amigos?"),
          body: qsTr("Prueba una pista ficticia en tu perfil. Cambia de estado y decide qué te gustaría mostrar."),
          choices: [qsTr("Sonando"), qsTr("En pausa"), qsTr("Sin pista")], view: discord },
        { key: "windows", name: "Windows", title: qsTr("Sin abrir la ventana."),
          body: qsTr("Prueba los controles de Windows. Al cambiar de pista también cambian la portada y el título."),
          choices: [qsTr("Reproducir"), qsTr("Pausar"), qsTr("Detener")], view: windows },
        { key: "lan", name: qsTr("Red local"), title: qsTr("Del PC al bolsillo."),
          body: qsTr("Sigue el viaje de una canción hasta el móvil. Prueba si prefieres conservar el archivo o enviar una copia más ligera."),
          choices: [qsTr("Vincular"), qsTr("Elegir"), qsTr("Enviar")], view: transfer },
        { key: "artist", name: qsTr("Artistas"), title: qsTr("¿Es el mismo artista?"),
          body: qsTr("Compara una coincidencia verificada con otra dudosa. La foto y el nombre no bastan para atribuir una biografía."),
          choices: [qsTr("Coincide"), qsTr("Hay dudas")], view: artist },
        { key: "updates", name: qsTr("Versiones"), title: qsTr("Antes de actualizar."),
          body: qsTr("Ciacco puede comprobar las publicaciones de GitHub al abrirse. Consulta y descarga son decisiones distintas."),
          choices: [qsTr("Al día"), qsTr("Disponible"), qsTr("Sin red")], view: update },
        { key: "overview", name: qsTr("Vista general"), title: qsTr("El sonido, más allá de la ventana."),
          body: qsTr("La misma canción puede salir de la ventana sin salir de Ciacco."),
          choices: [qsTr("Controlar"), qsTr("Llevar al móvil"), qsTr("Mostrar en Discord")], view: overview }
    ]
    readonly property var tools: topic === 0 && choice !== 2 ? visibilityOptions : topic === 2 ? transferOptions : null
    readonly property string hint: {
        switch (topic) {
        case 0: return choice === 2
            ? qsTr("Este estado solo se muestra si activas el modo inactivo. Puedes dejarlo oculto.")
            : cover ? qsTr("La portada real puede buscarse en Deezer o iTunes. La presencia se activa por separado en Ajustes → Integraciones.")
            : qsTr("Sin portada se usa el icono de Ciacco. Esta prueba no cambia tu perfil.")
        case 1: return qsTr("Si Windows no ofrece controles multimedia, puedes seguir usando los del reproductor.")
        case 2: return qsTr("La conexión real requiere iniciar el servidor y emparejar el móvil. Aquí no se abre un puerto ni se genera un código.")
        case 4: return qsTr("Puedes desactivar la comprobación automática en Ajustes → Actualizaciones. La instalación en Windows se hace aparte.")
        case 5: return qsTr("Esta visita no conecta servicios ni cambia tus permisos.")
        default: return qsTr("Puedes desactivar la consulta de fotos y biografías en Integraciones. Tus canciones siguen en la biblioteca.")
        }
    }

    readonly property var songs: [
        [ui.track, ui.artist, ui.album, 211],
        ["Un río en la ventana", "Norte de Tinta", "Horas de agua", 192],
        ["Ecos de papel", "Rojo Mineral", "Cuarto impar", 183]
    ]
    readonly property var track: songs[song]
    readonly property var versions: [qsTr("Original"), "192 kbps", "256 kbps"]
    readonly property bool animate: ui.motion && visible
    readonly property color ink: ui.ink
    readonly property color quiet: ui.quiet
    readonly property color accent: ui.accent
    readonly property color surface: ui.strong ? Theme.bg : Theme.dark ? "#1c1c25" : "#fafaff"
    readonly property color rule: ui.strong ? ink : Theme.glassBorderStrong
    readonly property real inset: ui.compact ? 21 : 28
    property real progress: 0
    function clock(sec) { return Math.floor(sec / 60) + ":" + ("0" + Math.floor(sec % 60)).slice(-2); }
    function playSample() {
        motion.stop();
        progress = topic === 2 && choice === 2 ? 1 : 0;
        if (!animate) return;
        if (topic < 2 && choice === 0 || topic === 2 && choice === 2) motion.restart();
    }
    onChoiceChanged: playSample()
    onTopicChanged: { song = 0; playSample(); }
    onSongChanged: playSample()
    onAnimateChanged: if (!animate && motion) { motion.stop(); progress = topic === 2 && choice === 2 ? 1 : 0; }
    Component.onCompleted: playSample()
    NumberAnimation {
        id: motion
        target: links
        property: "progress"
        from: 0; to: 1
        duration: links.topic === 2 ? 1350 : 7600
        easing.type: links.topic === 2 ? Easing.InOutCubic : Easing.Linear
    }

    component Type: Text {
        color: links.ink
        font.family: Theme.font
        font.pixelSize: 15
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }
    component Fine: Type {
        color: links.quiet
        font.pixelSize: 13
    }
    component Card: Rectangle {
        anchors.centerIn: parent
        width: Math.min(parent.width - 4, 488)
        radius: 18
        color: links.surface
        border.width: 1; border.color: links.rule
    }
    component Caption: Fine {
        anchors.horizontalCenter: parent.horizontalCenter
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
    }
    component Timing: Item {
        width: parent.width
        height: 34
        readonly property int seconds: 51 + links.song * 12 + Math.floor(links.progress * 8)
        Rectangle {
            width: parent.width
            height: 4; radius: 2
            color: links.rule
            Rectangle {
                height: parent.height
                width: parent.width * parent.parent.seconds / links.track[3]
                color: links.accent
                radius: 2
            }
        }
        Fine { y: 10; text: links.clock(parent.seconds); font.family: Theme.mono }
        Fine { y: 10; anchors.right: parent.right; text: links.clock(links.track[3]); font.family: Theme.mono }
    }
    Component {
        id: visibilityOptions
        Flow {
            spacing: 5
            Repeater {
                model: [[qsTr("Portada"), "cover"], [qsTr("Formato"), "technical"], [qsTr("Enlaces"), "buttons"]]
                OnboardingWorkshopButton {
                    required property var modelData
                    objectName: "discordDemo-" + modelData[1]
                    quiet: true
                    text: modelData[0]
                    glyph: links[modelData[1]] ? "check" : "plus"
                    motion: links.animate
                    Accessible.role: Accessible.CheckBox
                    Accessible.checkable: true
                    Accessible.checked: links[modelData[1]]
                    onClicked: links[modelData[1]] = !links[modelData[1]]
                }
            }
        }
    }
    Component {
        id: transferOptions
        Flow {
            spacing: 5
            Repeater {
                model: links.versions
                OnboardingWorkshopButton {
                    required property int index
                    required property string modelData
                    objectName: "lanDemo-" + index
                    text: modelData
                    active: links.quality === index
                    tab: true
                    motion: links.animate
                    onClicked: { links.quality = index; links.playSample(); }
                }
            }
        }
    }

    Loader { anchors.fill: parent; sourceComponent: links.entries[links.topic].view }

    Component {
        id: discord
        Item {
            objectName: "workshopDiscord"
            readonly property bool idle: links.choice === 2
            Card {
                id: activity
                height: presence.height + 2 * links.inset
                Column {
                    id: presence
                    x: links.inset; y: links.inset
                    width: parent.width - 2 * links.inset
                    spacing: 16
                    Type {
                        width: parent.width
                        text: qsTr("ACTIVIDAD  /  DISCORD")
                        font.pixelSize: 11
                        font.weight: 650
                        font.letterSpacing: 1.4
                        color: links.quiet
                    }
                    Row {
                        width: parent.width
                        spacing: 16
                        OnboardingDemoArt {
                            id: jacket
                            width: links.ui.compact ? 89 : 115
                            logo: !links.cover || activity.parent.idle
                            motion: links.animate
                            Rectangle {
                                visible: !activity.parent.idle
                                anchors.right: parent.right; anchors.bottom: parent.bottom
                                anchors.margins: -4
                                width: 28; height: width; radius: width / 2
                                color: links.accent
                                border.width: 3
                                border.color: links.surface
                                AppIcon {
                                    anchors.centerIn: parent
                                    width: 14; height: width
                                    color: Theme.bg
                                    name: links.choice === 0 ? "play" : "pause"
                                    filled: true
                                }
                            }
                        }
                        Column {
                            width: parent.width - jacket.width - 16
                            spacing: 4
                            anchors.verticalCenter: parent.verticalCenter
                            Type { text: "Ciacco"; font.pixelSize: 18; font.weight: 635 }
                            Type {
                                objectName: "discordDemoTitle"
                                width: parent.width
                                text: activity.parent.idle ? qsTr("Explorando la biblioteca") : links.track[0]
                            }
                            Fine {
                                width: parent.width
                                text: activity.parent.idle ? qsTr("Ciacco · Reproductor local")
                                    : links.track[1] + (links.choice === 1 ? qsTr(" · En pausa") : "")
                            }
                            Fine {
                                visible: !activity.parent.idle
                                text: links.technical ? "FLAC · 96 kHz" : links.choice === 1 ? qsTr("En pausa") : qsTr("Reproduciendo")
                                color: links.accent
                                font.family: Theme.mono
                                font.pixelSize: 12
                            }
                        }
                    }
                    Timing { visible: links.choice === 0 }
                    Row {
                        visible: links.buttons
                        spacing: 7
                        Repeater {
                            model: activity.parent.idle ? ["Ciacco en GitHub"] : [qsTr("Buscar en YouTube"), "Ciacco en GitHub"]
                            Rectangle {
                                required property string modelData
                                width: text.implicitWidth + 20; height: 32; radius: 7
                                color: Theme.active
                                Type { id: text; anchors.centerIn: parent; text: parent.modelData; font.pixelSize: 12 }
                            }
                        }
                    }
                }
            }
            Caption {
                anchors.top: activity.bottom
                anchors.topMargin: 17
                text: qsTr("Vista de ejemplo  ·  Artista ficticia  ·  Sin publicar")
            }
        }
    }
    Component {
        id: overview
        Item {
            objectName: "workshopConnectionsOverview"
            Column {
                anchors.centerIn: parent
                width: Math.min(parent.width, 400)
                spacing: 14
                OnboardingDemoArt {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(parent.width * .38, 148)
                    height: width
                    motion: links.animate
                }
                Fine {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: links.ui.track
                }
                Item {
                    width: parent.width
                    height: 30
                    Rectangle {
                        anchors.centerIn: parent
                        width: parent.width * .66
                        height: 1
                        color: links.rule
                    }
                    Rectangle {
                        width: 10; height: width; radius: width / 2
                        x: parent.width * (1 + 2 * links.choice) / 6 - width / 2
                        anchors.verticalCenter: parent.verticalCenter
                        color: links.accent
                        Behavior on x {
                            NumberAnimation { duration: links.animate ? 285 : 0; easing.type: Easing.OutCubic }
                        }
                    }
                }
                Row {
                    width: parent.width
                    Repeater {
                        model: [qsTr("Windows"), qsTr("Red local"), "Discord"]
                        Fine {
                            required property int index
                            required property string modelData
                            width: parent.width / 3
                            horizontalAlignment: Text.AlignHCenter
                            color: index === links.choice ? links.accent : links.quiet
                            text: modelData
                        }
                    }
                }
                Fine {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: [
                        qsTr("▶   La luz aprende a cantar"),
                        qsTr("Archivo original   →   Otro dispositivo"),
                        qsTr("Escuchando Ciacco   ·   Lía Nácar")
                    ][links.choice]
                    color: links.accent
                }
            }
        }
    }
    Component {
        id: windows
        Item {
            objectName: "workshopWindows"
            Card {
                id: controls
                height: deck.height + 2 * links.inset
                Column {
                    id: deck
                    x: links.inset; y: links.inset
                    width: parent.width - 2 * links.inset
                    spacing: 18
                    Fine { text: qsTr("Ciacco   /   Windows") }
                    Row {
                        width: parent.width
                        spacing: 18
                        OnboardingDemoArt {
                            id: album
                            width: links.ui.compact ? 78 : 98
                            variation: links.song
                            motion: links.animate
                        }
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - album.width - 18
                            spacing: 5
                            Type {
                                objectName: "windowsDemoTitle"
                                width: parent.width
                                text: links.track[0]
                                font.pixelSize: 19; font.weight: 610
                            }
                            Fine { width: parent.width; text: links.track[1] }
                        }
                    }
                    Timing { visible: links.choice !== 2 }
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 19
                        Repeater {
                            model: ["prev", links.choice === 0 ? "pause" : "play", "next"]
                            IconButton {
                                required property int index
                                required property string modelData
                                objectName: "windowsDemo-" + index
                                icon: modelData
                                buttonSize: 41
                                baseColor: links.ink
                                tooltip: index === 0 ? qsTr("Pista anterior de ejemplo")
                                    : index === 2 ? qsTr("Pista siguiente de ejemplo")
                                    : links.choice === 0 ? qsTr("Pausar muestra") : qsTr("Reanudar muestra")
                                onClicked: {
                                    if (index === 1) links.choice = links.choice === 0 ? 1 : 0;
                                    else {
                                        links.song = (links.song + (index === 2 ? 1 : 2)) % 3;
                                        links.choice = 0;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Caption {
                anchors.top: controls.bottom; anchors.topMargin: 18
                text: qsTr("Controles de ejemplo  ·  Sin sonido")
            }
        }
    }
    Component {
        id: transfer
        Item {
            objectName: "workshopLan"
            Column {
                width: parent.width
                anchors.verticalCenter: parent.verticalCenter
                spacing: 22
                Item {
                    width: parent.width
                    height: 173
                    Rectangle {
                        width: parent.width * .36; height: width * .71; radius: 10
                        anchors.verticalCenter: parent.verticalCenter
                        color: links.surface
                        border.width: 2; border.color: links.quiet
                        OnboardingDemoArt { anchors.centerIn: parent; width: parent.height * .74 }
                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: parent.height + 4; radius: 2
                            width: parent.width + 16; height: 4
                            color: links.quiet
                        }
                    }
                    Rectangle {
                        width: parent.width * .19; height: width * 1.87; radius: 13
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.right: parent.right
                        color: links.surface
                        border.width: 2; border.color: links.quiet
                        OnboardingDemoArt {
                            width: parent.width * .84
                            anchors.centerIn: parent
                            opacity: links.choice === 2 ? links.progress : 0
                        }
                        AppIcon {
                            anchors.centerIn: parent
                            name: "wifi"
                            color: links.accent
                            opacity: links.choice === 2 ? 1 - links.progress : 1
                        }
                    }
                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        x: parent.width * .4
                        width: parent.width * .37
                        spacing: (width - 54) / 8
                        Repeater {
                            model: 9
                            Rectangle {
                                required property int index
                                width: 6; height: 6; radius: 3
                                color: index < links.progress * 9 ? links.accent : links.rule
                            }
                        }
                    }
                }
                Type {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: links.choice === 0 ? qsTr("Vincular por QR") : links.choice === 1
                        ? links.versions[links.quality] : qsTr("Envío de ejemplo  ·  %1 %").arg(Math.floor(links.progress * 100))
                    font.pixelSize: 22; font.weight: 590
                }
                Caption {
                    text: links.choice === 0 ? qsTr("Misma red local  ·  Sin emparejar")
                         : links.quality ? qsTr("Copia compacta a %1  ·  El original no cambia").arg(links.versions[links.quality])
                         : qsTr("Mismo archivo  ·  Sin conversión")
                }
            }
        }
    }
    Component {
        id: update
        Item {
            objectName: "workshopUpdate"
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                spacing: 21
                OnboardingDemoArt {
                    width: 102; logo: true
                    anchors.horizontalCenter: parent.horizontalCenter
                    motion: links.animate
                }
                Type {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: [qsTr("Al día"), qsTr("Hay otra versión"), qsTr("Sin conexión")][links.choice]
                    font.pixelSize: 25; font.weight: 620
                }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 18
                    Repeater {
                        model: [qsTr("Ciacco"), qsTr("GitHub"), qsTr("Instalador")]
                        Column {
                            required property string modelData
                            required property int index
                            spacing: 7
                            AppIcon {
                                anchors.horizontalCenter: parent.horizontalCenter
                                name: index === 0 ? "floating" : index === 1 ? "external" : "download"
                                width: 26; height: width
                                color: index === 0 || index === 1 && links.choice !== 2 ? links.accent : links.quiet
                            }
                            Fine { text: parent.modelData }
                        }
                    }
                }
                Caption {
                    text: [qsTr("Sin cambios pendientes"), qsTr("Revisa las notas antes de instalar"),
                           qsTr("Inténtalo más tarde. Tu música sigue disponible.")][links.choice]
                }
                Caption { text: qsTr("Ejemplo  ·  Sin consultar ni descargar") }
            }
        }
    }
    Component {
        id: artist
        Item {
            objectName: "workshopArtist"
            Column {
                width: parent.width
                anchors.verticalCenter: parent.verticalCenter
                spacing: 17
                Rectangle {
                    width: 122; height: width; radius: 61
                    anchors.horizontalCenter: parent.horizontalCenter
                    color: links.surface
                    border.width: 1; border.color: links.rule
                    Type {
                        anchors.centerIn: parent
                        text: "LN"; font.family: Theme.editorial
                        font.pixelSize: 43; font.italic: true
                        color: links.accent
                    }
                }
                Type {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "Lía Nácar"
                    font.pixelSize: 28; font.weight: 635
                }
                Caption { text: qsTr("1 álbum  ·  3 canciones en tu biblioteca") }
                Rectangle { width: parent.width; height: 1; color: links.rule }
                Caption {
                    color: links.ink
                    text: links.choice ? qsTr("Sin biografía confirmada")
                        : qsTr("Lía Nácar compone con sonidos de lluvia y viejas cintas familiares. Su primer disco se llama El cielo al revés.")
                    font.pixelSize: 15
                }
                Caption { text: qsTr("Perfil ficticio  ·  Sin consulta en línea") }
            }
        }
    }
}
