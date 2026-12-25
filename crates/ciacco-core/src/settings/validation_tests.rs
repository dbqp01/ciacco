use super::{SettingsCapabilities, SettingsStore};
use crate::contracts::{AppPaths, CoreError, CoreEvent, EventSink, NullEventSink, SettingsPatch};
use crate::models::{BloomIntensity, EqSettings, ReplayGainMode, SyncProfile};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{SystemTime, UNIX_EPOCH};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "ciacco-settings-validation-{label}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn paths(&self) -> AppPaths {
        AppPaths::from_root(self.path.join("app_data"), self.path.join("playlists"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct RecordingSink {
    settings_events: AtomicU64,
}

impl RecordingSink {
    fn new() -> Self {
        Self {
            settings_events: AtomicU64::new(0),
        }
    }

    fn count(&self) -> u64 {
        self.settings_events.load(Ordering::Relaxed)
    }
}

impl EventSink for RecordingSink {
    fn emit(&self, event: CoreEvent) {
        if matches!(event, CoreEvent::SettingsChanged) {
            self.settings_events.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn capabilities_with_devices(devices: &[&str]) -> SettingsCapabilities {
    SettingsCapabilities::from_output_devices(devices.iter().copied())
}

#[test]
fn validated_patch_canonicalizes_persists_and_returns_effective_state() {
    let dir = TempDir::new("persist");
    let paths = dir.paths();
    let sink = Arc::new(RecordingSink::new());
    let store = SettingsStore::load_or_default(&paths, sink.clone());
    let capabilities = capabilities_with_devices(&["Studio DAC", "Speakers"]);
    let patch: SettingsPatch = serde_json::from_str(
        r##"{
            "theme": " LiGhT ",
            "accentColor": "#AbC",
            "fallbackAccentColor": " #00FF88 ",
            "followAlbumCoverColor": false,
            "liteMode": true,
            "downloadLyricsOnline": false,
            "saveLyricsToLrc": true,
            "localLyricsRepair": false,
            "karaokeHeuristic": true,
            "bloomStyle": " Rorschach ",
            "bloomIntensity": "subtle",
            "volume": 0.42,
            "ambientVolume": 0.18,
            "outputDevice": " Studio DAC ",
            "infiniteQueue": false,
            "reducedMotion": true,
            "replaygainMode": "album",
            "autoCheckUpdates": false,
            "floatingPlayerEnabled": true,
            "pluginCatalogueOnline": false
        }"##,
    )
    .unwrap();

    let applied = store.patch_validated(patch, &capabilities).unwrap();
    assert_eq!(applied.settings.theme, "light");
    assert_eq!(applied.settings.accent_color, "#aabbcc");
    assert_eq!(applied.settings.fallback_accent_color, "#00ff88");
    assert!(!applied.settings.follow_album_cover_color);
    assert!(applied.settings.lite_mode);
    assert!(!applied.settings.download_lyrics_online);
    assert!(applied.settings.save_lyrics_to_lrc);
    assert!(!applied.settings.local_lyrics_repair);
    assert!(applied.settings.karaoke_heuristic);
    assert_eq!(applied.settings.bloom_style, "rorschach");
    assert_eq!(applied.settings.bloom_intensity, BloomIntensity::Subtle);
    assert!((applied.settings.volume - 0.42).abs() < 1e-6);
    assert!((applied.settings.ambient_volume - 0.18).abs() < 1e-6);
    assert_eq!(
        applied.settings.output_device.as_deref(),
        Some("Studio DAC")
    );
    assert!(!applied.settings.infinite_queue);
    assert!(applied.settings.reduced_motion);
    assert_eq!(applied.settings.replay_gain_mode, ReplayGainMode::Album);
    assert!(!applied.settings.auto_check_updates);
    assert!(applied.settings.floating_player_enabled);
    assert!(!applied.settings.plugin_catalogue_online);
    assert!(applied.player_changed);
    assert_eq!(sink.count(), 1);

    let reopened = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink)).get();
    assert_eq!(reopened.theme, applied.settings.theme);
    assert_eq!(reopened.accent_color, applied.settings.accent_color);
    assert_eq!(
        reopened.fallback_accent_color,
        applied.settings.fallback_accent_color
    );
    assert!(!reopened.follow_album_cover_color);
    assert!(reopened.lite_mode);
    assert!(!reopened.download_lyrics_online);
    assert!(!reopened.local_lyrics_repair);
    assert_eq!(reopened.bloom_style, "rorschach");
    assert_eq!(reopened.bloom_intensity, BloomIntensity::Subtle);
    assert!((reopened.volume - 0.42).abs() < 1e-6);
    assert_eq!(reopened.output_device.as_deref(), Some("Studio DAC"));
    assert!(!reopened.infinite_queue);
    assert_eq!(reopened.replay_gain_mode, ReplayGainMode::Album);
    assert!(!reopened.auto_check_updates);
    assert!(reopened.floating_player_enabled);
    assert!(!reopened.plugin_catalogue_online);
}

#[test]
fn validated_patch_rejects_invalid_values_without_partial_writes() {
    let dir = TempDir::new("reject");
    let paths = dir.paths();
    let sink = Arc::new(RecordingSink::new());
    let store = SettingsStore::load_or_default(&paths, sink.clone());
    let default_caps = SettingsCapabilities::default();
    store
        .patch_validated(
            SettingsPatch {
                theme: Some("dark".into()),
                accent_color: Some("#112233".into()),
                lite_mode: Some(false),
                volume: Some(0.4),
                ..Default::default()
            },
            &default_caps,
        )
        .unwrap();
    let before = serde_json::to_value(store.get()).unwrap();
    let before_bytes = fs::read(paths.settings_path()).unwrap();
    let before_events = sink.count();

    let mut invalid_eq = EqSettings::default();
    invalid_eq.bands[0] = 99.0;
    let mut nan_eq = EqSettings::default();
    nan_eq
        .parametric_bands
        .push(crate::models::ParametricFilter {
            gain_db: f32::NAN,
            ..Default::default()
        });
    let cases = vec![
        SettingsPatch {
            volume: Some(f32::NAN),
            ..Default::default()
        },
        SettingsPatch {
            ambient_volume: Some(1.1),
            ..Default::default()
        },
        SettingsPatch {
            crossfade_ms: Some(10_001),
            ..Default::default()
        },
        SettingsPatch {
            volume: Some(0.1),
            theme: Some("neon".into()),
            lite_mode: Some(true),
            ..Default::default()
        },
        SettingsPatch {
            accent_color: Some("red".into()),
            ..Default::default()
        },
        SettingsPatch {
            fallback_accent_color: Some("#12".into()),
            ..Default::default()
        },
        SettingsPatch {
            bloom_style: Some("disco".into()),
            ..Default::default()
        },
        SettingsPatch {
            controls_layout: Some(vec!["shuffle".into(), "shuffle".into()]),
            ..Default::default()
        },
        SettingsPatch {
            plugin_registries: Some(vec!["file:///tmp/registry.json".into()]),
            ..Default::default()
        },
        SettingsPatch {
            equalizer: Some(invalid_eq),
            ..Default::default()
        },
        SettingsPatch {
            equalizer: Some(nan_eq),
            ..Default::default()
        },
        SettingsPatch {
            equalizer: Some(EqSettings {
                preset: "   ".into(),
                ..Default::default()
            }),
            ..Default::default()
        },
        SettingsPatch {
            output_device: Some(Some("   ".into())),
            ..Default::default()
        },
    ];

    for patch in cases {
        let err = store.patch_validated(patch, &default_caps).unwrap_err();
        assert!(
            matches!(err, CoreError::InvalidArgument(_)),
            "unexpected error: {err}"
        );
        assert_eq!(serde_json::to_value(store.get()).unwrap(), before);
        assert_eq!(fs::read(paths.settings_path()).unwrap(), before_bytes);
        assert_eq!(sink.count(), before_events);
    }
}

#[test]
fn validated_patch_checks_output_device_capability_when_available() {
    let dir = TempDir::new("output-capability");
    let paths = dir.paths();
    let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));

    let unavailable = capabilities_with_devices(&["Speakers"]);
    let err = store
        .patch_validated(
            SettingsPatch {
                output_device: Some(Some("Studio DAC".into())),
                ..Default::default()
            },
            &unavailable,
        )
        .unwrap_err();
    assert!(matches!(err, CoreError::InvalidArgument(_)));
    assert_eq!(store.get().output_device, None);

    let available = capabilities_with_devices(&[" Speakers "]);
    let selected = store
        .patch_validated(
            SettingsPatch {
                output_device: Some(Some(" Speakers ".into())),
                ..Default::default()
            },
            &available,
        )
        .unwrap();
    assert_eq!(selected.settings.output_device.as_deref(), Some("Speakers"));

    let default_output = store
        .patch_validated(
            SettingsPatch {
                output_device: Some(None),
                ..Default::default()
            },
            &capabilities_with_devices(&[]),
        )
        .unwrap();
    assert_eq!(default_output.settings.output_device, None);

    // With no enumeration capability, a persisted name stays editable.
    let unchecked = store
        .patch_validated(
            SettingsPatch {
                output_device: Some(Some("Unplugged DAC".into())),
                ..Default::default()
            },
            &SettingsCapabilities::default(),
        )
        .unwrap();
    assert_eq!(
        unchecked.settings.output_device.as_deref(),
        Some("Unplugged DAC")
    );
}

