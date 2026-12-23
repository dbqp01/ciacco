//! Sandboxed JavaScript plugin provider powered by pure-Rust `boa_engine`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use boa_engine::builtins::error::Error as BoaError;
use boa_engine::object::ObjectInitializer;
use boa_engine::property::Attribute;
use boa_engine::{
    js_string, Context, JsArgs, JsError, JsNativeError, JsResult, JsValue, NativeFunction, Source,
};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, LOCATION};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::contracts::{CoreError, CoreResult};
use crate::network::{run_optional, InternetLease};

use super::manifest::{is_safe_stream_url, is_url_allowed, PluginManifest};
use super::{
    plugin_http_client, run_plugin_async, PluginAlbumDetail, PluginArtistDetail,
    PluginArtistTracksPage, PluginHealth, PluginHomeFeed, PluginLyrics, PluginPlaylistDetail,
    PluginPlaylistsPage, PluginProvider, PluginRelated, PluginSearchResult,
    PluginSubscriptionsPage, PluginTracksPage, ResolvedStream,
};

const DEFAULT_LOOP_ITERATION_LIMIT: u64 = 200_000;
const DEFAULT_RECURSION_LIMIT: usize = 128;
const MAX_FETCH_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_FETCH_REDIRECTS: usize = 3;
const MAX_STORAGE_BYTES: usize = 1024 * 1024;

const SESSION_PLUGIN_ERROR: &str = "No se pudo completar la operación en esta fuente.";
const SESSION_PLUGIN_NOTICES: [(&str, &str); 4] = [
    (
        "rate_limited",
        "La fuente recibió demasiadas solicitudes. Espera un momento antes de volver a intentar.",
    ),
    (
        "temporarily_unavailable",
        "La fuente no está disponible temporalmente. Inténtalo más tarde.",
    ),
    (
        "not_available",
        "El contenido no está disponible en esta fuente.",
    ),
    (
        "restricted",
        "La fuente restringe el acceso a este contenido.",
    ),
];

fn session_method_error(error: &JsError) -> CoreError {
    let notice = (|| {
        // `throw new Error(code)` carries an opaque JS Error object in Boa's
        // VM. Inspect its own data descriptor; using .get() or .try_native()
        // here could run plugin accessors, and formatting may expose payloads.
        let object = error.as_opaque()?.as_object()?;
        if !object.is::<BoaError>() {
            return None;
        }
        let descriptor = object
            .try_borrow()
            .ok()?
            .properties()
            .get(&js_string!("message").into())?;
        let message = descriptor.value()?.as_string()?;
        SESSION_PLUGIN_NOTICES
            .into_iter()
            .find_map(|(code, notice)| (message == code).then_some(notice))
    })();
    CoreError::Internal(notice.unwrap_or(SESSION_PLUGIN_ERROR).into())
}

static STORAGE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

// Boa invokes its host callbacks on the same thread as `call_method`.
// Keep the Rust-only permission outside the VM's GC and restore any outer scope.
thread_local! {
    static INTERNET: RefCell<Option<InternetLease>> = const { RefCell::new(None) };
}

struct InternetScope(Option<InternetLease>);

impl Drop for InternetScope {
    fn drop(&mut self) {
        INTERNET.replace(self.0.take());
    }
}

fn storage_lock() -> &'static Mutex<()> {
    STORAGE_LOCK.get_or_init(|| Mutex::new(()))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsFetchOptions {
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    headers: HashMap<String, String>,
    #[serde(default)]
    body: Option<String>,
}

/// Executes a plugin's `index.js` inside a fresh `boa_engine::Context` per call.
pub struct JsPluginProvider {
    plugin_dir: PathBuf,
    manifest: PluginManifest,
    script: String,
    encoded_config: BTreeMap<String, String>,
    loop_iteration_limit: u64,
    internet: Option<InternetLease>,
}

