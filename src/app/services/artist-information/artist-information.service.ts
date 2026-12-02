import { Injectable } from '@angular/core';
import { DeezerArtistProfile, searchDeezerArtistProfileAsync } from '../../common/api/deezer/deezer-image-search';
import { LastfmApi } from '../../common/api/lastfm/lastfm.api';
import { LastfmArtist } from '../../common/api/lastfm/lastfm-artist';
import { fetchWikipediaArtistBiographyAsync } from '../../common/api/wikipedia/wikipedia-artist-biography';
import { Logger } from '../../common/logger';
import { StringUtils } from '../../common/utils/string-utils';
import { TrackModel } from '../track/track-model';
import { TranslatorServiceBase } from '../translator/translator.service.base';
import { ArtistInformation } from './artist-information';
import { ArtistInformationFactory } from './artist-information-factory';
import { ArtistInformationServiceBase } from './artist-information.service.base';
import { OnlineArtistImageGetter } from './online-artist-image-getter';

interface CachedArtistEntry {
    name: string;
    url: string;
    imageUrl: string;
    biography: string;
    similarArtists: Array<{ name: string; url: string; imageUrl: string }>;
    expiresAt: number;
}

const CACHE_STORAGE_KEY = 'dopamine.artistInfoCache.v1';
const CACHE_TTL_MS = 14 * 24 * 60 * 60 * 1000;
const CACHE_MAX_ENTRIES = 150;

@Injectable()
export class ArtistInformationService implements ArtistInformationServiceBase {
    public constructor(
        private translatorService: TranslatorServiceBase,
        private artistInformationFactory: ArtistInformationFactory,
        private onlineArtistImageGetter: OnlineArtistImageGetter,
        private lastfmApi: LastfmApi,
        private logger: Logger,
    ) {}

    private cachedArtistInformation: ArtistInformation = ArtistInformation.empty();

    public getQuickArtistInformation(track: TrackModel | undefined): ArtistInformation {
        if (track == undefined) {
            return ArtistInformation.empty();
        }

        return this.artistInformationFactory.create(track.rawFirstArtist, '', '', '');
    }

