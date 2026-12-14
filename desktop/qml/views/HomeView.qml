pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Item {
    id: root

    required property var store

    component ShelfHeading: Item {
        id: sectionHeading
        property string number: ""
        required property string title
        property string link: ""
        signal activated()
        width: parent.width
        height: 28

        Row {
            anchors.left: parent.left
            anchors.right: more.left
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            Text {
                visible: sectionHeading.number.length > 0
                text: sectionHeading.number
                color: Theme.muted
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 15
                anchors.baseline: headingText.baseline
            }

            Text {
                id: headingText
                text: sectionHeading.title
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 18
                font.weight: 700
                font.letterSpacing: -0.35
                elide: Text.ElideRight
            }
        }

        Text {
            id: more
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            text: parent.link
            color: pointer.containsMouse || activeFocus ? Theme.text : Theme.muted
            font.family: Theme.font
            font.pixelSize: 12
            font.weight: 500
            font.underline: activeFocus || pointer.containsMouse
            activeFocusOnTab: !!text
            Accessible.role: Accessible.Button
            Accessible.name: text
            Accessible.onPressAction: parent.activated()
            Keys.onReturnPressed: parent.activated()
            MouseArea {
                id: pointer
                anchors.fill: parent
                anchors.topMargin: -6
                anchors.bottomMargin: -6
                cursorShape: Qt.PointingHandCursor
                hoverEnabled: true
                onClicked: sectionHeading.activated()
            }
        }
    }

    readonly property real windowWidth: width + Theme.sidebarWidth
    readonly property color detail: Theme.dark ? Qt.rgba(1, 1, 1, 0.58) : Theme.textSecondary
    readonly property color hairline: Theme.dark ? Qt.rgba(1, 1, 1, 0.065) : Qt.rgba(0, 0, 0, 0.08)
    readonly property var recent: store.recentTracks.length ? store.recentTracks : store.recentlyAdded
    readonly property var lead: store.currentTrack || recent[0] || null
    readonly property var leadArtists: lead && lead.artists?.length ? lead.artists : (lead?.albumArtists || [])

    function openSearch(host) {
        // Main restores keyboard focus on Escape; embedded views may not own a sidebar.
        if (host && typeof host.focusSearch === "function") host.focusSearch();
        else store.openSearch();
    }

    function playLead() {
        if (store.currentTrack) store.togglePlay();
        else if (recent.length) store.playTracksList(recent, 0);
    }

    function showArtists() {
        store.selectedArtist = "";
        store.go("artists");
    }

    // Keep the original collection destinations, including when returning
    // from a drilled-down album, playlist or artist.
    component MetricBlock: Button {
        id: metric
        required property string value
        required property string label
        property bool first: false
        hoverEnabled: enabled
        focusPolicy: enabled ? Qt.StrongFocus : Qt.NoFocus
        padding: 0
        width: labels.implicitWidth + (first ? 18 : 37)
        height: 44
        Accessible.role: enabled ? Accessible.Button : Accessible.StaticText
        Accessible.name: value + " " + label
        Keys.onReturnPressed: if (enabled) clicked()
        background: Rectangle {
            radius: 4
            color: metric.hovered && metric.enabled ? Theme.hover : "transparent"
            border.color: metric.visualFocus ? Theme.focusRing : "transparent"
            Rectangle {
                width: 1
                height: parent.height
                visible: !metric.first
                color: root.hairline
            }
        }
        contentItem: Item {
            Column {
                id: labels
                x: metric.first ? 0 : 19
                spacing: 2
                Text {
                    height: 27
                    text: metric.value
                    color: metric.enabled ? Theme.text : Theme.textSecondary
                    font.family: "Palatino Linotype"
                    font.pixelSize: 27
                    font.letterSpacing: -0.54
                    verticalAlignment: Text.AlignVCenter
                }
                Text {
                    height: 15
                    text: metric.label.toUpperCase()
                    color: root.detail
                    font.family: "Segoe UI"
                    font.pixelSize: 10
                    font.weight: 600
                    font.letterSpacing: 1
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }

    component LeadButton: Button {
        id: button
        required property string glyph
        property string caption: ""
        property bool filled: false
        property bool primary: false
        readonly property bool loved: glyph === "heart" && filled && !caption
        readonly property color ink: primary ? Theme.accentText : loved ? Theme.love : Theme.text
        padding: 0
        hoverEnabled: true
        height: 48
        width: caption ? content.implicitWidth + 34 : primary ? 48 : 40
        Accessible.name: text
        Keys.onReturnPressed: if (enabled) clicked()
        scale: !Theme.motion ? 1 : down ? 0.94 : hovered ? (primary ? 1.07 : 1.03) : 1
        Behavior on scale { NumberAnimation { duration: Theme.durMed; easing.type: Easing.OutQuart } }
        background: Item {
            Rectangle {
                anchors.centerIn: parent
                width: parent.width
                height: button.primary ? 48 : 40
                radius: height / 2
                color: button.primary ? Theme.accent : button.hovered ? Theme.hover
                     : Theme.dark ? Qt.rgba(0, 0, 0, 0.3) : Qt.rgba(1, 1, 1, 0.72)
                border.width: button.visualFocus ? 2 : button.primary ? 0 : 1
                border.color: button.visualFocus ? Theme.focusRing : button.loved ? Theme.love
                            : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.15)
            }
        }
        contentItem: Item {
            Row {
                id: content
                anchors.centerIn: parent
                spacing: 8
                AppIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    width: button.caption ? 15 : 18
                    height: width
                    name: button.glyph
                    filled: button.filled
                    color: button.ink
                }
                Text {
                    visible: button.caption.length > 0
                    anchors.verticalCenter: parent.verticalCenter
                    text: button.caption
                    font.family: "Segoe UI"
                    font.pixelSize: 14
                    font.weight: 600
                    color: button.ink
                }
            }
        }
        ToolTip.visible: hovered && !caption
        ToolTip.text: text
        ToolTip.delay: 520
    }

    component LeadLink: Text {
        id: link
        signal activated()
        height: 23
        textFormat: Text.PlainText
        elide: Text.ElideRight
        font.family: "Segoe UI"
        font.pixelSize: 16
        font.underline: enabled && (hover.containsMouse || activeFocus)
        color: activeFocus || hover.containsMouse ? Theme.text : Theme.dark ? "#b8b8b8" : Theme.textSecondary
        verticalAlignment: Text.AlignVCenter
        activeFocusOnTab: enabled
        Accessible.role: enabled ? Accessible.Link : Accessible.StaticText
        Accessible.name: text
        Accessible.onPressAction: if (enabled) activated()
        Keys.onReturnPressed: if (enabled) activated()
        Keys.onSpacePressed: if (enabled) activated()
        MouseArea {
            id: hover
            anchors.fill: parent
            enabled: link.enabled
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: link.activated()
        }
    }

    // Empty library state — pure AMOLED editorial
    Item {
        anchors.fill: parent
        visible: root.store.trackCount === 0

        Column {
            anchors.centerIn: parent
            width: Math.min(460, parent.width - 64)
            spacing: 16

            Rectangle {
                width: 56
                height: 56
                radius: Theme.radiusMd
                color: Theme.glassCard
                border.width: 1
                border.color: Theme.glassBorder
                anchors.horizontalCenter: parent.horizontalCenter

                AppIcon {
                    anchors.centerIn: parent
                    width: 24
                    height: 24
                    name: "music"
                    color: Theme.text
                }
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: qsTr("Tu música, en un solo lugar")
                color: Theme.text
                font.family: Theme.display
                font.pixelSize: 28
                font.weight: 700
                font.letterSpacing: -0.6
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: root.store.folderFeedback || qsTr("Elige dónde guardas tus canciones. Ciacco las organiza sin mover ni modificar tus archivos.")
                textFormat: Text.PlainText
                color: Theme.textSecondary
                font.family: Theme.font
                font.pixelSize: 14
                lineHeight: 1.4
                wrapMode: Text.WordWrap
            }

            Item { width: 1; height: 4 }

            ActionButton {
                anchors.horizontalCenter: parent.horizontalCenter
                objectName: "homeAddFolder"
                text: root.store.scanning ? qsTr("Escaneando…") : qsTr("Añadir carpeta de música")
                enabled: !root.store.scanning
                icon: "folder"
                primary: true
                onClicked: root.store.requestMusicFolder()
            }

            ActionButton {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: root.store.canRetryScan
                icon: "refresh"
                text: qsTr("Volver a escanear")
                onClicked: root.store.scanLibrary(false)
            }
        }
    }

    // Main content when library has music
    Flickable {
        id: scroller
        objectName: "homeScroll"
        visible: root.store.trackCount > 0
        anchors.fill: parent
        contentWidth: width
        contentHeight: pageColumn.height + 36
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Column {
            id: pageColumn
            x: (parent.width - width) / 2
            y: 12
            width: Math.max(0, Math.min(1360, parent.width - 64))
            spacing: 24

            // Home owns the 4.6.2 masthead below the native draggable strip.
            Item {
                id: masthead
                objectName: "homeMasthead"
                width: parent.width
                height: Math.max(heading.height, metrics.height) + 19
                Column {
                    id: heading
                    width: Math.max(0, parent.width - (metrics.visible ? metrics.width + 32 : 0))
                    spacing: 6
                    Text {
                        text: qsTr("Ciacco · biblioteca").toUpperCase()
                        font.family: "Segoe UI"
                        font.pixelSize: 11
                        font.weight: 600
                        font.letterSpacing: 1.6
                        color: Theme.text
                        height: 15
                        verticalAlignment: Text.AlignVCenter
                    }
                    Text {
                        objectName: "homeGreeting"
                        width: parent.width
                        text: root.store.greeting
                        color: Theme.text
                        font.family: "Segoe UI"
                        readonly property int px: Math.round(Math.min(46, Math.max(32, root.windowWidth * 0.038)))
                        font.pixelSize: px
                        font.weight: 700
                        font.letterSpacing: -0.035 * px
                        wrapMode: Text.WordWrap
                        lineHeightMode: Text.FixedHeight
                        lineHeight: px * 1.04
                        height: lineCount * lineHeight
                        verticalAlignment: Text.AlignVCenter
                    }
                    Text {
                        width: parent.width
                        height: 17
                        text: root.store.todayLabel.toUpperCase()
                        color: root.detail
                        font.family: "Segoe UI"
                        font.pixelSize: 12
                        font.weight: 600
                        font.letterSpacing: 0.9
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }

                Row {
                    id: metrics
                    visible: root.store.trackCount > 0 && width + 190 <= masthead.width
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 19
                    Item {
                        visible: root.windowWidth <= 1000
                        width: 110
                        height: 44
                        Row {
                            spacing: 6
                            Repeater {
                                model: 2
                                Rectangle {
                                    width: 44
                                    height: 44
                                    radius: 22
                                    color: Theme.glassCard
                                    border.color: Theme.glassBorder
                                }
                            }
                        }
                        Row {
                            spacing: 6
                            IconButton {
                                objectName: "homeSearch"
                                circular: true
                                buttonSize: 44
                                iconSize: 20
                                icon: "search"
                                tooltip: qsTr("Buscar")
                                onClicked: root.openSearch(root.Window.window)
                            }
                            IconButton {
                                objectName: "homeSettings"
                                circular: true
                                buttonSize: 44
                                iconSize: 20
                                icon: "settings"
                                tooltip: qsTr("Ajustes")
                                onClicked: root.store.openSettings(0)
                            }
                        }
                    }
                    MetricBlock {
                        first: true
                        objectName: "homeSongs"
                        value: String(root.store.trackCount)
                        label: root.store.trackCount === 1 ? qsTr("canción") : qsTr("canciones")
                        onClicked: root.store.setLibraryTab("songs")
                    }
                    MetricBlock {
                        objectName: "homeAlbums"
                        value: String(root.store.albums.length)
                        label: root.store.albums.length === 1 ? qsTr("álbum") : qsTr("álbumes")
                        onClicked: root.store.setLibraryTab("albums")
                    }
                    MetricBlock {
                        objectName: "homeArtists"
                        value: String(root.store.artists.length)
                        label: root.store.artists.length === 1 ? qsTr("artista") : qsTr("artistas")
                        onClicked: root.showArtists()
                    }
                    MetricBlock {
                        value: String(Math.round((root.store.totalHours || 0) * 10) / 10)
                        label: qsTr("horas")
                        enabled: false
                    }
                }
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: root.hairline
                }
            }

            // A compact window keeps the context rail below the collection.
            Item {
                id: body
                width: parent.width
                readonly property bool alongside: root.windowWidth > 1080 && rightColumn.visible
                height: rightColumn.visible
                        ? Math.max(shelves.height, rightColumn.y + rightColumn.height)
                        : shelves.height

                Column {
                    id: shelves
                    width: body.alongside ? body.width - 310 : body.width
                    readonly property int columns: Math.max(2, Math.min(5, Math.floor((width + 18) / 172)))
                    readonly property real tile: (width - (columns - 1) * 18) / columns
                    spacing: 28

                    // In 4.6.2 the lead is a track, not the first album
                    // alphabetically. Its surface opens the player; the
                    // circular control toggles playback independently.
                    Rectangle {
                        id: hero
                        objectName: "homeLead"
                        readonly property real inset: Math.min(38, Math.max(20, root.windowWidth * 0.026)) + 1
                        readonly property real gap: Math.min(44, Math.max(18, root.windowWidth * 0.03))
                        readonly property bool live: !!root.store.currentTrack && root.store.playing
                        readonly property bool loved: (root.lead?.love || 0) === 1
                        readonly property bool lifted: Theme.motion && surface.containsMouse
                        width: parent.width
                        height: Math.max(292, 2 * inset + Math.max(copyBlock.height, sleeve.height + 6))
                        radius: Math.min(28, Math.max(18, root.windowWidth * 0.022))
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0; color: Theme.dark ? "#151515" : Theme.elevated }
                            GradientStop { position: 0.55; color: Theme.dark ? "#0a0a0a" : Theme.elevated }
                            GradientStop {
                                position: 1
                                color: Theme.hasAmbientColor ? Qt.tint(Theme.hero, Theme.accentSoft) : Theme.hero
                            }
                        }
                        border.width: activeFocus ? 2 : 1
                        border.color: activeFocus ? Theme.focusRing : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.14)
                        activeFocusOnTab: !!root.lead
                        Accessible.role: Accessible.Button
                        Accessible.name: root.store.currentTrack ? qsTr("Abrir reproducción actual") : qsTr("Reproducir pista destacada")
                        Accessible.onPressAction: openLead()
                        Keys.onReturnPressed: openLead()
                        Keys.onSpacePressed: openLead()

                        function openLead() {
                            if (root.store.currentTrack) root.store.openNowPlaying();
                            else root.playLead();
                        }

                        MouseArea {
                            id: surface
                            anchors.fill: parent
                            enabled: !!root.lead
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: hero.openLead()
                        }

                        Column {
                            id: copyBlock
                            x: hero.inset
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(0, sleeve.x - x - hero.gap)
                            spacing: 8
                            Row {
                                height: 15
                                spacing: 7
                                Row {
                                    visible: hero.live
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 2
                                    height: 11
                                    Repeater {
                                        model: ["low", "mid", "high"]
                                        Rectangle {
                                            required property string modelData
                                            width: 2
                                            anchors.bottom: parent.bottom
                                            color: Theme.text
                                            height: 3 + (Theme.motion && hero.live ? 8 * root.store.meters[modelData] : 3)
                                        }
                                    }
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: (root.store.currentTrack ? qsTr("En reproducción") : qsTr("Última reproducción")).toUpperCase()
                                    color: Theme.text
                                    font.family: "Segoe UI"
                                    font.pixelSize: 11
                                    font.weight: 600
                                    font.letterSpacing: 1.6
                                }
                            }
                            Item {
                                width: parent.width
                                height: leadTitle.lineCount * leadTitle.lineHeight
                                Text {
                                    id: leadTitle
                                    anchors.verticalCenter: parent.verticalCenter
                                    objectName: "homeLeadTitle"
                                    width: parent.width
                                    text: root.lead?.title || root.lead?.fileName || ""
                                    textFormat: Text.PlainText
                                    color: Theme.text
                                    font.family: "Segoe UI"
                                    readonly property int px: Math.round(Math.min(48, Math.max(30, root.windowWidth * 0.038)))
                                    font.pixelSize: px
                                    font.weight: 700
                                    font.letterSpacing: -0.04 * px
                                    lineHeightMode: Text.FixedHeight
                                    lineHeight: px * 1.05
                                    maximumLineCount: 3
                                    wrapMode: Text.WordWrap
                                    elide: Text.ElideRight
                                }
                            }
                            Row {
                                width: parent.width
                                height: 23
                                spacing: 12
                                Item {
                                    id: artistClip
                                    visible: root.leadArtists.length > 0
                                    width: Math.min(artistLinks.implicitWidth, parent.width * (albumName.visible ? 0.65 : 1))
                                    height: parent.height
                                    clip: true
                                    Row {
                                        id: artistLinks
                                        Repeater {
                                            model: root.leadArtists
                                            LeadLink {
                                                required property int index
                                                required property string modelData
                                                objectName: "homeLeadArtist" + index
                                                width: Math.min(implicitWidth, copyBlock.width * (albumName.visible ? 0.65 : 1))
                                                activeFocusOnTab: x < artistClip.width
                                                text: modelData + (index + 1 < root.leadArtists.length ? ", " : "")
                                                onActivated: root.store.openArtist(modelData)
                                            }
                                        }
                                    }
                                }
                                Text {
                                    visible: albumName.visible && root.leadArtists.length > 0
                                    text: "·"
                                    color: root.detail
                                    anchors.verticalCenter: parent.verticalCenter
                                }
                                LeadLink {
                                    id: albumName
                                    objectName: "homeLeadAlbum"
                                    visible: text.length > 0
                                    enabled: !!root.lead?.albumKey
                                    width: Math.min(implicitWidth, Math.max(0, parent.width - x))
                                    text: root.lead?.albumTitle || ""
                                    opacity: activeFocus || Theme.light ? 1 : 0.8
                                    onActivated: root.store.openAlbum(root.lead.albumKey)
                                }
                            }

                            Item {
                                visible: !!root.store.currentTrack && root.store.durationMs > 0
                                width: Math.min(340, parent.width)
                                height: 32
                                SeekBar {
                                    objectName: "homeLeadSeek"
                                    x: -2
                                    y: 2
                                    width: parent.width + 4
                                    height: 18
                                    trackThickness: 2
                                    alwaysShowThumb: false
                                    value: root.store.progressFraction
                                    interactionKey: root.store.playbackInteractionKey
                                    stepFraction: root.store.durationMs > 0 ? 5000 / root.store.durationMs : 0.02
                                    onSeeked: function (fraction) { root.store.seekFraction(fraction); }
                                }
                                Text {
                                    anchors.bottom: parent.bottom
                                    text: root.store.formatTime(root.store.positionMs)
                                    color: root.detail
                                    font.family: Theme.mono
                                    font.pixelSize: 10
                                }
                                Text {
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    text: root.store.formatTime(root.store.durationMs)
                                    color: root.detail
                                    font.family: Theme.mono
                                    font.pixelSize: 10
                                }
                            }
                            Item {
                                width: parent.width
                                height: actions.height + 18
                                Flow {
                                    id: actions
                                    y: 18
                                    width: parent.width
                                    spacing: 10
                                    LeadButton {
                                        objectName: "homeShuffle"
                                        glyph: "shuffle"
                                        text: qsTr("Aleatorio")
                                        caption: text
                                        onClicked: root.store.shuffleAll()
                                    }
                                    LeadButton {
                                        objectName: "homePlayFavorites"
                                        visible: root.store.favoriteTracks.length > 0
                                        glyph: "heart"
                                        filled: true
                                        caption: String(root.store.favoriteTracks.length)
                                        text: qsTr("Reproducir Me gusta")
                                        onClicked: root.store.playTracksList(root.store.favoriteTracks, 0)
                                    }
                                    LeadButton {
                                        objectName: "homeLove"
                                        visible: !!root.lead
                                        glyph: "heart"
                                        filled: hero.loved
                                        text: hero.loved ? qsTr("Quitar de Me gusta") : qsTr("Me gusta")
                                        onClicked: root.store.toggleLove(root.lead)
                                    }
                                    LeadButton {
                                        objectName: "homePlay"
                                        visible: !!root.lead
                                        glyph: hero.live ? "pause" : "play"
                                        filled: true
                                        primary: true
                                        text: hero.live ? qsTr("Pausar") : qsTr("Reproducir")
                                        onClicked: root.playLead()
                                    }
                                }
                            }
                        }

                        Item {
                            id: sleeve
                            objectName: "homeSleeve"
                            width: Math.min(250, Math.max(176, root.windowWidth * 0.19))
                            height: width
                            anchors.right: parent.right
                            anchors.rightMargin: hero.inset
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.verticalCenterOffset: -3
                            Rectangle {
                                width: parent.width
                                height: width
                                x: hero.lifted ? 20 : 14
                                y: x
                                radius: 14
                                rotation: hero.lifted ? 3 : 2.2
                                color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.26)
                                Behavior on x { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                Behavior on rotation { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                            }
                            Rectangle {
                                width: parent.width
                                height: width
                                x: hero.lifted ? -13 : -9
                                y: hero.lifted ? 23 : 17
                                radius: 14
                                rotation: hero.lifted ? -2.8 : -2
                                color: "transparent"
                                border.color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.14)
                                Behavior on x { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                Behavior on y { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                                Behavior on rotation { NumberAnimation { duration: Theme.motion ? 520 : 0; easing.type: Easing.OutQuart } }
                            }
                            Rectangle {
                                objectName: "homeBareSleeve"
                                anchors.fill: parent
                                visible: !root.lead?.artworkId
                                radius: 14
                                color: Theme.elevated
                                BrandMark { anchors.centerIn: parent; size: 48 }
                            }
                            CoverArt {
                                anchors.fill: parent
                                visible: !!root.lead?.artworkId
                                radius: 14
                                masked: true
                                animateReveal: true
                                title: root.lead?.albumTitle || root.lead?.title || ""
                                source: root.lead?.artworkId ? root.store.fileUrl(root.lead.artworkId) : ""
                                scale: !Theme.motion ? 1 : surface.pressed ? 0.99 : hero.lifted ? 1.025 : 1
                                rotation: hero.lifted ? -0.4 : 0
                                Behavior on scale { NumberAnimation { duration: Theme.motion ? 600 : 0; easing.type: Easing.OutQuart } }
                                Behavior on rotation { NumberAnimation { duration: Theme.motion ? 600 : 0; easing.type: Easing.OutQuart } }
                            }
                        }
                    }

                    // ----- 01 Escuchado recientemente -----
                    Column {
                        width: parent.width
                        spacing: 14

                        ShelfHeading {
                            title: root.store.recentTracks.length > 0 ? qsTr("Escuchado recientemente")
                                                                      : qsTr("Añadido recientemente")
                            link: qsTr("Ver biblioteca")
                            onActivated: root.store.go("library")
                        }

                        Row {
                            width: parent.width
                            spacing: 18

                            Repeater {
                                model: root.store.recentTracks.length > 0
                                       ? root.store.recentAlbums.slice(0, shelves.columns)
                                       : root.store.recentAddedAlbums.slice(0, shelves.columns)

                                AlbumCard {
                                    required property int index
                                    required property var modelData
                                    store: root.store
                                    album: modelData
                                    cardWidth: shelves.tile
                                    rounded: !root.store.settings.liteMode
                                    badgeIndex: index + 1
                                }
                            }
                        }
                    }

                    // ----- 02 Álbumes -----
                    Column {
                        width: parent.width
                        spacing: 14
                        visible: root.store.homeAlbums.length > 0

                        ShelfHeading {
                            title: qsTr("Álbumes")
                            link: qsTr("Ver todos")
                            onActivated: {
                                root.store.libraryTab = "albums";
                                root.store.go("library");
                            }
                        }

                        Row {
                            width: parent.width
                            spacing: 18

                            Repeater {
                                model: root.store.homeAlbums.slice(0, shelves.columns)

                                AlbumCard {
                                    required property var modelData
                                    store: root.store
                                    album: modelData
                                    cardWidth: shelves.tile
                                    rounded: !root.store.settings.liteMode
                                }
                            }
                        }
                    }
                }

                // ----- Right column: TOP ARTISTAS + Live Lyrics glass card -----
                Column {
                    id: rightColumn
                    visible: root.store.homeArtists.length > 0 || !!root.store.currentTrack
                    x: body.alongside ? shelves.width + 43 : 0
                    y: body.alongside ? 0 : shelves.height + 28
                    width: body.alongside ? 267 : body.width
                    spacing: 18

                    Column {
                        visible: root.store.homeArtists.length > 0
                        width: parent.width
                        spacing: 10

                        ShelfHeading {
                            title: qsTr("Artistas destacados")
                            link: qsTr("Ver todos")
                            onActivated: root.store.go("artists")
                        }

                        Column {
                            width: parent.width
                            spacing: 4

                            Repeater {
                                model: root.store.homeArtists.slice(0, 4)

                                Rectangle {
                                    id: artistEntry
                                    required property int index
                                    required property var modelData
                                    width: parent.width
                                    height: 48
                                    radius: Theme.radiusSm
                                    color: artistPointer.containsMouse ? Theme.hover : "transparent"

                                    MouseArea {
                                        id: artistPointer
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.store.openArtist(artistEntry.modelData.name)
                                    }

                                    Text {
                                        x: 4
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: String(artistEntry.index + 1).padStart(2, "0")
                                        color: Theme.muted
                                        font.family: Theme.editorial
                                        font.italic: true
                                        font.pixelSize: 12
                                    }

                                    CoverArt {
                                        x: 28
                                        width: 36
                                        height: 36
                                        radius: 8
                                        masked: true
                                        anchors.verticalCenter: parent.verticalCenter
                                        title: artistEntry.modelData.name
                                        source: artistEntry.modelData.artworkId ? root.store.fileUrl(artistEntry.modelData.artworkId) : ""
                                    }

                                    Column {
                                        x: 74
                                        width: parent.width - 96
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 1

                                        Text {
                                            width: parent.width
                                            text: artistEntry.modelData.name
                                            color: Theme.text
                                            font.family: Theme.font
                                            font.pixelSize: 13
                                            font.weight: 600
                                            elide: Text.ElideRight
                                        }

                                        Text {
                                            width: parent.width
                                            text: artistEntry.modelData.trackCount + (artistEntry.modelData.trackCount === 1 ? qsTr(" canción") : qsTr(" canciones"))
                                            color: Theme.muted
                                            font.family: Theme.font
                                            font.pixelSize: 11
                                            elide: Text.ElideRight
                                        }
                                    }

                                    Text {
                                        anchors.right: parent.right
                                        anchors.rightMargin: 6
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: "›"
                                        color: artistPointer.containsMouse ? Theme.text : Theme.muted
                                        font.pixelSize: 16
                                    }
                                }
                            }
                        }
                    }

                    // ----- Live Lyrics Frosted Glass Card -----
                    Rectangle {
                        visible: !!root.store.currentTrack
                        width: parent.width
                        height: lyricsCardCol.implicitHeight + 30
                        radius: Theme.radiusLg
                        color: Theme.hasAmbientColor
                               ? Qt.rgba(Theme.ambientColor.r, Theme.ambientColor.g, Theme.ambientColor.b, Theme.dark ? 0.14 : 0.12)
                               : Theme.glassCard
                        border.width: 1
                        border.color: Theme.glassBorder

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.store.openNowPlaying()
                        }

                        Column {
                            id: lyricsCardCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 15
                            spacing: 12

                            // Mini track header
                            Row {
                                width: parent.width
                                spacing: 10

                                CoverArt {
                                    width: 34
                                    height: 34
                                    radius: 6
                                    masked: true
                                    title: root.store.currentTrack ? root.store.currentTrack.albumTitle : ""
                                    source: (root.store.currentTrack && root.store.currentTrack.artworkId)
                                            ? root.store.fileUrl(root.store.currentTrack.artworkId) : ""
                                }

                                Column {
                                    width: parent.width - 44
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 1

                                    Text {
                                        width: parent.width
                                        text: root.store.currentTrack ? root.store.currentTrack.title : ""
                                        color: Theme.text
                                        font.family: Theme.font
                                        font.pixelSize: 13
                                        font.weight: 600
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        width: parent.width
                                        text: root.store.currentTrack ? (root.store.currentTrack.artists || []).join(", ") : ""
                                        color: Theme.muted
                                        font.family: Theme.font
                                        font.pixelSize: 11
                                        elide: Text.ElideRight
                                    }
                                }
                            }

                            // Synced lyric lines preview
                            Column {
                                width: parent.width
                                spacing: 8
                                visible: root.store.lyricLines.length > 0

                                Repeater {
                                    model: Math.min(4, Math.max(0, root.store.lyricLines.length - Math.max(0, root.store.activeLyricIndex)))

                                    Text {
                                        required property int index
                                        width: parent.width
                                        text: {
                                            const lines = root.store.lyricLines;
                                            const base = Math.max(0, root.store.activeLyricIndex);
                                            const line = lines[base + index];
                                            return line ? line.text : "";
                                        }
                                        color: index === 0 ? Theme.text : Theme.textSecondary
                                        opacity: index === 0 ? 1.0 : (index === 1 ? 0.62 : (index === 2 ? 0.42 : 0.25))
                                        font.family: Theme.font
                                        font.pixelSize: 13
                                        font.weight: index === 0 ? 700 : 500
                                        wrapMode: Text.WordWrap
                                        maximumLineCount: 2
                                        elide: Text.ElideRight
                                    }
                                }
                            }

                            Text {
                                visible: root.store.lyricLines.length === 0
                                width: parent.width
                                text: root.store.lyricsLoading ? qsTr("Buscando letra…") : qsTr("Toca para abrir letras y detalles")
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }
            }
        }
    }
}
