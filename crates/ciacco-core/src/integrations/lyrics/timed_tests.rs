//! Public metadata example only; all lyric text and timings are invented.
use super::*;
use serde_json::{json, Value};

const YAML: &str = r#"version: '1.0'
metadata:
  title: A Susurros Suaves
  artist: Rupatrupa
  album: Estudio
  duration_ms: 180000
lines:
  - text: 'Mi canción'
    start_ms: 1000
    end_ms: 2500
    words:
      - {text: 'Mi ', start_ms: 1000, end_ms: 1289}
      - {text: can, start_ms: 1400, end_ms: 1672}
      - {text: ción, start_ms: 1672, end_ms: 2499}
  - text: '清风'
    start_ms: 3701
    words:
      - {text: 清, start_ms: 3701}
      - {text: 风, start_ms: 3899, end_ms: 4510}
plain: |
  Texto sin tiempo
"#;

fn fixture(duration_ms: u64) -> Track {
    Track {
        title: "A Susurros Suaves".into(),
        artists: vec!["Rupatrupa".into()],
        album_title: "Estudio".into(),
        duration_ms,
        ..Track::default()
    }
}

fn identity(track: &Track) -> LyricsIdentity<'_> {
    LyricsIdentity::for_track(track, &track.title, &track.artists[0]).unwrap()
}

fn record(seconds: f64, yaml: Option<&str>) -> Value {
    json!({
        "id": 17, "trackName":"A Susurros Suaves", "artistName":"Rupatrupa",
        "albumName":"Estudio", "duration":seconds, "instrumental":false,
        "hasWordSync":yaml.is_some(), "lyricsfile":yaml,
        "syncedLyrics":"[00:01.00]Mi canción\n[00:03.70]清风",
        "plainLyrics":"Texto sin tiempo"
    })
}

fn choose(track: &Track, data: Vec<Value>) -> Option<LrclibResponse> {
    let hits = data.into_iter().map(|r| serde_json::from_value(r).unwrap());
    select_lrclib_hit(hits, &identity(track))
}

#[test]
fn real_segments_survive_lrc_round_trip_including_gaps_and_syllables() {
    let hit = choose(&fixture(180000), vec![record(180.0, Some(YAML))]).unwrap();
    let (lrc, lines) = hit.valid_lrc(Some(180000)).unwrap();
    assert!(lrc_has_word_timings(lrc));
    assert_eq!(lines[0].text, "Mi canción");
    assert_eq!(lines[1].text, "清风");
    assert_eq!(lines[1].time_ms, 3701);
    assert!(lines.iter().flat_map(|l| &l.words).all(|w| !w.synthetic));
    assert_eq!(lines[0].words[0].end_ms, Some(1289));
    assert_eq!(lines[0].words[1].time_ms, 1400);
    assert_eq!(lines[0].words[2].text, "ción");
    assert_eq!(lines[0].words[2].end_ms, Some(2499));
    assert_eq!(lines[1].words[1].end_ms, Some(4510));
    let roundtrip = parse_lrc(&sidecar_contents("Demo", "Artista", lrc));
    assert_eq!(
        serde_json::to_value(roundtrip).unwrap(),
        serde_json::to_value(lines).unwrap()
    );
}

#[test]
fn exact_edition_precedes_precision_and_never_promotes_studio_over_live() {
    let lines = record(191.0, None);
    let words = record(180.0, Some(YAML));
    for (ms, expected) in [(191000, LyricsTiming::Line), (180000, LyricsTiming::Word)] {
        let hit = choose(&fixture(ms), vec![lines.clone(), words.clone()]).unwrap();
        assert_eq!(hit.timing(Some(ms)), Some(expected));
    }
    for (key, value) in [
        ("trackName", "A Susurros Suaves (en vivo)"),
        ("artistName", "Rupatrupa feat. Otra voz"),
        ("albumName", "Estudio - Directo"),
    ] {
        let mut wrong = words.clone();
        wrong[key] = value.into();
        assert!(choose(&fixture(180000), vec![wrong]).is_none());
    }
    let hit = choose(&fixture(181200), vec![words, record(181.2, None)]).unwrap();
    assert_eq!(hit.timing(Some(181200)), Some(LyricsTiming::Line));
}

#[test]
fn malformed_or_ambiguous_lyricsfiles_fall_back_without_claiming_words() {
    let only_one = YAML.split("  - text: '清风'").next().unwrap();
    for raw in [
        YAML.replace("'1.0'", "'2.0'"),
        YAML.replace("Rupatrupa", "Rupatrupa feat. Otra voz"),
        YAML.replace("180000", "191000"),
        YAML.replace("3701", "301"),
        YAML.replace("start_ms: 1000\n", "start_ms: 1000\n    start_ms: 2000\n"),
        YAML.replace("title: A", "title: !include A"),
        YAML.replace("title: A", "title: &alias A"),
        YAML.replace("album: Estudio", "album: *missing"),
        format!("{YAML}\n---\n{YAML}"),
        format!("{YAML}\ndepth: {}0{}", "[".repeat(24), "]".repeat(24)),
        format!("{YAML}\n#{}", "a".repeat(512 * 1024)),
        only_one.replace("can, start_ms: 1400", "can, start_ms: 999"),
        only_one.replace("end_ms: 1672", "end_ms: 1200"),
        only_one.replace("end_ms: 1672", "end_ms: 195000"),
        only_one.replace("can, start_ms", "otra, start_ms"),
    ] {
        let hit = choose(&fixture(180000), vec![record(180.0, Some(&raw))]).unwrap();
        assert_eq!(
            hit.timing(Some(180000)),
            Some(LyricsTiming::Line),
            "bad input: {:?}",
            raw.chars().take(135).collect::<String>()
        );
    }
    let mut plain = record(180.0, Some("invalid"));
    plain["syncedLyrics"] = Value::Null;
    let hit = choose(&fixture(180000), vec![plain]).unwrap();
    assert_eq!(hit.timing(Some(180000)), Some(LyricsTiming::Plain));
    let mut flag = record(180.0, Some(YAML));
    flag["hasWordSync"] = false.into();
    assert_eq!(
        choose(&fixture(180000), vec![flag])
            .unwrap()
            .timing(Some(180000)),
        Some(LyricsTiming::Line)
    );
}

