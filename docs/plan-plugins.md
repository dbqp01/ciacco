# Plan técnico: Sistema de plugins en Ciacco v5

Fecha: 2026-12-13  
Alcance: `crates/ciacco-core`, `cli` y futura exposición en `crates/desktop-ffi` / `crates/android-ffi`.

> [!IMPORTANT]
> Este plan resuelve **ambos frentes con una sola arquitectura**: usuario general (instalación en 1 clic por URL o repositorio JSON) y servidores autoalojados (OpenSubsonic/Navidrome, Jellyfin, Plex o puentes locales `127.0.0.1`), manteniendo `ciacco-core` 100 % **MIT** y libre de scrapers, DRM o claves incrustadas.

> [!NOTE]
> **Arquitectura principal:** `ciacco-core` mantiene su propia arquitectura **100 % MIT** y autónoma en Windows + Android mediante `boa_engine` 0.22 (`JsPluginProvider`, 100 % Rust puro) + `HttpPluginAdapter`. El diseño paralelo en [`plan-streaming-repo.md`](plan-streaming-repo.md) (`streamd`) queda como una alternativa opcional externa que se conecta directamente a través de `HttpPluginAdapter` sin modificar `ciacco-core`.

---

## 1. Objetivo y principios

1. **Superar el arranque en frío:** permitir que un usuario sin archivos locales pueda buscar, reproducir en streaming, descargar a su biblioteca o importar sus playlists y "Me gusta" en el primer minuto, llevando ese audio a los diferenciadores reales de Ciacco (EQ de 32 bandas + AutoEQ, Mood v2 CLAP, Lyrics Studio ONNX, Sinestesia y Resonancia).
2. **Un único camino de audio (`SymphoniaDecoder`):** todo stream remoto entra por `symphonia::core::io::MediaSource`, sin pipelines paralelos. Así se conservan EQ, ReplayGain, crossfade, gapless y medidores.
3. **Mínima superficie en el core:** ningún código específico de Spotify/YouTube/Deezer vive en `ciacco-core`; Ciacco solo provee el host sandboxed y conectores oficiales limpios.

---

## 2. Decisión de runtime: ¿por qué JS (`boa_engine`) y no Rust nativo (`.dll`/`.so`)?

Los plugins externos instalables en tiempo de ejecución **no pueden ser `.dll`/`.so` en Rust** por tres límites técnicos:
- **ABI inestable:** Rust no tiene ABI estable; un plugin compilado con otra versión de `rustc` o distinto perfil puede provocar *undefined behavior* o crashes en memoria.
- **Portabilidad y Android (`targetSdk 36`):** cada plugin exigiría compilar binarios por arquitectura (`x86_64` Windows + `arm64-v8a` Android), y Android moderno/Play Store restringe ejecutar binarios cargados dinámicamente fuera del APK.
- **Sin aislamiento:** una `.dll`/`.so` comparte todo el proceso con acceso libre a disco, red y credenciales.

| Opción | Experiencia autor | Peso en binario | Portabilidad Windows + Android | Sandbox |
|---|---|---|---|---|
| **JS embebido (`boa_engine`, Unlicense/MIT)** | 1 archivo `index.js`, cero toolchain, 100 % Rust puro | ~1–2 MB | Total (sin bindings C/NDK) | Completo (`fetch` allowlist, límites de bucles/recursión) |
| **JS embebido C (`rquickjs`, MIT)** | 1 archivo `index.js` | ~600 KB | Requiere bindings C (`bindgen`/`libclang` en `aarch64-linux-android`) | Completo |
| **HTTP sidecar local** | Libre (Rust/Python/Node/Go), pero exige proceso externo | ~0 | Solo Desktop (en móvil requiere delegado LAN) | Aislamiento por proceso |

**Decisión:**
1. Definir en `crates/ciacco-core/src/plugins/` el *trait* en Rust `PluginProvider`. La lógica del core (reproductor, cola, descargas, importador) **solo habla Rust con ese trait**.
2. Incluir **dos** adaptadores integrados bajo `PluginProvider`:
   - **`JsPluginProvider` (`boa_engine` 0.22, Unlicense/MIT):** elegido tras validar en NDK Android que `rquickjs-sys 0.9.0` carecía de bindings precompilados `aarch64-linux-android` sin `libclang`. Plugins comunitarios `.js` sandboxed instalables en 1 clic en Windows y Android.
   - **`HttpPluginAdapter` (~100 líneas sobre `reqwest`):** habla exactamente el mismo contrato JSON contra un proceso externo local (`http://127.0.0.1:<puerto>`) o en LAN/autoalojado. Esta frontera de proceso garantiza que `ciacco-core` siga siendo **100 % MIT** aunque el usuario conecte un conector propio en Rust/Python/Go en otro repositorio bajo GPL-3.0 (por ejemplo, usando `ytmusic-rs`) o el daemon `streamd`.
