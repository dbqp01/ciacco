//! Native OS media controls integration:
//! - Desktop (Windows SMTC / Linux MPRIS / macOS) via `souvlaki`.
//! - Android via JNI bridge to `com.dbqp01.dafhi.PlaybackForegroundService`
//!   (`MediaSession` + `Notification.MediaStyle` + Bluetooth/lockscreen controls).
//!
//! Gracefully degrades with a warning log when running headless or when no platform
//! handle is available — never panics.

use std::ffi::c_void;
use std::sync::mpsc::Sender;

#[cfg(not(target_os = "android"))]
use std::panic::{self, AssertUnwindSafe};
#[cfg(not(target_os = "android"))]
use std::time::Duration;

#[cfg(not(target_os = "android"))]
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};

use crate::models::Track;

/// Media control events forwarded to the audio engine.
#[derive(Debug, Clone)]
pub enum MediaEvent {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    Seek(u64),
    SetVolume(f32),
}

impl MediaEvent {
    /// Name sent to the frontend once the engine has applied this event (Android only;
    /// desktop transport keys go straight to the frontend as `ui-*`).
    pub fn frontend_action(&self) -> Option<&'static str> {
        match self {
            Self::Play => Some("native-play"),
            Self::Pause => Some("native-pause"),
            Self::Toggle => Some("native-toggle"),
            Self::Stop => Some("native-stop"),
            Self::Next => Some("native-next"),
            Self::Previous => Some("native-previous"),
            Self::Seek(_) | Self::SetVolume(_) => None,
        }
    }
}