#[tokio::test]
async fn ttml_is_an_offline_read_only_source_and_never_supplants_an_lrc() {
    let dir = std::env::temp_dir().join(format!(
        "ciacco_ttml_{}_{}",
        std::process::id(),
        unix_millis()
    ));
    std::fs::create_dir(&dir).unwrap();
    let mut track = fixture(180000);
    track.path = dir.join("sample.flac").to_string_lossy().into_owned();
    let path = dir.join("sample.ttml");
    let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml"><body><div>
        <p begin="00:01.000" end="00:00:02.500"><span begin="1s" end="1289ms">Mi</span> <span begin="1.4s" end="1.672s">can</span><span begin="1672ms" end="2499ms">ción</span></p>
        <p begin="5s">A &amp; B</p>
        </div></body></tt>"#;
    std::fs::write(&path, xml).unwrap();
    let client = reqwest::Client::new();
    let read = || get_lyrics(&client, &track, None, false, true, false);
    let result = read().await.unwrap();
    assert_eq!(result.source, LyricsSource::Lrc);
    assert!(result.has_word_timing && result.saved_lrc_path.is_none());
    assert_eq!(result.text, "Mi canción\nA & B");
    assert_eq!(result.lines[0].words[0].end_ms, Some(1289));
    assert_eq!(result.lines[0].words[1].time_ms, 1400);
    assert_eq!(result.lines[0].words[2].end_ms, Some(2499));
    assert!(result.lines[1].words.iter().all(|w| w.synthetic));
    let sidecar = dir.join("sample.lrc");
    assert!(!sidecar.exists());
    std::fs::write(&sidecar, "[00:01]Manual").unwrap();
    assert_eq!(read().await.unwrap().text, "Manual");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), xml);
    std::fs::remove_file(&sidecar).unwrap();
    for invalid in [
        format!("<!DOCTYPE tt>{xml}"),
        xml.replace("1s", "NaN"),
        xml.replace("</body>", ""),
        xml.replace("5s", "195s"),
    ] {
        std::fs::write(&path, invalid).unwrap();
        assert!(read().await.unwrap().text.is_empty());
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}

async fn fake_api(
    replies: Vec<(&'static str, String)>,
) -> (String, tokio::task::JoinHandle<Vec<String>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for (status, body) in replies {
            let (mut socket, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                assert!(bytes.len() < 8192);
                bytes.push(socket.read_u8().await.unwrap());
            }
            requests.push(String::from_utf8(bytes).unwrap());
            let reply = format!("HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nRetry-After: 4\r\nConnection: close\r\n\r\n{body}",body.len());
            socket.write_all(reply.as_bytes()).await.unwrap();
        }
        requests
    });
    (url, task)
}

#[tokio::test]
async fn lookup_upgrades_an_exact_line_hit_and_honors_a_server_cooldown() {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let track = fixture(180000);
    let id = identity(&track);
    let exact = record(180.0, None).to_string();
    let rich = json!([record(180.0, Some(YAML))]).to_string();
    for (response, expected) in [
        (("200 OK", rich), LyricsTiming::Word),
        (("200 OK", "{".into()), LyricsTiming::Line),
        (("503 Service Unavailable", "".into()), LyricsTiming::Line),
    ] {
        let gate = LrclibGate::default();
        let (base, task) = fake_api(vec![("200 OK", exact.clone()), response]).await;
        let hit = fetch_lrclib(&client, &base, &gate, &track.title, &track.artists[0], &id)
            .await
            .unwrap();
        assert_eq!(hit.timing(id.duration_ms), Some(expected));
        let requests = task.await.unwrap();
        assert!(requests[0].starts_with("GET /get?") && requests[0].contains(LRCLIB_CLIENT_HEADER));
        assert!(requests[1].starts_with("GET /search?"));
    }
    let gate = LrclibGate::default();
    let (base, task) = fake_api(vec![("429 Too Many Requests", "".into())]).await;
    assert!(
        fetch_lrclib(&client, &base, &gate, &track.title, &track.artists[0], &id)
            .await
            .is_none()
    );
    assert_eq!(task.await.unwrap().len(), 1);
    assert!(gate.0.lock().await.unwrap() >= tokio::time::Instant::now() + Duration::from_secs(3));
}