impl JsPluginProvider {
    pub fn new(
        plugin_dir: PathBuf,
        manifest: PluginManifest,
        config: HashMap<String, Value>,
    ) -> CoreResult<Self> {
        let entry_path = plugin_dir.join(&manifest.entry);
        let script = fs::read_to_string(&entry_path).map_err(|err| {
            CoreError::Internal(format!(
                "Failed reading JS entry '{}' for '{}': {err}",
                entry_path.display(),
                manifest.id
            ))
        })?;
        let mut encoded_config = BTreeMap::new();
        for (k, v) in config {
            if let Ok(encoded) = serde_json::to_string(&v) {
                encoded_config.insert(k, encoded);
            }
        }
        Ok(Self {
            plugin_dir,
            manifest,
            script,
            encoded_config,
            loop_iteration_limit: DEFAULT_LOOP_ITERATION_LIMIT,
            internet: None,
        })
    }

    pub(super) fn with_internet(mut self, internet: InternetLease) -> Self {
        self.internet = Some(internet);
        self
    }

    #[cfg(test)]
    pub(crate) fn with_loop_limit(mut self, limit: u64) -> Self {
        self.loop_iteration_limit = limit;
        self
    }

    fn non_method_error(&self, legacy: impl FnOnce() -> CoreError) -> CoreError {
        if self.manifest.session_only {
            CoreError::Internal(SESSION_PLUGIN_ERROR.into())
        } else {
            legacy()
        }
    }

    fn call_method<T: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        args: &[Value],
    ) -> CoreResult<T> {
        if let Some(internet) = &self.internet {
            internet.check()?;
        }
        let _internet_scope = InternetScope(INTERNET.replace(self.internet.clone()));
        let mut ctx = Context::default();
        ctx.runtime_limits_mut()
            .set_loop_iteration_limit(self.loop_iteration_limit);
        ctx.runtime_limits_mut()
            .set_recursion_limit(DEFAULT_RECURSION_LIMIT);

        register_ciacco_host(
            &mut ctx,
            &self.plugin_dir,
            &self.manifest,
            &self.encoded_config,
        )
        .map_err(|err| self.non_method_error(|| err))?;

        ctx.eval(Source::from_bytes(self.script.as_bytes()))
            .map_err(|err| {
                self.non_method_error(|| {
                    CoreError::Internal(format!(
                        "Plugin '{}' failed loading '{}': {err}",
                        self.manifest.id, self.manifest.entry
                    ))
                })
            })?;

        let global = ctx.global_object();
        let plugin_val = global.get(js_string!("plugin"), &mut ctx).map_err(|err| {
            self.non_method_error(|| {
                CoreError::Internal(format!(
                    "Plugin '{}' failed reading globalThis.plugin: {err}",
                    self.manifest.id
                ))
            })
        })?;
        let plugin_obj = plugin_val.as_object().ok_or_else(|| {
            self.non_method_error(|| {
                CoreError::Internal(format!(
                    "Plugin '{}' must define globalThis.plugin object",
                    self.manifest.id
                ))
            })
        })?;

        let func_val = plugin_obj
            .get(js_string!(method), &mut ctx)
            .map_err(|err| {
                self.non_method_error(|| {
                    CoreError::Internal(format!(
                        "Plugin '{}' failed accessing method '{method}': {err}",
                        self.manifest.id
                    ))
                })
            })?;
        if func_val.is_undefined() || func_val.is_null() {
            return Err(self.non_method_error(|| {
                CoreError::InvalidArgument(format!(
                    "Plugin '{}' does not implement '{method}'",
                    self.manifest.id
                ))
            }));
        }
        let func_obj = func_val.as_object().ok_or_else(|| {
            self.non_method_error(|| {
                CoreError::Internal(format!(
                    "Plugin '{}' property '{method}' is not callable",
                    self.manifest.id
                ))
            })
        })?;

        let mut js_args = Vec::with_capacity(args.len());
        for arg in args {
            let converted = JsValue::from_json(arg, &mut ctx).map_err(|err| {
                self.non_method_error(|| {
                    CoreError::Internal(format!("Failed converting JS arg: {err}"))
                })
            })?;
            js_args.push(converted);
        }

        let this_val = JsValue::from(plugin_obj);
        let result = func_obj
            .call(&this_val, &js_args, &mut ctx)
            .map_err(|err| {
                if self.manifest.session_only {
                    session_method_error(&err)
                } else {
                    CoreError::Internal(format!(
                        "Plugin '{}' JS error in '{method}': {err}",
                        self.manifest.id
                    ))
                }
            })?;

        let json = result
            .to_json(&mut ctx)
            .map_err(|err| {
                self.non_method_error(|| {
                    CoreError::Internal(format!(
                        "Plugin '{}' returned non-JSON value in '{method}': {err}",
                        self.manifest.id
                    ))
                })
            })?
            .unwrap_or(Value::Null);

        if let Some(internet) = &self.internet {
            internet.check()?;
        }
        serde_json::from_value(json).map_err(|err| {
            self.non_method_error(|| {
                CoreError::Internal(format!(
                    "Plugin '{}' returned invalid payload for '{method}': {err}",
                    self.manifest.id
                ))
            })
        })
    }
}

