//! Provider boundaries. Only MusicBrainz sees the display name. Every later
//! lookup starts from a verified identifier, never from a free-text mention.
use super::{ArtistInfo, SimilarArtist, HTTP_TIMEOUT, USER_AGENT};
use crate::integrations::{encode_url_segment, json_body};
use serde_json::Value;
use std::time::Duration;
use tokio::{sync::Mutex, time::Instant};

const MB: &str = "https://musicbrainz.org/ws/2/artist";
const WD: &str = "https://query.wikidata.org/sparql";
const COMMONS: &str = "https://commons.wikimedia.org/w/api.php";
const DZ: &str = "https://api.deezer.com/artist";
const REQUEST_INTERVAL: Duration = Duration::from_millis(1050);
// One shared limiter, not one per profile, view or async runtime. Never reserve
// a future slot: a cancelled waiter must not stall subsequent requests.
static NEXT_MB: Mutex<Option<Instant>> = Mutex::const_new(None);

// Only the two throttling statuses are retryable. An HTTP-date or malformed
// value is never guessed for automatic retry; the existing card stays usable.
pub(super) fn backoff(status: u16, after: Option<&str>) -> Option<u64> {
    if !matches!(status, 429 | 503) {
        return None;
    }
    Some(
        after
            .map_or(3, |seconds| seconds.trim().parse::<u64>().unwrap_or(300))
            .clamp(2, 86400),
    )
}

pub(super) struct Sources<'a> {
    pub http: &'a reqwest::Client,
    #[cfg(test)]
    pub fixture: Option<&'a str>,
}

impl<'a> Sources<'a> {
    pub fn new(http: &'a reqwest::Client) -> Self {
        Self {
            http,
            #[cfg(test)]
            fixture: None,
        }
    }

    async fn json(&self, url: &str, params: &[(&str, &str)]) -> Option<Value> {
        let throttle = url.starts_with(MB);
        #[cfg(test)]
        let fixture = self
            .fixture
            .map(|base| format!("{base}/{}", url.trim_start_matches("https://")));
        #[cfg(test)]
        let (url, throttle) = (
            fixture.as_deref().unwrap_or(url),
            throttle && self.fixture.is_none(),
        );

        for attempt in 0..=1 {
            // Keep the lock through the response headers so a concurrent
            // viewport lookup cannot slip in before a 503 backoff is applied.
            let mut guard = if throttle {
                Some(NEXT_MB.lock().await)
            } else {
                None
            };
            if let Some(slot) = guard.as_deref_mut() {
                if let Some(when) = *slot {
                    if when > Instant::now() + Duration::from_secs(6) {
                        return None;
                    }
                    tokio::time::sleep_until(when).await;
                }
                *slot = Some(Instant::now() + REQUEST_INTERVAL);
            }
            let result = self
                .http
                .get(url)
                .header("User-Agent", USER_AGENT)
                .timeout(HTTP_TIMEOUT)
                .query(params)
                .send()
                .await;
            #[cfg(test)]
            if self.fixture.is_none() {
                match &result {
                    Ok(response) => eprintln!(
                        "[artist probe] {}: {}",
                        response.url().host_str().unwrap_or("?"),
                        response.status()
                    ),
                    Err(error) => eprintln!(
                        "[artist probe] timeout={} connection={}",
                        error.is_timeout(),
                        error.is_connect()
                    ),
                }
            }
            let resp = result.ok()?;
            if resp.status().is_success() {
                drop(guard);
                return json_body(resp).await;
            }
            let slot = guard.as_deref_mut()?;
            let after = resp
                .headers()
                .get("retry-after")
                .map(|v| v.to_str().unwrap_or(""));
            let wait = backoff(resp.status().as_u16(), after)?;
            *slot = Some(Instant::now() + Duration::from_secs(wait));
            if attempt != 0 || wait > 6 {
                return None;
            }
        }
        None
    }

