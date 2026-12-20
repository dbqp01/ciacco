use super::*;

#[test]
fn backoff_only_for_throttling_and_no_immediate_retry_of_http_dates() {
    assert_eq!(identity::backoff(403, None), None);
    assert_eq!(identity::backoff(503, None), Some(3));
    assert_eq!(identity::backoff(429, Some("35")), Some(35));
    assert!(identity::backoff(429, Some("Wed, 21 Oct 2037 07:28:00 GMT")).unwrap() > 6);
}

#[test]
fn only_canonical_equivalence_and_case_are_ignored_in_tags() {
    let key = ArtistInfoCache::normalize_key;
    assert_eq!(key("DÁRSENA"), key("Da\u{301}rsena"));
    assert_ne!(key("Dársena"), key("Darsena"));
    assert_ne!(key("M.I.A."), key("MIA"));
}

fn temp_cache_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "ciacco_artist_cache_{}_{}.json",
        name,
        std::process::id()
    ))
}

#[test]
fn artist_cache_read_write_and_ttl_eviction() {
    let path = temp_cache_path("ttl");
    let _ = std::fs::remove_file(&path);

    let ttl = 14 * 24 * 60 * 60;
    let cache = ArtistInfoCache::with_config(path.clone(), 150, ttl);

    let info = ArtistInfo {
        name: "Daft Punk".to_string(),
        biography: "French electronic music duo.".to_string(),
        url: "https://en.wikipedia.org/wiki/Daft_Punk".to_string(),
        image_url: "https://example.com/daft.jpg".to_string(),
        image_path: String::new(),
        similar_artists: vec![SimilarArtist {
            name: "Justice".to_string(),
            url: "https://www.deezer.com/artist/1".to_string(),
            image_url: "https://example.com/justice.jpg".to_string(),
        }],
        ..ArtistInfo::default()
    };

    let t0 = 1_700_000_000;
    cache.insert("Daft Punk", info, t0);

    let reloaded = ArtistInfoCache::with_config(path.clone(), 150, ttl);
    let hit = reloaded
        .get("daft punk", t0 + 100)
        .expect("expected cache hit from disk");
    assert_eq!(hit.name, "Daft Punk");
    assert_eq!(hit.similar_artists.len(), 1);
    assert_eq!(hit.similar_artists[0].name, "Justice");

    assert!(reloaded.get("Daft Punk", t0 + ttl + 1).is_none());

    let _ = std::fs::remove_file(&path);
}

#[test]
fn artist_cache_evicts_oldest_when_max_entries_reached() {
    let path = temp_cache_path("max");
    let _ = std::fs::remove_file(&path);

    let cache = ArtistInfoCache::with_config(path.clone(), 2, 3600);
    let make = |name: &str| ArtistInfo {
        name: name.to_string(),
        ..ArtistInfo::default()
    };

    cache.insert("Artist A", make("Artist A"), 100);
    cache.insert("Artist B", make("Artist B"), 200);
    cache.insert("Artist C", make("Artist C"), 300);

    assert!(
        cache.get("Artist A", 350).is_none(),
        "oldest should be evicted"
    );
    assert!(cache.get("Artist B", 350).is_some());
    assert!(cache.get("Artist C", 350).is_some());

    let _ = std::fs::remove_file(&path);
}

#[test]
fn image_file_names_are_stable_and_keyed_by_url() {
    let a = image_file_name("https://cdn.example.com/a.jpg?x=1");
    assert_eq!(a, image_file_name("https://cdn.example.com/a.jpg?x=1"));
    assert_eq!(a.len(), 16 + 4);
    assert!(a.ends_with(".jpg"));
    assert_ne!(a, image_file_name("https://cdn.example.com/b.jpg?x=1"));
    assert!(image_file_name("https://cdn.example.com/a.webp").ends_with(".webp"));
    assert!(image_file_name("https://cdn.example.com/a").ends_with(".jpg"));
}

