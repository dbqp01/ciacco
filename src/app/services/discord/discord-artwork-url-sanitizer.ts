import { StringUtils } from '../../common/utils/string-utils';

export class DiscordArtworkUrlSanitizer {
    private static readonly _maxUrlLength: number = 256;
    private static readonly _placeholderImageHash: string = '2a96cbd8b46e442fc41c2b86b821562f';
    private static readonly _allowedExactHosts: ReadonlySet<string> = new Set<string>([
        'lastfm.freetls.fastly.net',
        'lastfm-img2.akamaized.net',
    ]);
    private static readonly _allowedHostSuffixes: readonly string[] = ['.fastly.net', '.akamaized.net', '.last.fm', '.dzcdn.net'];
    private static readonly _ipv4Pattern: RegExp = /^\d{1,3}(\.\d{1,3}){3}$/;

    public static sanitize(rawUrl: string | undefined): string | undefined {
        if (StringUtils.isNullOrWhiteSpace(rawUrl)) {
            return undefined;
        }

        const trimmed: string = rawUrl!.trim();
        let parsedUrl: URL;

        try {
            parsedUrl = new URL(trimmed);
        } catch {
            return undefined;
        }

        if (parsedUrl.protocol !== 'https:' || parsedUrl.username !== '' || parsedUrl.password !== '') {
            return undefined;
        }

        const hostname: string = parsedUrl.hostname.toLowerCase();

        if (!this.isAllowedHostname(hostname)) {
            return undefined;
        }

        if (parsedUrl.pathname.toLowerCase().includes(this._placeholderImageHash)) {
            return undefined;
        }

        const normalized: string = parsedUrl.toString();

        if (normalized.length > this._maxUrlLength) {
            return undefined;
        }

        return normalized;
    }

    private static isAllowedHostname(hostname: string): boolean {
        if (hostname.length === 0 || !hostname.includes('.') || hostname.startsWith('.')) {
            return false;
        }

        if (hostname === 'localhost' || hostname.endsWith('.localhost')) {
            return false;
        }

        if (this._ipv4Pattern.test(hostname) || hostname.includes(':') || hostname.includes('[') || hostname.includes(']')) {
            return false;
        }

        if (this._allowedExactHosts.has(hostname)) {
            return true;
        }

        return this._allowedHostSuffixes.some((suffix: string) => hostname.endsWith(suffix) && hostname.length > suffix.length);
    }
}