#[cfg(not(target_os = "android"))]
fn media_cover_url(raw: Option<&str>) -> Option<String> {
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.contains("://") || raw.starts_with("data:") {
        return Some(raw.to_string());
    }
    #[cfg(target_os = "windows")]
    {
        // souvlaki strips "file://" and passes the rest to GetFileFromPathAsync; a standard
        // file URL keeps a leading "/" before the drive letter, which Windows rejects (and a
        // failed SetThumbnail aborts the whole metadata update).
        Some(format!("file://{raw}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        tauri::Url::from_file_path(raw)
            .ok()
            .map(|url| url.to_string())
    }
}

#[cfg(all(test, target_os = "windows"))]
mod cover_url_tests {
    use super::media_cover_url;

    #[test]
    fn file_url_leaves_no_leading_slash_before_drive() {
        let url = media_cover_url(Some(r"C:\Music\cover.jpg")).unwrap();
        assert_eq!(url, r"file://C:\Music\cover.jpg");
    }
}

#[cfg(not(target_os = "android"))]
/// Safe wrapper around `souvlaki::MediaControls`.
pub struct OsMediaControls {
    controls: Option<MediaControls>,
}

#[cfg(not(target_os = "android"))]
impl OsMediaControls {
    /// Attempts to initialize OS media controls with an optional native window handle (`HWND` on Windows).
    /// Never panics; degrades gracefully if headless or platform handle is unavailable.
    pub fn try_new_with_hwnd(event_tx: Sender<MediaEvent>, hwnd: Option<*mut c_void>) -> Self {
        #[cfg(target_os = "windows")]
        if hwnd.is_none() {
            log::warn!(
                "[MediaControls] Windows SMTC requires a valid HWND; degrading gracefully without OS media controls"
            );
            return Self { controls: None };
        }

        let config = PlatformConfig {
            dbus_name: "ciacco",
            display_name: "Ciacco",
            hwnd,
        };

        // Defense-in-depth: guard against any platform panic inside souvlaki initialization.
        let init_result = panic::catch_unwind(AssertUnwindSafe(|| MediaControls::new(config)));

        let mut controls = match init_result {
            Ok(Ok(c)) => c,
            Ok(Err(err)) => {
                log::warn!(
                    "[MediaControls] OS media controls unavailable (degrading gracefully): {:?}",
                    err
                );
                return Self { controls: None };
            }
            Err(_) => {
                log::warn!(
                    "[MediaControls] OS media controls initialization panicked; degrading gracefully"
                );
                return Self { controls: None };
            }
        };

        if let Err(err) = controls.attach(move |event: MediaControlEvent| match event {
            // Desktop: the frontend drives all transport keys ("ui-*" actions run the real
            // command there). Sending them to the engine too raced the frontend's state read:
            // a paused->play key started audio while the UI stayed paused and stopped polling,
            // and the engine's Next played the preload before the frontend advanced again.
            MediaControlEvent::Play => crate::emit_media_control_action("ui-play"),
            MediaControlEvent::Pause => crate::emit_media_control_action("ui-pause"),
            MediaControlEvent::Toggle => crate::emit_media_control_action("ui-toggle"),
            MediaControlEvent::Stop => crate::emit_media_control_action("ui-stop"),
            MediaControlEvent::Next => crate::emit_media_control_action("next"),
            MediaControlEvent::Previous => crate::emit_media_control_action("previous"),
            MediaControlEvent::SetPosition(pos) => {
                let _ = event_tx.send(MediaEvent::Seek(pos.0.as_millis() as u64));
            }
            MediaControlEvent::SetVolume(vol) => {
                let _ = event_tx.send(MediaEvent::SetVolume(vol as f32));
            }
            _ => {}
        }) {
            log::warn!("[MediaControls] Failed to attach event handler: {:?}", err);
            return Self { controls: None };
        }

        log::info!("[MediaControls] Native OS media controls initialized");
        Self {
            controls: Some(controls),
        }
    }

    pub fn update_now_playing(
        &mut self,
        track: &Track,
        is_playing: bool,
        is_paused: bool,
        position_ms: u64,
    ) {
        self.set_metadata(track);
        self.update_playback(is_playing, is_paused, position_ms);
    }

    fn set_metadata(&mut self, track: &Track) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };

        let artist = if track.artists.is_empty() {
            None
        } else {
            Some(track.artists.join(", "))
        };
        let album = if track.album_title.is_empty() {
            None
        } else {
            Some(track.album_title.as_str())
        };
        let duration = if track.duration_ms > 0 {
            Some(Duration::from_millis(track.duration_ms))
        } else {
            None
        };
        let title = if track.title.is_empty() {
            track.file_name.as_str()
        } else {
            track.title.as_str()
        };

        // `artwork_id` is a resolved filesystem path here; souvlaki requires a URL.
        let cover = media_cover_url(track.artwork_id.as_deref());
        let metadata = MediaMetadata {
            title: Some(title),
            album,
            artist: artist.as_deref(),
            cover_url: cover.as_deref(),
            duration,
        };

        if let Err(err) = controls.set_metadata(metadata) {
            log::warn!("[MediaControls] Failed to update metadata: {:?}", err);
        }
    }

    pub fn update_playback(&mut self, is_playing: bool, is_paused: bool, position_ms: u64) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };

        let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
        let status = if is_playing {
            MediaPlayback::Playing { progress }
        } else if is_paused {
            MediaPlayback::Paused { progress }
        } else {
            MediaPlayback::Stopped
        };

        if let Err(err) = controls.set_playback(status) {
            log::warn!("[MediaControls] Failed to update playback state: {:?}", err);
        }
    }
}

#[cfg(target_os = "android")]
mod android_impl {
    use super::*;
    use std::path::Path;
    use std::sync::{Mutex, OnceLock};

    use jni::objects::{GlobalRef, JClass, JObject, JValue};
    use jni::sys::{jboolean, jclass, jint, jlong};
    use jni::{JNIEnv, JavaVM};

    static ANDROID_EVENT_TX: OnceLock<Mutex<Option<Sender<MediaEvent>>>> = OnceLock::new();
    static SERVICE_CLASS_REF: OnceLock<GlobalRef> = OnceLock::new();

    const SERVICE_CLASS_DOT: &str = "com.dbqp01.dafhi.PlaybackForegroundService";
    const UPDATE_METHOD_SIG: &str =
        "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZJJ)V";

    /// Native Android media controls bridge driving `PlaybackForegroundService`
    /// (`MediaSession` + `Notification.MediaStyle` + audio focus + lockscreen controls).
    pub struct OsMediaControls {
        title: String,
        artist: String,
        album: String,
        artwork_path: String,
        duration_ms: u64,
        is_playing: bool,
        is_paused: bool,
        position_ms: u64,
    }