impl JsPluginProvider {
    fn resolve_media(
        &self,
        remote_id: &str,
        quality: Option<&str>,
        fresh: bool,
    ) -> CoreResult<ResolvedStream> {
        let mut args = vec![
            Value::String(remote_id.to_owned()),
            quality.map_or(Value::Null, |v| Value::String(v.to_owned())),
        ];
        if fresh {
            args.push(serde_json::json!({"forceRefresh": true}));
        }
        let resolved: ResolvedStream = self.call_method("resolveStream", &args)?;
        if !is_safe_stream_url(&resolved.url, self.manifest.allow_localhost) {
            return Err(self.non_method_error(|| {
                CoreError::InvalidArgument(format!(
                    "Plugin '{}' resolved disallowed stream URL",
                    self.manifest.id
                ))
            }));
        }
        Ok(resolved)
    }
}

impl PluginProvider for JsPluginProvider {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn get_health(&self) -> CoreResult<PluginHealth> {
        self.call_method("getHealth", &[])
    }

    fn get_home(&self) -> CoreResult<PluginHomeFeed> {
        self.call_method("getHome", &[])
    }

    fn search(&self, query: &str, kind: &str, page: u32) -> CoreResult<PluginSearchResult> {
        self.call_method(
            "search",
            &[
                Value::String(query.to_string()),
                Value::String(kind.to_string()),
                Value::from(page),
            ],
        )
    }

    fn resolve_stream(&self, remote_id: &str, quality: Option<&str>) -> CoreResult<ResolvedStream> {
        self.resolve_media(remote_id, quality, false)
    }

    fn resolve_stream_fresh(
        &self,
        remote_id: &str,
        quality: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        self.resolve_media(remote_id, quality, true)
    }

    fn get_album(&self, remote_id: &str) -> CoreResult<PluginAlbumDetail> {
        self.call_method("getAlbum", &[Value::String(remote_id.to_string())])
    }

    fn get_playlist(&self, remote_id: &str) -> CoreResult<PluginPlaylistDetail> {
        self.call_method("getPlaylist", &[Value::String(remote_id.to_string())])
    }

    fn get_artist(&self, remote_id: &str) -> CoreResult<PluginArtistDetail> {
        self.call_method("getArtist", &[Value::String(remote_id.to_string())])
    }

    fn get_artist_tracks(&self, remote_id: &str, page: u32) -> CoreResult<PluginArtistTracksPage> {
        self.call_method(
            "getArtistTracks",
            &[Value::String(remote_id.to_string()), Value::from(page)],
        )
    }

