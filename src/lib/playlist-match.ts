/**
 * Matching helpers for `.m3u` playlists. Playlist files are written by other apps, so
 * their entries differ from the library paths stored by the Rust indexer in case,
 * separators and relative segments.
 */

/** Normalized key: forward slashes, collapsed `.`/`..`, NFC, lowercased. */
export function pathKey(path: string): string {
    const parts: string[] = [];
    for (const segment of path.replace(/\\/g, '/').normalize('NFC').split('/')) {
        if (!segment || segment === '.') continue;
        if (segment === '..' && parts.length > 0 && parts[parts.length - 1] !== '..') {
            parts.pop();
        } else {
            parts.push(segment);
        }
    }
    return parts.join('/').toLowerCase();
}

/** Resolves playlist entries to library tracks, keeping playlist order and duplicates. */
export function playlistTracks<T extends { path: string }>(entries: string[], tracks: T[]): T[] {
    const byKey = new Map<string, T>();
    for (const track of tracks) byKey.set(pathKey(track.path), track);
    const result: T[] = [];
    for (const entry of entries) {
        const track = byKey.get(pathKey(entry));
        if (track) result.push(track);
    }
    return result;
}
