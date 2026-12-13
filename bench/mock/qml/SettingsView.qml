import QtQuick

Item {
    id: root

    property Store store

    ViewHeader {
        id: viewHeader
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        store: root.store
        kicker: "CIACCO · CONFIGURACIÓN"
        title: "Ajustes"
        detail: "v4.6.2"
    }

    Flickable {
        x: 24
        anchors.top: viewHeader.bottom
        anchors.topMargin: 16
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        width: parent.width - 48
        contentWidth: width
        contentHeight: settings.height + 20
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: settings
            width: parent.width
            spacing: 20

            Column {
                width: parent.width
                spacing: 8

                Text {
                    text: "APARIENCIA"
                    color: store ? store.theme.muted : "#888888"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1.3
                }

                Row {
                    spacing: 14

                    SettingCard {
                        store: root.store
                        title: "Tema"
                        subtitle: "Ciacco sigue el modo oscuro por defecto."

                        Row {
                            height: 32
                            spacing: 2

                            Rectangle {
                                width: 64
                                height: 30
                                radius: 6
                                color: store.dark ? (store ? store.theme.active : "#262626") : "transparent"
                                border.width: 1
                                border.color: store.dark ? (store ? store.theme.borderStrong : "#333333") : "transparent"

                                Text {
                                    anchors.centerIn: parent
                                    text: "Oscuro"
                                    color: store ? store.theme.text : "#f3f3f4"
                                    font.family: store ? store.theme.font : "Segoe UI Variable"
                                    font.pixelSize: 12
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: store.dark = true
                                }
                            }

                            Rectangle {
                                width: 60
                                height: 30
                                radius: 6
                                color: !store.dark ? (store ? store.theme.active : "#262626") : "transparent"
                                border.width: 1
                                border.color: !store.dark ? (store ? store.theme.borderStrong : "#333333") : "transparent"

                                Text {
                                    anchors.centerIn: parent
                                    text: "Claro"
                                    color: store ? store.theme.text : "#f3f3f4"
                                    font.family: store ? store.theme.font : "Segoe UI Variable"
                                    font.pixelSize: 12
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: store.dark = false
                                }
                            }
                        }
                    }

                    SettingCard {
                        store: root.store
                        title: "Acento"
                        subtitle: "El blanco es el acento de la app; los demás son presets."

                        Row {
                            height: 32
                            spacing: 8

                            Repeater {
                                model: ["#ededed", "#4f86e0", "#39b36b", "#e05a5a", "#e0a23a", "#b26be0"]

                                Rectangle {
                                    width: 22
                                    height: 22
                                    radius: 11
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: modelData
                                    border.width: store.theme.accentChoice === modelData && store.theme.accentSet ? 2 : 0
                                    border.color: store ? store.theme.text : "#ffffff"

                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: store.setAccent(modelData)
                                    }
                                }
                            }
                        }
                    }
                }

                Row {
                    spacing: 14

                    SettingCard {
                        store: root.store
                        title: "Portadas cuadradas"
                        subtitle: "Desactiva el redondeo de las carátulas."

                        Toggle {
                            store: root.store
                            checked: store.squareCovers
                            onToggled: store.toggleCovers()
                        }
                    }

                    SettingCard {
                        store: root.store
                        title: "Efectos visuales"
                        subtitle: "Cristal, desenfoques y onda de progreso."

                        Toggle {
                            store: root.store
                            checked: store.effects
                            onToggled: store.toggleEffects()
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 8

                Text {
                    text: "REPRODUCCIÓN"
                    color: store ? store.theme.muted : "#888888"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1.3
                }

                Row {
                    spacing: 14

                    SettingCard {
                        store: root.store
                        title: "Crossfade"
                        subtitle: "Fundido de 6 s entre canciones."

                        Toggle {
                            store: root.store
                            checked: store.crossfade
                            onToggled: {
                                store.crossfade = !store.crossfade
                                store.showToast(store.crossfade ? "Crossfade activado" : "Crossfade desactivado")
                            }
                        }
                    }

                    SettingCard {
                        store: root.store
                        title: "Gapless"
                        subtitle: "Sin silencio entre pistas del mismo álbum."

                        Toggle {
                            store: root.store
                            checked: store.gapless
                            onToggled: {
                                store.gapless = !store.gapless
                                store.showToast(store.gapless ? "Gapless activado" : "Gapless desactivado")
                            }
                        }
                    }
                }

                Row {
                    spacing: 14

                    SettingCard {
                        store: root.store
                        title: "Reproductor flotante"
                        subtitle: "Ventana compacta siempre visible sobre otras apps."

                        Toggle {
                            store: root.store
                            checked: store.floatingOpen
                            onToggled: store.floatingOpen = !store.floatingOpen
                        }
                    }

                    SettingCard {
                        store: root.store
                        title: "Modo Lite"
                        subtitle: "Misma UI sin blur ni shaders; solo CPU."

                        Toggle {
                            store: root.store
                            checked: store.lite
                            onToggled: store.toggleLite()
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 8

                Text {
                    text: "MOTOR DE LETRAS"
                    color: store ? store.theme.muted : "#888888"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1.3
                }

                Row {
                    spacing: 14

                    Repeater {
                        model: [
                            { id: "Lite", title: "Lite", desc: "wav2vec2 int8 ONNX · CPU · 90 ms" },
                            { id: "Turbo", title: "Turbo", desc: "GPU ligera · alineado por palabra" },
                            { id: "Studio", title: "Studio", desc: "GPU · requiere 5 GB VRAM" }
                        ]

                        Rectangle {
                            width: 274
                            height: 112
                            radius: 12
                            color: store.lyricsEngine === modelData.id
                                   ? (store ? store.theme.accentSoft : "#101820")
                                   : (store ? store.theme.cardBg : "#141414")
                            border.width: 1
                            border.color: store.lyricsEngine === modelData.id
                                          ? (store ? store.theme.accentRing : "#4f86e0")
                                          : (store ? store.theme.border : "#1a1a1a")

                            Text {
                                x: 16
                                y: 14
                                text: modelData.title
                                color: store ? store.theme.text : "#f3f3f4"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 15
                                font.weight: 700
                            }

                            Text {
                                x: 16
                                y: 38
                                width: parent.width - 32
                                text: modelData.desc
                                color: store ? store.theme.textSecondary : "#b8b8b8"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            Text {
                                x: 16
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 12
                                text: store.lyricsEngine === modelData.id ? "● ACTIVO" : "○ DISPONIBLE"
                                color: store.lyricsEngine === modelData.id
                                       ? (store ? store.theme.success : "#10b981")
                                       : (store ? store.theme.muted : "#888888")
                                font.family: store ? store.theme.mono : "Cascadia Mono"
                                font.pixelSize: 10
                                font.letterSpacing: 0.6
                            }

                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    store.lyricsEngine = modelData.id
                                    store.showToast("Motor de letras: " + modelData.title)
                                }
                            }
                        }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 8

                Text {
                    text: "BIBLIOTECA"
                    color: store ? store.theme.muted : "#888888"
                    font.family: store ? store.theme.font : "Segoe UI Variable"
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1.3
                }

                Row {
                    spacing: 14

                    SettingCard {
                        store: root.store
                        width: 578
                        title: "Carpeta de música"
                        subtitle: "C:\\Users\\akimi\\Music · 416 canciones · 3.1 GB"

                        Rectangle {
                            width: 96
                            height: 30
                            radius: 15
                            color: "transparent"
                            border.width: 1
                            border.color: store ? store.theme.borderStrong : "#333333"

                            Text {
                                anchors.centerIn: parent
                                text: "Reescanear"
                                color: store ? store.theme.text : "#f3f3f4"
                                font.family: store ? store.theme.font : "Segoe UI Variable"
                                font.pixelSize: 11
                            }

                            MouseArea {
                                anchors.fill: parent
                                onClicked: store.showToast("Reescaneando biblioteca… (mock)")
                            }
                        }
                    }

                    SettingCard {
                        store: root.store
                        width: 252
                        title: "Acerca de"
                        subtitle: "Ciacco 4.6.2 · Qt 6.12.1"

                        Text {
                            text: "ciacco.app"
                            color: store ? store.theme.textSecondary : "#b8b8b8"
                            font.family: store ? store.theme.font : "Segoe UI Variable"
                            font.pixelSize: 11
                        }
                    }
                }
            }
        }
    }
}
