import QtQuick
import QtQuick.Controls

Rectangle {
    id: root

    property Store store
    width: 216

    gradient: Gradient {
        GradientStop { position: 0.0; color: store ? store.theme.railTop : "#0b0b0b" }
        GradientStop { position: 1.0; color: store ? store.theme.railBottom : "#050505" }
    }

    Rectangle {
        anchors.right: parent.right
        width: 1
        height: parent.height
        color: store ? store.theme.border : "#1a1a1a"
    }

    Row {
        id: brand
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: 16
        anchors.rightMargin: 12
        height: 62
        spacing: 10

        Image {
            anchors.verticalCenter: parent.verticalCenter
            width: 26
            height: 26
            source: "../assets/ciacco-mark.png"
            fillMode: Image.PreserveAspectFit
            scale: brandHover.hovered ? 1.08 : 1
            rotation: brandHover.hovered ? -8 : 0
            Behavior on scale {
                NumberAnimation { duration: 260; easing.type: Easing.OutBack }
            }
            Behavior on rotation {
                NumberAnimation { duration: 260; easing.type: Easing.OutBack }
            }
        }

        HoverHandler { id: brandHover }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "Ciacco"
            color: store ? store.theme.text : "#f3f3f4"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 21
            font.weight: 800
            font.letterSpacing: -0.6
        }
    }

    Rectangle {
        id: searchBox
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: brand.bottom
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        height: 36
        radius: 18
        color: store ? store.theme.searchBg : "#101010"
        border.width: 1
        border.color: searchField.activeFocus
                      ? (store ? store.theme.accentRing : "#666666")
                      : (store ? store.theme.border : "#222222")

        Text {
            x: 13
            anchors.verticalCenter: parent.verticalCenter
            text: "⌕"
            color: store ? store.theme.muted : "#888888"
            font.family: "Segoe UI Symbol"
            font.pixelSize: 17
        }

        TextField {
            id: searchField
            anchors.left: parent.left
            anchors.leftMargin: 37
            anchors.right: hint.left
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            height: parent.height
            text: store ? store.query : ""
            placeholderText: "Buscar"
            color: store ? store.theme.text : "#f3f3f4"
            placeholderTextColor: store ? store.theme.muted : "#888888"
            selectionColor: store ? store.theme.accent : "#ededed"
            selectedTextColor: store ? store.theme.accentText : "#111114"
            font.family: store ? store.theme.font : "Segoe UI Variable"
            font.pixelSize: 14
            background: null
            leftPadding: 0
            rightPadding: 0
            onTextEdited: if (store) store.searchFor(text)
        }

        Text {
            id: hint
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            text: "Ctrl K"
            color: store ? store.theme.muted : "#777777"
            font.family: store ? store.theme.mono : "Cascadia Mono"
            font.pixelSize: 10
        }
    }

    Shortcut {
        sequence: "Ctrl+K"
        onActivated: searchField.forceActiveFocus()
    }

    Column {
        id: nav
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: searchBox.bottom
        anchors.topMargin: 16
        spacing: 16

        Column {
            width: parent.width
            spacing: 2

            Text {
                leftPadding: 12
                text: "EXPLORAR"
                color: store ? store.theme.muted : "#888888"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 10
                font.weight: 600
                font.letterSpacing: 1.2
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Inicio"
                glyph: "⌂"
                active: store && store.section === "home"
                onActivated: store.go("home")
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Álbumes"
                glyph: "▦"
                active: store && store.section === "albums"
                onActivated: store.go("albums")
            }
        }

        Column {
            width: parent.width
            spacing: 2

            Text {
                leftPadding: 12
                text: "TU MÚSICA"
                color: store ? store.theme.muted : "#888888"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 10
                font.weight: 600
                font.letterSpacing: 1.2
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Artistas"
                glyph: "☺"
                active: store && store.section === "artists"
                onActivated: store.go("artists")
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Canciones"
                glyph: "♫"
                active: store && store.section === "tracks"
                onActivated: store.go("tracks")
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Letras"
                glyph: "❝"
                active: store && store.section === "nowplaying"
                onActivated: store.openNowPlaying()
            }
        }

        Column {
            width: parent.width
            spacing: 2

            Text {
                leftPadding: 12
                text: "COLECCIÓN"
                color: store ? store.theme.muted : "#888888"
                font.family: store ? store.theme.font : "Segoe UI Variable"
                font.pixelSize: 10
                font.weight: 600
                font.letterSpacing: 1.2
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Géneros"
                glyph: "◍"
                available: false
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Carpetas"
                glyph: "▤"
                available: false
            }

            NavItem {
                width: parent.width
                store: root.store
                label: "Listas"
                glyph: "≡"
                available: false
            }
        }
    }

    NavItem {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        anchors.bottomMargin: 12
        store: root.store
        label: "Ajustes"
        glyph: "⚙"
        active: store && store.section === "settings"
        onActivated: store.go("settings")
    }
}