    public async getArtistInformationAsync(track: TrackModel | undefined): Promise<ArtistInformation> {
        let artistInformation: ArtistInformation = ArtistInformation.empty();

        if (track == undefined || StringUtils.isNullOrWhiteSpace(track.rawFirstArtist)) {
            return artistInformation;
        }

        if (this.cachedArtistInformation != ArtistInformation.empty() && this.cachedArtistInformation.name === track.rawFirstArtist) {
            return this.cachedArtistInformation;
        }

        const languageCode = this.translatorService.get('language-code');
        const cacheKey = `${track.rawFirstArtist.trim().toLowerCase()}\0${(languageCode || 'en').toLowerCase()}`;
        const persisted = this.readFromPersistentCache(cacheKey);
        if (persisted != undefined) {
            this.cachedArtistInformation = persisted;
            return persisted;
        }

        // Run Last.fm, Deezer profile/related, and Wikipedia in parallel so cold loads stay fast
        const [lastfmArtist, deezerProfile, wikipediaBiography] = await Promise.all([
            this.fetchLastfmArtistAsync(track.rawFirstArtist, languageCode),
            searchDeezerArtistProfileAsync(track.rawFirstArtist).catch(() => undefined),
            fetchWikipediaArtistBiographyAsync(track.rawFirstArtist, languageCode).catch(() => undefined),
        ]);

        if (lastfmArtist == undefined && deezerProfile == undefined && wikipediaBiography == undefined) {
            return artistInformation;
        }

        const artistName: string = !StringUtils.isNullOrWhiteSpace(lastfmArtist?.name) ? lastfmArtist!.name : track.rawFirstArtist;
        let artistUrl: string = lastfmArtist?.url ?? '';
        let artistImageUrl: string = '';

        try {
            if (!StringUtils.isNullOrWhiteSpace(lastfmArtist?.musicBrainzId)) {
                artistImageUrl = (await this.onlineArtistImageGetter.getResizedArtistImageAsync(lastfmArtist!.musicBrainzId, 300)) ?? '';
            }
        } catch (e: unknown) {
            this.logger.error(e, 'Could not get artistImageUrl', 'ArtistInformationService', 'getArtistInformationAsync');
        }

        if (StringUtils.isNullOrWhiteSpace(artistImageUrl)) {
            if (!StringUtils.isNullOrWhiteSpace(deezerProfile?.imageUrl)) {
                artistImageUrl = deezerProfile!.imageUrl;
            } else {
                try {
                    artistImageUrl = (await this.onlineArtistImageGetter.getResizedArtistImageByNameAsync(track.rawFirstArtist, 300)) ?? '';
                } catch (e: unknown) {
                    this.logger.warn(
                        `Could not get fallback artistImageUrl for '${track.rawFirstArtist}': ${String(e)}`,
                        'ArtistInformationService',
                        'getArtistInformationAsync',
                    );
                }
            }
        }

        let biography: string = '';

        if (lastfmArtist?.biography != undefined && !StringUtils.isNullOrWhiteSpace(lastfmArtist.biography.content)) {
            biography = this.removeUrlAndConvertLineBreaks(lastfmArtist.biography.content);
        } else if (wikipediaBiography != undefined) {
            biography = this.removeUrlAndConvertLineBreaks(wikipediaBiography.biography);
            if (StringUtils.isNullOrWhiteSpace(artistUrl)) {
                artistUrl = wikipediaBiography.url;
            }
        } else if (deezerProfile != undefined && (deezerProfile.fanCount > 0 || deezerProfile.albumCount > 0)) {
            const parts: string[] = [];
            if (deezerProfile.albumCount > 0) {
                parts.push(`${deezerProfile.albumCount.toLocaleString()} albums`);
            }
            if (deezerProfile.fanCount > 0) {
                parts.push(`${deezerProfile.fanCount.toLocaleString()} fans on Deezer`);
            }
            biography = parts.join(' · ');
        }

        if (StringUtils.isNullOrWhiteSpace(artistUrl) && !StringUtils.isNullOrWhiteSpace(deezerProfile?.url)) {
            artistUrl = deezerProfile!.url;
        }

        artistInformation = this.artistInformationFactory.create(artistName, artistUrl, artistImageUrl, biography);

        // Similar artists: Last.fm first, then Deezer related artists fallback
        if (lastfmArtist?.similarArtists != undefined && lastfmArtist.similarArtists.length > 0) {
            for (const similarArtist of lastfmArtist.similarArtists) {
                try {
                    const similarLastfm: LastfmArtist = await this.lastfmApi.getArtistInfoAsync(similarArtist.name, true, 'EN');
                    let similarArtistImageUrl: string = '';
                    try {
                        similarArtistImageUrl = (await this.onlineArtistImageGetter.getArtistImageAsync(similarLastfm.musicBrainzId)) ?? '';
                    } catch {
                        similarArtistImageUrl = '';
                    }

                    if (StringUtils.isNullOrWhiteSpace(similarArtistImageUrl)) {
                        try {
                            similarArtistImageUrl = (await this.onlineArtistImageGetter.getArtistImageByNameAsync(similarLastfm.name)) ?? '';
                        } catch {
                            similarArtistImageUrl = '';
                        }
                    }

                    artistInformation.addSimilarArtist(similarLastfm.name, similarLastfm.url, similarArtistImageUrl);
                } catch (e: unknown) {
                    this.logger.error(
                        e,
                        `Could not get info for similar artist '${similarArtist.name}'`,
                        'ArtistInformationService',
                        'getArtistInformationAsync',
                    );
                }
            }
        } else if (deezerProfile != undefined && deezerProfile.similarArtists.length > 0) {
            this.addDeezerSimilarArtists(artistInformation, deezerProfile);
        }

        this.cachedArtistInformation = artistInformation;
        this.writeToPersistentCache(cacheKey, artistInformation);

        return artistInformation;
    }

