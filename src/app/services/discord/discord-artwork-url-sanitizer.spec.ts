import { DiscordArtworkUrlSanitizer } from './discord-artwork-url-sanitizer';

describe('DiscordArtworkUrlSanitizer', () => {
    describe('sanitize', () => {
        it('should accept a valid Last.fm fastly HTTPS URL', () => {
            const url: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/abcdef1234567890.png';

            expect(DiscordArtworkUrlSanitizer.sanitize(url)).toBe(url);
        });

        it('should trim surrounding whitespace on a valid URL', () => {
            const url: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/abcdef1234567890.png';

            expect(DiscordArtworkUrlSanitizer.sanitize(`  ${url}  `)).toBe(url);
        });

        it('should accept allowed Last.fm and Deezer CDN hosts and suffixes', () => {
            const akamaiUrl: string = 'https://lastfm-img2.akamaized.net/i/u/300x300/abcdef.jpg';
            const lastfmSubdomainUrl: string = 'https://cdn.last.fm/i/u/300x300/abcdef.jpg';
            const deezerUrl: string = 'https://cdn-images.dzcdn.net/images/cover/cbeeef7b06249a5a3df052442bf77872/500x500-000000-80-0-0.jpg';

            expect(DiscordArtworkUrlSanitizer.sanitize(akamaiUrl)).toBe(akamaiUrl);
            expect(DiscordArtworkUrlSanitizer.sanitize(lastfmSubdomainUrl)).toBe(lastfmSubdomainUrl);
            expect(DiscordArtworkUrlSanitizer.sanitize(deezerUrl)).toBe(deezerUrl);
        });

        it('should reject http URLs', () => {
            expect(DiscordArtworkUrlSanitizer.sanitize('http://lastfm.freetls.fastly.net/i/u/300x300/abcdef.png')).toBeUndefined();
        });

        it('should reject file URLs', () => {
            expect(DiscordArtworkUrlSanitizer.sanitize('file:///C:/music/cover.jpg')).toBeUndefined();
        });

        it('should reject data URLs', () => {
            expect(DiscordArtworkUrlSanitizer.sanitize('data:image/png;base64,iVBORw0KGgo=')).toBeUndefined();
        });

        it('should reject URLs containing credentials', () => {
            expect(
                DiscordArtworkUrlSanitizer.sanitize('https://user:pass@lastfm.freetls.fastly.net/i/u/300x300/abcdef.png'),
            ).toBeUndefined();
            expect(
                DiscordArtworkUrlSanitizer.sanitize('https://user@lastfm.freetls.fastly.net/i/u/300x300/abcdef.png'),
            ).toBeUndefined();
        });

        it('should reject localhost', () => {
            expect(DiscordArtworkUrlSanitizer.sanitize('https://localhost/cover.png')).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize('https://sub.localhost/cover.png')).toBeUndefined();
        });

        it('should reject IPv4 and IPv6 addresses', () => {
            expect(DiscordArtworkUrlSanitizer.sanitize('https://127.0.0.1/cover.png')).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize('https://[::1]/cover.png')).toBeUndefined();
        });

        it('should reject untrusted domains and suffix lookalikes', () => {
            expect(DiscordArtworkUrlSanitizer.sanitize('https://example.com/cover.png')).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize('https://evil-fastly.net/cover.png')).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize('https://fastly.net/cover.png')).toBeUndefined();
        });

        it('should reject the Last.fm star placeholder image hash', () => {
            expect(
                DiscordArtworkUrlSanitizer.sanitize('https://lastfm.freetls.fastly.net/i/u/300x300/2a96cbd8b46e442fc41c2b86b821562f.png'),
            ).toBeUndefined();
            expect(
                DiscordArtworkUrlSanitizer.sanitize('https://lastfm.freetls.fastly.net/i/u/300x300/2A96CBD8B46E442FC41C2B86B821562F.png'),
            ).toBeUndefined();
        });

        it('should reject URLs longer than 256 characters', () => {
            const base: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/';
            const tooLong: string = `${base}${'a'.repeat(257 - base.length)}`;
            const maxAllowed: string = `${base}${'a'.repeat(256 - base.length)}`;

            expect(tooLong.length).toBe(257);
            expect(maxAllowed.length).toBe(256);
            expect(DiscordArtworkUrlSanitizer.sanitize(tooLong)).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize(maxAllowed)).toBe(maxAllowed);
        });

        it('should reject undefined, whitespace, and malformed URLs', () => {
            expect(DiscordArtworkUrlSanitizer.sanitize(undefined)).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize('')).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize('   ')).toBeUndefined();
            expect(DiscordArtworkUrlSanitizer.sanitize('not a valid url')).toBeUndefined();
        });
    });
});
