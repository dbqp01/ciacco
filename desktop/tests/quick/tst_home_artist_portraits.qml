import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    id: scene
    width: 1120
    height: 300
    QtObject {
        id: fake
        property string section: "home"
        property bool internetEnabled: false
        property var settings: ({downloadArtistInformation: false})
        property var requests: []
        property var photos: ({})
        property var homeArtists: ["Uno", "Dos", "Tres", "Cuatro", "Cinco"].map(name =>
            ({ name: name, trackCount: 1, artworkId: "not-a-portrait" }))
        readonly property var currentTrack: null
        property var queue: []
        property int currentQueueIndex: -1
        function prefetchArtistPhotos(names) { requests = requests.concat([names.slice()]); }
        function artistInfoFor(name) { return photos[name] || null; }
        function fileUrl(value) { return value; }
        function coverUrlForTrack(track) { return track?.artworkId || ""; }
        function openArtist(name) {}
    }
    Flickable {
        id: viewport
        anchors.fill: parent
        contentWidth: width
        contentHeight: 1200
        clip: true
        HomeContext {
            id: home
            width: viewport.width
            y: 460
            store: fake
            photoViewport: viewport
            compactTitle: track => track.title
            artistLabel: track => track.artist
        }
    }
    TestCase {
        name: "HomeArtistPortraits"
        when: windowShown
        function init() {
            fake.section = "home"
            fake.settings = {downloadArtistInformation: false}
            fake.internetEnabled = false
            fake.photos = {}
            fake.queue = []
            fake.currentQueueIndex = -1
            viewport.contentY = 0
            fake.requests = []
        }
        function positiveRequests() { return fake.requests.filter(names => names.length); }

        function test_viewport_consent_and_cap() {
            fake.internetEnabled = true
            fake.settings = {downloadArtistInformation: true}
            wait(270)
            compare(positiveRequests().length, 0, "Artists below the fold")
            fake.internetEnabled = false
            viewport.contentY = 460
            wait(270)
            compare(positiveRequests().length, 0, "Offline")
            fake.settings = {downloadArtistInformation: false}
            fake.internetEnabled = true
            wait(270)
            compare(positiveRequests().length, 0, "Artist metadata disabled")
            fake.settings = {downloadArtistInformation: true}
            tryVerify(() => positiveRequests().length === 1)
            compare(positiveRequests()[0].join(","), "Uno,Dos,Tres,Cuatro")
            viewport.contentY += 1
            wait(270)
            compare(positiveRequests().length, 1, "Unchanged visible artists are not resubmitted")
            fake.section = "songs"
            tryVerify(() => (fake.requests[fake.requests.length - 1] || []).length === 0)
        }

        function test_portrait_requires_exact_identity_and_is_not_an_album_cover() {
            viewport.contentY = 460
            const tile = findChild(home, "homeArtist0")
            verify(tile)
            const face = findChild(tile, "homeArtistPortrait")
            verify(face)
            verify(!face.hasSleeve && !face.hasPhoto)
            compare(face.initial, "U")
            const fixture = String(Qt.resolvedUrl("../../assets/ciacco-mark.png"))
            fake.photos = {Uno: {name: "Otro", imagePath: fixture}}
            compare(face.photo, "")
            fake.photos = {Uno: {name: "Uno", imagePath: fixture}}
            tryCompare(face, "hasPhoto", true)
            fake.photos = {}
            tryCompare(face, "hasPhoto", false)
            compare(positiveRequests().length, 0)
        }
    }
}
