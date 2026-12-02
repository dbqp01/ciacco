import { Injectable } from '@angular/core';
import { searchDeezerAlbumCoverUrlsAsync } from '../../common/api/deezer/deezer-image-search';
import { LastfmAlbum } from '../../common/api/lastfm/lastfm-album';
import { LastfmApi } from '../../common/api/lastfm/lastfm.api';
import { DateProxy } from '../../common/io/date-proxy';
import { Logger } from '../../common/logger';
import { StringUtils } from '../../common/utils/string-utils';
import { TrackModel } from '../track/track-model';
import { DiscordArtworkUrlSanitizer } from './discord-artwork-url-sanitizer';

interface ArtworkCacheEntry {
    url: string | undefined;
    expiresAt: number;
}

export interface ArtworkCacheLookupResult {
    hit: boolean;
    url: string | undefined;
}

@Injectable({ providedIn: 'root' })
export class DiscordArtworkResolver {
    private static readonly _maxEntries: number = 200;
    private static readonly _positiveTtlMillis: number = 6 * 60 * 60 * 1000;
    private static readonly _negativeTtlMillis: number = 30 * 60 * 1000;
    private static readonly _transientErrorTtlMillis: number = 60 * 1000;
    private static readonly _requestTimeoutMillis: number = 4000;

    private readonly _cache: Map<string, ArtworkCacheEntry> = new Map<string, ArtworkCacheEntry>();
    private readonly _inFlightRequests: Map<string, Promise<string | undefined>> = new Map<string, Promise<string | undefined>>();

    public constructor(
        private lastfmApi: LastfmApi,
        private dateProxy: DateProxy,
        private logger: Logger,
    ) {}

    public lookupCache(track: TrackModel | undefined): ArtworkCacheLookupResult {
        const key: string | undefined = this.createCacheKey(track);

        if (key == undefined) {
            return { hit: false, url: undefined };
        }

        const entry: ArtworkCacheEntry | undefined = this._cache.get(key);

        if (entry == undefined) {
            return { hit: false, url: undefined };
        }

        if (this.dateProxy.now() >= entry.expiresAt) {
            this._cache.delete(key);
            return { hit: false, url: undefined };
        }

        this._cache.delete(key);
        this._cache.set(key, entry);

        return { hit: true, url: entry.url };
    }

    public async resolveArtworkUrlAsync(track: TrackModel | undefined): Promise<string | undefined> {
        const key: string | undefined = this.createCacheKey(track);

        if (key == undefined) {
            return undefined;
        }

        const cached: ArtworkCacheLookupResult = this.lookupCache(track);

        if (cached.hit) {
            return cached.url;
        }

        const existingRequest: Promise<string | undefined> | undefined = this._inFlightRequests.get(key);

        if (existingRequest != undefined) {
            return existingRequest;
        }

        const artist: string = track!.rawFirstArtist.trim();
        const album: string = track!.rawAlbumTitle.trim();

        const requestPromise: Promise<string | undefined> = this.fetchAndCacheArtworkUrlAsync(key, artist, album).finally(() => {
            this._inFlightRequests.delete(key);
        });

        this._inFlightRequests.set(key, requestPromise);

        return requestPromise;
    }

    private createCacheKey(track: TrackModel | undefined): string | undefined {
        if (track == undefined) {
            return undefined;
        }

        const artist: string = track.rawFirstArtist;
        const album: string = track.rawAlbumTitle;

        if (StringUtils.isNullOrWhiteSpace(artist) || StringUtils.isNullOrWhiteSpace(album)) {
            return undefined;
        }

        return `${artist.trim().toLowerCase()}\0${album.trim().toLowerCase()}`;
    }

    private async fetchAndCacheArtworkUrlAsync(key: string, artist: string, album: string): Promise<string | undefined> {
        try {
            const { url: resolvedUrl, hadError } = await this.withTimeoutAsync(() => this.resolveFromSourcesAsync(artist, album));
            const ttlMillis: number =
                resolvedUrl != undefined
                    ? DiscordArtworkResolver._positiveTtlMillis
                    : hadError
                      ? DiscordArtworkResolver._transientErrorTtlMillis
                      : DiscordArtworkResolver._negativeTtlMillis;

            this.setCacheEntry(key, resolvedUrl, ttlMillis);

            return resolvedUrl;
        } catch (e: unknown) {
            this.logger.warn(
                `Could not resolve Discord artwork for artist='${artist}' and album='${album}': ${String(e)}`,
                'DiscordArtworkResolver',
                'fetchAndCacheArtworkUrlAsync',
            );

            this.setCacheEntry(key, undefined, DiscordArtworkResolver._transientErrorTtlMillis);

            return undefined;
        }
    }

