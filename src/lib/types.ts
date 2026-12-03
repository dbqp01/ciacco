export type LoopMode = 'none' | 'all' | 'one';

export type LyricsSource = 'embedded' | 'lrc' | 'lrclib' | 'none';

export type NavSection =
    | 'home'
    | 'highlights'
    | 'albums'
    | 'artists'
    | 'tracks'
    | 'genres'
    | 'folders'
    | 'playlists'
    | 'now-playing'
    | 'settings';

export type NowPlayingTab = 'cover' | 'lyrics' | 'artist' | 'visualizer';

export type NowPlayingBackdropMode = 'blurred' | 'gradient' | 'solid';

export type CoverStyle = 'rounded' | 'square';

export type SleepTimerMode = 'off' | '15' | '30' | '45' | '60' | 'track';

export interface EqSettings {
    enabled: boolean;
    preset: string;
    bands: number[]; // 10 bands, -12..12 dB
}

export interface Track {
    id: number;
    path: string;
    fileName: string;
    title: string;
    artists: string[];
    albumTitle: string;
    albumArtists: string[];
    albumKey: string;
    genres: string[];
    trackNumber: number;
    trackCount: number;
    discNumber: number;
    discCount: number;
    durationMs: number;
    year: number;
    bitRate: number;
    sampleRate: number;
    fileSize: number;
    mimeType: string;
    rating: number;
    love: number;
    playCount: number;
    skipCount: number;
    dateAdded: number;
    dateLastPlayed: number;
    hasLyrics: boolean;
    artworkId: string | null;
    replayGainTrackGain: number | null;
    replayGainTrackPeak: number | null;
    replayGainAlbumGain: number | null;
    replayGainAlbumPeak: number | null;
}

export interface Album {
    albumKey: string;
    title: string;
    albumArtists: string[];
    artists: string[];
    year: number;
    genres: string[];
    trackCount: number;
    durationMs: number;
    dateAdded: number;
    artworkId: string | null;
}

export interface Artist {
    name: string;
    albumCount: number;
    trackCount: number;
    artworkId: string | null;
}

export interface Genre {
    name: string;
    albumCount: number;
    trackCount: number;
}

export interface Folder {
    id: number;
    path: string;
    showInCollection: boolean;
}

export interface DirectoryEntry {
    name: string;
    path: string;
}

export interface DirectoryListing {
    currentPath: string;
    parentPath: string | null;
    entries: DirectoryEntry[];
    quickPaths: DirectoryEntry[];
}

export interface Playlist {
    name: string;
    path: string;
    folderName: string;
    trackCount: number;
    imagePath: string | null;
}

export interface CustomPlaylist {
    id: string;
    name: string;
    trackIds: number[];
    createdAt: number;
}

export interface PlaybackState {
    isPlaying: boolean;
    isPaused: boolean;
    currentTrack: Track | null;
    positionMs: number;
    durationMs: number;
    volume: number;
    isMuted: boolean;
    isShuffled: boolean;
    loopMode: LoopMode;
    queue: Track[];
    queueIndex: number | null;
}

export interface VisualizerData {
    bins: number[];
    rms: number;
}

export interface LyricsLine {
    timeMs: number;
    text: string;
}

export interface LyricsResult {
    source: LyricsSource;
    text: string;
    isSynced: boolean;
    lines: LyricsLine[];
    savedLrcPath: string | null;
}

export interface SimilarArtist {
    name: string;
    url: string;
    imageUrl: string;
}

export interface ArtistInfo {
    name: string;
    biography: string;
    url: string;
    imageUrl: string;
    similarArtists: SimilarArtist[];
}

export interface AppSettings {
    theme: 'dark' | 'light' | 'system';
    accentColor: string;
    followAlbumCoverColor: boolean;
    volume: number;
    enableDiscordRichPresence: boolean;
    downloadLyricsOnline: boolean;
    saveLyricsToLrc: boolean;
    downloadArtistInformation: boolean;
    showVisualizer: boolean;
    minimizeToTray: boolean;
    closeToTray: boolean;
    gaplessPlayback: boolean;
    replayGainMode: 'off' | 'track' | 'album';
    equalizer?: EqSettings;
    crossfadeSeconds?: number;
}
