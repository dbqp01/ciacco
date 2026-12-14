pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtTest
import Ciacco.Desktop

TestCase {
    id: test
    name: "ControlMotion"
    width: 960; height: 620
    visible: true
    when: windowShown

    Component {
        id: actionSample
        ActionButton {
            x: 40; y: 32; width: 240
            text: "Agregar carpeta de música"
            property int clicks: 0
            onClicked: clicks++
        }
    }
    Component {
        id: iconSample
        IconButton {
            x: 40; y: 32
            icon: "next"; buttonSize: 48
            property int clicks: 0
            onClicked: clicks++
        }
    }
    Component {
        id: songSample
        TrackRow {
            x: 20; y: 290; width: 790
            track: ({ id: 1, title: "Pista 1", artists: ["Test"], albumTitle: "Disco", albumKey: "disco", durationMs: 4000 })
            songColumns: ({ numberWidth: 20, durationMargin: 114, albumGap: 12,
                            albumWidth: 140, showYear: false, accentInk: Theme.text })
            store: QtObject {
                property var player: ({ trackId: -1 })
                property var customPlaylists: [{ id: "demo", name: "Para luego" }]
                property int played: 0
                property int loves: 0
                property string added: ""
                property int adds: 0
                function formatTime(ms) { return "0:04" }
                function playTrack(song) { played++ }
                function toggleLove(song) { loves++ }
                function addToPlaylist(id, song) { adds++; added = id + ":" + song.id }
                function createPlaylistWithTracks(name, tracks) { adds++; added = name + ":" + tracks[0].id }
            }
        }
    }

    Component {
        id: albumSample
        AlbumCard {
            x: 42; y: 50
            cardWidth: 160
            albumBrowser: true
            openOnClick: true
            album: ({ albumKey: "a", title: "Disco", artists: ["Alba"] })
            property int selections: 0
            onActivated: selections++
            store: QtObject {
                property int plays: 0
                property var currentTrack: null
                function playAlbum(album) { plays++ }
            }
        }
    }

    function init() {
        Theme.motion = true
        mouseMove(test, 2, 2)
    }
    function cleanup() { Theme.motion = true }
    function create(source, args = {}) {
        const control = createTemporaryObject(source, test, args)
        verify(control && waitForRendering(control))
        return control
    }
    function glyph(control) {
        for (const child of control.children) {
            for (const part of child.children) if (part instanceof AppIcon) return child
        }
        fail("Icon surface not found")
    }

    Component {
        id: destinationSample
        NavItem {
            x: 32; y: 32; width: 180
            glyph: "home"
            text: "Inicio"
            property int clicks: 0
            onClicked: clicks++
        }
    }

    function test_navigation_keeps_the_target() {
        const nav = create(destinationSample)
        const still = [0,0,0,1]
        nav.active = true
        const gestures = new Set()
        for (const name of ["album", "home", "artists", "music", "genres", "folder", "list",
                            "lyrics", "sparkle", "heart", "radio", "download", "settings"]) {
            nav.glyph = name
            if (Theme.controlMotion) {
                verify(nav.pose[3] > 1, name)
                gestures.add(nav.pose.join(":"))
            } else compare(nav.pose, still)
        }
        if (Theme.controlMotion) compare(gestures.size, 13)
        nav.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(nav.clicks, 1)
        verify(nav.activeFocus)
        compare(nav.mapToItem(test, 0, 0).x, 32)
        Theme.motion = false
        compare(nav.pose, still)
        compare(nav.contentItem.scale, 1)
        compare(nav.background.scale, 1)
        keyClick(Qt.Key_Return)
        compare(nav.clicks, 2)
    }

    function test_edge_and_activation_data() {
        return [{ tag: "action", source: actionSample, low: 0.975 },
                { tag: "icon", source: iconSample, low: 0.92 }]
    }

    function test_edge_and_activation(data) {
        const control = create(data.source)
        compare(control.Accessible.role, Accessible.Button)
        // Use the parent's coordinates so transforming the target cannot
        // silently move the simulated cursor along with it.
        mouseMove(test, control.x + 1, control.y + 12)
        mousePress(test, control.x + 1, control.y + 12, Qt.LeftButton)
        tryCompare(control, "visualScale", Theme.controlMotion ? data.low : 1)
        compare(control.mapToItem(test, 0, 0).x, control.x)
        compare(control.mapToItem(test, control.width, control.height).x, control.x + control.width)
        mouseRelease(test, control.x + 1, control.y + 12, Qt.LeftButton)
        compare(control.clicks, 1)
        verify(control.activeFocus)
        mouseMove(test, 2, 2)
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Space)
        keyClick(Qt.Key_Enter)
        compare(control.clicks, 4)
        tryCompare(control, "visualScale", 1)
        control.enabled = false
        mouseClick(control)
        control.triggerAction()
        compare(control.clicks, 4)
        compare(control.visualScale, 1)
    }

    function test_album_sleeve_does_not_move_or_play_nested_target() {
        const card = create(albumSample)
        const play = findChild(card, "albumPlay")
        verify(play && play.width === 38)
        const corner = play.mapToItem(test, 0, 0)
        mouseMove(card, 12, 14)
        tryCompare(card, "sleeveScale", Theme.controlMotion ? 1.035 : 1)
        mousePress(card, 12, 14)
        tryCompare(card, "sleeveScale", Theme.controlMotion ? 0.97 : 1)
        compare(play.mapToItem(test, 0, 0), corner)
        mouseRelease(card, 12, 14)
        compare(card.selections, 1)
        compare(card.store.plays, 0)
        mouseClick(test, corner.x + 2, corner.y + 19)
        compare(card.store.plays, 1)
        compare(card.selections, 1)
        play.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        compare(card.store.plays, 2)
        compare(card.selections, 1)
        Theme.motion = false
        compare(card.sleeveScale, 1)
        compare(play.mapToItem(test, 0, 0), corner)
    }

    // The row heart is 15 px in a 30 px button. Fractional manual centering
    // softens its outline even at rest, especially with reduced motion.
    Item {
        visible: false
        width: 30; height: 30
        Item { id: restGlyph; width: 15; height: 15; anchors.centerIn: parent }
    }
    function test_odd_icon_alignment() {
        const heart = create(iconSample, { icon: "heart", buttonSize: 30, iconSize: 15 })
        const surface = glyph(heart)
        compare(surface.x, restGlyph.x)
        compare(surface.y, restGlyph.y)
        heart.triggerAction()
        Theme.motion = false
        compare(surface.x, restGlyph.x)
        compare(surface.y, restGlyph.y)
        compare(surface.scale, 1)
    }

    function test_direction_and_interrupt() {
        const back = create(iconSample, { icon: "prev" })
        const next = create(iconSample, { x: 140, icon: "next" })
        const a = glyph(back), b = glyph(next)
        const center = (back.width - a.width) / 2
        back.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        if (Theme.controlMotion) tryVerify(() => a.x < center)
        compare(b.x, center)
        next.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        if (Theme.controlMotion) tryVerify(() => b.x > center)
        Theme.motion = false
        compare(a.x, center)
        compare(b.x, center)
        compare(back.visualScale, 1)
        compare(next.visualScale, 1)
        next.triggerAction()
        compare(next.clicks, 2)
        compare(b.x, center)
        verify(next.activeFocus)
        Theme.motion = true
        compare(b.x, center)
    }

    function test_release_off_target_and_disable() {
        const control = create(iconSample, { icon: "heart" })
        const surface = glyph(control)
        mousePress(control)
        mouseMove(test, 2, 2, 0, Qt.LeftButton)
        mouseRelease(test, 2, 2)
        compare(control.clicks, 0)
        control.triggerAction()
        control.enabled = false
        compare(surface.scale, 1)
        compare(surface.pulse, 0)
        control.enabled = true
        compare(surface.pulse, 0)
        compare(control.clicks, 1)
    }

    function test_row_controls_do_not_play_or_retain_a_recycled_impulse() {
        const row = create(songSample)
        const love = findChild(row, "songLove")
        verify(love)
        mouseMove(row, 80, row.height / 2)
        tryCompare(love, "opacity", 1)
        mouseClick(love)
        compare(row.store.loves, 1)
        compare(row.store.played, 0)
        const surface = glyph(love)
        if (Theme.controlMotion) tryVerify(() => surface.pulse > 0)
        row.track = { id: 2, title: "Pista 2", artists: ["Test"], albumTitle: "Disco", albumKey: "disco", durationMs: 2000 }
        compare(surface.pulse, 0)
        row.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        compare(row.store.played, 1)
    }

    function test_reduced_motion_and_rapid_retrigger() {
        const control = create(iconSample)
        const surface = glyph(control)
        const actions = ["prev", "next", "heart", "plus", "shuffle", "repeat", "queue",
                         "timer", "volume", "eq", "moon", "more", "settings", "play"]
        let expected = 0
        for (const icon of actions) {
            control.icon = icon
            control.triggerAction()
            control.triggerAction()
            expected += 2
            compare(control.clicks, expected)
        }
        Theme.motion = false
        compare(surface.pulse, 0)
        compare(surface.scale, 1)
        compare(control.visualScale, 1)
        for (const icon of actions) {
            control.icon = icon
            control.triggerAction()
            compare(surface.pulse, 0)
            compare(surface.scale, 1)
        }
        compare(control.clicks, expected + actions.length)
    }

    function test_many_playlists_stay_on_screen_and_navigate() {
        const row = create(songSample, { x: 80, y: 270, width: 864 })
        row.store.customPlaylists = Array.from({length: 96}, (_, i) => ({
            id: "id-" + i, name: "Lista " + (i + 1)
        }))
        const add = findChild(row, "songAdd")
        const popup = findChild(row, "trackPlaylistPicker")
        verify(!findChild(popup, "trackPlaylistChoices"))
        inputOpen(add, popup)
        const choices = findChild(popup, "trackPlaylistChoices")
        verify(choices && choices.count === 96)
        const creator = findChild(popup, "trackPlaylistCreate")
        verify(creator)
        const corner = creator.mapToItem(test, 0, 0)
        verify(corner.y >= 0 && corner.y + creator.height <= test.height)
        verify(choices.height >= 6 * 30 && choices.height < 7 * 30 + 6 * 8)
        verify(!choices.itemAtIndex(60))
        tryVerify(() => choices.currentItem?.activeFocus)
        keyClick(Qt.Key_Down)
        tryCompare(choices, "currentIndex", 1)
        keyClick(Qt.Key_End)
        tryCompare(choices, "currentIndex", 95)
        tryVerify(() => choices.currentItem?.activeFocus)
        const last = choices.currentItem
        verify(last.background.border.width > 0)
        const topEdge = last.mapToItem(choices, 0, 0).y
        verify(topEdge >= 0 && topEdge + last.height <= choices.height)
        compare(creator.mapToItem(test, 0, 0), corner)
        keyClick(Qt.Key_Return)
        tryCompare(popup, "visible", false)
        compare(row.store.added, "id-95:1")
        compare(row.store.adds, 1)
        compare(row.store.played, 0)
        tryVerify(() => !findChild(popup, "trackPlaylistChoices"))
    }

    function inputOpen(add, popup) {
        add.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryCompare(popup, "opened", true)
        waitForPolish(popup.contentItem)
    }

    function test_playlist_create_and_cancel() {
        const row = create(songSample)
        row.store.customPlaylists = Array.from({length: 24}, (_, i) => ({
            id: "id-" + i, name: "Lista " + i
        }))
        const add = findChild(row, "songAdd")
        const popup = findChild(row, "trackPlaylistPicker")
        inputOpen(add, popup)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Home)
        const choices = findChild(popup, "trackPlaylistChoices")
        tryCompare(choices, "currentIndex", 0)
        keyClick(Qt.Key_Escape)
        tryCompare(popup, "visible", false)
        compare(row.store.adds, 0)
        inputOpen(add, popup)
        const field = findChild(popup, "trackPlaylistName")
        const creator = findChild(popup, "trackPlaylistCreate")
        keyClick(Qt.Key_Tab)
        tryCompare(field, "activeFocus", true)
        field.text = "  A solas  "
        keyClick(Qt.Key_Tab)
        tryCompare(creator, "activeFocus", true)
        keyClick(Qt.Key_Return)
        tryCompare(popup, "visible", false)
        compare(row.store.added, "A solas:1")
        compare(row.store.adds, 1)
        compare(row.store.played, 0)
    }

    function test_picker_draft_belongs_to_the_same_song() {
        const row = create(songSample)
        const popup = findChild(row, "trackPlaylistPicker")
        const add = findChild(row, "songAdd")
        function editName() {
            add.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            tryCompare(popup, "opened", true)
            const field = findChild(popup.contentItem.item, "trackPlaylistName")
            verify(field)
            field.forceActiveFocus(Qt.TabFocusReason)
            return field
        }
        const first = editName()
        keyClick(Qt.Key_A)
        keyClick(Qt.Key_B)
        const draft = first.text
        compare(draft.length, 2)
        keyClick(Qt.Key_Escape)
        tryCompare(popup, "visible", false)
        verify(!popup.contentItem.active)
        tryCompare(add, "activeFocus", true, 500)
        compare(editName().text, draft)
        row.track = { id: 4, title: "Otra", artists: ["Alba"], albumTitle: "Faro", albumKey: "k", durationMs: 2000 }
        tryCompare(popup, "visible", false)
        compare(popup.draftName, "")
        compare(editName().text, "")
        keyClick(Qt.Key_Escape)
        tryCompare(popup, "visible", false)
        compare(row.store.adds, 0)
        compare(row.store.played, 0)
    }

    function test_first_right_click_opens_an_action_without_playing() {
        const row = create(songSample)
        mouseClick(row, 88, 24, Qt.RightButton)
        const menu = findChild(row, "songTrackMenu")
        verify(menu)
        tryCompare(menu, "opened", true)
        const favorite = menu.itemAt(2)
        verify(favorite && favorite.visible)
        mouseClick(favorite)
        tryCompare(menu, "visible", false)
        compare(row.store.loves, 1)
        compare(row.store.played, 0)
        tryCompare(row, "activeFocus", true, 500)
    }

    function test_first_click_on_more_opens_just_one_editor() {
        const row = create(songSample)
        const more = findChild(row, "songMore")
        const picker = findChild(row, "trackPlaylistPicker")
        mouseMove(row, 80, row.height / 2)
        tryCompare(more, "opacity", 1)
        mouseClick(more)
        const menu = findChild(row, "songTrackMenu")
        verify(menu)
        tryCompare(menu, "opened", true)
        const item = menu.itemAt(8)
        verify(item && item.visible)
        mouseClick(item)
        tryCompare(menu, "visible", false)
        tryCompare(picker, "opened", true)
        const editor = picker.contentItem.item
        verify(editor && findChild(editor, "trackPlaylistName"))
        compare(picker.contentItem.children.length, 1)
        keyClick(Qt.Key_Escape)
        tryCompare(picker, "visible", false)
        compare(picker.contentItem.item, null)
        compare(row.store.adds, 0)
        compare(row.store.played, 0)
        tryCompare(more, "activeFocus", true, 500)
    }

    function test_menu_closes_when_a_detail_row_is_reassigned() {
        const row = create(songSample, { songColumns: null, albumDetail: true })
        mouseClick(row, 88, 24, Qt.RightButton)
        const menu = findChild(row, "albumTrackMenu")
        verify(menu)
        tryCompare(menu, "opened", true)
        row.track = { id: 4, title: "Otra", artists: ["Alba"], albumTitle: "Faro", albumKey: "k", durationMs: 2000 }
        tryCompare(menu, "visible", false, 500)
        compare(row.store.played, 0)
        compare(row.store.adds, 0)
    }

    function test_context_menu_on_demand() {
        const row = create(songSample)
        const picker = findChild(row, "trackPlaylistPicker")
        verify(picker && !picker.contentItem.active)
        verify(!findChild(row, "songTrackMenu"))
        row.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Menu)
        const menu = findChild(row, "songTrackMenu")
        verify(menu && menu.parent === row)
        tryCompare(menu, "opened", true)
        compare(menu.itemAt(0).text, "Reproducir")
        keyClick(Qt.Key_Escape)
        tryCompare(menu, "visible", false)
        tryCompare(row, "activeFocus", true, 500)
        mouseClick(row, 88, 24, Qt.RightButton)
        tryCompare(menu, "opened", true)
        compare(findChild(row, "songTrackMenu"), menu)
        row.track = { id: 4, title: "Otra", artists: ["Alba"], albumTitle: "Faro", albumKey: "k", durationMs: 2000 }
        tryCompare(menu, "visible", false)
        compare(row.store.played, 0)
        compare(row.store.adds, 0)
    }

    function test_picker_keyboard_data() {
        return [Qt.Key_Return, Qt.Key_Space].map(key => ({ tag: String(key), key: key }))
    }

    function test_picker_keyboard(data) {
        const row = create(songSample)
        const add = findChild(row, "songAdd")
        verify(add)
        add.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        const popup = findChild(row, "trackPlaylistPicker")
        tryCompare(popup, "opened", true)
        const choices = findChild(popup, "trackPlaylistChoices")
        verify(choices)
        const option = choices.currentItem
        verify(option && option.Accessible.name === "Para luego")
        option.forceActiveFocus(Qt.TabFocusReason)
        keyClick(data.key)
        tryCompare(popup, "visible", false)
        compare(row.store.added, "demo:1")
        compare(row.store.adds, 1)
        compare(row.store.played, 0)
    }
}