    /// None = transport/protocol failure. An empty ID is an inconclusive
    /// search. Neither is evidence for caching a blank profile for a month.
    pub async fn resolve(&self, name: &str) -> Option<(ArtistInfo, bool, String)> {
        let mut info = ArtistInfo {
            name: name.to_owned(),
            ..Default::default()
        };
        let phrase = name.replace('\\', "\\\\").replace('"', "\\\"");
        let query = format!(r#"artist:"{phrase}" OR alias:"{phrase}""#);
        let search = self
            .json(MB, &[("query", &query), ("limit", "100"), ("fmt", "json")])
            .await?;
        let hits = search["artists"].as_array()?;
        // Refuse incomplete results: the missing page might contain a homonym.
        if search["count"].as_u64()? != hits.len() as u64 {
            return Some((info, true, String::new()));
        }
        let Some(id) = unique(
            hits.iter()
                .filter(|hit| named(hit, name))
                .map(|hit| field(hit, "id")),
        )
        .filter(|id| mbid(id)) else {
            return Some((info, true, String::new()));
        };
        let details = self
            .json(
                &format!("{MB}/{id}"),
                &[
                    ("inc", "aliases+url-rels+release-groups+artist-credits"),
                    ("fmt", "json"),
                ],
            )
            .await?;
        if field(&details, "id") != id || !named(&details, name) {
            return Some((info, true, String::new()));
        }
        fill_profile(&mut info, &details);
        // Optional providers may be unavailable. Keep the verified profile
        // usable but never replace a good disk entry with a transient failure.
        let mut alternate = String::new();
        let complete = matches!(
            tokio::time::timeout(
                Duration::from_secs(8),
                self.enrich(&mut info, &details, &mut alternate)
            )
            .await,
            Ok(Some(()))
        );
        Some((info, complete, alternate))
    }

    async fn enrich(
        &self,
        info: &mut ArtistInfo,
        details: &Value,
        alternate: &mut String,
    ) -> Option<()> {
        let id = field(details, "id");
        let wd = self.wikidata(id).await;
        let linked = wd.as_ref().and_then(|body| entity(body, id));
        let links = entries(details, "relations");
        let deezer_ids = links.filter_map(|rel| artist_link(field(&rel["url"], "resource")));
        let artist = field(details, "name");
        let deezer = unique(deezer_ids.chain(linked.iter().flat_map(|x| x.deezer.iter().copied())));
        let mut complete = wd.is_some();
        if let Some(entity) = linked {
            // A separately asserted, incompatible identity is stronger than
            // either source taken in isolation.
            if entries(details, "relations")
                .filter(|r| r["type"] == "wikidata")
                .any(|r| {
                    field(&r["url"], "resource").rsplit('/').next() != Some(entity.qid.as_str())
                })
            {
                return Some(());
            }
            complete &= self.extract(info, &entity).await;
            if !cfg!(target_os = "android") {
                if let Some(file) = entity.image {
                    complete &= self.commons(info, &file).await.is_some();
                }
            }
        }
        if let Some(id) = deezer {
            complete &= self.deezer(info, id, artist, alternate).await.is_some();
        }
        complete.then_some(())
    }

    async fn wikidata(&self, id: &str) -> Option<Value> {
        // P434 is an exact artist MBID. Return all current IDs as well as
        // the sitelinks; an ambiguity or a conflicting P434 fails closed.
        let query = format!(
            r#"SELECT DISTINCT ?item ?mb ?es ?en ?photo ?deezer WHERE {{
            ?item wdt:P434 "{id}"; wdt:P434 ?mb .
            OPTIONAL {{ ?espage schema:about ?item; schema:isPartOf <https://es.wikipedia.org/>; schema:name ?es . }}
            OPTIONAL {{ ?enpage schema:about ?item; schema:isPartOf <https://en.wikipedia.org/>; schema:name ?en . }}
            OPTIONAL {{ ?item wdt:P18 ?photo . }}
            OPTIONAL {{ ?item wdt:P2722 ?deezer . }}
        }} LIMIT 12"#
        );
        let body = self
            .json(WD, &[("format", "json"), ("query", &query)])
            .await?;
        body["results"]["bindings"].as_array()?;
        Some(body)
    }

    async fn extract(&self, info: &mut ArtistInfo, entity: &Entity) -> bool {
        let mut complete = true;
        for (lang, title) in [("es", &entity.es), ("en", &entity.en)] {
            let Some(title) = title else { continue };
            if !single_title(title) {
                continue;
            }
            let Some(body) = self
                .json(
                    &format!("https://{lang}.wikipedia.org/w/api.php"),
                    &[
                        ("action", "query"),
                        ("format", "json"),
                        ("formatversion", "2"),
                        ("prop", "pageprops|extracts"),
                        ("ppprop", "wikibase_item|disambiguation"),
                        ("exintro", "1"),
                        ("explaintext", "1"),
                        ("titles", title),
                    ],
                )
                .await
            else {
                complete = false;
                continue;
            };
            let Some(page) = matching_page(&body, title) else {
                continue;
            };
            if page["pageprops"]["wikibase_item"] != entity.qid
                || page["pageprops"].get("disambiguation").is_some()
            {
                continue;
            }
            let text = field(page, "extract")
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("");
            if text.is_empty() || text.contains(['<', '>']) || text.chars().count() > 4000 {
                continue;
            }
            info.biography_source = format!(
                "https://{lang}.wikipedia.org/wiki/{}",
                encode_url_segment(&title.replace(' ', "_"))
            );
            info.biography = text.to_owned();
            // Legacy Android renders the plain-text biography directly.
            #[cfg(target_os = "android")]
            info.biography.push_str(&format!(
                "\n\nWikipedia: {} · CC BY-SA 4.0 https://creativecommons.org/licenses/by-sa/4.0/",
                info.biography_source
            ));
            break;
        }
        complete
    }

    async fn commons(&self, info: &mut ArtistInfo, file: &str) -> Option<()> {
        let title = format!("File:{file}");
        if !single_title(&title) {
            return Some(());
        }
        let body = self
            .json(
                COMMONS,
                &[
                    ("action", "query"),
                    ("format", "json"),
                    ("formatversion", "2"),
                    ("prop", "imageinfo"),
                    ("iiprop", "url|mime|extmetadata"),
                    ("iiurlwidth", "500"),
                    (
                        "iiextmetadatafilter",
                        "Artist|Attribution|LicenseShortName|LicenseUrl",
                    ),
                    ("titles", &title),
                ],
            )
            .await?;
        let Some(page) = matching_page(&body, &title) else {
            return Some(());
        };
        let image = &page["imageinfo"][0];
        let thumb = field(image, "thumburl");
        if !matches!(
            field(image, "mime"),
            "image/jpeg" | "image/png" | "image/webp"
        ) || !commons_thumb(thumb)
        {
            return Some(());
        }
        let meta = &image["extmetadata"];
        let mut credit = field(&meta["Attribution"], "value");
        if credit.is_empty() {
            credit = field(&meta["Artist"], "value")
        }
        let license = field(&meta["LicenseShortName"], "value");
        let license_url = field(&meta["LicenseUrl"], "value");
        // Do not scrape HTML, display markup or guess a photographer/license.
        if credit.is_empty()
            || credit.contains(['<', '>'])
            || credit.chars().count() > 180
            || !licensed(license, license_url)
        {
            return Some(());
        }
        info.image_url = thumb.to_owned();
        info.image_source = format!(
            "https://commons.wikimedia.org/wiki/File:{}",
            encode_url_segment(&file.replace(' ', "_"))
        );
        info.image_credit = credit.to_owned();
        info.image_license = license.to_owned();
        info.image_license_url = license_url.to_owned();
        Some(())
    }

    /// Never query Deezer by display name. Both a linked numerical ID and
    /// corroborating artist name are required, including for recommendations.
    async fn deezer(
        &self,
        info: &mut ArtistInfo,
        id: u64,
        artist: &str,
        alternate: &mut String,
    ) -> Option<()> {
        let profile = self.json(&format!("{DZ}/{id}"), &[]).await?;
        if profile["id"].as_u64()? != id || !same_name(field(&profile, "name"), artist) {
            return Some(());
        }
        if info.image_url.is_empty() {
            info.image_url = picture(&profile).to_owned();
        } else {
            *alternate = picture(&profile).to_owned();
        }
        let related = self
            .json(&format!("{DZ}/{id}/related"), &[("limit", "6")])
            .await?;
        for item in entries(&related, "data").take(6) {
            let Some(other) = item["id"].as_u64().filter(|n| *n > 0 && *n != id) else {
                continue;
            };
            let name = label(item, "name");
            if !name.is_empty()
                && !same_name(&name, artist)
                && !info
                    .similar_artists
                    .iter()
                    .any(|a| same_name(&a.name, &name))
            {
                info.similar_artists.push(SimilarArtist {
                    name,
                    url: format!("https://www.deezer.com/artist/{other}"),
                    image_url: picture(item).to_owned(),
                });
            }
        }
        Some(())
    }
}

fn field<'a>(obj: &'a Value, key: &str) -> &'a str {
    obj[key].as_str().unwrap_or("").trim()
}

fn label(obj: &Value, key: &str) -> String {
    let value = field(obj, key);
    if value.contains(['<', '>'])
        || value.chars().any(char::is_control)
        || value.chars().count() > 210
    {
        String::new()
    } else {
        value.to_owned()
    }
}

fn entries<'a>(obj: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    obj[key].as_array().into_iter().flatten()
}

