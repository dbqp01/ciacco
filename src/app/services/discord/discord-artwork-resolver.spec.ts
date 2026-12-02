import { IMock, It, Mock, Times } from 'typemoq';
import { searchDeezerAlbumCoverUrlsAsync } from '../../common/api/deezer/deezer-image-search';
import { LastfmAlbum } from '../../common/api/lastfm/lastfm-album';
import { LastfmApi } from '../../common/api/lastfm/lastfm.api';
import { DateTime } from '../../common/date-time';
import { DateProxy } from '../../common/io/date-proxy';
import { Logger } from '../../common/logger';
import { Track } from '../../data/entities/track';
import { TrackModel } from '../track/track-model';
import { TranslatorServiceBase } from '../translator/translator.service.base';
import { DiscordArtworkResolver } from './discord-artwork-resolver';

jest.mock('../../common/api/deezer/deezer-image-search', () => ({
    searchDeezerAlbumCoverUrlsAsync: jest.fn(),
}));

describe('DiscordArtworkResolver', () => {
    let lastfmApiMock: IMock<LastfmApi>;
    let dateProxyMock: IMock<DateProxy>;
    let loggerMock: IMock<Logger>;
    let dateTimeMock: IMock<DateTime>;
    let translatorServiceMock: IMock<TranslatorServiceBase>;
    let nowMillis: number;

    beforeEach(() => {
        lastfmApiMock = Mock.ofType<LastfmApi>();
        dateProxyMock = Mock.ofType<DateProxy>();
        loggerMock = Mock.ofType<Logger>();
        dateTimeMock = Mock.ofType<DateTime>();
        translatorServiceMock = Mock.ofType<TranslatorServiceBase>();

        nowMillis = 1_000_000;
        dateProxyMock.setup((x) => x.now()).returns(() => nowMillis);
        (searchDeezerAlbumCoverUrlsAsync as jest.Mock).mockReset();
        (searchDeezerAlbumCoverUrlsAsync as jest.Mock).mockResolvedValue([]);
    });

    afterEach(() => {
        jest.useRealTimers();
    });

    function createResolver(): DiscordArtworkResolver {
        return new DiscordArtworkResolver(lastfmApiMock.object, dateProxyMock.object, loggerMock.object);
    }

    function createTrackModel(artist: string, album: string, path: string = 'track-path'): TrackModel {
        const track: Track = new Track(path);
        track.artists = artist;
        track.albumTitle = album;

        return new TrackModel(track, dateTimeMock.object, translatorServiceMock.object, '');
    }

    function createLastfmAlbum(urls: Partial<Record<'mega' | 'extralarge' | 'large' | 'medium' | 'small', string>>): LastfmAlbum {
        const album: LastfmAlbum = new LastfmAlbum();
        album.imageMega = urls.mega ?? '';
        album.imageExtraLarge = urls.extralarge ?? '';
        album.imageLarge = urls.large ?? '';
        album.imageMedium = urls.medium ?? '';
        album.imageSmall = urls.small ?? '';

        return album;
    }

    it('should resolve largest valid artwork URL and return cached hit on subsequent calls', async () => {
        const resolver: DiscordArtworkResolver = createResolver();
        const track: TrackModel = createTrackModel('Artist A', 'Album A');
        const expectedUrl: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/validcover.png';

        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync('Artist A', 'Album A', false, 'EN'))
            .returns(() =>
                Promise.resolve(
                    createLastfmAlbum({
                        large: expectedUrl,
                        small: 'https://lastfm.freetls.fastly.net/i/u/34s/smallcover.png',
                    }),
                ),
            );

        expect(resolver.lookupCache(track)).toEqual({ hit: false, url: undefined });

        const firstResult: string | undefined = await resolver.resolveArtworkUrlAsync(track);
        const secondResult: string | undefined = await resolver.resolveArtworkUrlAsync(createTrackModel('  artist a ', ' ALBUM A '));

        expect(firstResult).toBe(expectedUrl);
        expect(secondResult).toBe(expectedUrl);
        expect(resolver.lookupCache(track)).toEqual({ hit: true, url: expectedUrl });
        lastfmApiMock.verify((x) => x.getAlbumInfoAsync('Artist A', 'Album A', false, 'EN'), Times.once());
    });

    it('should cache negative misses for 30 minutes and prevent re-fetching during TTL', async () => {
        const resolver: DiscordArtworkResolver = createResolver();
        const track: TrackModel = createTrackModel('Artist B', 'Album B');
        const upgradedUrl: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/foundlater.png';

        let callCount: number = 0;
        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync('Artist B', 'Album B', false, 'EN'))
            .returns(() => {
                callCount++;
                return Promise.resolve(callCount === 1 ? createLastfmAlbum({}) : createLastfmAlbum({ extralarge: upgradedUrl }));
            });

        const firstResult: string | undefined = await resolver.resolveArtworkUrlAsync(track);
        expect(firstResult).toBeUndefined();
        expect(callCount).toBe(1);
        expect(resolver.lookupCache(track)).toEqual({ hit: true, url: undefined });

        nowMillis += 29 * 60 * 1000;
        const cachedMissResult: string | undefined = await resolver.resolveArtworkUrlAsync(track);
        expect(cachedMissResult).toBeUndefined();
        expect(callCount).toBe(1);

        nowMillis += 2 * 60 * 1000;
        const refreshedResult: string | undefined = await resolver.resolveArtworkUrlAsync(track);
        expect(refreshedResult).toBe(upgradedUrl);
        expect(callCount).toBe(2);
        lastfmApiMock.verify((x) => x.getAlbumInfoAsync('Artist B', 'Album B', false, 'EN'), Times.exactly(2));
    });

    it('should cache transient errors for a short 60 second TTL and retry afterwards', async () => {
        const resolver: DiscordArtworkResolver = createResolver();
        const track: TrackModel = createTrackModel('Artist C', 'Album C');
        const recoveredUrl: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/recovered.png';

        let callCount: number = 0;
        let shouldThrow: boolean = true;
        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync('Artist C', 'Album C', false, 'EN'))
            .returns(() => {
                callCount++;
                if (shouldThrow) {
                    return Promise.reject(new Error('Network failure'));
                }
                return Promise.resolve(createLastfmAlbum({ mega: recoveredUrl }));
            });

        expect(await resolver.resolveArtworkUrlAsync(track)).toBeUndefined();
        expect(callCount).toBe(1);
        expect(resolver.lookupCache(track)).toEqual({ hit: true, url: undefined });

        nowMillis += 30 * 1000;
        expect(await resolver.resolveArtworkUrlAsync(track)).toBeUndefined();
        expect(callCount).toBe(1);

        shouldThrow = false;
        nowMillis += 31 * 1000;
        expect(await resolver.resolveArtworkUrlAsync(track)).toBe(recoveredUrl);
        expect(callCount).toBe(2);
        lastfmApiMock.verify((x) => x.getAlbumInfoAsync('Artist C', 'Album C', false, 'EN'), Times.exactly(2));
    });

    it('should evict least-recently-used entry when cache exceeds 200 entries', async () => {
        const resolver: DiscordArtworkResolver = createResolver();

        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync(It.isAnyString(), It.isAnyString(), false, 'EN'))
            .returns((artist: string, album: string) =>
                Promise.resolve(
                    createLastfmAlbum({
                        mega: `https://lastfm.freetls.fastly.net/i/u/300x300/${artist}_${album}.png`,
                    }),
                ),
            );

        for (let i = 0; i < 200; i++) {
            await resolver.resolveArtworkUrlAsync(createTrackModel(`Artist${i}`, `Album${i}`));
        }

        // Touch entry 0 so entry 1 becomes least recently used
        const entry0Track: TrackModel = createTrackModel('Artist0', 'Album0');
        expect(resolver.lookupCache(entry0Track).hit).toBe(true);

        // Insert 201st entry -> evicts entry 1
        await resolver.resolveArtworkUrlAsync(createTrackModel('Artist200', 'Album200'));

        expect(resolver.lookupCache(entry0Track).hit).toBe(true);
        expect(resolver.lookupCache(createTrackModel('Artist1', 'Album1'))).toEqual({ hit: false, url: undefined });
        expect(resolver.lookupCache(createTrackModel('Artist200', 'Album200')).hit).toBe(true);
    });

    it('should deduplicate concurrent in-flight requests for the same artist and album', async () => {
        const resolver: DiscordArtworkResolver = createResolver();
        const track1: TrackModel = createTrackModel('Artist D', 'Album D', 'path-1');
        const track2: TrackModel = createTrackModel('artist d', 'album d', 'path-2');
        const expectedUrl: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/dedup.png';

        let resolveRequest!: (album: LastfmAlbum) => void;
        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync('Artist D', 'Album D', false, 'EN'))
            .returns(
                () =>
                    new Promise<LastfmAlbum>((resolve) => {
                        resolveRequest = resolve;
                    }),
            );

        const promise1: Promise<string | undefined> = resolver.resolveArtworkUrlAsync(track1);
        const promise2: Promise<string | undefined> = resolver.resolveArtworkUrlAsync(track2);

        await Promise.resolve();
        resolveRequest(createLastfmAlbum({ large: expectedUrl }));

        const [result1, result2] = await Promise.all([promise1, promise2]);

        expect(result1).toBe(expectedUrl);
        expect(result2).toBe(expectedUrl);
        lastfmApiMock.verify((x) => x.getAlbumInfoAsync(It.isAnyString(), It.isAnyString(), false, 'EN'), Times.once());
    });

    it('should skip Last.fm API when track is undefined or missing rawFirstArtist or rawAlbumTitle', async () => {
        const resolver: DiscordArtworkResolver = createResolver();

        expect(await resolver.resolveArtworkUrlAsync(undefined)).toBeUndefined();
        expect(await resolver.resolveArtworkUrlAsync(createTrackModel('', 'Album'))).toBeUndefined();
        expect(await resolver.resolveArtworkUrlAsync(createTrackModel('Artist', '   '))).toBeUndefined();
        expect(await resolver.resolveArtworkUrlAsync(createTrackModel(';;', 'Album'))).toBeUndefined();

        lastfmApiMock.verify((x) => x.getAlbumInfoAsync(It.isAnyString(), It.isAnyString(), It.isAny(), It.isAnyString()), Times.never());
    });

    it('should reject Last.fm placeholder hashes and fall back to smaller valid sizes', async () => {
        const resolver: DiscordArtworkResolver = createResolver();
        const track: TrackModel = createTrackModel('Artist E', 'Album E');
        const fallbackUrl: string = 'https://lastfm.freetls.fastly.net/i/u/174s/realcover.png';

        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync('Artist E', 'Album E', false, 'EN'))
            .returns(() =>
                Promise.resolve(
                    createLastfmAlbum({
                        mega: 'https://lastfm.freetls.fastly.net/i/u/300x300/2a96cbd8b46e442fc41c2b86b821562f.png',
                        extralarge: 'http://lastfm.freetls.fastly.net/i/u/300x300/insecure.png',
                        large: fallbackUrl,
                    }),
                ),
            );

        expect(await resolver.resolveArtworkUrlAsync(track)).toBe(fallbackUrl);

        const placeholderOnlyTrack: TrackModel = createTrackModel('Artist F', 'Album F');
        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync('Artist F', 'Album F', false, 'EN'))
            .returns(() =>
                Promise.resolve(
                    createLastfmAlbum({
                        mega: 'https://lastfm.freetls.fastly.net/i/u/300x300/2a96cbd8b46e442fc41c2b86b821562f.png',
                    }),
                ),
            );

        expect(await resolver.resolveArtworkUrlAsync(placeholderOnlyTrack)).toBeUndefined();
        expect(resolver.lookupCache(placeholderOnlyTrack)).toEqual({ hit: true, url: undefined });
    });

    it('should time out hung Last.fm requests after 4000ms', async () => {
        jest.useFakeTimers();
        const resolver: DiscordArtworkResolver = createResolver();
        const track: TrackModel = createTrackModel('Artist G', 'Album G');

        lastfmApiMock
            .setup((x) => x.getAlbumInfoAsync('Artist G', 'Album G', false, 'EN'))
            .returns(() => new Promise<LastfmAlbum>(() => {}));

        const resolutionPromise: Promise<string | undefined> = resolver.resolveArtworkUrlAsync(track);

        jest.advanceTimersByTime(4000);
        const result: string | undefined = await resolutionPromise;

        expect(result).toBeUndefined();
        expect(resolver.lookupCache(track)).toEqual({ hit: true, url: undefined });
    });

    it('should fall back to Deezer when Last.fm returns no cover or throws', async () => {
        const resolver: DiscordArtworkResolver = createResolver();
        const track: TrackModel = createTrackModel("D'huizar", 'TROPIEZOTERAPIA (Deluxe)');
        const deezerUrl: string = 'https://cdn-images.dzcdn.net/images/cover/cbeeef7b06249a5a3df052442bf77872/500x500-000000-80-0-0.jpg';

        lastfmApiMock.setup((x) => x.getAlbumInfoAsync("D'huizar", 'TROPIEZOTERAPIA (Deluxe)', false, 'EN')).throws(new Error('Last.fm down'));
        (searchDeezerAlbumCoverUrlsAsync as jest.Mock).mockResolvedValue([
            'https://untrusted.example.com/bad.jpg',
            deezerUrl,
        ]);

        const result: string | undefined = await resolver.resolveArtworkUrlAsync(track);

        expect(result).toBe(deezerUrl);
        expect(searchDeezerAlbumCoverUrlsAsync).toHaveBeenCalledWith("D'huizar", 'TROPIEZOTERAPIA (Deluxe)');
        expect(resolver.lookupCache(track)).toEqual({ hit: true, url: deezerUrl });
    });
});