    impl OsMediaControls {
        pub fn try_new_with_hwnd(event_tx: Sender<MediaEvent>, _hwnd: Option<*mut c_void>) -> Self {
            let lock = ANDROID_EVENT_TX.get_or_init(|| Mutex::new(None));
            if let Ok(mut guard) = lock.lock() {
                *guard = Some(event_tx);
            }
            log::info!("[MediaControls] Android MediaSession JNI bridge initialized");
            Self {
                title: String::new(),
                artist: String::new(),
                album: String::new(),
                artwork_path: String::new(),
                duration_ms: 0,
                is_playing: false,
                is_paused: false,
                position_ms: 0,
            }
        }

        pub fn update_now_playing(
            &mut self,
            track: &Track,
            is_playing: bool,
            is_paused: bool,
            position_ms: u64,
        ) {
            self.set_metadata_fields(track);
            self.is_playing = is_playing;
            self.is_paused = is_paused;
            self.position_ms = position_ms;
            self.push_to_android();
        }

        fn set_metadata_fields(&mut self, track: &Track) {
            self.title = if track.title.is_empty() {
                track.file_name.clone()
            } else {
                track.title.clone()
            };
            self.artist = track.artists.join(", ");
            self.album = track.album_title.clone();
            self.artwork_path = resolve_android_artwork_path(track.artwork_id.as_deref());
            self.duration_ms = track.duration_ms;
        }

        pub fn update_playback(&mut self, is_playing: bool, is_paused: bool, position_ms: u64) {
            self.is_playing = is_playing;
            self.is_paused = is_paused;
            self.position_ms = position_ms;
            self.push_to_android();
        }

        fn push_to_android(&self) {
            let ctx = ndk_context::android_context();
            let vm_ptr = ctx.vm();
            let context_ptr = ctx.context();
            if vm_ptr.is_null() || context_ptr.is_null() {
                log::warn!("[MediaControls] Android ndk_context not initialized yet");
                return;
            }

            let vm = match unsafe { JavaVM::from_raw(vm_ptr.cast()) } {
                Ok(vm) => vm,
                Err(err) => {
                    log::warn!("[MediaControls] Failed to obtain JavaVM: {err}");
                    return;
                }
            };

            let mut env = match vm.attach_current_thread() {
                Ok(env) => env,
                Err(err) => {
                    log::warn!("[MediaControls] Failed to attach JNI thread: {err}");
                    return;
                }
            };

            if let Err(err) = self.invoke_update_from_rust(&mut env, context_ptr) {
                log::warn!("[MediaControls] JNI updateFromRust failed: {err}");
                clear_jni_exception(&mut env);
            }
        }

        fn invoke_update_from_rust(
            &self,
            env: &mut JNIEnv<'_>,
            context_ptr: *mut c_void,
        ) -> Result<(), String> {
            let context_obj = unsafe { JObject::from_raw(context_ptr.cast()) };
            let service_cls_ref = get_or_load_service_class(env, &context_obj)?;

            let title_j = env
                .new_string(&self.title)
                .map_err(|e| format!("new_string(title): {e}"))?;
            let artist_j = env
                .new_string(&self.artist)
                .map_err(|e| format!("new_string(artist): {e}"))?;
            let album_j = env
                .new_string(&self.album)
                .map_err(|e| format!("new_string(album): {e}"))?;
            let artwork_j = env
                .new_string(&self.artwork_path)
                .map_err(|e| format!("new_string(artwork_path): {e}"))?;

            let cls = unsafe { JClass::from_raw(service_cls_ref.as_raw() as jclass) };
            let is_playing_j: jboolean = if self.is_playing { 1 } else { 0 };
            let is_paused_j: jboolean = if self.is_paused { 1 } else { 0 };

            env.call_static_method(
                &cls,
                "updateFromRust",
                UPDATE_METHOD_SIG,
                &[
                    JValue::Object(&context_obj),
                    JValue::Object(&title_j),
                    JValue::Object(&artist_j),
                    JValue::Object(&album_j),
                    JValue::Object(&artwork_j),
                    JValue::Bool(is_playing_j),
                    JValue::Bool(is_paused_j),
                    JValue::Long(self.position_ms as jlong),
                    JValue::Long(self.duration_ms as jlong),
                ],
            )
            .map_err(|e| format!("call_static_method(updateFromRust): {e}"))?;

            clear_jni_exception(env);
            Ok(())
        }
    }

