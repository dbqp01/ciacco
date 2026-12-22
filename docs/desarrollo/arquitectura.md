# Arquitectura de Ciacco v5

## Principio rector

Un solo core Rust, puro y multiplataforma, es dueño del estado y de las reglas.
Los shells (Qt/QML en escritorio, Jetpack Compose en Android, CLI/MCP) son delgados:
traducen gestos a comandos y dibujan snapshots/eventos. No duplican cola, biblioteca,
DSP, sesiones ni lógica de proveedores.

```mermaid
flowchart LR
    QML["Qt / QML"] --> Bridge["CoreBridge · C++"] --> FFI["desktop-ffi · cxx"]
    UI["Android · Compose"] --> Kotlin["android-ffi · UniFFI"]
    CLI["CLI o MCP"] --> API["API local · HTTP"]
    CLI -->|CLI sin servicio, comandos compatibles| Core["CiaccoCore"]
    FFI --> Core
    Kotlin --> Core
    API --> Core
    Core --> Audio["Reproductor y DSP"]
    Core --> Datos["SQLite, listas y preferencias"]
    Core --> Servicios["Plugins, modelos y LAN"]
```

## Mapa de módulos (`crates/ciacco-core/src/`)

| Módulo | Responsabilidad |
|---|---|
| `contracts.rs` | Contratos entre capas: `CoreBootConfig`, `PlayerCommand`, `PlayerSnapshot`, `QueueItem`, `SettingsPatch`, `EventSink`, `AppPaths`, `CoreError/CoreResult` |
| `lib.rs` | `CiaccoCore`: boot, lock de perfil, runtime Tokio perezoso, wiring de servicios, API, sync, plugins, shutdown |
| `models.rs` | Modelos serde de dominio: `Track`, `TrackAnalysis`, `AppSettings` y DTOs de sync; los DTO de plugins viven en [plugins/mod.rs](../../crates/ciacco-core/src/plugins/mod.rs) |
| `audio/` | Decodificador Symphonia y adaptador Opus con libopus incluido (sin FFmpeg para reproducir), `http_source` con Range para streams, resampler, EQ paramétrico de 32 bandas + 10 bandas, AutoEQ, compresor multibanda, loudness ISO 226, ReplayGain, soft limiter, gapless/crossfade, medidores |
| `player/` | `Player` y cola: índice, shuffle/repeat, sleep timer, EOF, restauración de sesión, resolución de pistas `plugin://` |
| `db/` | SQLite v5 (ver [persistencia](#persistencia)), indexador incremental, playlists `.m3u8`, settings, tablas `PluginState`, `PluginTrackMap` y `PluginTrackReaction` |
| `settings/` | `SettingsStore`: carga, parches por campo, eventos, valores por defecto |
| `sync/` | Sincronización LAN, HTTP Range, descubrimiento mDNS, vinculación, transcodificación, delegación y control remoto. El [arranque del servidor](../../crates/ciacco-core/src/sync/server.rs) mantiene desactivada la apertura de puertos WAN |
| [`network.rs`](../../crates/ciacco-core/src/network.rs) | Política de acceso a Internet. La red local y la API de agentes se controlan por separado. |
| `listening_room.rs` | Propuestas en memoria para la [sala experimental](sala-lan.md). |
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

Para seguir una acción usa el [índice de desarrollo](flujo.md#navegar-el-código-con-ciacco_v5).
Por ejemplo, al pulsar una fila de [Cola](../../desktop/qml/QueuePanel.qml),
`Store.playQueueIndex` distingue una pista de plugin de la selección local.

- **Fila local.** `CoreBridge::playQueueIndex` llama a `queue_play_index_json` y este a `Player::play_queue_index`. El puente aplica la respuesta de cola y actualiza el progreso.
- **Fila de plugin.** La solicitud conserva el `entryId` para distinguir dos apariciones de la misma pista. El puente entrega el resultado de la preparación asíncrona. Ver [reproducción remota](#reproducción-remota-plugins).
- **Actualización de la interfaz.** El [puente](../../desktop/src/core_bridge.cpp) agrupa las lecturas de cola pendientes en cada sondeo. [Store](../../desktop/qml/Store.qml) conserva la pista actual cuando solo cambian las recomendaciones posteriores.

### Buscar artistas

La [búsqueda](../../desktop/qml/views/SearchView.qml) combina coincidencias locales
y resultados de las fuentes habilitadas. Una fuente que declara `artist_tracks`
puede entregar páginas de canciones por ID de artista. El [host](../../crates/ciacco-core/src/plugins/mod.rs)
comprueba la capacidad antes de pedirlas. La [cobertura de la respuesta](../integraciones/plugins.md#contrato-común)
determina qué puede afirmarse sobre la discografía.

En la [ficha del artista](../../desktop/qml/views/ArtistsView.qml) se distingue
una descarga mapeada de una coincidencia por catálogo. Con evidencia de dos
o más lanzamientos propios, la ruta de corroboración comprueba créditos y
pistas. Con menos evidencia, el modo catálogo puede mostrar al candidato
mejor puntuado: ver una foto o canciones no demuestra que se haya resuelto un homónimo.

### Detección de cambios en Windows

1. [Ajustes](../../desktop/qml/views/SettingsView.qml) muestra el estado recibido. [Store](../../desktop/qml/Store.qml) llama a `setLibraryWatchPreference` del [puente C++](../../desktop/src/core_bridge.cpp).
2. [desktop-ffi](../../crates/desktop-ffi/src/lib.rs) valida disponibilidad y guarda la elección mediante [`SettingsStore::set_library_auto_watch`](../../crates/ciacco-core/src/settings/mod.rs). Se exige esta operación explícita. Un parche genérico de preferencias no habilita la vigilancia.
3. En el arranque normal, `prepareLibraryWatch` restaura la elección. La [fuente de eventos](../../crates/desktop-ffi/src/library_watch_source.rs) y el [trabajador](../../crates/desktop-ffi/src/library_watch_worker.rs) coordinan las carpetas con el [indexador](../../crates/ciacco-core/src/db/indexer.rs). El escaneo vigilado distingue una ausencia confirmada de un error de acceso.
4. `libraryWatchStatusChanged` actualiza la interfaz. `preferred` expresa la elección guardada, `active` la actividad y `watching` el número de carpetas vigiladas. El escaneo manual sigue disponible. El análisis automático depende de otra preferencia, `autoAnalyzeLibrary`.

### Colecciones privadas de una fuente

[PluginAccountCollection](../../desktop/qml/components/PluginAccountCollection.qml)
puede identificar una única fuente sin leer sus listas. Al pedir **Cargar**
o elegir la fuente, [Store](../../desktop/qml/Store.qml) comprueba el acceso y
envía `requestPluginUserLibrary`. El puente asíncrono entrega a
`plugin_user_library_request` la fuente, `playlists` o `likes` y la página
(`u32` desde cero). [`get_user_library_page`](../../crates/ciacco-core/src/plugins/mod.rs)
vuelve a validar la operación y el permiso de la cuenta. La respuesta incluye
identificador de solicitud, fuente, tipo y página. El panel conserva lo ya
cargado ante un fallo de paginación. Al cambiar de fuente o perder el permiso,
limpia los datos y descarta las respuestas anteriores. Este recorrido no
escribe en la biblioteca.
La [importación](../../crates/ciacco-core/src/plugins/importer.rs) es otra operación.
Consulta el [contrato de cuenta](../integraciones/plugins.md#lectura-de-la-biblioteca-de-una-cuenta).

### Android

`devices/` (Kotlin + Compose) consume `android-ffi` por UniFFI y servicios Kotlin
(`PlaybackForegroundService`, `SyncForegroundService`, Media3). Los bindings Kotlin
generados se versionan. No hay ONNX en el APK: el móvil usa DSP/.lrc local y puede
delegar trabajos al desktop por LAN.

Al elegir una fila, `CoreRepository.playQueueIndex` envía el índice y el
identificador de ocurrencia. `dispatch_command_json` de [android-ffi](../../crates/android-ffi/src/lib.rs)
rechaza la selección si la fila ya no coincide antes de llamar al reproductor.

### Reproducción remota (plugins)

```text
Búsqueda → resultados con remoteId y proveedor
Selección → solicitud plugin:// → resolución por PluginManager
  → JsPluginProvider (boa_engine) o HttpPluginAdapter (servicio HTTP autorizado)
  → ResolvedStream { url, headers, mime }
  → SymphoniaDecoder sobre HttpRangeSource
  → misma cadena DSP (EQ, loudness, medidores, gapless/crossfade)
```

[Buscar](../../desktop/qml/views/SearchView.qml) pide conservar la cola al
elegir un resultado. El [puente](../../crates/desktop-ffi/src/lib.rs) acepta
`preserve_queue` únicamente con una fila. El [reproductor](../../crates/ciacco-core/src/player/mod.rs)
usa `begin_plugin_play_now` para insertarla, o `begin_plugin_queue` para
sustituir la cola de una colección. En ambos casos el cambio se confirma
tras preparar el medio. Una operación posterior puede invalidar el resultado.
Las [descargas](../integraciones/plugins.md#guardar-una-pista) se identifican por proveedor
y pista. La respuesta de biblioteca enlaza cada URI guardada con su ID local.

Una fuente `sessionOnly` no se descarga, no se importa y no persiste filas ni URLs;
el búfer de audio vive en memoria. La [continuidad de la cola](../integraciones/plugins.md#continuidad-de-la-cola-remota)
se decide en el reproductor, independientemente de la precarga del audio.

### CLI, MCP y daemon

Esta sección describe el MCP del reproductor. Para consultar el código usa [`ciacco_v5`](flujo.md#navegar-el-código-con-ciacco_v5).

La [CLI](../../cli/src/main.rs) comprueba el servicio del perfil. Si no responde,
`is_headless_capable` permite ejecutar comandos de datos y plugins en un proceso
temporal sin audio. Para transporte y MCP intenta conectar con el escritorio o
lanzarlo en bandeja, salvo `--no-launch`. `ciacco daemon` ofrece un proceso
persistente sin ventana. En escritorio, [el bloqueo de perfil](../../crates/ciacco-core/src/lib.rs)
es exclusivo para la app o el daemon; las invocaciones one-shot usan un bloqueo
compartido entre ellas, no una exclusión mutua global.
Ver [ejemplos y opciones](../../cli/README.md).

## Modelos y datos

### Modelos locales

| Modelo | Uso | Notas |
|---|---|---|
| `Xenova/clap-htsat-unfused` ONNX cuantizado (~34 MB, Apache-2.0) | Mood v2, etiquetas zero-shot, similitud | Embeddings de 512 dimensiones + anclas + DSP temporal/tonal; en Windows se validó en CPU porque la sesión DirectML falló |
| wav2vec2 ONNX | Alineado de letras existentes en escritorio | Windows; el móvil delega o usa `.lrc`/DSP |
| Whisper mediante `whisper.cpp` | Generar borradores desde audio en Windows | Lite admite modelos compactos, Turbo permite elegir el modelo de voz y Studio usa Large v3 con GPU compatible. |

CLAP y wav2vec2 usan ONNX Runtime cargado dinámicamente. La
[transcripción](../../crates/ciacco-core/src/integrations/local_align.rs) invoca
`whisper-cli.exe` con sus propios pesos. Los componentes se preparan bajo
demanda en el perfil. `CIACCO_MODELS_DIR` se usa en la [prueba CLAP](../verificacion-v5.md).

### Persistencia

En Windows, [el directorio de datos](../../crates/ciacco-core/src/db/mod.rs)
predeterminado es `%APPDATA%\Ciacco`. [AppPaths](../../crates/ciacco-core/src/contracts.rs)
resuelve `ciacco-v5.db`, `v5-settings.json`, `v5-session.json`, `models/`,
`plugins/` y `downloads/`. `agent.json` contiene una credencial efímera de
la API local. Exclúyelo de informes, ejemplos y perfiles reutilizados.

- **SQLite v5** ([`CURRENT_SCHEMA_VERSION = 7`](../../crates/ciacco-core/src/db/schema.rs)): `Folder`, `Track`, `Artist`, `Genre`, `Album`,
  `AlbumArtwork`, `ArtistArtwork`, `FolderTrack`, `RemovedTrack`, `TrackStatistic`,
  `PlaylistSession*`, `Lyrics`, `TrackAnalysis`, `EqDeviceProfile`,
  `TrackEqOverride`, `PluginState`, `PluginTrackMap` y `PluginTrackReaction`.
- **Pistas remotas.** Las [reacciones locales](../integraciones/plugins.md#listas-y-reacciones-locales) se identifican por proveedor e ID remoto. Se aplican al generar sugerencias futuras.
- **Listas.** [El directorio predeterminado](../../crates/ciacco-core/src/db/playlists.rs) es `<Música>/Ciacco/Playlists`, con alternativa `<perfil>/Playlists`. Las listas propias viven en la subcarpeta `Ciacco`. Se distinguen de archivos `.m3u` y `.m3u8` escaneados. Al iniciar Qt con `--app-data`, las listas quedan en `<perfil>/Playlists` salvo que se indique `--playlists`.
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

[Estado y pendientes](../verificacion/aceptacion.md) · [Fuentes](../integraciones/plugins.md) · [Verificación](../verificacion-v5.md) · [Estándares](../producto/diseno.md)