    fn get_radio(&self, kind: &str, remote_id: &str, page: u32) -> CoreResult<PluginTracksPage> {
        self.call_method(
            "getRadio",
            &[
                Value::String(kind.to_string()),
                Value::String(remote_id.to_string()),
                Value::from(page),
            ],
        )
    }

    fn get_related(&self, remote_id: &str) -> CoreResult<PluginRelated> {
        self.call_method("getRelated", &[Value::String(remote_id.to_string())])
    }

    fn get_lyrics(&self, remote_id: &str) -> CoreResult<PluginLyrics> {
        self.call_method("getLyrics", &[Value::String(remote_id.to_string())])
    }

    fn list_user_playlists(&self, page: u32) -> CoreResult<PluginPlaylistsPage> {
        self.call_method("listUserPlaylists", &[Value::from(page)])
    }

    fn get_likes(&self, page: u32) -> CoreResult<PluginTracksPage> {
        self.call_method("getLikes", &[Value::from(page)])
    }

    fn get_subscriptions(&self, page: u32) -> CoreResult<PluginSubscriptionsPage> {
        self.call_method("getSubscriptions", &[Value::from(page)])
    }
}

fn register_ciacco_host(
    ctx: &mut Context,
    plugin_dir: &Path,
    manifest: &PluginManifest,
    encoded_config: &BTreeMap<String, String>,
) -> CoreResult<()> {
    let storage_path = plugin_dir
        .join(".storage.json")
        .to_string_lossy()
        .into_owned();
    let fetch_caps = (
        manifest.id.clone(),
        manifest.allowed_domains.clone(),
        manifest.allow_localhost,
    );

    let fetch_fn = NativeFunction::from_copy_closure_with_captures(
        |_this, args, (plugin_id, allowed_domains, allow_localhost), ctx| {
            let url = js_arg_string(args.get_or_undefined(0), ctx)?;
            let opts = parse_fetch_opts(args.get_or_undefined(1), ctx)?;
            let response =
                execute_sandboxed_fetch(plugin_id, &url, opts, allowed_domains, *allow_localhost)?;
            JsValue::from_json(&response, ctx)
        },
        fetch_caps,
    );
    let http_obj = ObjectInitializer::new(ctx)
        .function(fetch_fn, js_string!("fetch"), 2)
        .build();

    let cfg_get_fn = NativeFunction::from_copy_closure_with_captures(
        |_this, args, config_map, ctx| {
            let key = js_arg_string(args.get_or_undefined(0), ctx)?;
            match config_map.get(&key) {
                Some(raw_json) => {
                    let parsed: Value = serde_json::from_str(raw_json).unwrap_or(Value::Null);
                    JsValue::from_json(&parsed, ctx)
                }
                None => Ok(JsValue::null()),
            }
        },
        encoded_config.clone(),
    );
    let config_obj = ObjectInitializer::new(ctx)
        .function(cfg_get_fn, js_string!("get"), 1)
        .build();

    let storage_get_fn = NativeFunction::from_copy_closure_with_captures(
        |_this, args, storage_path, ctx| {
            let key = js_arg_string(args.get_or_undefined(0), ctx)?;
            let val = read_storage_key(Path::new(storage_path), &key)?;
            JsValue::from_json(&val, ctx)
        },
        storage_path.clone(),
    );
    let storage_set_fn = NativeFunction::from_copy_closure_with_captures(
        |_this, args, storage_path, ctx| {
            let key = js_arg_string(args.get_or_undefined(0), ctx)?;
            let val = args
                .get_or_undefined(1)
                .to_json(ctx)?
                .unwrap_or(Value::Null);
            write_storage_key(Path::new(storage_path), &key, val)?;
            Ok(JsValue::undefined())
        },
        storage_path,
    );
    let storage_obj = ObjectInitializer::new(ctx)
        .function(storage_get_fn, js_string!("get"), 1)
        .function(storage_set_fn, js_string!("set"), 2)
        .build();

    let log_fn = NativeFunction::from_copy_closure_with_captures(
        |_this, args, (plugin_id, session_only), ctx| {
            if *session_only {
                return Ok(JsValue::undefined());
            }
            let level = js_arg_string(args.get_or_undefined(0), ctx)?;
            let msg = js_arg_string(args.get_or_undefined(1), ctx)?;
            match level.to_ascii_lowercase().as_str() {
                "error" => log::error!("[plugin:{plugin_id}] {msg}"),
                "warn" => log::warn!("[plugin:{plugin_id}] {msg}"),
                "debug" => log::debug!("[plugin:{plugin_id}] {msg}"),
                _ => log::info!("[plugin:{plugin_id}] {msg}"),
            }
            Ok(JsValue::undefined())
        },
        (manifest.id.clone(), manifest.session_only),
    );

    let mut ciacco = ObjectInitializer::new(ctx);
    ciacco
        .property(js_string!("http"), http_obj, Attribute::READONLY)
        .property(js_string!("config"), config_obj, Attribute::READONLY)
        .property(
            js_string!("sessionOnly"),
            manifest.session_only,
            Attribute::READONLY,
        )
        .function(log_fn, js_string!("log"), 2);
    if !manifest.session_only {
        ciacco.property(js_string!("storage"), storage_obj, Attribute::READONLY);
    }
    let ciacco_obj = ciacco.build();

    ctx.register_global_property(js_string!("ciacco"), ciacco_obj, Attribute::READONLY)
        .map_err(|err| CoreError::Internal(format!("Failed registering JS host API: {err}")))?;
    Ok(())
}

