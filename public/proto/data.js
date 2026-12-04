// PROTOTYPE DATA — throwaway, shared by the three dealt directions.
// Invented albums; covers are flat two-tone compositions drawn in CSS, no photography needed.
window.__DP = {
    library: { tracks: 2481, albums: 187, artists: 93, hours: 168.4 },
    nav: ['Home', 'Albums', 'Artists', 'Tracks', 'Genres', 'Folders', 'Playlists'],
    albums: [
        { title: 'Nightfall Rituals', artist: 'Sable Veil', year: 2023, tracks: 9, time: '42 min', art: ['#1d1b38', '#e9c9a6', 'rings'] },
        { title: 'Paper Cities', artist: 'Noa Marchetti', year: 2024, tracks: 11, time: '48 min', art: ['#e7dccb', '#b5563a', 'grid'] },
        { title: 'Static Bloom', artist: 'Halcyon Drift', year: 2022, tracks: 8, time: '37 min', art: ['#123a34', '#d9f2b6', 'bloom'] },
        { title: 'Between Tides', artist: 'Marisol Vega', year: 2021, tracks: 12, time: '54 min', art: ['#0f2a44', '#efe0c4', 'wave'] },
        { title: 'Copper Sky', artist: 'The Lantern Society', year: 2020, tracks: 10, time: '44 min', art: ['#452418', '#e2a25e', 'arc'] },
        { title: 'Velvet Static', artist: 'Iiro Koski', year: 2024, tracks: 7, time: '31 min', art: ['#2a1233', '#e6a2c0', 'dots'] },
        { title: 'Glasshouse', artist: 'Amara Osei', year: 2023, tracks: 13, time: '58 min', art: ['#152822', '#efdcb8', 'grid'] },
        { title: 'Midnight Transit', artist: 'Kaito Mori', year: 2022, tracks: 9, time: '40 min', art: ['#101122', '#9fb4ff', 'wave'] },
        { title: 'Fever Maps', artist: 'Inés Duarte', year: 2019, tracks: 11, time: '46 min', art: ['#33101a', '#f2b394', 'rings'] },
        { title: 'Slow Orbit', artist: 'Ardent Field', year: 2024, tracks: 6, time: '29 min', art: ['#141a1f', '#d4e6ec', 'arc'] },
        { title: 'Echoes in Ochre', artist: 'Sana Qureshi', year: 2021, tracks: 10, time: '43 min', art: ['#33230f', '#f0d8a4', 'dots'] },
        { title: 'Neon Monsoon', artist: 'Ravi Chatterjee', year: 2023, tracks: 12, time: '52 min', art: ['#0d2230', '#d7f4f0', 'bloom'] },
        { title: 'Quiet Machinery', artist: 'Elise Verhoeven', year: 2020, tracks: 8, time: '35 min', art: ['#1c1c1c', '#e8e8e8', 'grid'] },
        { title: 'Salt & Signal', artist: 'Owen Bracken', year: 2022, tracks: 9, time: '41 min', art: ['#17252e', '#f2ecdf', 'wave'] },
        { title: 'Golden Hour Service', artist: 'The Ferrymen', year: 2018, tracks: 14, time: '61 min', art: ['#38200c', '#ffedc4', 'arc'] },
        { title: 'Low Tide Lullabies', artist: 'Wren Halloway', year: 2024, tracks: 7, time: '33 min', art: ['#181f2e', '#dfe7f0', 'rings'] },
        { title: 'Dust & Reverie', artist: 'Bilal Haddad', year: 2021, tracks: 10, time: '45 min', art: ['#2a2014', '#eadbbc', 'dots'] },
        { title: 'Signal Fires', artist: 'Petra Lund', year: 2023, tracks: 11, time: '49 min', art: ['#25131a', '#ffd2a0', 'bloom'] },
    ],
    // Ordered history, newest first — the listening ribbon reads from this
    history: [
        { album: 3, track: 'Harbour Lights', at: 'now' },
        { album: 2, track: 'Slow Static', at: '12 min ago' },
        { album: 8, track: 'Midnight Bus Home', at: '40 min ago' },
        { album: 4, track: 'Copper Sky', at: '1 h ago' },
        { album: 0, track: 'Vesper', at: 'yesterday' },
        { album: 14, track: 'Last Ferry', at: 'yesterday' },
        { album: 10, track: 'Ochre', at: '2 days ago' },
    ],
    queue: [
        { title: 'Harbour Lights', artist: 'Marisol Vega', time: '4:12', album: 3, playing: true },
        { title: 'Saltwater', artist: 'Marisol Vega', time: '3:41', album: 3 },
        { title: 'Low Tide', artist: 'Marisol Vega', time: '5:08', album: 3 },
        { title: 'Between Tides', artist: 'Marisol Vega', time: '4:57', album: 3 },
        { title: 'Quiet Machinery', artist: 'Elise Verhoeven', time: '3:22', album: 12 },
        { title: 'Nocturne 4', artist: 'Elise Verhoeven', time: '4:03', album: 12 },
    ],
    loved: [
        { title: 'Harbour Lights', artist: 'Marisol Vega', album: 'Between Tides', time: '4:12', albumIdx: 3 },
        { title: 'Slow Static', artist: 'Halcyon Drift', album: 'Static Bloom', time: '3:48', albumIdx: 2 },
        { title: 'Copper Sky', artist: 'The Lantern Society', album: 'Copper Sky', time: '5:02', albumIdx: 4 },
        { title: 'Night Bus Home', artist: 'Kaito Mori', album: 'Midnight Transit', time: '4:31', albumIdx: 7 },
        { title: 'Ochre', artist: 'Sana Qureshi', album: 'Echoes in Ochre', time: '3:19', albumIdx: 10 },
    ],
    nowPlaying: { title: 'Harbour Lights', artist: 'Marisol Vega', album: 'Between Tides', albumIdx: 3, time: '4:12', elapsed: '2:36', progress: 0.62 },
};

// Flat cover composition: one solid field + one geometric motif in the ink colour.
// Returns cssText for an element whose background *is* the cover.
window.__dpArt = function (art /*, size */) {
    const [base, ink, motif] = art;
    const a = (alpha) => ink + alpha;
    const layers = {
        rings:
            `radial-gradient(circle at 50% 46%, transparent 0 21%, ${a('e6')} 21% 22.4%, transparent 23% 35%, ${a('99')} 35% 35.8%, transparent 36%)`,
        grid:
            `repeating-linear-gradient(0deg, ${a('22')} 0 1px, transparent 1px 12%), repeating-linear-gradient(90deg, ${a('22')} 0 1px, transparent 1px 12%)`,
        wave:
            `radial-gradient(140% 66% at 50% 108%, ${a('e0')} 0 26%, ${a('66')} 26.6% 34%, transparent 34.6%)`,
        arc:
            `radial-gradient(circle at 76% 24%, ${a('d9')} 0 30%, transparent 30.8%)`,
        dots:
            `radial-gradient(${a('cc')} 1.4px, transparent 1.8px)`,
        bloom:
            `radial-gradient(circle at 66% 32%, ${a('e6')} 0 9%, ${a('88')} 9.6% 19%, transparent 19.6%)`,
    };
    const extra = motif === 'dots' ? 'background-size:auto,auto,20px 20px;' : '';
    return `background-color:${base};background-image:${layers[motif] || 'none'};${extra}background-repeat:no-repeat;`;
};
