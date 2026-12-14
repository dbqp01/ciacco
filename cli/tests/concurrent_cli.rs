//! End-to-end concurrency: one `ciacco daemon` and several real `ciacco`
//! client processes hitting the loopback API at the same time.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ciacco_core::{AppPaths, CiaccoCore, CoreBootConfig, NullEventSink};
use serde_json::Value;

const CLIENTS: usize = 4;
const TRACKS: usize = 8;

fn cli_exe() -> &'static str {
    env!("CARGO_BIN_EXE_ciacco")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("ciacco-cli-{label}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn app_data(&self) -> PathBuf {
        self.0.join("app_data")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn write_test_wav(dir: &Path, name: &str, frequency: f32) {
    let sample_rate = 48_000u32;
    let channels = 2u16;
    let path = dir.join(name);
    let num_frames = (sample_rate as f32 * 0.1) as u32;
    let data_size = num_frames * 4;
    let riff_size = 36 + data_size;
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(b"RIFF").unwrap();
    file.write_all(&riff_size.to_le_bytes()).unwrap();
    file.write_all(b"WAVE").unwrap();
    file.write_all(b"fmt ").unwrap();
    file.write_all(&16u32.to_le_bytes()).unwrap();
    file.write_all(&1u16.to_le_bytes()).unwrap();
    file.write_all(&channels.to_le_bytes()).unwrap();
    file.write_all(&sample_rate.to_le_bytes()).unwrap();
    file.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
    file.write_all(&4u16.to_le_bytes()).unwrap();
    file.write_all(&16u16.to_le_bytes()).unwrap();
    file.write_all(b"data").unwrap();
    file.write_all(&data_size.to_le_bytes()).unwrap();
    for frame in 0..num_frames {
        let sample =
            (2.0 * std::f32::consts::PI * frequency * frame as f32 / sample_rate as f32).sin();
        let value = (sample * 12_000.0) as i16;
        file.write_all(&value.to_le_bytes()).unwrap();
        file.write_all(&value.to_le_bytes()).unwrap();
    }
}

/// Seeds `app_data` through the core itself, without the agent API.
fn seed_library(app_data: &Path) -> Vec<i64> {
    let paths = AppPaths::from_root(app_data.to_path_buf(), app_data.join("Playlists"));
    let core = CiaccoCore::boot(
        paths,
        CoreBootConfig {
            enable_audio: false,
            enable_agent_api: false,
            enable_sync: false,
        },
        Arc::new(NullEventSink),
    )
    .expect("seed core boot");

    let music = app_data.join("music");
    std::fs::create_dir_all(&music).unwrap();
    core.db.add_folder(&music.to_string_lossy()).unwrap();
    for index in 0..TRACKS {
        write_test_wav(
            &music,
            &format!("track{index:02}.wav"),
            220.0 + index as f32 * 30.0,
        );
    }
    core.indexer.index_all_sync(&core.db).unwrap();
    let mut ids: Vec<i64> = core
        .db
        .get_tracks(None)
        .unwrap()
        .iter()
        .map(|track| track.id)
        .collect();
    ids.sort_unstable();
    assert_eq!(ids.len(), TRACKS);
    core.shutdown();
    ids
}

fn run_cli(app_data: &Path, args: &[&str]) -> Output {
    Command::new(cli_exe())
        .arg("--app-data")
        .arg(app_data)
        .arg("--no-launch")
        .args(args)
        // The parent environment must not redirect the clients to another app.
        .env_remove("CIACCO_AGENT_JSON")
        .env_remove("CIACCO_APP_EXE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn ciacco CLI")
}

fn json_stdout(output: &Output, context: &str) -> Value {
    assert!(
        output.status.success(),
        "{context}: exit {:?}\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "{context}: invalid JSON ({err})\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn start_daemon(app_data: &Path) -> Daemon {
    let child = Command::new(cli_exe())
        .arg("--app-data")
        .arg(app_data)
        .args(["daemon", "--no-audio"])
        .env_remove("CIACCO_AGENT_JSON")
        .env_remove("CIACCO_APP_EXE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn ciacco daemon");
    let mut daemon = Daemon(child);

    let agent_json = app_data.join("agent.json");
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if agent_json.is_file() {
            // Only the daemon's status carries its pid; a headless fallback
            // would answer with the probe process pid.
            let probe = run_cli(app_data, &["--json", "status"]);
            if probe.status.success() {
                if let Ok(status) = serde_json::from_slice::<Value>(&probe.stdout) {
                    if status["pid"].as_u64() == Some(u64::from(daemon.0.id())) {
                        return daemon;
                    }
                }
            }
        }
        if let Ok(Some(status)) = daemon.0.try_wait() {
            panic!("daemon exited early with {status}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("daemon did not publish agent.json in time");
}

#[test]
fn concurrent_cli_clients_share_one_daemon() {
    let temp = TempDir::new("concurrent");
    let app_data = temp.app_data();
    let track_ids = seed_library(&app_data);

    let daemon = start_daemon(&app_data);

    // A second daemon must not become a second audio/DB writer.
    let second = Command::new(cli_exe())
        .arg("--app-data")
        .arg(&app_data)
        .args(["daemon", "--no-audio"])
        .env_remove("CIACCO_AGENT_JSON")
        .env_remove("CIACCO_APP_EXE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn second daemon");
    assert!(
        !second.status.success(),
        "second daemon should fail to take agent.json"
    );
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert!(
        stderr.contains("agent.json") || stderr.contains("already owned"),
        "second daemon failed for an unexpected reason: {stderr}"
    );

    {
        let first_track = track_ids[0].to_string();
        let created = json_stdout(
            &run_cli(
                &app_data,
                &[
                    "--json",
                    "playlist",
                    "create",
                    "Compartida",
                    "--tracks",
                    &first_track,
                ],
            ),
            "create shared playlist",
        );
        assert_eq!(created["name"], "Compartida");
    }

    let barrier = Arc::new(Barrier::new(CLIENTS));
    let daemon_pid = u64::from(daemon.0.id());
    let mut handles = Vec::new();
    for client in 0..CLIENTS {
        let app_data = app_data.clone();
        let track_ids = track_ids.clone();
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            let name = format!("Cliente {client}");
            let first = track_ids[client % TRACKS];
            let first_arg = first.to_string();

            let status = json_stdout(
                &run_cli(&app_data, &["--json", "status"]),
                "concurrent status",
            );
            assert_eq!(
                status["pid"].as_u64(),
                Some(daemon_pid),
                "client must use HTTP"
            );
            assert_eq!(status["library"]["tracks"], TRACKS as u64);

            let created = json_stdout(
                &run_cli(
                    &app_data,
                    &[
                        "--json", "playlist", "create", &name, "--tracks", &first_arg,
                    ],
                ),
                "concurrent playlist create",
            );
            assert_eq!(created["name"], name);

            let added_ids = format!(
                "{},{}",
                track_ids[(client * 2) % TRACKS],
                track_ids[(client * 2 + 1) % TRACKS]
            );
            let added = json_stdout(
                &run_cli(
                    &app_data,
                    &["--json", "playlist", "add", &name, "--tracks", &added_ids],
                ),
                "concurrent playlist add",
            );
            assert!(added["trackPaths"]
                .as_array()
                .is_some_and(|p| !p.is_empty()));

            let removed = json_stdout(
                &run_cli(
                    &app_data,
                    &[
                        "--json", "playlist", "remove", &name, "--tracks", &first_arg,
                    ],
                ),
                "concurrent playlist remove",
            );
            assert_eq!(removed["name"], name);

            // Every client appends two unique tracks to the shared playlist:
            // the API must not lose any read-modify-write.
            json_stdout(
                &run_cli(
                    &app_data,
                    &[
                        "--json",
                        "playlist",
                        "add",
                        "Compartida",
                        "--tracks",
                        &added_ids,
                    ],
                ),
                "concurrent shared append",
            );

            // Non-headless commands prove the clients are talking HTTP.
            json_stdout(
                &run_cli(&app_data, &["--json", "play", &first_arg]),
                "concurrent play",
            );
            json_stdout(
                &run_cli(&app_data, &["--json", "control", "volume", "55"]),
                "concurrent volume",
            );
            json_stdout(
                &run_cli(&app_data, &["--json", "control", "shuffle", "on"]),
                "concurrent shuffle",
            );
            json_stdout(
                &run_cli(&app_data, &["--json", "control", "loop", "all"]),
                "concurrent loop",
            );
            let snapshot = json_stdout(
                &run_cli(&app_data, &["--json", "playback"]),
                "concurrent playback snapshot",
            );
            assert!(snapshot["volume"].is_number());
            for _ in 0..3 {
                let listed = json_stdout(
                    &run_cli(&app_data, &["--json", "jobs", "list"]),
                    "concurrent jobs list",
                );
                assert!(listed.is_array());
                json_stdout(
                    &run_cli(&app_data, &["--json", "similar", &first_arg]),
                    "concurrent similar",
                );
            }
        }));
    }
    for handle in handles {
        handle.join().expect("client thread");
    }

    let listed = json_stdout(
        &run_cli(&app_data, &["--json", "playlist", "list"]),
        "list after concurrency",
    );
    let custom = listed["custom"].as_array().expect("custom playlists array");
    let shared = custom
        .iter()
        .find(|playlist| playlist["name"] == "Compartida")
        .expect("shared playlist survived");
    assert_eq!(
        shared["trackPaths"].as_array().map(Vec::len),
        Some(TRACKS),
        "concurrent appends must keep every track: {shared}"
    );
    for client in 0..CLIENTS {
        let name = format!("Cliente {client}");
        assert!(
            custom.iter().any(|playlist| playlist["name"] == name),
            "missing {name}: {listed}"
        );
    }

    // One-shot analysis goes through the daemon, then analysis reads the mood.
    let first_arg = track_ids[0].to_string();
    json_stdout(
        &run_cli(&app_data, &["--json", "analyze", &first_arg]),
        "analyze through daemon",
    );
    let analysis = json_stdout(
        &run_cli(&app_data, &["--json", "analysis", &first_arg]),
        "read analysis through daemon",
    );
    assert_eq!(analysis["moodSource"], "dsp");

    json_stdout(
        &run_cli(&app_data, &["--json", "playlist", "delete", "Cliente 0"]),
        "delete playlist",
    );

    drop(daemon);

    // Without the daemon, independent processes still serialize edits on disk.
    let barrier = Arc::new(Barrier::new(CLIENTS));
    let writers: Vec<_> = track_ids
        .iter()
        .take(CLIENTS)
        .map(|id| {
            let app_data = app_data.clone();
            let barrier = barrier.clone();
            let id = id.to_string();
            std::thread::spawn(move || {
                barrier.wait();
                json_stdout(
                    &run_cli(
                        &app_data,
                        &[
                            "--json",
                            "playlist",
                            "remove",
                            "Compartida",
                            "--tracks",
                            &id,
                        ],
                    ),
                    "one-shot remove",
                );
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }
    // The daemon is gone: reads fall back to one-shot SQLite without audio.
    let status = json_stdout(
        &run_cli(&app_data, &["--json", "status"]),
        "one-shot status after daemon",
    );
    assert_eq!(status["library"]["tracks"], TRACKS as u64);
    let listed = json_stdout(
        &run_cli(&app_data, &["--json", "playlist", "list"]),
        "one-shot playlists after daemon",
    );
    let custom = listed["custom"].as_array().unwrap();
    assert!(custom.iter().all(|p| p["name"] != "Cliente 0"));
    let shared = custom.iter().find(|p| p["name"] == "Compartida").unwrap();
    assert_eq!(
        shared["trackPaths"].as_array().unwrap().len(),
        TRACKS - CLIENTS
    );
}