fn js_arg_string(val: &JsValue, ctx: &mut Context) -> JsResult<String> {
    if val.is_undefined() || val.is_null() {
        return Ok(String::new());
    }
    Ok(val.to_string(ctx)?.to_std_string_escaped())
}

fn parse_fetch_opts(val: &JsValue, ctx: &mut Context) -> JsResult<JsFetchOptions> {
    if val.is_undefined() || val.is_null() {
        return Ok(JsFetchOptions::default());
    }
    let json = if let Some(s) = val.as_string() {
        serde_json::from_str::<Value>(&s.to_std_string_escaped()).map_err(|err| {
            JsNativeError::error().with_message(format!("Invalid fetch options JSON: {err}"))
        })?
    } else {
        val.to_json(ctx)?.unwrap_or(Value::Null)
    };
    if json.is_null() {
        return Ok(JsFetchOptions::default());
    }
    serde_json::from_value(json).map_err(|err| {
        JsNativeError::error()
            .with_message(format!("Invalid fetch options: {err}"))
            .into()
    })
}

fn execute_sandboxed_fetch(
    plugin_id: &str,
    url: &str,
    opts: JsFetchOptions,
    allowed_domains: &[String],
    allow_localhost: bool,
) -> JsResult<Value> {
    if !is_url_allowed(url, allowed_domains, allow_localhost) {
        return Err(JsNativeError::error()
            .with_message(format!(
                "Plugin '{plugin_id}' blocked outbound request outside allowedDomains"
            ))
            .into());
    }

    let method = match opts.method.as_deref() {
        None => Method::GET,
        Some(raw) => Method::from_bytes(raw.trim().to_ascii_uppercase().as_bytes())
            .map_err(|_| JsNativeError::error().with_message("Unsupported HTTP method"))?,
    };
    let mut header_map = HeaderMap::new();
    for (k, v) in opts.headers {
        let name = HeaderName::from_bytes(k.trim().as_bytes()).map_err(|_| {
            JsNativeError::error().with_message(format!("Invalid HTTP header '{k}'"))
        })?;
        let val = HeaderValue::from_str(&v).map_err(|_| {
            JsNativeError::error().with_message(format!("Invalid value for header '{name}'"))
        })?;
        header_map.insert(name, val);
    }

    let domains = allowed_domains.to_vec();
    let initial_url = url.to_string();
    let body = opts.body;

    let internet = INTERNET.with_borrow(Clone::clone);
    run_plugin_async(run_optional(internet, async move {
        let client = plugin_http_client()?;
        let mut current_url = initial_url;
        let mut current_method = method;
        let mut current_body = body;

        for hop in 0..=MAX_FETCH_REDIRECTS {
            let mut req = client
                .request(current_method.clone(), &current_url)
                .headers(header_map.clone());
            if let Some(ref b) = current_body {
                req = req.body(b.clone());
            }
            let resp = req
                .send()
                .await
                .map_err(|err| CoreError::Internal(format!("HTTP fetch failed: {err}")))?;

            if resp.status().is_redirection() {
                if hop == MAX_FETCH_REDIRECTS {
                    return Err(CoreError::Internal("Too many HTTP redirects".into()));
                }
                let Some(loc) = resp.headers().get(LOCATION).and_then(|v| v.to_str().ok()) else {
                    return Err(CoreError::Internal(
                        "Redirect missing Location header".into(),
                    ));
                };
                let base = reqwest::Url::parse(&current_url)
                    .map_err(|err| CoreError::InvalidArgument(err.to_string()))?;
                let next_url = base
                    .join(loc)
                    .map_err(|err| CoreError::InvalidArgument(err.to_string()))?
                    .to_string();
                if !is_url_allowed(&next_url, &domains, allow_localhost) {
                    return Err(CoreError::InvalidArgument(
                        "HTTP redirect target is outside allowedDomains".into(),
                    ));
                }
                if matches!(resp.status().as_u16(), 301..=303) {
                    current_method = Method::GET;
                    current_body = None;
                }
                current_url = next_url;
                continue;
            }

            let status = resp.status().as_u16();
            let ok = resp.status().is_success();
            let mut resp_headers = Map::new();
            for (k, v) in resp.headers() {
                if let Ok(text) = v.to_str() {
                    resp_headers.insert(k.as_str().to_string(), Value::String(text.to_string()));
                }
            }
            let bytes = crate::http_util::body_limited(resp, MAX_FETCH_BODY_BYTES)
                .await
                .ok_or_else(|| CoreError::Internal("HTTP response exceeded 4 MiB cap".into()))?;
            let body_text = String::from_utf8_lossy(&bytes).into_owned();
            return Ok(serde_json::json!({
                "status": status,
                "ok": ok,
                "headers": resp_headers,
                "body": body_text,
            }));
        }

        Err(CoreError::Internal("Unexpected redirect loop".into()))
    }))
    .map_err(|err| JsNativeError::error().with_message(err.to_string()).into())
}

