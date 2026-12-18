# Arquitectura v5 — mapa de trabajo

Estado: 2026-12-14, rama `v5` (`ciacco-core 5.0.0-alpha.0`). Este documento
sintetiza cómo está montado el código **hoy**; el plan de migración y sus decisiones
originales están en `docs/plan-core-desktop-devices.md`.

La referencia de **producto, diseño y comportamiento** es la app 4.6.2 (`src/`,
`src-tauri/`, `README.md`): v5 debe alcanzar un estilo similar o casi idéntico,
mejorado y con features nuevas, pero sobre la arquitectura nativa descrita aquí, sin
copiar Tauri/Svelte ni migrar sus datos.

## Principio rector

Un solo core Rust, puro y multiplataforma, es dueño del estado y de las reglas.
Los shells (Qt/QML en escritorio, Jetpack Compose en Android, CLI/MCP) son delgados:
traducen gestos a comandos y dibujan snapshots/eventos. No duplican cola, biblioteca,
DSP, sesiones ni lógica de proveedores.

```text
desktop/qml (Qt/QML) ── C++ CoreBridge ── cxx ── desktop-ffi ─┐
devices/ (Compose) ──────────────── UniFFI ── android-ffi ────┼── ciacco-core
cli/ (ciacco / mcp) ── HTTP loopback (agent.json) ────────────┘        │
                                                                       ├─ audio/DSP + cpal
                                                                       ├─ SQLite v5 + indexer
                                                                       ├─ player / cola / sesión
                                                                       ├─ sync LAN / Resonancia
                                                                       ├─ ML ONNX (Mood/letras)
                                                                       ├─ plugins (JS/HTTP)
                                                                       └─ agent_api loopback
```

## Mapa de módulos (`crates/ciacco-core/src/`)

| Módulo | Responsabilidad |
|---|---|
| `contracts.rs` | Contratos congelados entre capas: `CoreBootConfig`, `PlayerCommand`, `PlayerSnapshot`, `QueueItem`, `SettingsPatch`, `EventSink`, `AppPaths`, `CoreError/CoreResult` |
| `lib.rs` | `CiaccoCore`: boot, lock de perfil, runtime Tokio perezoso, wiring de servicios, API, sync, plugins, shutdown |
| `models.rs` | Modelos serde de dominio: `Track`, `TrackAnalysis`, `AppSettings` y DTOs de sync; los DTOs de plugins viven en `plugins/mod.rs` |
| `audio/` | Decodificador Symphonia y adaptador Opus con libopus incluido (sin FFmpeg para reproducir), `http_source` con Range para streams, resampler, EQ paramétrico de 32 bandas + 10 bandas, AutoEQ, compresor multibanda, loudness ISO 226, ReplayGain, soft limiter, gapless/crossfade, medidores |
| `player/` | `Player` y cola: índice, shuffle/repeat, sleep timer, EOF, restauración de sesión, resolución de pistas `plugin://` |
| `db/` | SQLite v5 (hoy `user_version = 6`), indexador incremental, playlists `.m3u8`, settings, tablas `PluginState` y `PluginTrackMap` |
| `settings/` | `SettingsStore`: carga, parches por campo, eventos, valores por defecto |
| `sync/` | Servidor LAN HTTP Range, cliente/descubrimiento mDNS, pairing QR, manifest, gateway WAN, transcodificación, delegación de jobs y control remoto (base de Resonancia; ver `docs/sesiones-y-resonancia.md`) |
| `integrations/` | Letras (`.lrc`/LRCLIB), alineado local ONNX, AutoEQ, paleta de portada, info de artista |
| `ml/` | Mood v2 con CLAP ONNX, anclas zero-shot y features DSP |
| `jobs.rs` | `JobManager` en memoria para indexado, análisis, alineado, descargas e importaciones |
| `agent_api/` | HTTP loopback autenticado (`agent.json` + bearer + Host loopback), eventos y comandos para CLI/MCP |
| `plugins/` | Host de plugins JS sandboxed, adaptador HTTP, registro/marketplace, descarga e importación |

## Flujos clave

### Escritorio

```text
QML (Store.qml / vistas)
  → CoreBridge (desktop/src/core_bridge.cpp, Q_INVOKABLE + señales)
  → desktop-ffi (crates/desktop-ffi/src/lib.rs, cxx)
  → CiaccoCore → player/audio/db/plugins
  ← eventos drenados y snapshots JSON
```