fn unique<T: Eq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

fn same_name(left: &str, right: &str) -> bool {
    !left.is_empty()
        && super::ArtistInfoCache::normalize_key(left)
            == super::ArtistInfoCache::normalize_key(right)
}

fn aliases(record: &Value) -> impl Iterator<Item = &Value> {
    entries(record, "aliases").filter(|alias| matches!(field(alias, "type"), "" | "Artist name"))
}

fn named(record: &Value, name: &str) -> bool {
    same_name(field(record, "name"), name)
        || aliases(record).any(|alias| same_name(field(alias, "name"), name))
}

fn mbid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
        && id.bytes().any(|ch| !matches!(ch, b'0' | b'-'))
}

fn fill_profile(info: &mut ArtistInfo, record: &Value) {
    let id = field(record, "id");
    info.musicbrainz_id = id.to_owned();
    info.url = format!("https://musicbrainz.org/artist/{id}");
    info.artist_type = label(record, "type");
    info.origin = label(&record["begin-area"], "name");
    if info.origin.is_empty() {
        info.origin = label(&record["area"], "name");
    }
    let name = field(record, "name");
    for alias in aliases(record) {
        let alias = label(alias, "name");
        if !alias.is_empty() && !same_name(&alias, name) && !info.aliases.contains(&alias) {
            info.aliases.push(alias);
            if info.aliases.len() == 6 {
                break;
            }
        }
    }
    for release in entries(record, "release-groups") {
        // A search hit, a mention, compilation, or release credited to
        // another artist is not evidence of a shared artist credit.
        if !mbid(field(release, "id"))
            || !entries(release, "artist-credit").any(|c| c["artist"]["id"] == id)
        {
            continue;
        }
        if release["primary-type"] == "Album" && info.releases.len() < 8 {
            let title = label(release, "title");
            if !title.is_empty() && !info.releases.contains(&title) {
                info.releases.push(title)
            }
        }
        for credit in entries(release, "artist-credit") {
            if info.collaborators.len() >= 8 {
                break;
            }
            let other = &credit["artist"];
            let other_id = field(other, "id");
            let other_name = label(other, "name");
            let url = format!("https://musicbrainz.org/artist/{other_id}");
            if !other_name.is_empty()
                && !same_name(&other_name, name)
                && mbid(other_id)
                && other_id != id
                && !info.collaborators.iter().any(|c| c.url == url)
            {
                info.collaborators.push(SimilarArtist {
                    name: other_name,
                    url,
                    ..Default::default()
                });
            }
        }
    }
}