fn read_storage_key(path: &Path, key: &str) -> JsResult<Value> {
    let _guard = storage_lock()
        .lock()
        .map_err(|_| JsNativeError::error().with_message("Plugin storage lock poisoned"))?;
    let map: Map<String, Value> = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    Ok(map.get(key).cloned().unwrap_or(Value::Null))
}

fn write_storage_key(path: &Path, key: &str, val: Value) -> JsResult<()> {
    let _guard = storage_lock()
        .lock()
        .map_err(|_| JsNativeError::error().with_message("Plugin storage lock poisoned"))?;
    let mut map: Map<String, Value> = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    if val.is_null() {
        map.remove(key);
    } else {
        map.insert(key.to_string(), val);
    }
    let serialized = serde_json::to_string(&Value::Object(map))
        .map_err(|err| JsNativeError::error().with_message(err.to_string()))?;
    if serialized.len() > MAX_STORAGE_BYTES {
        return Err(JsNativeError::error()
            .with_message("Plugin storage exceeded 1 MiB limit")
            .into());
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serialized.as_bytes())
        .and_then(|_| fs::rename(&tmp, path))
        .map_err(|err| {
            let _ = fs::remove_file(&tmp);
            JsNativeError::error().with_message(format!("Failed saving plugin storage: {err}"))
        })?;
    Ok(())
}