`CoreBridge` encola operaciones asíncronas (búsqueda de plugin, instalación, etc.) y
las devuelve como señales. No añadas estado de negocio en QML que ya exista en el
core.

### Android

`devices/` (Kotlin + Compose) consume `android-ffi` por UniFFI y servicios Kotlin
(`PlaybackForegroundService`, `SyncForegroundService`, Media3). Los bindings Kotlin
generados se versionan. No hay ONNX en el APK: el móvil usa DSP/.lrc local y puede
delegar trabajos al desktop por LAN.

### Reproducción remota (plugins)

```text
Store.searchPlugin → CoreBridge → PluginManager
  → JsPluginProvider (boa_engine) o HttpPluginAdapter (sidecar loopback/LAN)
  → ResolvedStream { url, headers, mime }
  → SymphoniaDecoder sobre HttpRangeSource
  → misma cadena DSP (EQ, loudness, medidores, gapless/crossfade)
```

Una fuente `sessionOnly` no se descarga, no se importa y no persiste filas ni URLs;
el búfer de audio vive en memoria.

### CLI, MCP y daemon

La CLI habla con la API loopback si existe `agent.json` vivo. Si la app no corre,
los comandos de datos abren SQLite en modo one-shot (`enable_audio = false`, sin tocar
la salida de audio). La reproducción headless requiere `ciacco daemon`. Nunca hay dos
procesos publicando `agent.json` a la vez.

## Modelos y datos

### Modelos locales

| Modelo | Uso | Notas |
|---|---|---|
| `Xenova/clap-htsat-unfused` ONNX cuantizado (~34 MB, Apache-2.0) | Mood v2, etiquetas zero-shot, similitud | Embeddings de 512 dimensiones + anclas + DSP temporal/tonal; en Windows se validó en CPU porque la sesión DirectML falló |
| wav2vec2 ONNX | Alineado de letras existentes en escritorio | Windows; el móvil delega o usa `.lrc`/DSP |
| Whisper (turbo / large-v3, opcional) | Crear letras faltantes antes de alinear | Descarga bajo demanda; no va en el APK |

Todos corren con ONNX Runtime (`ort = 2.0.0-rc.15`) y `load-dynamic`. Los modelos se
descargan solo por acción explícita del usuario en `CIACCO_MODELS_DIR` / directorio
de modelos del perfil.

### Persistencia

- **SQLite v5** (`user_version = 6`): `Folder`, `Track`, `Artist`, `Genre`, `Album`,
  `AlbumArtwork`, `ArtistArtwork`, `FolderTrack`, `RemovedTrack`, `TrackStatistic`,
  `PlaylistSession*`, `Lyrics`, `TrackAnalysis`, `EqDeviceProfile`,
  `TrackEqOverride`, `PluginState`, `PluginTrackMap`.
- **Playlists portables:** `.m3u8` gestionados; no se corrompen archivos del usuario.
- **Settings** por campo en `SettingsStore`; los secretos de plugin se redactan en
  salida y nunca se registran en logs.
- **Sesión de reproducción** persistida en el perfil; no se restaura si la pista ya
  no existe.

## Límites que no deben romperse

1. `ciacco-core` no depende de Qt, QML, Tauri, `HWND` ni JNI de Activities.
2. El audio no espera a la red en el callback; los streams entran por
   `HttpRangeSource` y el mismo decoder/DSP.
3. Los shells no acceden a SQLite ni a archivos de audio por su cuenta.
4. Un cambio de contrato recorre UI → bridge/FFI → core → persistencia y vuelta.
5. Las pruebas automáticas de UI usan perfiles temporales o fixtures; una copia
   de perfil real para medir rendimiento va en una ruta ignorada y nunca se
   versiona ni mezcla datos personales en el repo.

## Dónde ampliar

- Estado verificado y pendientes: `docs/checklist-producto-1.0.md`.
- Plataforma de plugins y licencias: `docs/plugins.md`.
- Comandos y criterios de verificación/bench: `docs/verificacion-v5.md`.
- Decisiones de migración y versiones de toolchain: `docs/plan-core-desktop-devices.md`.
- Estándares visuales y presupuestos: `docs/estandares-skills-por-capa.md`.