3. Futuros loaders (`wasmi`) pueden implementar el mismo `PluginProvider` sin tocar `Player` ni `AudioEngine`.

---

## 3. Formato de paquete y sandbox de seguridad

Cada plugin vive en `AppPaths::plugins_dir()` (`<app_data>/plugins/<plugin_id>/`):

```text
<app_data>/plugins/
  opensubsonic/
    manifest.json
    index.js
```

### `manifest.json` mínimo
```json
{
  "id": "opensubsonic",
  "name": "OpenSubsonic / Navidrome",
  "version": "0.1.0",
  "apiVersion": 1,
  "runtime": "js",
  "entry": "index.js",
  "capabilities": ["search", "stream", "download", "import_playlists", "import_likes", "auth"],
  "allowedDomains": ["music.example.com"],
  "allowLocalhost": true,
  "configSchema": [
    { "key": "baseUrl", "label": "Servidor", "type": "url", "required": true },
    { "key": "username", "label": "Usuario", "type": "string", "required": true },
    { "key": "token", "label": "Contraseña / Token", "type": "string", "secret": true }
  ]
}
```

- **`runtime` soportado:** `"js"` (por defecto, requiere `entry: "index.js"`) o `"http"` (usa `HttpPluginAdapter`, con `endpoint` por defecto y campos `baseUrl` / `bearerToken` en `configSchema` para hablar el mismo contrato JSON con un servicio local o LAN).
- **Instalación en 1 clic:** desde URL directa (`.zip` o URL a `manifest.json` + `index.js`) o desde un índice estático `registry.json`.
- **API sandboxed expuesta al JS (`globalThis.ciacco`):**
  - `http.fetch(url, opts)`: rechaza cualquier dominio fuera de `allowedDomains` (y solo permite `127.0.0.1`/`localhost` o IP privada LAN si `allowLocalhost: true` fue aceptado por el usuario al configurar el servidor). Timeout fijo de 15 s y límite de cuerpo en memoria.
  - `storage.get(key)` / `storage.set(key, val)`: almacenamiento clave-valor aislado por `plugin_id`; los campos con `secret: true` nunca se escriben en logs ni salidas de diagnóstico.
  - `log(level, msg)`: redirige al logger de Ciacco con prefijo `[plugin:<id>]`.
  - Sin acceso a sistema de archivos, procesos ni sockets crudos; límite de memoria y *interrupt handler* por timeout de ejecución JS.

### 3.1 Marketplace descentralizado (`registry.json`)
- **Repositorios configurables:** [`AppSettings`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/models.rs) / [`SettingsStore`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/settings/mod.rs) almacena `plugin_registries: Vec<String>` (lista de URLs a archivos estáticos `registry.json`), incluyendo una URL por defecto mantenida aparte del código fuente.
- **Fetch automático con caché local:** `ciacco-core` descarga los índices configurados bajo demanda y los cachea en disco con `ETag` / TTL; si no hay red o falla el fetch, usa el último índice válido sin bloquear el arranque offline.
- **Esquema mínimo por entrada en `registry.json`:** `id`, `name`, `description`, `version`, `runtime` (`"js"` | `"http"`), `capabilities`, `allowedDomains`, `downloadUrl`, `sha256`, `homepage`.
- **Seguridad e higiene MIT:** `PluginManager` verifica el `sha256` del paquete antes de extraerlo o activarlo y muestra al usuario los `allowedDomains` y `capabilities` declarados antes de habilitarlo. En el código de Ciacco no vive ningún plugin privativo ni scraper: el índice oficial por defecto solo lista conectores limpios y el usuario puede añadir repositorios comunitarios propios en 1 clic.

---

## 4. Contrato del plugin (`PluginProvider` / JS)

Contrato pequeño (6 operaciones opcionales declaradas según `capabilities`):

| Método | Entrada | Salida mínima |
|---|---|---|
| `search` | `(query, kind, page)` | `{ items: [PluginTrack \| PluginAlbum \| PluginPlaylist], nextPage? }` |
| `resolveStream` | `(remoteId, quality)` | `{ url, headers?, mime?, bitrate?, expiresAt? }` |
| `getAlbum` | `(remoteId)` | `{ album, tracks }` |
| `getPlaylist` | `(remoteId)` | `{ playlist, tracks }` |
| `listUserPlaylists` | `(page)` | `{ playlists, nextPage? }` |
| `getLikes` | `(page)` | `{ tracks, nextPage? }` |

- **Identificadores namespaced:** los elementos remotos usan la URI `plugin://<plugin_id>/<remote_id>`, evitando colisiones con rutas de disco y con `TrackID` numérico de SQLite.