struct Entity {
    qid: String,
    es: Option<String>,
    en: Option<String>,
    image: Option<String>,
    deezer: Vec<u64>,
}

fn entity(body: &Value, id: &str) -> Option<Entity> {
    let rows = body["results"]["bindings"].as_array()?;
    if rows.len() >= 12 || rows.iter().any(|row| field(&row["mb"], "value") != id) {
        return None;
    }
    let column = |key: &'static str| rows.iter().map(move |r| field(&r[key], "value"));
    let uri = unique(column("item"))?;
    let qid = uri
        .strip_prefix("http://www.wikidata.org/entity/")
        .or_else(|| uri.strip_prefix("https://www.wikidata.org/entity/"))?;
    let n = qid.strip_prefix('Q')?;
    if n.is_empty() || n.len() > 18 || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let optional = |key| {
        unique(column(key))
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    Some(Entity {
        qid: qid.to_owned(),
        es: optional("es"),
        en: optional("en"),
        image: unique(column("photo")).and_then(image_title),
        deezer: column("deezer")
            .filter_map(|v| v.parse().ok())
            .filter(|id| *id > 0)
            .collect(),
    })
}

fn image_title(uri: &str) -> Option<String> {
    let encoded = uri
        .strip_prefix("http://commons.wikimedia.org/wiki/Special:FilePath/")
        .or_else(|| uri.strip_prefix("https://commons.wikimedia.org/wiki/Special:FilePath/"))?;
    if encoded.is_empty() || encoded.contains(['&', '+', '#', '?']) {
        return None;
    }
    // FilePath stores a percent-encoded filename, not a fetchable URL.
    reqwest::Url::parse(&format!("https://commons.wikimedia.org/?file={encoded}"))
        .ok()?
        .query_pairs()
        .next()
        .map(|(_, v)| v.into_owned())
}

fn single_title(title: &str) -> bool {
    !title.is_empty()
        && title.len() <= 300
        && !title.contains(['|', '#', '<', '>', '\u{fffd}'])
        && !title.chars().any(char::is_control)
}

fn matching_page<'a>(body: &'a Value, title: &str) -> Option<&'a Value> {
    let [page] = body["query"]["pages"].as_array()?.as_slice() else {
        return None;
    };
    (page.get("missing").is_none()
        && field(page, "title").replace('_', " ") == title.replace('_', " "))
    .then_some(page)
}

