import fetch from 'node-fetch';
import { StringUtils } from '../../utils/string-utils';

interface FetchLikeResponse {
    ok: boolean;
    json(): Promise<unknown>;
}

const typedFetch = fetch as unknown as (url: string, init: { method: string; timeout: number }) => Promise<FetchLikeResponse>;

interface DeezerAlbumItem {
    title?: string;
    artist?: { name?: string };
    cover_xl?: string;
    cover_big?: string;
    cover_medium?: string;
}

interface DeezerArtistItem {
    id?: number;
    name?: string;
    link?: string;
    nb_fan?: number;
    nb_album?: number;
    picture_xl?: string;
    picture_big?: string;
    picture_medium?: string;
}

export interface DeezerSimilarArtist {
    name: string;
    url: string;
    imageUrl: string;
}

export interface DeezerArtistProfile {
    name: string;
    url: string;
    imageUrl: string;
    fanCount: number;
    albumCount: number;
    similarArtists: DeezerSimilarArtist[];
}

const DEEZER_TIMEOUT_MS = 4000;

async function fetchDeezerResultsAsync<T>(endpoint: 'album' | 'artist', query: string, limit: number): Promise<T[]> {
    if (StringUtils.isNullOrWhiteSpace(query)) {
        return [];
    }

    const url = `https://api.deezer.com/search/${endpoint}?q=${encodeURIComponent(query.trim())}&limit=${limit}`;
    const response: FetchLikeResponse = await typedFetch(url, { method: 'GET', timeout: DEEZER_TIMEOUT_MS });
    if (!response.ok) {
        return [];
    }

    const json = (await response.json()) as { data?: unknown };
    return Array.isArray(json?.data) ? (json.data as T[]) : [];
}

function pickNonEmptyUrls(candidates: Array<string | undefined>): string[] {
    return candidates.filter(
        (u): u is string => u !== undefined && !StringUtils.isNullOrWhiteSpace(u) && !u.includes('/artist//') && !u.includes('/cover//'),
    );
}

export async function searchDeezerAlbumCoverUrlsAsync(artist: string, album: string): Promise<string[]> {
    const results = await fetchDeezerResultsAsync<DeezerAlbumItem>('album', `${artist} ${album}`, 5);
    if (results.length === 0) {
        return [];
    }

    const normalizedAlbum = album.trim().toLowerCase();
    const normalizedArtist = artist.trim().toLowerCase();
    const match =
        results.find((r) => r.title?.trim().toLowerCase() === normalizedAlbum) ??
        results.find((r) => r.artist?.name?.trim().toLowerCase() === normalizedArtist) ??
        results[0];

    return pickNonEmptyUrls([match.cover_big, match.cover_xl, match.cover_medium]);
}

export async function searchDeezerArtistImageUrlsAsync(artistName: string): Promise<string[]> {
    const results = await fetchDeezerResultsAsync<DeezerArtistItem>('artist', artistName, 5);
    if (results.length === 0) {
        return [];
    }

    const normalizedArtist = artistName.trim().toLowerCase();
    const match = results.find((r) => r.name?.trim().toLowerCase() === normalizedArtist) ?? results[0];

    return pickNonEmptyUrls([match.picture_xl, match.picture_big, match.picture_medium]);
}

export async function searchDeezerArtistProfileAsync(artistName: string, relatedLimit: number = 6): Promise<DeezerArtistProfile | undefined> {
    const results = await fetchDeezerResultsAsync<DeezerArtistItem>('artist', artistName, 5);
    if (results.length === 0) {
        return undefined;
    }

    const normalizedArtist = artistName.trim().toLowerCase();
    const match = results.find((r) => r.name?.trim().toLowerCase() === normalizedArtist) ?? results[0];
    const imageUrl = pickNonEmptyUrls([match.picture_xl, match.picture_big, match.picture_medium])[0] ?? '';

    let similarArtists: DeezerSimilarArtist[] = [];
    if (match.id != undefined) {
        try {
            const url = `https://api.deezer.com/artist/${match.id}/related?limit=${relatedLimit}`;
            const response: FetchLikeResponse = await typedFetch(url, { method: 'GET', timeout: DEEZER_TIMEOUT_MS });
            if (response.ok) {
                const json = (await response.json()) as { data?: unknown };
                if (Array.isArray(json?.data)) {
                    similarArtists = (json.data as DeezerArtistItem[])
                        .filter((item) => !StringUtils.isNullOrWhiteSpace(item.name))
                        .map((item) => ({
                            name: item.name!.trim(),
                            url: item.link ?? '',
                            imageUrl: pickNonEmptyUrls([item.picture_medium, item.picture_big, item.picture_xl])[0] ?? '',
                        }));
                }
            }
        } catch {
            similarArtists = [];
        }
    }

    return {
        name: match.name?.trim() || artistName.trim(),
        url: match.link ?? '',
        imageUrl,
        fanCount: match.nb_fan ?? 0,
        albumCount: match.nb_album ?? 0,
        similarArtists,
    };
}