#[test]
fn validated_patch_write_failure_keeps_state_permissions_and_events() {
    let dir = TempDir::new("write-failure");
    let paths = dir.paths();
    let sink = Arc::new(RecordingSink::new());
    let store = SettingsStore::load_or_default(&paths, sink.clone());
    let caps = SettingsCapabilities::default();
    let hooks = Arc::new(AtomicU64::new(0));
    let hook_counter = Arc::clone(&hooks);
    store.on_internet_disabled(move || {
        hook_counter.fetch_add(1, Ordering::Relaxed);
    });
    store
        .patch_validated(
            SettingsPatch {
                theme: Some("light".into()),
                volume: Some(0.31),
                lite_mode: Some(true),
                ..Default::default()
            },
            &caps,
        )
        .unwrap();
    let before = serde_json::to_value(store.get()).unwrap();
    let before_events = sink.count();
    let settings_path = paths.settings_path();
    fs::remove_file(&settings_path).unwrap();
    fs::create_dir(&settings_path).unwrap();
    fs::write(settings_path.join("keep"), b"occupied").unwrap();

    let err = store
        .patch_validated(
            SettingsPatch {
                volume: Some(0.6),
                theme: Some("dark".into()),
                lite_mode: Some(false),
                internet_enabled: Some(false),
                ..Default::default()
            },
            &caps,
        )
        .unwrap_err();
    assert!(matches!(err, CoreError::Io(_)), "unexpected error: {err}");
    assert_eq!(serde_json::to_value(store.get()).unwrap(), before);
    assert!(store.internet().enabled());
    assert_eq!(sink.count(), before_events);
    assert_eq!(hooks.load(Ordering::Relaxed), 0);
    let names: Vec<String> = fs::read_dir(&paths.app_data)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!names.iter().any(|name| name.ends_with(".tmp")));
}

