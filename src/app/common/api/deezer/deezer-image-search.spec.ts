import fetch from 'node-fetch';
import { searchDeezerAlbumCoverUrlsAsync, searchDeezerArtistImageUrlsAsync } from './deezer-image-search';

jest.mock('node-fetch', () => jest.fn());

describe('deezer-image-search', () => {
    const fetchMock = fetch as unknown as jest.Mock;

    beforeEach(() => {
        fetchMock.mockReset();
    });

    it('should pick exact album title match and return ordered cover URLs', async () => {
        fetchMock.mockResolvedValue({
            ok: true,
            json: () =>
                Promise.resolve({
                    data: [
                        {
                            title: 'TROPIEZOTERAPIA',
                            artist: { name: "D'huizar" },
                            cover_big: 'https://cdn-images.dzcdn.net/images/cover/std/500x500.jpg',
                        },
                        {
                            title: 'TROPIEZOTERAPIA (DELUXE)',
                            artist: { name: "D'huizar" },
                            cover_big: 'https://cdn-images.dzcdn.net/images/cover/dlx/500x500.jpg',
                            cover_xl: 'https://cdn-images.dzcdn.net/images/cover/dlx/1000x1000.jpg',
                        },
                    ],
                }),
        });

        const urls: string[] = await searchDeezerAlbumCoverUrlsAsync("D'huizar", 'TROPIEZOTERAPIA (Deluxe)');

        expect(urls).toEqual([
            'https://cdn-images.dzcdn.net/images/cover/dlx/500x500.jpg',
            'https://cdn-images.dzcdn.net/images/cover/dlx/1000x1000.jpg',
        ]);
    });

    it('should filter empty-hash album URLs and return empty array on non-ok response', async () => {
        fetchMock.mockResolvedValueOnce({
            ok: true,
            json: () =>
                Promise.resolve({
                    data: [
                        {
                            title: 'Album',
                            cover_big: 'https://cdn-images.dzcdn.net/images/cover//500x500.jpg',
                            cover_medium: 'https://cdn-images.dzcdn.net/images/cover/real/250x250.jpg',
                        },
                    ],
                }),
        });

        expect(await searchDeezerAlbumCoverUrlsAsync('Artist', 'Album')).toEqual([
            'https://cdn-images.dzcdn.net/images/cover/real/250x250.jpg',
        ]);

        fetchMock.mockResolvedValueOnce({ ok: false });
        expect(await searchDeezerAlbumCoverUrlsAsync('Artist', 'Album')).toEqual([]);
    });

    it('should pick exact artist match case-insensitively or fall back to first result', async () => {
        fetchMock.mockResolvedValueOnce({
            ok: true,
            json: () =>
                Promise.resolve({
                    data: [
                        { name: 'Other', picture_xl: 'https://cdn-images.dzcdn.net/images/artist/other/1000x1000.jpg' },
                        { name: 'Daft Punk', picture_xl: 'https://cdn-images.dzcdn.net/images/artist/dp/1000x1000.jpg' },
                    ],
                }),
        });

        expect(await searchDeezerArtistImageUrlsAsync('daft punk')).toEqual([
            'https://cdn-images.dzcdn.net/images/artist/dp/1000x1000.jpg',
        ]);

        fetchMock.mockResolvedValueOnce({
            ok: true,
            json: () =>
                Promise.resolve({
                    data: [{ name: 'Fallback', picture_big: 'https://cdn-images.dzcdn.net/images/artist/fb/500x500.jpg' }],
                }),
        });

        expect(await searchDeezerArtistImageUrlsAsync('Unknown')).toEqual([
            'https://cdn-images.dzcdn.net/images/artist/fb/500x500.jpg',
        ]);
    });

    it('should filter empty-hash artist URLs and skip blank queries', async () => {
        expect(await searchDeezerArtistImageUrlsAsync('   ')).toEqual([]);
        expect(fetchMock).not.toHaveBeenCalled();

        fetchMock.mockResolvedValueOnce({
            ok: true,
            json: () =>
                Promise.resolve({
                    data: [
                        {
                            name: 'Artist',
                            picture_xl: 'https://cdn-images.dzcdn.net/images/artist//1000x1000.jpg',
                            picture_big: 'https://cdn-images.dzcdn.net/images/artist/ok/500x500.jpg',
                        },
                    ],
                }),
        });

        expect(await searchDeezerArtistImageUrlsAsync('Artist')).toEqual([
            'https://cdn-images.dzcdn.net/images/artist/ok/500x500.jpg',
        ]);
    });
});
