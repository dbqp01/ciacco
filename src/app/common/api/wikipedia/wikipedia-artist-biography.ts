import fetch from 'node-fetch';
import { StringUtils } from '../../utils/string-utils';

export interface WikipediaArtistBiography {
    biography: string;
    url: string;
}

interface FetchLikeResponse {
    ok: boolean;
    json(): Promise<unknown>;
}

interface WikipediaSummaryResponse {
    type?: string;
    extract?: string;
    content_urls?: { desktop?: { page?: string } };
}

interface WikipediaSearchResponse {
    query?: { search?: Array<{ title?: string }> };
}

const WIKIPEDIA_TIMEOUT_MS = 4000;
const WIKIPEDIA_HEADERS = { 'User-Agent': 'Dopamine/3.0 (https://github.com/digimezzo/dopamine)' };

const typedFetch = fetch as unknown as (
    url: string,
    init: { method: string; headers: Record<string, string>; timeout: number },
) => Promise<FetchLikeResponse>;

async function fetchSummaryAsync(lang: string, title: string): Promise<WikipediaSummaryResponse | undefined> {
    const slug = encodeURIComponent(title.trim().replace(/\s+/g, '_'));
    const url = `https://${lang}.wikipedia.org/api/rest_v1/page/summary/${slug}`;
    const response = await typedFetch(url, { method: 'GET', headers: WIKIPEDIA_HEADERS, timeout: WIKIPEDIA_TIMEOUT_MS });
    if (!response.ok) {
        return undefined;
    }

    return (await response.json()) as WikipediaSummaryResponse;
}

async function searchMusicPageTitleAsync(lang: string, artistName: string): Promise<string | undefined> {
    const query = encodeURIComponent(`${artistName.trim()} music OR band OR singer OR musician`);
    const url = `https://${lang}.wikipedia.org/w/api.php?action=query&list=search&srsearch=${query}&srlimit=1&format=json`;
    const response = await typedFetch(url, { method: 'GET', headers: WIKIPEDIA_HEADERS, timeout: WIKIPEDIA_TIMEOUT_MS });
    if (!response.ok) {
        return undefined;
    }

    const json = (await response.json()) as WikipediaSearchResponse;
    return json?.query?.search?.[0]?.title;
}

async function fetchForLanguageAsync(lang: string, artistName: string): Promise<WikipediaArtistBiography | undefined> {
    let summary = await fetchSummaryAsync(lang, artistName);

    if (summary == undefined || summary.type === 'disambiguation' || StringUtils.isNullOrWhiteSpace(summary.extract)) {
        const matchedTitle = await searchMusicPageTitleAsync(lang, artistName);
        if (!StringUtils.isNullOrWhiteSpace(matchedTitle)) {
            summary = await fetchSummaryAsync(lang, matchedTitle!);
        }
    }

    if (summary == undefined || summary.type === 'disambiguation' || StringUtils.isNullOrWhiteSpace(summary.extract)) {
        return undefined;
    }

    return {
        biography: summary.extract!.trim(),
        url: summary.content_urls?.desktop?.page ?? '',
    };
}

export async function fetchWikipediaArtistBiographyAsync(
    artistName: string,
    languageCode: string,
): Promise<WikipediaArtistBiography | undefined> {
    if (StringUtils.isNullOrWhiteSpace(artistName)) {
        return undefined;
    }

    const normalizedLang = (languageCode || 'en').trim().toLowerCase().split(/[-_]/)[0] || 'en';
    const languages = normalizedLang === 'en' ? ['en'] : [normalizedLang, 'en'];

    for (const lang of languages) {
        try {
            const result = await fetchForLanguageAsync(lang, artistName);
            if (result != undefined) {
                return result;
            }
        } catch {
            // Try next language or fail gracefully
        }
    }

    return undefined;
}
