import QtQuick

QtObject {
    id: data

    property var stats: ({ tracks: 416, albums: 70, artists: 70, hours: 23.8 })

    // Portadas y metadatos reales de la biblioteca de la web. Las duraciones
    // son de maqueta; los títulos y artistas sí salen del catálogo.
    property var albums: [
        {
            key: "la-casa-verde", title: "La Casa Verde", artist: "Rupatrupa", year: 2020,
            cover: "../assets/la-casa-verde.png", accent: "#a8a39a",
            tracks: [
                { title: "La Casa Verde", duration: 219000 },
                { title: "A Dos Palmos del Suelo", duration: 234000 },
                { title: "Un Día Cualquiera", duration: 201000 }
            ]
        },
        {
            key: "humanz", title: "Humanz", artist: "Gorillaz", year: 2017,
            cover: "../assets/cover-03.webp", accent: "#b58cff",
            tracks: [
                { title: "Saturnz Barz", duration: 296000 },
                { title: "Andromeda", duration: 200000 },
                { title: "Let Me Out", duration: 193000 }
            ]
        },
        {
            key: "la-utopia", title: "La Utopía en que Vivimos", artist: "Rupatrupa", year: 2019,
            cover: "../assets/cover-08.webp", accent: "#a8d96e",
            tracks: [
                { title: "La Utopía", duration: 210000 },
                { title: "Se Va", duration: 198000 }
            ]
        },
        {
            key: "chaparrita", title: "La Playlist de mi Chaparrita", artist: "Cyclo", year: 2024,
            cover: "../assets/cover-07.webp", accent: "#ff6b8a",
            tracks: [
                { title: "Se Va", duration: 198000 },
                { title: "Chaparrita", duration: 187000 }
            ]
        },
        {
            key: "jueves", title: "Jueves", artist: "El Cuarteto de Nos", year: 2019,
            cover: "../assets/cover-05.webp", accent: "#c8c8c8",
            tracks: [
                { title: "Jueves", duration: 241000 }
            ]
        },
        {
            key: "happy-piscis", title: "Happy Piscis", artist: "Happy Piscis", year: 2023,
            cover: "../assets/cover-01.webp", accent: "#e8d84a",
            tracks: [
                { title: "Happy Piscis", duration: 205000 },
                { title: "Piscis", duration: 189000 }
            ]
        },
        {
            key: "red-stone", title: "Red Stone", artist: "Sergio's Soul", year: 2022,
            cover: "../assets/cover-02.webp", accent: "#d94b4b",
            tracks: [
                { title: "Red Stone", duration: 223000 }
            ]
        },
        {
            key: "pastel-room", title: "Pastel Room", artist: "Midnight Garden", year: 2023,
            cover: "../assets/cover-04.webp", accent: "#e8a8c8",
            tracks: [
                { title: "Pastel Room", duration: 176000 }
            ]
        },
        {
            key: "lofi-window", title: "Lofi Window", artist: "Nube", year: 2024,
            cover: "../assets/cover-06.webp", accent: "#9ab8d8",
            tracks: [
                { title: "Lofi Window", duration: 164000 }
            ]
        },
        {
            key: "flores", title: "Flores", artist: "Collage", year: 2021,
            cover: "../assets/cover-09.webp", accent: "#d8a8b8",
            tracks: [
                { title: "Flores", duration: 201000 }
            ]
        },
        {
            key: "hombres", title: "Los Hombres También Lloran", artist: "Junior / Güero", year: 2020,
            cover: "../assets/cover-10.webp", accent: "#e86b4a",
            tracks: [
                { title: "Los Hombres También Lloran", duration: 214000 }
            ]
        },
        {
            key: "toscano", title: "más normal de lo normal", artist: "Toscano", year: 2022,
            cover: "../assets/cover-11.webp", accent: "#5a8ad8",
            tracks: [
                { title: "más normal de lo normal", duration: 198000 }
            ]
        },
        {
            key: "merida", title: "Mérida Coffee Club", artist: "Mérida Coffee Club", year: 2023,
            cover: "../assets/cover-12.webp", accent: "#c85a4a",
            tracks: [
                { title: "Mérida", duration: 187000 }
            ]
        }
    ]

    function buildTracks() {
        var out = []
        for (var a = 0; a < albums.length; a++) {
            var album = albums[a]
            for (var t = 0; t < album.tracks.length; t++) {
                var track = album.tracks[t]
                out.push({
                    index: out.length,
                    title: track.title,
                    duration: track.duration,
                    albumKey: album.key,
                    album: album.title,
                    artist: album.artist,
                    cover: album.cover,
                    year: album.year,
                    accent: album.accent
                })
            }
        }
        return out
    }

    property var allTracks: buildTracks()

    function artists() {
        var map = {}
        var out = []
        for (var a = 0; a < albums.length; a++) {
            var album = albums[a]
            if (!map[album.artist]) {
                map[album.artist] = { name: album.artist, cover: album.cover, albums: 0, tracks: 0 }
                out.push(map[album.artist])
            }
            map[album.artist].albums++
            map[album.artist].tracks += album.tracks.length
        }
        return out
    }

    property var topArtists: [
        { name: "El Cuarteto De Nos", count: 87, cover: "../assets/cover-05.webp" },
        { name: "Cyclo", count: 76, cover: "../assets/cover-07.webp" },
        { name: "Artificial.Music", count: 59, cover: "../assets/cover-01.webp" },
        { name: "Rupatrupa", count: 43, cover: "../assets/la-casa-verde.png" }
    ]

    property var laCasaLyrics: [
        { t: 0, text: "Encontré un lugar donde no se le permite entrar al tedio" },
        { t: 8000, text: "Donde guardo a medio hacer la vida entera" },
        { t: 16000, text: "Marcas de amor en las arrugas del colchón" },
        { t: 24000, text: "Y en nuestra habitación el tiempo es una ruina" },
        { t: 32000, text: "Parece que detrás de las cortinas" },
        { t: 40000, text: "El mundo se pelea pero a ti y a mí eso nos da igual" },
        { t: 48000, text: "Hay veces que las horas no caminan" },
        { t: 56000, text: "No sé qué día es, ha vuelto a anochecer" },
        { t: 64000, text: "Y me hundo en tu regazo" }
    ]

    property var genericLyrics: [
        { t: 0, text: "La luz entra por la ventana" },
        { t: 9000, text: "y el día empieza sin prisa" },
        { t: 18000, text: "Hay una canción en la cocina" },
        { t: 27000, text: "y el café se enfría despacio" },
        { t: 36000, text: "Si el mundo se apaga un momento" },
        { t: 45000, text: "yo me quedo con esta mañana" },
        { t: 54000, text: "Nada nos puede quitar el tiempo" },
        { t: 63000, text: "que guardamos en una mirada" }
    ]

    function lyricsFor(track) {
        if (!track)
            return genericLyrics
        return track.title === "La Casa Verde" ? laCasaLyrics : genericLyrics
    }
}
