jest.mock('node-fetch', () => jest.fn());

import fetch from 'node-fetch';
import { fetchWikipediaArtistBiographyAsync } from './wikipedia-artist-biography';

const mockFetch = fetch as unknown as jest.Mock;

describe('fetchWikipediaArtistBiographyAsync', () => {
    beforeEach(() => {
        mockFetch.mockReset();
    });

    it('should return localized summary when Wikipedia returns a standard article', async () => {
        mockFetch.mockResolvedValueOnce({
            ok: true,
            json: async () => ({
                type: 'standard',
                extract: 'Banda de rock uruguaya.',
                content_urls: { desktop: { page: 'https://es.wikipedia.org/wiki/El_Cuarteto_de_Nos' } },
            }),
        });

        const result = await fetchWikipediaArtistBiographyAsync('El Cuarteto De Nos', 'ES');

        expect(result).toEqual({
            biography: 'Banda de rock uruguaya.',
            url: 'https://es.wikipedia.org/wiki/El_Cuarteto_de_Nos',
        });
    });

    it('should search for a music page when direct lookup is a disambiguation page', async () => {
        mockFetch
            .mockResolvedValueOnce({
                ok: true,
                json: async () => ({ type: 'disambiguation', extract: 'Panda may refer to...' }),
            })
            .mockResolvedValueOnce({
                ok: true,
                json: async () => ({ query: { search: [{ title: 'Panda (banda)' }] } }),
            })
            .mockResolvedValueOnce({
                ok: true,
                json: async () => ({
                    type: 'standard',
                    extract: 'Banda mexicana de rock.',
                    content_urls: { desktop: { page: 'https://es.wikipedia.org/wiki/Panda_(banda)' } },
                }),
            });

        const result = await fetchWikipediaArtistBiographyAsync('Panda', 'es');

        expect(result).toEqual({
            biography: 'Banda mexicana de rock.',
            url: 'https://es.wikipedia.org/wiki/Panda_(banda)',
        });
    });
});