### Permisos del manifiesto v1

`capabilities` es una lista de permisos del host, no solo informativa. Una lista
omitida o vacía permite instalar, listar y configurar el plugin, pero no ejecutar
operaciones de proveedor. Los plugins v1 existentes deben declarar explícitamente
los permisos que implementan en `manifest.json` y reinstalar la versión corregida.
No cambia `apiVersion` (sigue siendo 1).

| Permiso | Operación autorizada |
|---|---|
| `search` | Buscar en el catálogo remoto. |
| `stream` | Resolver una pista para escucharla. |
| `download` | Descargar una copia local. Usa el método `resolveStream` del proveedor, pero no concede reproducción por streaming. |
| `import_playlists` | Leer e importar una lista remota con `getPlaylist`. |
| `import_likes` | Leer e importar favoritos con `getLikes`. |

Un proveedor de radio normal declara `["search", "stream"]`, sin permisos de
descarga ni importación. `auth` indica que usa autenticación y no concede las
operaciones anteriores. El host rechaza operaciones que carecen de permiso antes
de crear el runtime o iniciar la petición y el error indica qué permiso falta.
Las copias locales ya indexadas siguen reproduciéndose sin conexión al proveedor.

`sessionOnly: true` es opcional y el valor por defecto es falso. Una fuente de
sesión puede buscar y reproducir si declara esos permisos, pero nunca descargar,
importar ni guardar sus filas en sesión/M3U. Guardar una cola que mezcle pistas
locales y de sesión se rechaza por completo: no produce una lista parcial ni
edita la cola. El host conserva las filas duraderas al restaurar y retiene la
última sesión duradera cuando se escucha temporalmente una fuente sin filas que
guardar. Vaciar o retirar de forma explícita las últimas filas locales invalida
ese respaldo; no reaparece en el próximo arranque.

El runtime JS expone `ciacco.sessionOnly`. Los plugins que requieran esta
política comprueban que sea `true` antes de llamar al proveedor, incluso en
hosts que aún no la entiendan. Esas ejecuciones no tienen almacenamiento
persistente `ciacco.storage` ni logs de payload; el búfer de audio vive en
memoria. La política afecta lo que guarda Ciacco, no los sistemas externos.

Si un método de una fuente de sesión necesita explicar un fallo, puede usar
`throw new Error("rate_limited")`, `"temporarily_unavailable"`, `"not_available"`
o `"restricted"` como mensaje completo. Ciacco traduce únicamente esos códigos
a avisos fijos. No se debe adjuntar estado HTTP libre, una URL, ID ni detalles
del proveedor. Mensajes no reconocidos, valores lanzados que no sean un Error
de JavaScript, y fallos al cargar o convertir la respuesta se muestran como
un error genérico.

---

## 5. Integración con `ciacco-core` (cambios mínimos)

