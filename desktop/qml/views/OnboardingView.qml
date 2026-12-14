import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Rectangle {
    id: root

    required property var store
    property int step: 0
    readonly property int lastStep: 5
    property bool marketplaceRequested: false
    property string pluginOrRegistryUrl: ""

    readonly property var settings: store ? (store.settings || ({})) : ({})
    readonly property var accents: ["#f2f2f2", "#6260e3", "#f0266f", "#f78f1e", "#10b981", "#3fdcdd", "#a682ff", "#fb7185"]

    color: Qt.rgba(0, 0, 0, Theme.dark ? 0.78 : 0.36)

    function next() {
        if (step < lastStep) {
            step += 1;
        } else {
            root.store.completeOnboarding();
        }
    }

    function save(key, value) {
        if (root.store) {
            root.store.setSetting(key, value);
        }
    }

    function themeValue() {
        const value = settings.theme || "dark";
        return value === "light" || value === "system" ? value : "dark";
    }

    onStepChanged: {
        if (Theme.motion) stepIn.restart();
        if (step === 4 && !marketplaceRequested) {
            marketplaceRequested = true;
            root.store.fetchMarketplace();
        }
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
    }

    Rectangle {
        id: card
        anchors.centerIn: parent
        width: Math.min(parent.width - 56, 720)
        height: Math.min(parent.height - 56, 560)
        radius: Theme.radiusXl
        color: Theme.glassPanel
        border.width: 1
        border.color: Theme.glassBorderStrong
        clip: true

        NumberAnimation {
            id: stepIn
            target: stepContainer
            property: "opacity"
            from: 0.2
            to: 1.0
            duration: Theme.durMed
            easing.type: Easing.OutCubic
        }

        // Specular top glass highlight
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: Theme.radiusXl
            anchors.rightMargin: Theme.radiusXl
            height: 1
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.25; color: Theme.glassHighlight }
                GradientStop { position: 0.75; color: Theme.glassHighlight }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }

        // Top bar: animated BrandMark + step label + Skip
        Item {
            id: topHeader
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 64

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 28
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1

                BrandMark {
                    anchors.verticalCenter: parent.verticalCenter
                    size: 26
                    live: root.visible && root.step === 0
                    level: 0.28
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "iacco"
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 20
                    font.weight: 800
                    font.letterSpacing: -0.5
                }
            }

            Text {
                anchors.centerIn: parent
                text: String(root.step + 1).padStart(2, "0") + "  /  06"
                color: Theme.muted
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 13
            }

            Text {
                anchors.right: parent.right
                anchors.rightMargin: 28
                anchors.verticalCenter: parent.verticalCenter
                visible: root.step < root.lastStep
                text: qsTr("Omitir")
                color: skipHover.containsMouse ? Theme.text : Theme.muted
                font.family: Theme.font
                font.pixelSize: 12
                font.weight: 500

                MouseArea {
                    id: skipHover
                    anchors.fill: parent
                    anchors.margins: -6
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.store.completeOnboarding()
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: Theme.border
            }
        }

        // Step content host
        Item {
            id: stepContainer
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: topHeader.bottom
            anchors.bottom: footerBar.top
            anchors.leftMargin: 32
            anchors.rightMargin: 32
            anchors.topMargin: 20
            anchors.bottomMargin: 12
            clip: true

            // ===== Step 0: Welcome =====
            Column {
                anchors.centerIn: parent
                width: parent.width
                spacing: 16
                visible: root.step === 0

                BrandMark {
                    anchors.horizontalCenter: parent.horizontalCenter
                    size: 56
                    live: root.visible && root.step === 0
                    level: 0.32
                }

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: qsTr("Tu música, como merece sonar")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 30
                    font.weight: 800
                    font.letterSpacing: -0.7
                    wrapMode: Text.WordWrap
                }

                Text {
                    width: Math.min(parent.width, 500)
                    anchors.horizontalCenter: parent.horizontalCenter
                    horizontalAlignment: Text.AlignHCenter
                    text: qsTr("Reproductor nativo, rápido y privado. Sin cuentas, sin anuncios y diseñado para que cada carátula cobre vida.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 14
                    lineHeight: 1.4
                    wrapMode: Text.WordWrap
                }

                Item { width: 1; height: 6 }

                Flow {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(parent.width, 580)
                    spacing: 10

                    Repeater {
                        model: [
                            { icon: "library", title: qsTr("Biblioteca local"), sub: qsTr("FLAC, MP3, Opus y más") },
                            { icon: "eq", title: qsTr("Audio DSP real"), sub: qsTr("EQ 10 bandas y AutoEQ") },
                            { icon: "lyrics", title: qsTr("Letras en vivo"), sub: qsTr("Sincronizadas y estudio") },
                            { icon: "sync", title: qsTr("Plugins y LAN"), sub: qsTr("Radio y sincronización") }
                        ]

                        Rectangle {
                            required property var modelData
                            width: Math.floor((parent.width - 10) / 2)
                            height: 60
                            radius: Theme.radiusMd
                            color: Theme.glassCard
                            border.width: 1
                            border.color: Theme.glassBorder

                            Row {
                                anchors.fill: parent
                                anchors.leftMargin: 14
                                anchors.rightMargin: 12
                                spacing: 12

                                AppIcon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 18
                                    height: 18
                                    name: modelData.icon
                                    color: Theme.accent
                                }

                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 36
                                    spacing: 1

                                    Text {
                                        width: parent.width
                                        text: modelData.title
                                        color: Theme.text
                                        font.family: Theme.font
                                        font.pixelSize: 13
                                        font.weight: 600
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        width: parent.width
                                        text: modelData.sub
                                        color: Theme.muted
                                        font.family: Theme.font
                                        font.pixelSize: 11
                                        elide: Text.ElideRight
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ===== Step 1: Music Folders =====
            Column {
                anchors.centerIn: parent
                width: parent.width
                spacing: 14
                visible: root.step === 1

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: qsTr("Añade tu biblioteca")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 28
                    font.weight: 700
                    font.letterSpacing: -0.5
                }

                Text {
                    width: Math.min(parent.width, 500)
                    anchors.horizontalCenter: parent.horizontalCenter
                    horizontalAlignment: Text.AlignHCenter
                    text: qsTr("Elige una o más carpetas donde guardas tu música. Ciacco nunca mueve ni modifica tus archivos originales.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    lineHeight: 1.4
                    wrapMode: Text.WordWrap
                }

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 10

                    ActionButton {
                        text: qsTr("Añadir carpeta")
                        icon: "plus"
                        primary: true
                        objectName: "onboardingAddFolder"
                        enabled: !root.store.scanning
                        onClicked: root.store.requestMusicFolder()
                    }

                    ActionButton {
                        text: qsTr("Elegir después")
                        onClicked: root.step = 2
                    }
                }

                Rectangle {
                    width: Math.min(parent.width, 460)
                    height: 52
                    anchors.horizontalCenter: parent.horizontalCenter
                    radius: Theme.radiusMd
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder

                    Text {
                        anchors.centerIn: parent
                        width: parent.width - 20
                        horizontalAlignment: Text.AlignHCenter
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        text: root.store.folderFeedback || (root.store.folders.length === 0
                              ? qsTr("Aún no hay carpetas conectadas")
                              : root.store.librarySummary)
                        color: root.store.trackCount === 0 ? Theme.muted : Theme.success
                        font.family: Theme.font
                        font.pixelSize: 13
                        font.weight: 500
                    }
                }

                JobProgress {
                    width: Math.min(parent.width, 460)
                    anchors.horizontalCenter: parent.horizontalCenter
                    store: root.store
                    job: root.store.scanning ? root.store.scanJob : null
                    cancellable: false
                }
            }

            // ===== Step 2: Appearance & Synesthesia (Live!) =====
            Flickable {
                anchors.fill: parent
                visible: root.step === 2
                contentWidth: width
                contentHeight: lookCol.implicitHeight + 12
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: lookCol
                    width: parent.width
                    spacing: 14

                    Text {
                        text: qsTr("Estilo y sinestesia")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 24
                        font.weight: 700
                        font.letterSpacing: -0.4
                    }

                    Text {
                        width: parent.width
                        text: qsTr("Todo se aplica al instante. Cuando reproduzcas un álbum, la interfaz puede adaptarse automáticamente a su carátula.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    // Theme mode
                    Row {
                        spacing: 8

                        Repeater {
                            model: [
                                { id: "dark", label: qsTr("Oscuro AMOLED") },
                                { id: "light", label: qsTr("Claro") },
                                { id: "system", label: qsTr("Sistema") }
                            ]

                            ActionButton {
                                required property var modelData
                                text: modelData.label
                                small: true
                                primary: root.themeValue() === modelData.id
                                onClicked: {
                                    root.save("theme", modelData.id);
                                    root.store.applyTheme();
                                }
                            }
                        }
                    }

                    // Accent swatches + follow cover toggle
                    Rectangle {
                        width: parent.width
                        height: accentCol.implicitHeight + 24
                        radius: Theme.radiusMd
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder

                        Column {
                            id: accentCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 12
                            spacing: 10

                            Row {
                                spacing: 10

                                Repeater {
                                    model: root.accents

                                    Rectangle {
                                        required property string modelData
                                        width: 24
                                        height: 24
                                        radius: 12
                                        color: modelData
                                        border.width: (root.settings.accentColor || "#f2f2f2") === modelData ? 2 : 1
                                        border.color: (root.settings.accentColor || "#f2f2f2") === modelData ? Theme.text : Theme.glassBorderStrong

                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                root.save("accentColor", modelData);
                                                root.store.applyTheme();
                                            }
                                        }
                                    }
                                }
                            }

                            SettingRow {
                                width: parent.width
                                title: qsTr("Adaptar color a la carátula")
                                subtitle: qsTr("Toma los colores del álbum que está sonando.")

                                ToggleSwitch {
                                    checked: root.settings.followAlbumCoverColor !== false
                                    onToggled: function (value) {
                                        root.save("followAlbumCoverColor", value);
                                        root.store.applyTheme();
                                    }
                                }
                            }
                        }
                    }

                    // Synesthesia style & intensity
                    Rectangle {
                        width: parent.width
                        height: synCol.implicitHeight + 24
                        radius: Theme.radiusMd
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder

                        Column {
                            id: synCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 12
                            spacing: 10

                            Text {
                                text: qsTr("Fondo reactivo a la música")
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: 13
                                font.weight: 600
                            }

                            Flow {
                                width: parent.width
                                spacing: 6

                                Repeater {
                                    model: [
                                        { id: "bokeh", label: qsTr("Bokeh") },
                                        { id: "lava", label: qsTr("Lava") },
                                        { id: "rorschach", label: qsTr("Rorschach") }
                                    ]

                                    ActionButton {
                                        required property var modelData
                                        text: modelData.label
                                        small: true
                                        primary: (root.settings.bloomStyle || "bokeh") === modelData.id
                                        onClicked: root.save("bloomStyle", modelData.id)
                                    }
                                }

                                Item { width: 10; height: 1 }

                                Repeater {
                                    model: [
                                        { id: "intense", label: qsTr("Intenso") },
                                        { id: "subtle", label: qsTr("Sutil") },
                                        { id: "off", label: qsTr("Apagado") }
                                    ]

                                    ActionButton {
                                        required property var modelData
                                        text: modelData.label
                                        small: true
                                        primary: (root.settings.bloomIntensity || "intense") === modelData.id
                                        onClicked: root.save("bloomIntensity", modelData.id)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ===== Step 3: Audio, Lyrics & Integrations =====
            Flickable {
                anchors.fill: parent
                visible: root.step === 3
                contentWidth: width
                contentHeight: audioCol.implicitHeight + 12
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: audioCol
                    width: parent.width
                    spacing: 12

                    Text {
                        text: qsTr("Audio, letras e integraciones")
                        color: Theme.text
                        font.family: Theme.display
                        font.pixelSize: 24
                        font.weight: 700
                        font.letterSpacing: -0.4
                    }

                    Text {
                        width: parent.width
                        text: qsTr("Ajusta las funciones principales. Podrás cambiar cualquiera en Ajustes cuando quieras.")
                        color: Theme.textSecondary
                        font.family: Theme.font
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    Rectangle {
                        width: parent.width
                        height: togglesCol.implicitHeight + 16
                        radius: Theme.radiusMd
                        color: Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder

                        Column {
                            id: togglesCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 12
                            spacing: 2

                            SettingRow {
                                width: parent.width
                                title: qsTr("Buscar letras automáticamente")
                                subtitle: qsTr("Descarga letras sincronizadas de LRCLIB cuando no hay archivo .lrc local.")

                                ToggleSwitch {
                                    checked: root.settings.downloadLyricsOnline !== false
                                    onToggled: function (value) { root.save("downloadLyricsOnline", value); }
                                }
                            }

                            SettingRow {
                                width: parent.width
                                title: qsTr("Compensación de volumen (Loudness)")
                                subtitle: qsTr("Mantiene graves y agudos equilibrados cuando escuchas a volumen bajo.")

                                ToggleSwitch {
                                    checked: !(root.settings.equalizer && root.settings.equalizer.loudness === false)
                                    onToggled: function (value) {
                                        const next = JSON.parse(JSON.stringify(root.settings.equalizer || {}));
                                        next.loudness = value;
                                        root.store.saveEqualizer(next);
                                    }
                                }
                            }

                            SettingRow {
                                width: parent.width
                                title: qsTr("Discord Rich Presence")
                                subtitle: qsTr("Muestra lo que estás escuchando en tu perfil de Discord.")

                                ToggleSwitch {
                                    checked: root.settings.enableDiscordRichPresence === true
                                    onToggled: function (value) { root.save("enableDiscordRichPresence", value); }
                                }
                            }
                        }
                    }
                }
            }

            // ===== Step 4: Plugins & Sources (v5) =====
            Column {
                anchors.fill: parent
                spacing: 10
                visible: root.step === 4

                Text {
                    width: parent.width
                    text: qsTr("Conectar fuentes y plugins")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 24
                    font.weight: 700
                    font.letterSpacing: -0.4
                }

                Text {
                    width: parent.width
                    text: qsTr("Opcional. Instala plugins de radio por internet, streaming o servidores propios sin salir de Ciacco.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Row {
                    width: parent.width
                    spacing: 8

                    Rectangle {
                        width: parent.width - connectBtn.width - 8
                        height: 32
                        radius: Theme.radiusSm
                        color: Theme.glassInput
                        border.width: 1
                        border.color: onboardingUrlField.activeFocus ? Theme.accentRing : Theme.glassBorderStrong

                        TextInput {
                            id: onboardingUrlField
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: TextInput.AlignVCenter
                            clip: true
                            text: root.pluginOrRegistryUrl
                            color: Theme.text
                            font.family: Theme.mono
                            font.pixelSize: 11
                            selectByMouse: true
                            onTextEdited: root.pluginOrRegistryUrl = text

                            Text {
                                anchors.fill: parent
                                verticalAlignment: Text.AlignVCenter
                                text: qsTr("https://…/registry.json o URL de plugin (.zip)")
                                color: Theme.muted
                                font.family: Theme.mono
                                font.pixelSize: 11
                                visible: onboardingUrlField.text.length === 0
                            }
                        }
                    }

                    ActionButton {
                        id: connectBtn
                        text: qsTr("Conectar")
                        small: true
                        enabled: root.pluginOrRegistryUrl.trim().length > 0 && !root.store.pluginInstalling
                        onClicked: {
                            const url = root.pluginOrRegistryUrl.trim();
                            if (/\.zip(\?|$)/i.test(url) || /manifest\.json(\?|$)/i.test(url)) {
                                root.store.installPlugin(url, "");
                            } else {
                                root.store.addPluginRegistry(url);
                                root.store.fetchMarketplace();
                            }
                            root.pluginOrRegistryUrl = "";
                        }
                    }
                }

                Rectangle {
                    width: parent.width
                    height: Math.max(120, parent.height - 120)
                    radius: Theme.radiusMd
                    color: Theme.glassCard
                    border.width: 1
                    border.color: Theme.glassBorder
                    clip: true

                    Flickable {
                        anchors.fill: parent
                        anchors.margins: 10
                        contentWidth: width
                        contentHeight: marketColumn.implicitHeight
                        clip: true

                        Column {
                            id: marketColumn
                            width: parent.width
                            spacing: 6

                            Text {
                                visible: root.store.marketplaceLoading
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                text: qsTr("Buscando plugins disponibles…")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                            }

                            Text {
                                visible: !root.store.marketplaceLoading && root.store.marketplacePlugins.length === 0
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                text: qsTr("Sin plugins externos por ahora. Puedes añadir fuentes más tarde en Ajustes.")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            Repeater {
                                model: root.store.marketplacePlugins

                                Rectangle {
                                    required property var modelData
                                    readonly property bool installed: {
                                        const list = root.store.plugins || [];
                                        for (let i = 0; i < list.length; ++i) {
                                            if (list[i].id === modelData.id) return true;
                                        }
                                        return false;
                                    }
                                    width: marketColumn.width
                                    height: 46
                                    radius: Theme.radiusSm
                                    color: Theme.elevated
                                    border.width: 1
                                    border.color: Theme.border

                                    Column {
                                        anchors.left: parent.left
                                        anchors.leftMargin: 12
                                        anchors.right: installBtn.left
                                        anchors.rightMargin: 10
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 1

                                        Text {
                                            width: parent.width
                                            text: modelData.name + "  ·  v" + modelData.version
                                            color: Theme.text
                                            font.family: Theme.font
                                            font.pixelSize: 12
                                            font.weight: 600
                                            elide: Text.ElideRight
                                        }

                                        Text {
                                            width: parent.width
                                            text: modelData.description || modelData.author || ""
                                            color: Theme.muted
                                            font.family: Theme.font
                                            font.pixelSize: 11
                                            elide: Text.ElideRight
                                        }
                                    }

                                    ActionButton {
                                        id: installBtn
                                        anchors.right: parent.right
                                        anchors.rightMargin: 8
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

            // ===== Step 5: Ready & Shortcuts =====
            Column {
                anchors.centerIn: parent
                width: parent.width
                spacing: 18
                visible: root.step === 5

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: qsTr("Todo listo para escuchar")
                    color: Theme.text
                    font.family: Theme.display
                    font.pixelSize: 28
                    font.weight: 700
                    font.letterSpacing: -0.5
                }

                Text {
                    width: Math.min(parent.width, 480)
                    anchors.horizontalCenter: parent.horizontalCenter
                    horizontalAlignment: Text.AlignHCenter
                    text: qsTr("La cola y el ecualizador se abren desde la barra inferior. Puedes sincronizar con tu Android en Ajustes → Sincronización.")
                    color: Theme.textSecondary
                    font.family: Theme.font
                    font.pixelSize: 13
                    lineHeight: 1.4
                    wrapMode: Text.WordWrap
                }

                Flow {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(parent.width, 520)
                    spacing: 12

                    Repeater {
                        model: [
                            { keys: "Espacio", label: qsTr("Reproducir / Pausa") },
                            { keys: "Ctrl + K", label: qsTr("Buscar música") },
                            { keys: "Ctrl + →", label: qsTr("Siguiente canción") },
                            { keys: "Esc", label: qsTr("Cerrar panel") }
                        ]

                        Rectangle {
                            required property var modelData
                            width: Math.floor((parent.width - 12) / 2)
                            height: 44
                            radius: Theme.radiusSm
                            color: Theme.glassCard
                            border.width: 1
                            border.color: Theme.glassBorder

                            Row {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 10

                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: keyText.implicitWidth + 14
                                    height: 22
                                    radius: 6
                                    color: Theme.elevated
                                    border.width: 1
                                    border.color: Theme.borderStrong

                                    Text {
                                        id: keyText
                                        anchors.centerIn: parent
                                        text: modelData.keys
                                        color: Theme.text
                                        font.family: Theme.mono
                                        font.pixelSize: 10
                                    }
                                }

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData.label
                                    color: Theme.textSecondary
                                    font.family: Theme.font
                                    font.pixelSize: 12
                                }
                            }
                        }
                    }
                }
            }
        }

        // Bottom footer: step indicators + Back / Next
        Item {
            id: footerBar
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: 68

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 1
                color: Theme.border
            }

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 28
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6

                Repeater {
                    model: root.lastStep + 1

                    Rectangle {
                        required property int index
                        width: root.step === index ? 22 : 7
                        height: 7
                        radius: 3.5
                        color: root.step === index ? Theme.accent : Theme.borderStrong

                        Behavior on width {
                            NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutCubic }
                        }
                        Behavior on color {
                            ColorAnimation { duration: Theme.durFast }
                        }

                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -4
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.step = index
                        }
                    }
                }
            }

            Row {
                anchors.right: parent.right
                anchors.rightMargin: 24
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8

                ActionButton {
                    visible: root.step > 0
                    text: qsTr("Atrás")
                    onClicked: root.step -= 1
                }

                ActionButton {
                    text: root.step === root.lastStep ? qsTr("Empezar a escuchar") : qsTr("Continuar")
                    icon: "chevron-right"
                    primary: true
                    onClicked: root.next()
                }
            }
        }
    }


}