#[test]
fn cached_portraits_reject_paths_outside_profile_and_linked_children() {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "ciacco-artist-confined-{}-{suffix}",
        std::process::id()
    ));
    let profile = root.join("profile");
    let outside = root.join("outside");
    let cache = ArtistInfoCache::in_app_data_dir(&profile);
    std::fs::create_dir_all(cache.image_dir()).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let valid = cache.image_dir().join("0123456789abcdef.jpg");
    let external = outside.join("0123456789abcdef.jpg");
    std::fs::write(&valid, b"local").unwrap();
    std::fs::write(&external, b"external").unwrap();
    let make = |path: &Path| ArtistInfo {
        name: "Artist".into(),
        image_path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let now = current_unix_secs();
    cache.insert("Artist", make(&valid), now);
    assert_eq!(cache.offline("Artist").image_path, valid.to_string_lossy());
    cache.insert("Artist", make(&external), now);
    assert!(cache.get("Artist", now).unwrap().image_path.is_empty());
    assert!(cache.offline("Artist").image_path.is_empty());

    if valid.exists() {
        std::fs::remove_file(&valid).unwrap();
    }
    #[cfg(unix)]
    let linked_file = std::os::unix::fs::symlink(&external, &valid);
    #[cfg(windows)]
    let linked_file = std::os::windows::fs::symlink_file(&external, &valid);
    if linked_file.is_ok() {
        cache.insert("Artist", make(&valid), now);
        assert!(cache.get("Artist", now).unwrap().image_path.is_empty());
        assert!(cache.offline("Artist").image_path.is_empty());
        std::fs::remove_file(&valid).unwrap();
    } else {
        eprintln!("File symlink case unavailable without OS permission");
    }
    std::fs::remove_dir(cache.image_dir()).unwrap();
    #[cfg(unix)]
    let linked_dir = std::os::unix::fs::symlink(&outside, cache.image_dir());
    #[cfg(windows)]
    let linked_dir = std::os::windows::fs::symlink_dir(&outside, cache.image_dir()).or_else(|e| {
        // Junctions normally do not require the developer-mode privilege
        // needed for symlink_dir. Pass paths via environment, not script text.
        let status = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference='Stop'; $null = New-Item -ItemType Junction -Path $env:CIACCO_TEST_LINK -Target $env:CIACCO_TEST_TARGET",
            ])
            .env("CIACCO_TEST_LINK", cache.image_dir())
            .env("CIACCO_TEST_TARGET", &outside)
            .status();
        if status.is_ok_and(|result| result.success()) {
            eprintln!("Directory junction fixture created");
            Ok(())
        } else {
            Err(e)
        }
    });
    if linked_dir.is_ok() {
        cache.insert("Artist", make(&valid), now);
        assert!(cache.get("Artist", now).unwrap().image_path.is_empty());
        #[cfg(unix)]
        std::fs::remove_file(cache.image_dir()).unwrap();
        #[cfg(windows)]
        std::fs::remove_dir(cache.image_dir()).unwrap();
    } else {
        eprintln!("Directory symlink case unavailable without OS permission");
    }
    std::fs::remove_file(&cache.inner.path).unwrap();
    std::fs::remove_dir(profile.join("Cache")).unwrap();
    std::fs::remove_dir(profile).unwrap();
    std::fs::remove_file(external).unwrap();
    std::fs::remove_dir(outside).unwrap();
    std::fs::remove_dir(root).unwrap();
}

fn synthetic_jpeg(size: u32) -> Vec<u8> {
    let rgb = image::RgbImage::from_fn(size, size, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
    });
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90)
        .encode(rgb.as_raw(), size, size, ExtendedColorType::Rgb8)
        .expect("encode synthetic jpeg");
    out
}