| Archivo actual | Cambio planteado |
|---|---|
| [`crates/ciacco-core/src/contracts.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/contracts.rs) | Añadir `AppPaths::plugins_dir()` y `AppPaths::downloads_dir()`. Soportar prefijo `plugin://` en `QueueItem.path` y eventos mínimos en `CoreEvent` para descargas/plugins. |
| [`crates/ciacco-core/src/audio/decoder.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/audio/decoder.rs) | Añadir `HttpRangeSource` (implementa `symphonia::core::io::MediaSource` sobre `reqwest` + peticiones `Range` y caché temporal en archivo/buffer para `seek` fiable) y `SymphoniaDecoder::open_source(...)`. Sin tocar [`audio/mod.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/audio/mod.rs) más allá del constructor por URL/source. |
| [`crates/ciacco-core/src/player/mod.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/player/mod.rs) | Cuando `QueueItem.path` empieza por `plugin://`, comprobar si `PluginTrackMap` ya apunta a un archivo local descargado; si no, resolver `{ url, headers }` vía `PluginManager::resolve_stream` y abrir con `SymphoniaDecoder`. |
| `crates/ciacco-core/src/plugins/` *(nuevo)* | `mod.rs` (`PluginManager`, trait `PluginProvider`), `manifest.rs`, `runtime_js.rs` (`boa_engine`), `runtime_http.rs` (`HttpPluginAdapter`), `registry.rs` (`registry.json`, caché + SHA-256), `downloader.rs`, `importer.rs`. |
| [`crates/ciacco-core/src/settings/mod.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/settings/mod.rs) | Añadir `plugin_registries: Vec<String>` en [`AppSettings`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/models.rs) / `SettingsPatch` para gestionar URLs del marketplace. |
| [`crates/ciacco-core/src/db/schema.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/db/schema.rs) | Subir a `CURRENT_SCHEMA_VERSION = 6` añadiendo solo 2 tablas: `PluginState` (`plugin_id`, `enabled`, `config_json`, `installed_at`) y `PluginTrackMap` (`plugin_uri UNIQUE`, `local_track_id`, `title`, `artist`, `album`, `duration_ms`, `artwork_url`, `updated_at`). |
| [`crates/ciacco-core/src/lib.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/lib.rs) y [`agent_api/mod.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/agent_api/mod.rs) | Montar `pub plugins: Arc<PluginManager>` en `CiaccoCore` y añadir comandos/rutas en `agent_api` + `cli` para probar búsqueda, stream, descarga e importación antes de conectar la UI. |

### 5.1 UI de primer inicio (Onboarding)
- En el asistente inicial (junto a la selección de carpetas locales), añadir un paso opcional y saltable: ***"Conectar fuentes y plugins"***.
- Al entrar en ese paso, la UI llama a `ciacco-core` para hacer **fetch automático** de los `registry.json` configurados, muestra los plugins disponibles con sus *badges* de capacidades (`buscar`, `streaming`, `descargar`, `importar playlists/likes`) y permite instalar/configurar en 1 clic —o pegar una URL propia de `registry.json`/plugin— para que cualquier usuario sin archivos locales pueda empezar a buscar, reproducir e importar en segundos.

### Flujo de descargas e importación
- **Descarga offline (`downloader.rs`):** usa [`JobManager`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/jobs.rs) para reportar progreso y cancelación; guarda en `downloads_dir/<plugin_id>/<artist>/<album>/<title>.<ext>` (escritura atómica con `.part`), escribe etiquetas y carátula con `lofty` (ya presente en [`Cargo.toml`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/Cargo.toml)), registra `local_track_id` en `PluginTrackMap` e indexa la pista en `Track`. Desde ese instante la canción es 100 % local (Mood v2, Lyrics Studio, offline y Resonancia).
- **Importación de playlists y "Me gusta" (`importer.rs`):**
  - Para cada pista remota busca coincidencia en `PluginTrackMap` o en `Track` por `(título, artista)` normalizado y duración aproximada.
  - Si existe copia local: escribe la ruta local en la `.m3u8` gestionada por [`playlists.rs`](file:///c:/Users/akimi/Desktop/Ciacco-dev/crates/ciacco-core/src/db/playlists.rs) (o marca `Love = 1` en `Track` / `TrackStatistic`).
  - Si no existe en disco: guarda la URI `plugin://<id>/<remote_id>` en la `.m3u8` y cachea sus metadatos en `PluginTrackMap`, dejando opcional la acción *"Descargar faltantes"* como un job en `JobManager`.

---

## 6. Fases de implementación y verificación

Cada fase cierra con pruebas unitarias/integración y verificación por `cli` sin bloquear al frontend:

1. **Fase 1 — Streaming en `SymphoniaDecoder`:** `HttpRangeSource` + `SymphoniaDecoder::open_source` + tests con servidor HTTP local simulado (`play`, `seek` con `Range: bytes=`, `EOF` y cabeceras personalizadas).
2. **Fase 2 — Host de plugins (`boa_engine` + `HttpPluginAdapter`) + Marketplace + conector limpio:** `manifest.json`, `PluginManager`, sandbox `fetch`/`storage`, `HttpPluginAdapter` (HTTP+JSON para servicios locales/LAN), `registry.rs` (fetch automático + caché `ETag`/TTL + verificación `sha256`), migración schema v6, endpoints `agent_api`/`cli` y **1 plugin de referencia limpio** (`internet-radio`) probado de punta a punta desde `cli`. Validado en Windows + Android NDK `arm64-v8a`.
3. **Fase 3 — Descargas offline e importador:** `downloader.rs` (`lofty` + `Indexer` + `JobManager`) e `importer.rs` (deduplicación local + `.m3u8` + `Love`), verificados por tests + `cli`.
4. **Fase 4 — FFI y frontend:** exponer contratos en `crates/desktop-ffi` (`cxx`) y `crates/android-ffi` (`UniFFI`), conectar la vista de Marketplace/Ajustes de plugins y el paso de **Onboarding de primer inicio** en Qt/QML y Jetpack Compose.

---

## 7. Fuera de alcance inicial (YAGNI)

- Sin servidor central ni proxy alojado por Ciacco para reenviar audio o credenciales (el Marketplace usa únicamente índices estáticos `registry.json`, por ejemplo vía GitHub Pages / raw JSON).
- Sin módulo Widevine/DRM ni WebView embebido en Fases 1–3.
- Sin demuxer HLS/DASH en Fase 1 (solo streams progresivos / HTTP Range soportados nativamente por `symphonia`: MP3, FLAC, OGG/Opus, WAV, M4A/AAC).