    fn resolve_android_artwork_path(raw: Option<&str>) -> String {
        let Some(id) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
            return String::new();
        };
        let p = Path::new(id);
        if p.is_absolute() {
            return id.to_string();
        }
        if let Some(app_dir) = crate::app_data_dir_cached() {
            let file_name = if id.ends_with(".jpg") || id.ends_with(".jpeg") || id.ends_with(".png")
            {
                id.to_string()
            } else {
                format!("{id}.jpg")
            };
            return app_dir
                .join("Cache")
                .join("CoverArt")
                .join(file_name)
                .to_string_lossy()
                .into_owned();
        }
        id.to_string()
    }

    /// Loads `PlaybackForegroundService` via the app `Context`'s `ClassLoader`
    /// (required from native Rust background threads where `FindClass` uses the
    /// boot classloader and cannot see app classes) and caches a `GlobalRef`.
    fn get_or_load_service_class<'a>(
        env: &mut JNIEnv<'a>,
        context_obj: &JObject<'a>,
    ) -> Result<&'static GlobalRef, String> {
        if let Some(cached) = SERVICE_CLASS_REF.get() {
            return Ok(cached);
        }

        let class_loader = env
            .call_method(
                context_obj,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                &[],
            )
            .and_then(|v| v.l())
            .map_err(|e| format!("getClassLoader failed: {e}"))?;

        let class_name = env
            .new_string(SERVICE_CLASS_DOT)
            .map_err(|e| format!("new_string(class_name): {e}"))?;

        let loaded_cls = env
            .call_method(
                &class_loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&class_name)],
            )
            .and_then(|v| v.l())
            .map_err(|e| format!("loadClass({SERVICE_CLASS_DOT}) failed: {e}"))?;

        let global = env
            .new_global_ref(loaded_cls)
            .map_err(|e| format!("new_global_ref failed: {e}"))?;

        let _ = SERVICE_CLASS_REF.set(global);
        SERVICE_CLASS_REF
            .get()
            .ok_or_else(|| "Failed to retrieve cached service class".to_string())
    }

    fn clear_jni_exception(env: &mut JNIEnv<'_>) {
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
    }

    /// JNI callback invoked by `PlaybackForegroundService.nativeOnMediaAction(action, seekMs)`.
    ///
    /// Action codes:
    /// - `1` = Play
    /// - `2` = Pause
    /// - `3` = Toggle
    /// - `4` = Stop
    /// - `5` = Next
    /// - `6` = Previous
    /// - `7` = Seek (`seek_ms`)
    #[no_mangle]
    pub extern "system" fn Java_com_dbqp01_dafhi_PlaybackForegroundService_nativeOnMediaAction(
        _env: JNIEnv,
        _class: JClass,
        action: jint,
        seek_ms: jlong,
    ) {
        // The audio worker tells the frontend after it has applied the event (see
        // `MediaEvent::frontend_action`), so the frontend never reads the pre-event state.
        let event = match action {
            1 => Some(MediaEvent::Play),
            2 => Some(MediaEvent::Pause),
            3 => Some(MediaEvent::Toggle),
            4 => Some(MediaEvent::Stop),
            5 => Some(MediaEvent::Next),
            6 => Some(MediaEvent::Previous),
            7 => Some(MediaEvent::Seek(seek_ms.max(0) as u64)),
            _ => {
                log::warn!("[MediaControls] Unknown Android media action code: {action}");
                None
            }
        };

        if let Some(ev) = event {
            if let Some(lock) = ANDROID_EVENT_TX.get() {
                if let Ok(guard) = lock.lock() {
                    if let Some(tx) = guard.as_ref() {
                        let _ = tx.send(ev);
                    }
                }
            }
        }
    }
}

#[cfg(target_os = "android")]
pub use android_impl::{
    Java_com_dbqp01_dafhi_PlaybackForegroundService_nativeOnMediaAction, OsMediaControls,
};