fn licensed(name: &str, url: &str) -> bool {
    let url = url.trim_end_matches('/');
    if name == "CC0" || name == "CC0 1.0" {
        return url == "https://creativecommons.org/publicdomain/zero/1.0";
    }
    let Some((license, version)) = name.rsplit_once(' ') else {
        return false;
    };
    let path = match license {
        "CC BY" => "by",
        "CC BY-SA" => "by-sa",
        _ => return false,
    };
    matches!(version, "2.0" | "2.5" | "3.0" | "4.0")
        && url == format!("https://creativecommons.org/licenses/{path}/{version}")
}

fn artist_link(url: &str) -> Option<u64> {
    url.strip_prefix("https://www.deezer.com/artist/")
        .or_else(|| url.strip_prefix("https://deezer.com/artist/"))?
        .trim_end_matches('/')
        .parse()
        .ok()
        .filter(|id| *id > 0)
}

fn commons_thumb(url: &str) -> bool {
    [
        "https://thumb.wikimedia.org/wikipedia/commons/",
        "https://upload.wikimedia.org/wikipedia/commons/",
    ]
    .iter()
    .any(|p| url.starts_with(p))
}

pub(super) fn portrait_allowed(url: &str) -> bool {
    commons_thumb(url) || deezer_thumb(url)
}

fn picture(artist: &Value) -> &str {
    ["picture_big", "picture_xl", "picture_medium", "picture"]
        .into_iter()
        .map(|key| field(artist, key))
        .find(|url| deezer_thumb(url))
        .unwrap_or("")
}

fn deezer_thumb(url: &str) -> bool {
    [
        "https://cdn-images.dzcdn.net/images/artist/",
        "https://e-cdns-images.dzcdn.net/images/artist/",
    ]
    .iter()
    .filter_map(|p| url.strip_prefix(p))
    .any(|v| {
        v.split('/')
            .next()
            .is_some_and(|hash| hash.len() == 32 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
    })
}