    private async resolveFromSourcesAsync(artist: string, album: string): Promise<{ url: string | undefined; hadError: boolean }> {
        let hadError: boolean = false;

        try {
            const deezerCandidates: string[] = await searchDeezerAlbumCoverUrlsAsync(artist, album);
            const deezerUrl: string | undefined = this.pickFirstSanitizedUrl(deezerCandidates);

            if (deezerUrl != undefined) {
                return { url: deezerUrl, hadError: false };
            }
        } catch (e: unknown) {
            hadError = true;
            this.logger.warn(
                `Deezer Discord artwork lookup failed for artist='${artist}' and album='${album}': ${String(e)}`,
                'DiscordArtworkResolver',
                'resolveFromSourcesAsync',
            );
        }

        try {
            const lastfmAlbum: LastfmAlbum = await this.lastfmApi.getAlbumInfoAsync(artist, album, false, 'EN');
            const lastfmUrl: string | undefined = this.selectValidArtworkUrl(lastfmAlbum);

            if (lastfmUrl != undefined) {
                return { url: lastfmUrl, hadError: false };
            }
        } catch (e: unknown) {
            hadError = true;
            this.logger.warn(
                `Last.fm Discord artwork fallback failed for artist='${artist}' and album='${album}': ${String(e)}`,
                'DiscordArtworkResolver',
                'resolveFromSourcesAsync',
            );
        }

        return { url: undefined, hadError };
    }

    private async withTimeoutAsync<T>(operation: () => Promise<T>): Promise<T> {
        let timeoutHandle: ReturnType<typeof setTimeout> | undefined;

        const timeoutPromise: Promise<never> = new Promise<never>((_resolve, reject) => {
            timeoutHandle = setTimeout(() => {
                reject(new Error(`Timed out after ${DiscordArtworkResolver._requestTimeoutMillis}ms fetching Discord album artwork`));
            }, DiscordArtworkResolver._requestTimeoutMillis);

            if (
                typeof (timeoutHandle as unknown) === 'object' &&
                timeoutHandle !== null &&
                'unref' in (timeoutHandle as unknown as Record<string, unknown>)
            ) {
                const unrefFn: unknown = (timeoutHandle as unknown as { unref?: unknown }).unref;

                if (typeof unrefFn === 'function') {
                    (unrefFn as () => void).call(timeoutHandle);
                }
            }
        });

        try {
            return await Promise.race([operation(), timeoutPromise]);
        } finally {
            if (timeoutHandle != undefined) {
                clearTimeout(timeoutHandle);
            }
        }
    }

    private selectValidArtworkUrl(lastfmAlbum: LastfmAlbum | undefined): string | undefined {
        if (lastfmAlbum == undefined) {
            return undefined;
        }

        return this.pickFirstSanitizedUrl([
            lastfmAlbum.imageMega,
            lastfmAlbum.imageExtraLarge,
            lastfmAlbum.imageLarge,
            lastfmAlbum.imageMedium,
            lastfmAlbum.imageSmall,
        ]);
    }

    private pickFirstSanitizedUrl(candidates: Array<string | undefined>): string | undefined {
        for (const candidate of candidates) {
            const sanitized: string | undefined = DiscordArtworkUrlSanitizer.sanitize(candidate);

            if (sanitized != undefined) {
                return sanitized;
            }
        }

        return undefined;
    }

    private setCacheEntry(key: string, url: string | undefined, ttlMillis: number): void {
        if (this._cache.has(key)) {
            this._cache.delete(key);
        } else if (this._cache.size >= DiscordArtworkResolver._maxEntries) {
            const oldestKey: string | undefined = this._cache.keys().next().value as string | undefined;

            if (oldestKey != undefined) {
                this._cache.delete(oldestKey);
            }
        }

        this._cache.set(key, {
            url: url,
            expiresAt: this.dateProxy.now() + ttlMillis,
        });
    }
}
