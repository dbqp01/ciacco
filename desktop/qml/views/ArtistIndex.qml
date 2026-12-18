pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

Rectangle {
    id: root
    objectName: "artistIndex"
    required property var store
    required property string artist
    required property color accent
    required property color ink
    property var artists: null
    signal choose(string name)
    signal play(string name)
    signal viewportChanged()

    implicitWidth: 300
    color: Qt.rgba(Theme.side.r, Theme.side.g, Theme.side.b, 0.72)
    readonly property color muted: Theme.dark ? "#949494" : Theme.muted
    readonly property color selected: Theme.dark && root.accent === Theme.defaultAccent
                                      ? Qt.rgba(72 / 255, 131 / 255, 224 / 255, 0.11)
                                      : Qt.rgba(accent.r, accent.g, accent.b, Theme.light ? 0.085 : 0.11)
    readonly property var sourceArtists: root.artists !== null ? root.artists
        : (typeof store.unifiedLibraryCollections === "function"
            ? store.unifiedLibraryCollections("artist", "") : store.artists)
    readonly property int count: sourceArtists.length
    readonly property string total: count + (count === 1 ? qsTr(" artista") : qsTr(" artistas"))
    readonly property var directory: {
        const groups = new Map();
        for (const entry of sourceArtists) {
            const first = entry.name.trim().charAt(0).toUpperCase();
            const letter = /^[A-Z]$/.test(first) ? first : "#";
            if (!groups.has(letter)) groups.set(letter, []);
            groups.get(letter).push(entry);
        }
        const rows = [{letter: ""}], jumps = [];
        // v4 keeps the library order within each group; # comes before A.
        for (const letter of Array.from(groups.keys()).sort()) {
            jumps.push({letter, row: rows.length});
            rows.push({letter, heading: true});
            for (const entry of groups.get(letter)) rows.push({letter, entry});
        }
        return {rows, jumps};
    }

    function visibleArtistNames() {
        const names = [];
        const top = list.contentY + 1;
        const bottom = top + list.height;
        let last = -1;
        for (let y = top; y <= bottom; y += 24) {
            const index = list.indexAt(1, y);
            if (index < 0 || index === last) continue;
            last = index;
            const entry = root.directory.rows[index]?.entry;
            if (entry && entry.local !== false) names.push(entry.name);
        }
        return names;
    }

    component LabelText: Text {
        font.family: "Segoe UI"
        textFormat: Text.PlainText
        color: Theme.text
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    component EntryButton: GestureButton {
        id: action
        property bool current: false
        padding: 0; horizontalPadding: 0
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.selected: current
        Keys.onShortcutOverride: function(event) {
            if (event.key === Qt.Key_Space && event.modifiers === Qt.NoModifier) event.accepted = true;
        }
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        background: Rectangle {
            radius: action.height < 30 ? 4 : 8
            color: action.current ? root.selected
                                  : action.hovered ? Theme.hover : "transparent"
            border.color: action.visualFocus ? Theme.focusRing : "transparent"
            Behavior on color { enabled: Theme.motion; ColorAnimation { duration: Theme.durFast } }
        }
    }

    function chooseEntry(entry) {
        if (!entry) {
            root.choose("");
            return;
        }
        if (entry.local === false && entry.source?.id
                && typeof root.store.openPluginHomeDetail === "function") {
            root.store.openPluginHomeDetail(entry.source.id, entry);
            return;
        }
        root.choose(entry.name || "");
    }

    function entryMeta(entry) {
        if (!entry) return root.total;
        const counts = entry.albumCount + (entry.albumCount === 1 ? qsTr(" álbum") : qsTr(" álbumes"))
            + "   " + entry.trackCount + (entry.trackCount === 1 ? qsTr(" canción") : qsTr(" canciones"));
        return entry.local === false && entry._metaLabel
            ? entry._metaLabel + " · " + counts : counts;
    }

    Rectangle {
        anchors.right: parent.right
        width: 1; height: parent.height
        color: Theme.border
    }
    Row {
        x: 18; y: 13; spacing: 7
        LabelText {
            text: qsTr("Tu música").toUpperCase()
            height: 18; font.pixelSize: 10; font.weight: Font.Bold
            font.letterSpacing: 1.6
            color: root.ink
        }
        LabelText {
            text: "02"; height: 18
            font.pixelSize: 12; font.family: Theme.editorial; font.italic: true
            color: root.ink
        }
    }
    Row {
        x: 18; y: 32; spacing: 8
        LabelText {
            text: qsTr("Artistas")
            height: 29; font.pixelSize: 24; font.bold: true
            font.letterSpacing: -0.7
        }
        LabelText {
            y: 6; height: 23; text: root.total
            font.family: Theme.editorial; font.italic: true; font.pixelSize: 14
            color: root.muted
        }
    }
    Rectangle { x: 18; y: 72; width: parent.width - 37; height: 1; color: Theme.border }

    Flickable {
        id: letters
        objectName: "artistJumps"
        x: 12; y: 73
        width: parent.width - 25
        visible: root.directory.jumps.length > 4
        height: visible ? 34 : 0
        contentWidth: strip.width; contentHeight: height
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.HorizontalFlick
        clip: true
        readonly property string currentLetter: root.directory.rows[list.indexAt(1, list.contentY + 1)]?.letter || ""
        WheelHandler {
            target: null
            onWheel: event => {
                const delta = event.angleDelta.x || event.angleDelta.y;
                letters.contentX = Math.max(0, Math.min(letters.contentWidth - letters.width,
                                                        letters.contentX - delta / 2));
            }
        }
        Row {
            id: strip
            spacing: 2
            Repeater {
                model: root.directory.jumps
                EntryButton {
                    id: jump
                    textCue: false
                    required property var modelData
                    objectName: "artistJump-" + text
                    width: 26; height: 26
                    text: modelData.letter
                    current: letters.currentLetter === text
                    Accessible.name: qsTr("Ir a la %1").arg(text)
                    onClicked: list.positionViewAtIndex(modelData.row, ListView.Beginning)
                    onActiveFocusChanged: {
                        if (!activeFocus) return;
                        if (x < letters.contentX) letters.contentX = x;
                        else if (x + width > letters.contentX + letters.width)
                            letters.contentX = x + width - letters.width;
                    }
                    contentItem: LabelText {
                        text: jump.text
                        transform: Translate { y: 2 * jump.gesture.press - 2.6 * jump.gesture.approach }
                        font.pixelSize: 12; font.weight: Font.Bold
                        color: jump.current ? root.ink : jump.hovered ? Theme.text : root.muted
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
            }
        }
    }

    ListView {
        id: list
        objectName: "artistList"
        x: 8; y: letters.y + letters.height
        width: parent.width - 17
        height: parent.height - y
        model: root.count ? root.directory.rows.length : 0
        WheelFlow { view: list }
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        keyNavigationEnabled: false
        ScrollBar.vertical: ScrollBar {}
        onContentYChanged: root.viewportChanged()
        onMovementEnded: root.viewportChanged()
        onCountChanged: root.viewportChanged()
        onHeightChanged: root.viewportChanged()
        function moveFocus(index, direction) {
            let next = index + direction;
            if (root.directory.rows[next]?.heading) next += direction;
            if (next < 0 || next >= count) return;
            currentIndex = next;
            positionViewAtIndex(next, ListView.Contain);
            currentItem?.action.forceActiveFocus(Qt.TabFocusReason);
        }
        delegate: Item {
            id: row
            required property int index
            readonly property var record: root.directory.rows[index]
            readonly property var entry: record?.entry
            readonly property string artist: entry?.name || ""
            property alias action: selectArtist
            width: list.width
            height: record?.heading ? 38 : 56
            LabelText {
                visible: row.record?.heading === true
                x: 10; y: 3; height: 30
                text: row.record?.letter || ""
                font.family: Theme.editorial; font.italic: true; font.pixelSize: 22
                color: root.ink
            }
            EntryButton {
                id: selectArtist
                textCue: false
                objectName: row.entry ? "artistRow-" + row.index : row.index === 0 ? "artistAll" : ""
                visible: !!row.record && !row.record.heading
                anchors.fill: parent
                text: row.artist || qsTr("Todos los artistas")
                current: root.artist === row.artist
                Accessible.name: text
                onClicked: {
                    if (!row.artist) root.choose("");
                    else root.chooseEntry(row.entry);
                }
                onDoubleClicked: {
                    if (!row.artist) return;
                    if (row.entry?.local === false) root.chooseEntry(row.entry);
                    else root.play(row.artist);
                }
                Keys.onUpPressed: list.moveFocus(row.index, -1)
                Keys.onDownPressed: list.moveFocus(row.index, 1)
                onActiveFocusChanged: if (activeFocus) list.positionViewAtIndex(row.index, ListView.Contain)
                contentItem: Item {
                    CoverArt {
                        x: 10; y: 7
                        width: 42; height: 42
                        radius: 21
                        masked: true
                        visible: row.entry?.local === false && !!row.entry?.artworkUrl
                        title: row.artist
                        source: row.entry?.artworkUrl || ""
                    }
                    ArtistPortrait {
                        x: 10; y: 7
                        artist: row.artist
                        scale: 1 + .09 * selectArtist.gesture.approach - .14 * selectArtist.gesture.press
                        accent: root.accent
                        store: root.store
                        visible: !(row.entry?.local === false && !!row.entry?.artworkUrl)
                    }
                    LabelText {
                        x: 64; y: 7; width: parent.width - 74; height: 22
                        text: selectArtist.text
                        color: selectArtist.current ? root.ink : Theme.text
                        font.pixelSize: 15; font.weight: Font.Bold
                    }
                    LabelText {
                        x: 64; y: 31; width: parent.width - 74; height: 17
                        text: root.entryMeta(row.entry)
                        font.pixelSize: 12; color: root.muted
                    }
                }
            }
        }
    }

    EmptyState {
        id: emptyArtists
        discoveryStore: root.store
        x: 12; y: list.y
        width: parent.width - 25
        height: list.height
        visible: !root.count
        icon: "artists"
        title: root.store.scanning ? qsTr("Buscando música…") : qsTr("Todavía no hay artistas")
        body: emptyArtists.offersDiscovery ? qsTr("Busca un artista en tus fuentes o añade música de tu equipo.")
            : root.store.scanning ? "" : qsTr("Agrega una carpeta de música para explorar tus artistas.")
        actionText: root.store.scanning ? "" : qsTr("Añadir música")
        onAction: root.store.requestMusicFolder()
    }
}