    private async fetchLastfmArtistAsync(artistName: string, languageCode: string): Promise<LastfmArtist | undefined> {
        try {
            let lastfmArtist = await this.lastfmApi.getArtistInfoAsync(artistName, true, languageCode);

            if (
                lastfmArtist != undefined &&
                !StringUtils.isNullOrWhiteSpace(lastfmArtist.name) &&
                (lastfmArtist.biography == undefined || StringUtils.isNullOrWhiteSpace(lastfmArtist.biography.content))
            ) {
                // Only retry EN if Last.fm actually responded with an artist (avoids a second 403)
                lastfmArtist = await this.lastfmApi.getArtistInfoAsync(artistName, true, 'EN');
            }

            return lastfmArtist;
        } catch (e: unknown) {
            this.logger.error(e, 'Could not get lastfmArtist', 'ArtistInformationService', 'getArtistInformationAsync');
            return undefined;
        }
    }

    private addDeezerSimilarArtists(artistInformation: ArtistInformation, deezerProfile: DeezerArtistProfile): void {
        for (const similar of deezerProfile.similarArtists) {
            artistInformation.addSimilarArtist(similar.name, similar.url, similar.imageUrl);
        }
    }

    private readFromPersistentCache(cacheKey: string): ArtistInformation | undefined {
        const cache = this.loadCacheMap();
        const entry = cache[cacheKey];
        if (entry == undefined) {
            return undefined;
        }

        if (Date.now() >= entry.expiresAt) {
            delete cache[cacheKey];
            this.saveCacheMap(cache);
            return undefined;
        }

        const info = this.artistInformationFactory.create(entry.name, entry.url, entry.imageUrl, entry.biography);
        for (const similar of entry.similarArtists) {
            info.addSimilarArtist(similar.name, similar.url, similar.imageUrl);
        }
        return info;
    }

    private writeToPersistentCache(cacheKey: string, info: ArtistInformation): void {
        if (info == undefined || (StringUtils.isNullOrWhiteSpace(info.imageUrl) && !info.hasBiography && !info.hasSimilarArtists)) {
            return;
        }

        // Skip persisting huge inline data URIs to stay well under localStorage's 5 MB quota
        const cacheableImageUrl = info.imageUrl.startsWith('data:') ? '' : info.imageUrl;
        const cache = this.loadCacheMap();
        delete cache[cacheKey];
        cache[cacheKey] = {
            name: info.name,
            url: info.url,
            imageUrl: cacheableImageUrl,
            biography: info.biography,
            similarArtists: info.similarArtists.map((s) => ({ name: s.name, url: s.url, imageUrl: s.imageUrl })),
            expiresAt: Date.now() + CACHE_TTL_MS,
        };

        const keys = Object.keys(cache);
        while (keys.length > CACHE_MAX_ENTRIES) {
            const oldest = keys.shift();
            if (oldest != undefined) {
                delete cache[oldest];
            }
        }

        this.saveCacheMap(cache);
    }

    private loadCacheMap(): Record<string, CachedArtistEntry> {
        try {
            if (typeof localStorage === 'undefined') {
                return {};
            }
            const raw = localStorage.getItem(CACHE_STORAGE_KEY);
            return raw ? (JSON.parse(raw) as Record<string, CachedArtistEntry>) : {};
        } catch {
            return {};
        }
    }

    private saveCacheMap(cache: Record<string, CachedArtistEntry>): void {
        try {
            if (typeof localStorage !== 'undefined') {
                localStorage.setItem(CACHE_STORAGE_KEY, JSON.stringify(cache));
            }
        } catch {
            // Ignore quota/storage errors
        }
    }

    private removeUrlAndConvertLineBreaks(biography: string): string {
        // Removes the URL from the Biography content and converts line breaks to html breaks
        return biography
            .replace(/(<a.*$)/, '')
            .replace(/\n/g, '<br/>')
            .trim();
    }
}