#[test]
fn validated_patch_reports_player_effects_from_effective_diff() {
    let dir = TempDir::new("player-effect");
    let paths = dir.paths();
    let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
    let caps = SettingsCapabilities::default();

    let appearance = store
        .patch_validated(
            SettingsPatch {
                theme: Some("light".into()),
                lite_mode: Some(true),
                bloom_style: Some("lava".into()),
                download_lyrics_online: Some(false),
                local_lyrics_repair: Some(false),
                ..Default::default()
            },
            &caps,
        )
        .unwrap();
    assert!(!appearance.player_changed);

    let unchanged_volume = store
        .patch_validated(
            SettingsPatch {
                volume: Some(appearance.settings.volume),
                ..Default::default()
            },
            &caps,
        )
        .unwrap();
    assert!(!unchanged_volume.player_changed);

    for patch in [
        SettingsPatch {
            volume: Some(0.5),
            ..Default::default()
        },
        SettingsPatch {
            infinite_queue: Some(false),
            ..Default::default()
        },
        SettingsPatch {
            eq_enabled: Some(true),
            ..Default::default()
        },
    ] {
        let applied = store.patch_validated(patch, &caps).unwrap();
        assert!(applied.player_changed);
    }
}

#[test]
fn concurrent_validated_patches_preserve_other_fields() {
    let dir = TempDir::new("concurrent");
    let paths = dir.paths();
    let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
    let caps = SettingsCapabilities::default();
    let barrier = Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            barrier.wait();
            for index in 0..12 {
                let volume = if index == 11 {
                    0.37
                } else if index % 2 == 0 {
                    0.22
                } else {
                    0.66
                };
                store
                    .patch_validated(
                        SettingsPatch {
                            volume: Some(volume),
                            ..Default::default()
                        },
                        &caps,
                    )
                    .unwrap();
            }
        });
        scope.spawn(|| {
            barrier.wait();
            for index in 0..12 {
                let theme = if index == 11 {
                    "light"
                } else if index % 2 == 0 {
                    "dark"
                } else {
                    "system"
                };
                store
                    .patch_validated(
                        SettingsPatch {
                            theme: Some(theme.into()),
                            lite_mode: Some(index == 11),
                            ..Default::default()
                        },
                        &caps,
                    )
                    .unwrap();
            }
        });
    });

    let final_settings = store.get();
    assert!((final_settings.volume - 0.37).abs() < 1e-6);
    assert_eq!(final_settings.theme, "light");
    assert!(final_settings.lite_mode);
    let reopened = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink)).get();
    assert!((reopened.volume - 0.37).abs() < 1e-6);
    assert_eq!(reopened.theme, "light");
    assert!(reopened.lite_mode);
}