#[test]
fn portraits_are_downscaled_before_they_reach_the_webview() {
    let shrunk = shrink_portrait(&synthetic_jpeg(1000), "jpg").expect("large portrait shrinks");
    let decoded = image::load_from_memory(&shrunk).expect("decoded shrunk portrait");
    assert_eq!((decoded.width(), decoded.height()), (512, 512));

    assert!(
        shrink_portrait(&synthetic_jpeg(200), "jpg").is_none(),
        "small portraits must keep their original bytes"
    );
}

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const RUPA: &str = "1723deaa-838b-47a9-b9ec-b17a401160cd";
const OTHER: &str = "44444444-1111-4333-8888-999999999999";

/// Real HTTP, deterministic fixtures. There is no resolver callback able to
/// return a live endpoint or send the artist name outside loopback.
struct Mock {
    http: reqwest::Client,
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Mock {
    async fn new(responses: Vec<Value>) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let task = tokio::spawn(async move {
            let mut replies = responses.into_iter();
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let mut sock = BufReader::new(stream);
                let mut header = String::new();
                while sock.read_line(&mut header).await.unwrap() > 0
                    && !header.ends_with("\r\n\r\n")
                {}
                seen.lock().unwrap().push(header);
                let body = replies.next().unwrap_or(Value::Null);
                if body == "stall" {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    continue;
                }
                let status = if body.is_null() {
                    "503 Service Unavailable"
                } else {
                    "200 OK"
                };
                let reply = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.to_string().len());
                let _ = sock.write_all(reply.as_bytes()).await;
            }
        });
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        Self {
            http,
            base,
            requests,
            task,
        }
    }
    fn sources(&self) -> identity::Sources<'_> {
        identity::Sources {
            http: &self.http,
            fixture: Some(&self.base),
        }
    }
    fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}
