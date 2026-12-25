# Arquitectura de Ciacco v5

## Principio rector

El core Rust conserva reglas, estado, SQLite, reproducción, fuentes y trabajos. Los shells presentan los datos y envían intenciones; ni la red ni la E/S pesada deben ejecutarse en el hilo de dibujo o callback de audio.

```mermaid
graph TD
    Desktop["Windows · desktop-ui (Rust)"] --> Core["ciacco-core"]
    Compose["Android · Compose"] --> FFI["android-ffi · UniFFI"] --> Core
    CLI["CLI / MCP"] --> API["API HTTP local"] --> Core
    Core --> SQLite["SQLite"]
    Core --> Audio["Audio / DSP"]
    Core --> Host["Host de plugins"]
    Host --> Sidecar["Procesos HTTP externos"]
```

El escritorio usa winit, Direct3D 11/DXGI y Direct2D/DirectWrite. No enlaza Qt ni necesita un puente C++. Android traduce contratos por UniFFI y gestiona permisos, MediaSession y lifecycle. El bridge GPL-3.0 se ejecuta como proceso OS separado; el core MIT no enlaza su código.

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

`crates/desktop-ui/src/app.rs` coordina intenciones y resultados del core. `state.rs` proyecta el estado para `views/`; `gfx/` dibuja y administra recursos gráficos. `CiaccoCore` es la fuente de player, ajustes y biblioteca. Comprueba la implementación y sus límites en el [README](../../crates/desktop-ui/README.md) y el [plan funcional](plan-ui-rust.md); no presupongas una prestación por haber existido en Qt.

### Buscar artistas

El [contrato de identidad y catálogo híbrido](biblioteca-y-fuentes.md) distingue resultados locales de identidades remotas. El core lleva caché, corroboración y cancelación (`plugins/{federated_search,hybrid_detail,unified_artist,artist_identity}.rs`). Las interfaces conservan procedencia, estados de cobertura y resultados parciales. No fusionan por nombre solamente.

### Detección de cambios en Windows

El indexador y los ajustes de vigilancia viven en el core. La anterior fuente de eventos Qt/C++ se retira; no dar por acreditada la integración nativa de Windows hasta su prueba explícita de aceptación.

### Colecciones privadas de una fuente

Consulta [contrato de plugins](../integraciones/plugins.md). El host aplica capacidades y permisos, valida identidad y ámbito por proveedor. La consulta no muta una cuenta externa; una acción explícita decide importar o guardar. El renderer no debe repetir estas reglas.

### Android

Compose → [CoreRepository](../../devices/app/src/main/java/io/ciacco/app/core/CoreRepository.kt) → [UniFFI](../../crates/android-ffi/src/lib.rs) → core. El gestor de sidecar Android arranca el ejecutable empaquetado en loopback cuando se habilita el plugin, sin token ni URL manual. Tras cambiar un contrato UniFFI, regenera bindings y prueba Android con el [runbook](../../devices/README.md).

### Reproducción remota (plugins)

El player prepara la URI `plugin://` a través del host. El core gestiona identidad de ocurrencia, continuidad, reintento acotado, sustitución de copia local exacta y warmup cancelable. La portada se resuelve con una clave estable y se sirve como ruta de caché local desde `plugins/artwork.rs`. Una respuesta obsoleta no debe modificar otra pista ni la cola.

### CLI, MCP y daemon

La [CLI](../../cli/README.md) usa la API HTTP autenticada local o modo one-shot cuando corresponde. El [contrato](../integraciones/api-local.md) distingue lectura de perfil, controles de transporte y credenciales. No reutilizar un token de agente para otros consumidores ni exponerlo en registros.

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

- **SQLite v5** ([`CURRENT_SCHEMA_VERSION = 10`](../../crates/ciacco-core/src/db/schema.rs)): `Folder`, `Track`, `Artist`, `Genre`, `Album`,
  `AlbumArtwork`, `ArtistArtwork`, `FolderTrack`, `RemovedTrack`, `TrackStatistic`,
  `PlaylistSession*`, `Lyrics`, `TrackAnalysis`, `EqDeviceProfile`,
  `TrackEqOverride`, `PluginState`, `PluginTrackMap` y `PluginTrackReaction`.
- **Pistas remotas.** Las [reacciones locales](../integraciones/plugins.md#listas-y-reacciones-locales) se identifican por proveedor e ID remoto. Se aplican al generar sugerencias futuras.
- **Listas.** [El directorio predeterminado](../../crates/ciacco-core/src/db/playlists.rs) es `<Música>/Ciacco/Playlists`, con alternativa `<perfil>/Playlists`. Las listas propias viven en la subcarpeta `Ciacco`. Se distinguen de archivos `.m3u` y `.m3u8` escaneados. Al iniciar el shell Rust con `--profile`, las listas quedan en `<perfil>/Playlists` salvo que se indique `--playlists`.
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