#[test]
fn legacy_patch_accepts_the_new_partial_fields_too() {
    let dir = TempDir::new("legacy-new-fields");
    let paths = dir.paths();
    let store = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink));
    let updated = store
        .patch(SettingsPatch {
            lite_mode: Some(true),
            download_lyrics_online: Some(false),
            bloom_intensity: Some(BloomIntensity::Off),
            auto_check_updates: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert!(updated.lite_mode);
    assert!(!updated.download_lyrics_online);
    assert_eq!(updated.bloom_intensity, BloomIntensity::Off);
    assert!(!updated.auto_check_updates);
}

#[test]
fn validated_patch_applies_sync_port_and_profile_and_reloads() {
    let dir = TempDir::new("sync-port-profile");
    let paths = dir.paths();
    let sink = Arc::new(RecordingSink::new());
    let store = SettingsStore::load_or_default(&paths, sink.clone());
    let caps = SettingsCapabilities::default();
    let token = store.ensure_sync_token().unwrap().sync_token;
    let events_before = sink.count();

    let applied = store
        .patch_validated(
            SettingsPatch {
                sync_port: Some(48_080),
                sync_profile: Some(SyncProfile::Compact256),
                ..Default::default()
            },
            &caps,
        )
        .unwrap();

    assert_eq!(applied.settings.sync_port, 48_080);
    assert_eq!(applied.settings.sync_profile, SyncProfile::Compact256);
    assert_eq!(applied.settings.sync_token, token);
    assert_eq!(sink.count(), events_before + 1);

    let reloaded = SettingsStore::load_or_default(&paths, Arc::new(NullEventSink)).get();
    assert_eq!(reloaded.sync_port, 48_080);
    assert_eq!(reloaded.sync_profile, SyncProfile::Compact256);
    assert_eq!(reloaded.sync_token, token);
}

#[test]
fn validated_patch_rejects_invalid_sync_port_without_mutation_or_event() {
    let dir = TempDir::new("sync-port-reject");
    let paths = dir.paths();
    let sink = Arc::new(RecordingSink::new());
    let store = SettingsStore::load_or_default(&paths, sink.clone());
    let caps = SettingsCapabilities::default();

    let applied = store
        .patch_validated(
            SettingsPatch {
                sync_port: Some(1024),
                sync_profile: Some(SyncProfile::Compact192),
                ..Default::default()
            },
            &caps,
        )
        .unwrap();
    assert_eq!(applied.settings.sync_port, 1024);
    assert_eq!(
        store
            .patch_validated(
                SettingsPatch {
                    sync_port: Some(65_535),
                    ..Default::default()
                },
                &caps,
            )
            .unwrap()
            .settings
            .sync_port,
        65_535
    );

    let before = serde_json::to_value(store.get()).unwrap();
    let before_bytes = fs::read(paths.settings_path()).unwrap();
    let before_events = sink.count();
    let err = store
        .patch_validated(
            SettingsPatch {
                sync_port: Some(1023),
                theme: Some("light".into()),
                ..Default::default()
            },
            &caps,
        )
        .unwrap_err();
    match err {
        CoreError::InvalidArgument(message) => {
            assert!(message.contains("1024"));
            assert!(message.contains("65535"));
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(serde_json::to_value(store.get()).unwrap(), before);
    assert_eq!(fs::read(paths.settings_path()).unwrap(), before_bytes);
    assert_eq!(sink.count(), before_events);
}

#[test]
fn permissive_patch_rejects_invalid_sync_settings_without_mutation_or_event() {
    let dir = TempDir::new("sync-permissive-reject");
    let paths = dir.paths();
    let sink = Arc::new(RecordingSink::new());
    let store = SettingsStore::load_or_default(&paths, sink.clone());
    store
        .patch(SettingsPatch {
            sync_port: Some(48_080),
            sync_profile: Some(SyncProfile::Compact192),
            ..Default::default()
        })
        .unwrap();

    let before = serde_json::to_value(store.get()).unwrap();
    let before_bytes = fs::read(paths.settings_path()).unwrap();
    let before_events = sink.count();
    for port in [0u16, 1, 1023] {
        let error = store
            .patch(SettingsPatch {
                sync_port: Some(port),
                theme: Some("light".into()),
                ..Default::default()
            })
            .unwrap_err();
        match error {
            CoreError::InvalidArgument(message) => {
                assert!(message.contains("1024"));
                assert!(message.contains("65535"));
            }
            other => panic!("unexpected error: {other}"),
        }
    }
    assert_eq!(serde_json::to_value(store.get()).unwrap(), before);
    assert_eq!(fs::read(paths.settings_path()).unwrap(), before_bytes);
    assert_eq!(sink.count(), before_events);
}

#[test]
fn settings_patch_sync_fields_use_camel_case_and_closed_profile() {
    let absent: SettingsPatch = serde_json::from_str("{}").unwrap();
    assert_eq!(absent.sync_port, None);
    assert_eq!(absent.sync_profile, None);

    let patch: SettingsPatch =
        serde_json::from_str(r#"{"syncPort":1024,"syncProfile":"compact192"}"#).unwrap();
    assert_eq!(patch.sync_port, Some(1024));
    assert_eq!(patch.sync_profile, Some(SyncProfile::Compact192));

    let upper: SettingsPatch =
        serde_json::from_str(r#"{"syncPort":65535,"syncProfile":"compact256"}"#).unwrap();
    assert_eq!(upper.sync_port, Some(65_535));
    assert_eq!(upper.sync_profile, Some(SyncProfile::Compact256));

    assert!(serde_json::from_str::<SettingsPatch>(r#"{"syncProfile":"compact128"}"#).is_err());
    assert!(serde_json::from_str::<SettingsPatch>(r#"{"syncPort":65536}"#).is_err());
}