impl Drop for Mock {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn search() -> Value {
    json!({"count":2,"artists":[
        {"name":"Artistas del Gremio","id":OTHER,"score":100},
        {"name":"Rupatrupa","id":RUPA,"score":93}
    ]})
}

fn details() -> Value {
    json!({"name":"Rupatrupa","id":RUPA,"type":"Group","area":{"name":"Europe"},
        "aliases":[{"name":"Rupa","type":"Artist name"},{"name":"Search hints","type":"Search hint"}],
        "release-groups":[{
            "id":"ed6e3d1d-5b8a-4703-a093-f0ab15bc288e",
            "primary-type":"Album","title":"Disco de prueba",
            "artist-credit":[{"artist":{"name":"Rupatrupa","id":RUPA}}]
        },{
            "id":"03464c5c-f5aa-45d6-8329-19993320ce48",
            "primary-type":"Single","title":"Colaboración de prueba",
            "artist-credit":[{"artist":{"name":"Rupatrupa","id":RUPA}},{"artist":{"id":OTHER,"name":"Banda invitada"}}]
        },{
            "id":"05031d5c-d43a-46f8-8a22-b55392562427",
            "primary-type":"Album","title":"No pertenece al artista",
            "artist-credit":[{"artist":{"id":OTHER,"name":"Banda invitada"}}]
        }]
    })
}

fn wd() -> Value {
    json!({"results":{"bindings":[{
        "mb":{"value":RUPA}, "item":{"value":"http://www.wikidata.org/entity/Q987654"},
        "es":{"value":"Banda de prueba"}, "en":{"value":"Test band"},
        "photo":{"value":"http://commons.wikimedia.org/wiki/Special:FilePath/Banda%20en%20directo.jpg"}
    }]}})
}

fn article(title: &str, qid: &str) -> Value {
    json!({"query":{"pages":[{"title":title,"extract":"Biografía sintética de prueba.\nPárrafo adicional.",
        "pageprops":{"wikibase_item":qid}}]}})
}

fn commons() -> Value {
    json!({"query":{"pages":[{"title":"File:Banda en directo.jpg","imageinfo":[{
        "mime":"image/jpeg","thumburl":"https://thumb.wikimedia.org/wikipedia/commons/thumb/a/ab/Photo.jpg/500px-Photo.jpg",
        "extmetadata":{"Artist":{"value":"Autor sintético"},"LicenseShortName":{"value":"CC BY-SA 4.0"},
            "LicenseUrl":{"value":"https://creativecommons.org/licenses/by-sa/4.0/"}}
    }]}]}})
}

#[tokio::test]
async fn rupatrupa_ignores_legacy_crossed_bio_and_never_runs_free_text_wikipedia() {
    let dir = temp_cache_path("crossed").with_extension("dir");
    std::fs::create_dir(&dir).unwrap();
    let old = dir.join("Cache").join("artist-info-cache.json");
    let old_cache = ArtistInfoCache::with_config(old.clone(), 20, CACHE_TTL_SECS);
    old_cache.insert(
        "Rupatrupa",
        ArtistInfo {
            name: "Rupatrupa".into(),
            biography: "Artistas del Gremio is a band.".into(),
            url: "https://en.wikipedia.org/wiki/Artistas_del_Gremio".into(),
            ..Default::default()
        },
        current_unix_secs(),
    );
    let original = std::fs::read(&old).unwrap();
    let cache = ArtistInfoCache::in_app_data_dir(&dir);
    let mock = Mock::new(vec![
        search(),
        details(),
        json!({"results":{"bindings":[]}}),
    ])
    .await;
    let src = mock.sources();
    let (first, second) = tokio::join!(
        lookup(&src, &cache, "Rupatrupa", None),
        lookup(&src, &cache, "Rupatrupa", None)
    );
    let info = first.unwrap();
    assert_eq!(info.url, format!("https://musicbrainz.org/artist/{RUPA}"));
    assert_eq!(info.releases, ["Disco de prueba"]);
    assert_eq!(info.collaborators.len(), 1);
    assert_eq!(info.collaborators[0].name, "Banda invitada");
    assert_eq!(info.aliases, ["Rupa"]);
    assert!(
        info.similar_artists.is_empty() && info.biography.is_empty() && info.image_url.is_empty()
    );
    assert_eq!(second.unwrap().musicbrainz_id, RUPA);
    assert_eq!(mock.count(), 3);
    let reqs = mock.requests.lock().unwrap();
    assert!(reqs[0].contains("musicbrainz.org/ws/2/artist?") && reqs[0].contains(USER_AGENT));
    assert!(reqs[1].contains(RUPA) && reqs[2].contains("P434") && reqs[2].contains(RUPA));
    assert!(reqs
        .iter()
        .all(|r| !r.contains("srsearch") && !r.contains("theaudiodb")));
    assert_eq!(std::fs::read(&old).unwrap(), original);
    let _ = std::fs::remove_file(old);
    let _ = std::fs::remove_file(&cache.inner.path);
    let _ = std::fs::remove_dir(dir.join("Cache"));
    let _ = std::fs::remove_dir(dir);
}

#[tokio::test]
async fn ambiguous_missing_truncated_and_collaboration_never_pick_a_person() {
    for body in [
        json!({"count":2,"artists":[{"id":RUPA,"name":"Rupatrupa"},{"id":OTHER,"name":"rupatrupa"}]}),
        json!({"count":1,"artists":[{"id":OTHER,"name":"Rupatrupa feat. Artistas del Gremio"}]}),
        json!({"count":6,"artists":[{"id":RUPA,"name":"Rupatrupa"}]}),
        json!({"count":1,"artists":[{"id":"not-an-id","name":"Rupatrupa"}]}),
        json!({"count":0,"artists":[]}),
    ] {
        let mock = Mock::new(vec![body]).await;
        let (profile, _, _) = mock.sources().resolve("Rupatrupa").await.unwrap();
        assert!(
            profile.url.is_empty()
                && profile.musicbrainz_id.is_empty()
                && profile.biography.is_empty()
        );
        assert_eq!(mock.count(), 1);
    }
}

#[tokio::test]
async fn verified_article_and_photo_include_attribution_and_license() {
    let mock = Mock::new(vec![
        search(),
        details(),
        wd(),
        article("Banda de prueba", "Q987654"),
        commons(),
    ])
    .await;
    let (profile, complete, _) = mock.sources().resolve("Rupatrupa").await.unwrap();
    assert!(complete);
    let value = serde_json::to_value(profile).unwrap();
    assert_eq!(value["musicbrainzId"], RUPA);
    assert_eq!(
        value["biographySource"],
        "https://es.wikipedia.org/wiki/Banda_de_prueba"
    );
    assert_eq!(value["biography"], "Biografía sintética de prueba.");
    assert_eq!(value["imageCredit"], "Autor sintético");
    assert_eq!(value["imageLicense"], "CC BY-SA 4.0");
    assert_eq!(
        value["imageLicenseUrl"],
        "https://creativecommons.org/licenses/by-sa/4.0/"
    );
    assert_eq!(
        value["imageSource"],
        "https://commons.wikimedia.org/wiki/File:Banda_en_directo.jpg"
    );
    assert_eq!(mock.count(), 5);
}

#[tokio::test]
async fn wrong_sitelink_or_entity_and_no_author_drop_the_section() {
    let mut image = commons();
    image["query"]["pages"][0]["imageinfo"][0]["extmetadata"]["Artist"] = Value::Null;
    let mock = Mock::new(vec![
        search(),
        details(),
        wd(),
        article("Artistas del Gremio", "Q987654"),
        article("Test band", "Q22"),
        image,
    ])
    .await;
    let (profile, _, _) = mock.sources().resolve("Rupatrupa").await.unwrap();
    assert!(
        profile.biography.is_empty()
            && profile.image_credit.is_empty()
            && profile.image_url.is_empty()
    );
    assert_eq!(mock.count(), 6);
}

#[tokio::test]
async fn negative_cache_is_memory_only_and_force_can_retry_but_not_erase_on_failure() {
    let path = temp_cache_path("negative");
    let _ = std::fs::remove_file(&path);
    let cache = ArtistInfoCache::with_config(path.clone(), 20, CACHE_TTL_SECS);
    let mock = Mock::new(vec![
        Value::Null,
        json!({"count":0,"artists":[]}),
        search(),
        details(),
        json!({"results":{"bindings":[]}}),
        Value::Null,
    ])
    .await;
    let src = mock.sources();
    assert!(lookup(&src, &cache, "Rupatrupa", None).await.is_err());
    for _ in 0..2 {
        assert!(lookup(&src, &cache, "Rupatrupa", None)
            .await
            .unwrap()
            .url
            .is_empty());
    }
    assert_eq!(mock.count(), 2);
    assert!(!path.exists());
    for _ in 0..2 {
        assert_eq!(
            lookup(&src, &cache, "Rupatrupa", Some(0))
                .await
                .unwrap()
                .musicbrainz_id,
            RUPA
        );
    }
    assert_eq!(mock.count(), 6);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn inconsistent_p434_and_multiple_wikidata_subjects_keep_only_musicbrainz() {
    let mut wrong = wd();
    wrong["results"]["bindings"][0]["mb"]["value"] = json!(OTHER);
    let mut duplicate = wd();
    let mut second = duplicate["results"]["bindings"][0].clone();
    second["item"]["value"] = json!("http://www.wikidata.org/entity/Q321");
    duplicate["results"]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(second);
    for body in [wrong, duplicate] {
        let mock = Mock::new(vec![search(), details(), body]).await;
        let (info, _, _) = mock.sources().resolve("Rupatrupa").await.unwrap();
        assert_eq!(mock.count(), 3);
        assert_eq!(info.musicbrainz_id, RUPA);
        assert!(info.biography.is_empty() && info.image_url.is_empty());
    }
}

#[tokio::test]
async fn deezer_needs_a_linked_id_and_a_matching_name_then_only_related_are_similar() {
    let mut item = details();
    item["relations"] = json!([{"url":{"resource":"https://www.deezer.com/artist/37"}}]);
    let no_wiki = json!({"results":{"bindings":[]}});
    let denied = Mock::new(vec![
        search(),
        item.clone(),
        no_wiki.clone(),
        json!({"id":37,"name":"Otra persona"}),
    ])
    .await;
    let (blank, _, _) = denied.sources().resolve("Rupatrupa").await.unwrap();
    assert!(blank.similar_artists.is_empty());
    assert_eq!(denied.count(), 4);
    let mock=Mock::new(vec![search(),item,no_wiki,json!({"id":37,"name":"Rupatrupa","picture_big":"https://cdn-images.dzcdn.net/images/artist//600.jpg"}),
        json!({"data":[{"name":"Rupatrupa","id":37},{"name":"Banda similar","id":38,"picture":"https://local.invalid/photo.jpg"}]})]).await;
    let (profile, complete, _) = mock.sources().resolve("Rupatrupa").await.unwrap();
    assert!(complete && profile.image_url.is_empty());
    assert_eq!(profile.similar_artists.len(), 1);
    assert_eq!(profile.similar_artists[0].name, "Banda similar");
    assert!(profile.similar_artists[0].image_url.is_empty());
    assert_ne!(
        profile.similar_artists[0].name,
        profile.collaborators[0].name
    );
    assert_eq!(mock.count(), 5);
}

#[tokio::test]
async fn failed_commons_image_falls_back_only_to_verified_deezer_portrait() {
    const PHOTO: &str =
        "https://cdn-images.dzcdn.net/images/artist/0123456789abcdef0123456789abcdef/500x500.jpg";
    for (id, name, expected) in [
        (37, "Rupatrupa", true),
        (37, "Otro artista", false),
        (38, "Rupatrupa", false),
    ] {
        let mut item = details();
        item["relations"] = json!([{"url":{"resource":"https://www.deezer.com/artist/37"}}]);
        let mock = Mock::new(vec![
            search(),
            item,
            wd(),
            article("Banda de prueba", "Q987654"),
            commons(),
            json!({"id":id,"name":name,"picture_big":PHOTO}),
            json!({"data":[]}),
        ])
        .await;
        let (mut profile, complete, alternate) = mock.sources().resolve("Rupatrupa").await.unwrap();
        assert!(complete && !profile.image_credit.is_empty());
        assert_eq!(alternate, if expected { PHOTO } else { "" });
        let primary = profile.image_url.clone();
        let mut called = Vec::new();
        choose_cached_portrait(&mut profile, alternate.clone(), |url| {
            called.push(url.clone());
            std::future::ready(if url == PHOTO {
                "portrait.jpg".into()
            } else {
                "".into()
            })
        })
        .await;
        if expected {
            assert_eq!(called, [primary, PHOTO.into()]);
            assert_eq!(profile.image_url, PHOTO);
            assert_eq!(profile.image_path, "portrait.jpg");
            assert!(
                profile.image_source.is_empty()
                    && profile.image_credit.is_empty()
                    && profile.image_license.is_empty()
                    && profile.image_license_url.is_empty()
            );
        } else {
            assert_eq!(called, [primary]);
            assert!(profile.image_path.is_empty() && !profile.image_credit.is_empty());
        }
        assert_eq!(profile.musicbrainz_id, RUPA);
    }
}

#[tokio::test]
async fn successful_commons_portrait_keeps_its_credits_without_downloading_the_alternate() {
    let mut info = ArtistInfo {
        image_url: "commons".into(),
        image_credit: "author".into(),
        image_license: "CC BY-SA".into(),
        ..Default::default()
    };
    choose_cached_portrait(&mut info, "alternate".into(), |url| {
        assert_eq!(url, "commons");
        std::future::ready("commons.jpg".into())
    })
    .await;
    assert_eq!(info.image_path, "commons.jpg");
    assert_eq!(info.image_credit, "author");
    assert_eq!(info.image_license, "CC BY-SA");
}

#[tokio::test]
async fn cancellation_and_secondary_outage_do_not_poison_cache_or_hold_the_gate() {
    let path = temp_cache_path("interrupted");
    let _ = std::fs::remove_file(&path);
    let cache = ArtistInfoCache::with_config(path.clone(), 20, CACHE_TTL_SECS);
    let mock = Mock::new(vec![
        json!("stall"),
        search(),
        details(),
        Value::Null,
        search(),
        details(),
        json!({"results":{"bindings":[]}}),
    ])
    .await;
    let src = mock.sources();
    {
        let pending = lookup(&src, &cache, "Rupatrupa", None);
        tokio::select! {
            _=pending => panic!("expected to cancel during first HTTP request"),
            _=async {while mock.count()==0 {tokio::time::sleep(Duration::from_millis(5)).await;}} => (),
        }
    }
    let profile = tokio::time::timeout(
        Duration::from_secs(3),
        lookup(&src, &cache, "Rupatrupa", None),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(profile.musicbrainz_id, RUPA);
    assert!(profile.biography.is_empty() && !path.exists());
    assert_eq!(
        lookup(&src, &cache, "Rupatrupa", None)
            .await
            .unwrap()
            .musicbrainz_id,
        RUPA
    );
    assert_eq!(mock.count(), 7);
    assert!(path.is_file());
    let _ = std::fs::remove_file(path);
}

/// Manual probe only. Uses two fixed public examples and an empty disposable
/// directory. No library, real profile, credentials or third-party fixtures.
#[tokio::test]
#[ignore = "uses live public metadata services; run explicitly"]
async fn public_artist_identity_probe() {
    let dir = temp_cache_path("public").with_extension("dir");
    std::fs::create_dir(&dir).unwrap();
    let cache = ArtistInfoCache::in_app_data_dir(&dir);
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let mut checks = Vec::new();
    for (name, id) in [
        ("Rupatrupa", RUPA),
        ("Daft Punk", "056e4f3e-d505-4dad-8ec1-d04f521cbb56"),
    ] {
        match get_artist_info(&http, &cache, name, None).await {
            Ok(info) => {
                let picture = Path::new(&info.image_path).is_file();
                let backed = cache.get(name, current_unix_secs()).is_some();
                eprintln!("{name}: id={} albums={} collaborators={} bio={} portrait={} credit={} related={} cached={}",
                    info.musicbrainz_id, info.releases.len(),info.collaborators.len(),!info.biography.is_empty(),picture,
                    !info.image_credit.is_empty(),info.similar_artists.len(),backed);
                let valid = info.musicbrainz_id == id
                    && !info.releases.is_empty()
                    && info.url == format!("https://musicbrainz.org/artist/{id}")
                    && match name {
                        "Rupatrupa" => info.biography.is_empty() && info.image_url.is_empty(),
                        _ => {
                            !info.biography.is_empty()
                                && info
                                    .biography_source
                                    .starts_with("https://es.wikipedia.org/wiki/")
                                && picture
                                && !info.image_credit.is_empty()
                                && !info.image_license_url.is_empty()
                        }
                    };
                checks.push(valid);
                remove_cached_image(cache.image_dir(), &info.image_path);
            }
            Err(err) => {
                eprintln!("{name}: {err}");
                checks.push(false);
            }
        }
    }
    let _ = std::fs::remove_file(&cache.inner.path);
    let _ = std::fs::remove_dir(cache.image_dir());
    let _ = std::fs::remove_dir(dir.join("Cache"));
    let _ = std::fs::remove_dir(dir);
    assert!(checks.into_iter().all(|valid| valid));
}
