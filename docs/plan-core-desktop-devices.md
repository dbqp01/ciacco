# Plan maestro de migración: Ciacco v5 (`ciacco-core`, `ciacco-desktop`, `ciacco-devices`)

Estado: **carta de arquitectura y plan aprobado** (2026-12-13). Consolida las decisiones del grilling, la auditoría contra el código real (`docs/auditoria-plan-2026-12-13.md`), la verificación local en PC y la matriz de versiones al 2026-12-13.

> [!NOTE]
> Este documento fija decisiones y alcance; **no es el estado de avance**. Para el mapa de código actual lee `docs/arquitectura.md`; para lo verificado, `docs/checklist-producto-1.0.md`; para comandos y benches, `docs/verificacion-v5.md`; para plugins y licencias, `docs/plugins.md`. El índice general está en `docs/README.md`.

Documentos relacionados:
- Checklist verificable de producto: `docs/checklist-producto-1.0.md` (actualizado a v5.0).
- Estándares, skills y colorimetría: `docs/estandares-skills-por-capa.md`.
- Arquitectura vigente sintetizada: `docs/arquitectura.md`.
- Verificación y benches: `docs/verificacion-v5.md` y `bench/README.md`.
- Plugins y frontera de licencias: `docs/plugins.md`.
- Auditoría histórica sobre 4.6.2: `docs/auditoria-plan-2026-12-13.md`.
- Investigación previa de frameworks: `docs/plan-rust-nativo.md` (referencia histórica; este documento manda).

---

## 1. Decisión y alcance de Ciacco v5

Ciacco v5 es un **reinicio limpio de implementación** (sin usuarios externos actuales; `4.6.2` queda etiquetada en git). No se mantiene retrocompatibilidad con `4.6.2` (ni updater Tauri, ni protocolo sync v4 congelado, ni migración de `localStorage` WebView2, ni nombres legacy `dafhi`/`dopamine`, ni base de datos previa). **La app 4.6.2 sí es la referencia de producto y diseño:** v5 debe alcanzar un estilo y una experiencia similares o casi idénticos, mejorándolos y añadiendo features nuevas.

Arquitectura objetivo:

- **`ciacco-core` (Rust 100 % puro):** motor de audio/DSP, `Player` (cola, índice, shuffle/repeat, sleep timer, EOF, sesión), `SettingsStore` (parches por campo + eventos), `AppPaths` + validación `ensure_library_path`, SQLite nueva, playlists `.m3u8`, indexador, sync LAN, Mood v2 (CLAP + DSP), alineado ONNX, `EventSink` y `agent_api` loopback (`127.0.0.1` + `agent.json`). Sin `tauri`, Qt, `HWND` ni JNI de Activities.
- **`ciacco-cli` (`ciacco` / `ciacco mcp`):** cliente HTTP loopback contra `agent.json` + modo headless perezoso sobre `ciacco-core` (consultas/análisis one-shot contra SQLite sin abrir audio; reproducción headless explícita vía `ciacco daemon`).
- **`ciacco-desktop` (Windows-first en v5.0):** **Qt 6.12.1 LTS (Qt Quick / QML + C++)** enlazando `ciacco-core` vía **`desktop-ffi` (`cxx 1.0.206`)**, que además aloja `souvlaki` (SMTC por `HWND`), `discord-rich-presence` y el actualizador Windows (`minisign`). **Sin macOS** en v5.0; **Linux llegará después mediante una TUI** sobre `ciacco-core`.
- **`ciacco-devices` (Android teléfono/tablet):** **Jetpack Compose (Kotlin)** enlazando `ciacco-core` vía **`android-ffi` (`uniffi 0.33.0`)** + servicios Kotlin (`Media3` / `PlaybackForegroundService`, `SyncForegroundService`, `CameraX + ML Kit`). Elimina LGPLv3 en móvil/monetización y evita abstraer un paquete `ui/` QML multi-plataforma. TV queda aplazado para un spike o app Compose TV aparte.
- **UI Tauri/Svelte 4.6.2 como referencia:** `src/` y `src-tauri/` se conservan como referencia de producto, diseño y comportamiento (estilo y experiencia similares o casi idénticos, mejorados con features nuevas). Solo se retiran cuando el shell nativo cubra esa experiencia y exista una decisión explícita; no se borran automáticamente.

---

## 2. Estructura del monorepo (Cargo virtual workspace)

```text
Cargo.toml                 # workspace virtual, publish = false, [profile.release] único
crates/
  ciacco-core/             # audio/DSP, db, settings, playlists, player, sync, integrations, ml, agent_api
  desktop-ffi/             # staticlib Rust (cxx 1.0.206) + souvlaki + discord + updater minisign
  android-ffi/             # cdylib Rust (uniffi 0.33.0) para arm64-v8a / x86_64
cli/                       # crate ciacco (HTTP loopback + modo headless + daemon + MCP stdio)
desktop/                   # CMake + C++17 + Qt 6.12.1 QML (Windows-only en v5.0)
devices/                   # Proyecto Gradle Kotlin DSL + Compose BOM 2026.12.00 + servicios Android
bench/                     # Fuentes QML/C++/shaders versionadas (ignorar .venv/, build*/, qt_archives/)
```

### Reparto estricto Core vs FFI/Shell

| En `ciacco-core` (puro, multiplataforma) | En `desktop-ffi` + `desktop/` (Windows) | En `android-ffi` + `devices/` (Kotlin) |
|---|---|---|
| Symphonia, resampler, EQ paramétrico 32 bandas, compresor multibanda 3 bandas, limiter, loudness, medidores multi-banda | `cxx 1.0.206` bridge, ventana frameless (`QQuickWindow`), titlebar, flotante transparente, bandeja (`QSystemTrayIcon`), single-instance (`QLocalServer`) | `uniffi 0.33.0` (`JNA 5.17.0@aar`), `PlaybackForegroundService` + `Media3 1.11.1`, `SyncForegroundService` |
| `Player` (cola, índice, shuffle/repeat, sleep timer, EOF, sesión) | `souvlaki` SMTC (vía `HWND`), `discord-rich-presence` | `MainActivity`, permisos, safe areas, edge-to-edge, back, `MulticastLock` |
| `SettingsStore` (mutación atómica por campo + eventos) + `AppPaths` + `ensure_library_path` | Updater Windows (`minisign` + instalador Inno Setup / NSIS + `windeployqt`) | Updater GitHub APK (`FileProvider` + `REQUEST_INSTALL_PACKAGES`; Play AAB en flavor aparte) |
| SQLite v5 nueva, playlists `.m3u8`, indexador, sync LAN | Asociaciones de audio, diálogos nativos, `--tray` | Escáner QR (`CameraX 1.7.0` + `ML Kit 17.3.0` bundled) + fallback manual |
| `ort` DirectML/CPU en Windows: alineado local + **Mood v2 (LAION CLAP ONNX)** + DSP | *Wallpaper Engine bridge queda diferido a post-v5.0* | *Sin ONNX en APK*: `.lrc`/LRCLIB + DSP fallback; delega alineado y Mood v2 al desktop por LAN |
| `agent_api` loopback (Tokio propio) + `agent.json` + `EventSink` | Consumidor de `PlayerSnapshot` y `EventSink` | Consumidor de callbacks UniFFI -> `StateFlow` |

---

## 3. Matriz de versiones verificadas (2026-12-13)

Todas las versiones están contrastadas contra fuentes oficiales y la PC de desarrollo:

### Rust y Core
- **Toolchain Rust:** `rustc / cargo 1.99.1` (instalado localmente).
- **FFI Desktop:** `cxx = "1.0.206"`, `cxx-build = "1.0.206"` (probado localmente enlazando `staticlib` con Qt 6.12.1).
- **FFI Android:** `uniffi = "0.33.0"` + `cargo-ndk = "4.1.2"` + `net.java.dev.jna:jna:5.17.0@aar` (obligatorio `>= 5.16.0` para páginas de 16 KB en `jnidispatch.so`).
- **ML / Audio / Sistema:**
  - `ort = "=2.0.0-rc.15"` (`load-dynamic`, `directml` solo Windows).
  - Mood v2 ONNX: **`Xenova/clap-htsat-unfused`** (`onnx/audio_model_quantized.onnx`, ~34,3 MB, **Apache-2.0**, apto comercialmente; entrada `input_features` `[batch, 1, 1001, 64]` log-mel float32 + `is_longer` `[batch, 1]` bool → `audio_embeds` `[batch, 512]` L2-normalizado), complementado con tempo/key DSP. *Descartados Essentia Discogs-EffNet (CC BY-NC-SA 4.0) y MERT-v1-95M (CC BY-NC 4.0) por restricción no comercial.*
  - `symphonia 0.5.5`, `lofty 0.22.4`, `rustfft 6.4.1`, `souvlaki 0.8.3`, `discord-rich-presence 1.1.0`, `mdns-sd 0.22.1`, `portmapper 0.20.3`, `dirs 6.0.0`.
  - Actualizables en Ola 1 si conviene tras tests de regresión: `rusqlite` (`0.32` → `0.44.0`), `cpal` (`0.15.3` → `0.18.2`), `reqwest` (`0.12.28` → `0.13.5`).

### Desktop Windows (`ciacco-desktop`)
- **Qt:** **`6.12.1` LTS** (soporte OSS hasta `2027-04-01`; última versión con Windows 10; salto planificado a **Qt 6.13+** tras abril 2027 asumiendo fin de Windows 10).
- **Licencia Qt (LGPLv3 estricto):**
  - Permitidos (LGPLv3): `Qt6::Quick`, `Qt6::QuickControls2`, `Qt6::QuickEffects` (`MultiEffect`), `Qt6::Svg`, `Qt6::Widgets` (`QSystemTrayIcon`), `qtimageformats` (`qwebp.dll`), `Qt6::QuickTest`, `qtshadertools` en runtime (la herramienta CLI `qsb` en build es GPLv3 y no contamina binarios resultantes).
  - **Prohibidos en CI (GPLv3-only):** `QtCanvasPainter`, `QtGraphs`, `QtHttpServer`, `QtQuick3D`, `QtQuickTimeline`, `QtVirtualKeyboard`.
- **Decisión de Toolchain Windows (hallazgo crítico en esta PC):**
  - El diseño objetivo del grilling apuntó a **MSVC** (`Qt 6.12.1 win64_msvc2022_64` + Rust `x86_64-pc-windows-msvc` + VS Build Tools 2022) por consistencia con DirectML, Authenticode y PDBs.
  - **Estado verificado de esta PC:** **no hay Visual Studio / MSVC instalado** (`cl.exe`/`vswhere` ausentes), Rust activo es `stable-x86_64-pc-windows-gnu` y Qt instalado es `C:\Qt\6.12.1\mingw_64` + `C:\Qt\Tools\mingw1510_64` (`g++ 15.1.0 posix-seh-msvcrt`), **sin `qtshadertools` (`qsb.exe`)**.
  - **Prueba empírica realizada:** `cxx v1.0.206` (`staticlib` en `x86_64-pc-windows-gnu`) compiló, enlazó y ejecutó correctamente contra `Qt 6.12.1 mingw_64` (`probe.exe`, exit 0). (Nota: el límite de 65.535 exports de MinGW solo afecta a `cdylib`, no a `staticlib`).
  - **Regla operativa antes de Ola 1:** o bien se mantiene **MinGW en local y CI** (`win64_mingw` + `x86_64-pc-windows-gnu` + instalar `-m qtshadertools`, asegurando `C:\Qt\Tools\mingw1510_64\bin` antes de WinLibs UCRT en `PATH`), o bien se instala VS Build Tools 2022 + `x86_64-pc-windows-msvc` + `win64_msvc2022_64 -m qtshadertools` si se mantiene MSVC estricto. Ambos compilan el mismo C++/Rust; no mezclar ambos en el mismo build.

### Android (`ciacco-devices`)
- **JDK:** `21` (Temurin, instalado localmente).
- **Gradle / AGP / Kotlin:** **Gradle `9.6.0`**, **AGP `9.4` / `9.5`**, **Kotlin `2.5.0`** (mínimo `2.2+`).
  - *Regla crítica AGP 9:* AGP 9 activa **built-in Kotlin** por defecto; **no aplicar** `org.jetbrains.kotlin.android` (rompe con extensión `kotlin` duplicada). Aplicar `com.android.application` + `org.jetbrains.kotlin.plugin.compose` (`2.5.0` o la versión del catálogo).
  - *Regla crítica R8 AGP 9:* mantener reglas explícitas `-keep class ... { *; <init>(); }` para servicios JNI/ML Kit porque AGP 9 activa `strictFullModeForKeepRules`.
- **Compose:** **Compose BOM `2026.12.00`** (Compose UI **`1.13.1`**, Material 3 **`1.5.0`**).
- **SDKs y NDK:**
  - `compileSdk = 37` (`minorApiLevel = 1` → **API `37.1`**, ya instalado en `C:\Android\sdk\platforms\android-37.1` y exigido por Compose `1.13`).
  - `targetSdk = 36` (cumple Play Store vigente desde 2026-08-31; subir a `37` obliga a `ACCESS_LOCAL_NETWORK` y reglas estrictas de audio en fondo de Android 17).
  - `minSdk = 26` (Android 8.0).
  - **NDK `30.0.16248370`** (instalado localmente; alineación automática de 16 KB en `.so`).
- **Cámara / QR / Media:**
  - **CameraX `1.7.0`** (`camera-core`, `camera-camera2`, `camera-lifecycle`, `camera-compose`, `camera-mlkit-vision`) — sobrescribe `libimage_processing_util_jni.so` con versión alineada a 16 KB.
  - **`com.google.mlkit:barcode-scanning:17.3.0`** (bundled) + fallback de código manual.
  - **AndroidX Media3 `1.11.1`** (`media3-session` para MediaSession y controles modernos).

---

## 4. Plan de ejecución en enjambres (por olas, en días)

En lugar de un calendario lineal de 20–28 semanas, la migración se ejecuta en **4 olas paralelizables** con propiedad disjunta de crates/carpetas y contratos congelados antes de cada fan-out.

### Ola 0 — Preparación y contratos (horas)

Objetivo: dejar el esqueleto compilable y las interfaces cerradas para que ningún trabajador del enjambre bloquee a otro.

- Etiquetar `4.6.2` como última versión de la línea Tauri y referencia de producto/diseño; inicializar workspace virtual Cargo v5 (`core/`, `crates/desktop-ffi/`, `crates/android-ffi/`, `cli/`).
- Fijar `.gitignore` para `bench/` (versionar QML/C++/shaders/READMEs; ignorar `.venv/`, `build*/`, `qt_archives/`).
- Instalar `qtshadertools` en Qt desktop (y resolver si el equipo usa MinGW unificado o instala MSVC).
- Definir en `ciacco-core/src/contracts/` los traits y DTOs congelados: `EventSink`, `AppPaths`, `PlayerCommand`/`PlayerSnapshot`, `SettingsPatch`, `LibraryRepository`, `AudioAnalyzer`.
- **Gate Ola 0:** `cargo check --workspace` verde con esqueletos y contratos compilando.

### Ola 1 — Core Rust + FFI + CLI (1–2 días, 5 trabajadores en paralelo)

| Worker | Propiedad exclusiva | Entregable |
|---|---|---|
| **W1: Audio & DSP** | `crates/ciacco-core/src/audio/` | Decoder Symphonia, resampler Butterworth, EQ paramétrico 32 bandas (`PK`/`LSC`/`HSC`/`LP`/`HP`), compresión multibanda 3 bandas (Linkwitz-Riley), AutoEQ parser/store, medidores multi-banda + mid-side/transientes/centroide para Bokeh |
| **W2: DB, Indexer & Sync** | `crates/ciacco-core/src/db/`, `sync/` | Esquema SQLite v5 limpio (sin migraciones `dafhi`/`dopamine`), `AppPaths`, `ensure_library_path`, playlists `.m3u8`, servidor/cliente sync LAN (con endpoint de delegación de jobs desde móvil) |
| **W3: Player, Settings & Agent API** | `crates/ciacco-core/src/player/`, `settings/`, `agent_api/` | Máquina de estados `Player` (cola, shuffle, repeat, sleep timer, EOF automático), `SettingsStore` con mutación por campo + eventos, `agent_api` sobre Tokio + `agent.json` con dueño único |
| **W4: Lyrics & Mood v2 (CLAP)** | `crates/ciacco-core/src/integrations/`, `ml/` | LRCLIB/sidecar/DB lyrics, alineado `ort` DirectML/CPU Windows, preprocesador log-mel `64×1001` + inferencia `Xenova/clap-htsat-unfused` ONNX cuantizado + anclas zero-shot + `find_similar_tracks` |
| **W5: CLI & Crates FFI** | `cli/`, `crates/desktop-ffi/`, `crates/android-ffi/` | `cli` con arranque perezoso (SQLite one-shot, `ciacco daemon`, `ciacco mcp`), `desktop-ffi` (`cxx 1.0.206` + `souvlaki` + `discord-rich-presence` + updater `minisign`), `android-ffi` (`uniffi 0.33.0`) |

- **Gate Ola 1:** `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace` verdes (incluyendo tests de `Player`, `SettingsStore`, `ensure_library_path`, `agent_api` + CLI concurrentes, DSP 32 bandas y CLAP smoke test).
- **Tauri 4.6.2 como referencia (no retirar automáticamente):** `src/`, `src-tauri/`, `package.json` y su tooling se conservan como referencia de producto, diseño y comportamiento hasta que el shell nativo cubra esa experiencia y se decida explícitamente retirarlos. Los workflows `desktop-release.yml` y `android-apk.yml` son legacy de 4.6.x: revisa que no se disparen sobre tags `v5*` antes de cualquier release v5; no los elimines sin una decisión explícita.

### Ola 2 — UI Desktop (`Qt/QML`) + UI Android (`Compose`) + CI (2–3 días, en paralelo)

**Rama Desktop (`desktop/`, Windows-only):**

| Worker | Propiedad exclusiva | Entregable |
|---|---|---|
| **D1: Shell C++ & Deploy** | `desktop/src/`, `desktop/CMakeLists.txt`, `desktop/installer/` | `QQuickWindow` frameless/DPI, `QSystemTrayIcon`, `QLocalServer` single-instance, puente C++ ↔ `desktop-ffi` (`cxx`), `windeployqt --qmldir` + script Inno/NSIS |
| **D2: Shell QML, Inicio & Ajustes** | `desktop/qml/shell/`, `desktop/qml/views/Home*`, `Settings*`, `Search*` | Barra `Inicio · Biblioteca · Artistas · Géneros · Ajustes`, búsqueda global/comandos, Carpetas y Sync en Ajustes, onboarding, `Theme.qml` + contraste AA |
| **D3: Biblioteca, Playlists & Cola** | `desktop/qml/views/Library*`, `Artists*`, `Genres*`, `Playlists*`, `Queue*` | Pestañas Canciones/Álbumes (lista/cuadrícula), Artistas, Géneros, Playlists contextuales, panel Cola, menús contextuales y multi-selección |
| **D4: Now Playing, Efectos, EQ & Flotante** | `desktop/qml/views/NowPlaying*`, `Equalizer*`, `Lyrics*`, `Floating*`, `shaders/` | Bokeh multi-banda por instrumentos, Lava, Rorschach, karaoke palabra con `QTextLayout`/shader, `LyricsStudio`, EQ 8+32 + AutoEQ + multibanda, ventana flotante transparente, `Accessible` AA |

**Rama Android (`devices/`, Jetpack Compose):**

| Worker | Propiedad exclusiva | Entregable |
|---|---|---|
| **A1: Gradle, Servicios & FFI** | `devices/gradle/`, `devices/app/.../service/`, `ffi/` | Proyecto AGP 9.4+/Compose BOM `2026.12.00`, `UniFFI` + `JNA 5.17.0@aar`, `PlaybackForegroundService` (`Media3 1.11.1`), `SyncForegroundService`, `MulticastLock`, updater APK (`FileProvider`) |
| **A2: Pantallas Compose & QR** | `devices/app/.../ui/` | Barra inferior `Inicio · Biblioteca · Buscar · Ajustes` (Artistas/Géneros como pestañas), Now Playing/Letras/Cola, EQ compacto, Sync LAN + **CameraX 1.7.0 + ML Kit 17.3.0** + delegación LAN de alineado/Mood, TalkBack y safe areas |

**Rama CI (`C1`):** `.github/workflows/ci.yml` ejecutando en cada push/PR: `cargo fmt/clippy/test`, build Qt + `QtQuickTest` + chequeo anti-GPLv3, build Android Compose + `llvm-readelf` (LOAD `0x4000`) + `zipalign -c -P 16`.

### Ola 3 — Gates reales en hardware y Release `v5.0.0` (1 día)

1. Ejecutar el gate local en `ciacco-desktop` (Release, perfil de prueba) con audio real: `>= 143 fps`, `idle <= 2 fps`, `PrivateUsage`, sin warnings QML (`QT_ASSUME_STDERR_HAS_CONSOLE=1`), DirectML CLAP + alineado reales. `bench/native` ya mide `PrivateUsage`; el bench del mock no sustituye la medición de la app real.
2. Probar APK arm64 firmado en teléfono Android físico: reproducción en fondo 1 h, `batterystats`, arranque en frío, TalkBack, QR real contra PC, sync LAN y delegación de análisis/alineado al desktop.
3. Publicar tag `v5.0.0`: instalador Windows firmado con `minisign` + APK Android GitHub Release + binario CLI npm actualizado.

---

## 5. Producto v5.0 (cierre de arquitectura de UX)

- **Barra desktop:** `Inicio · Biblioteca · Artistas · Géneros · Ajustes` (Inicio absorbe Destacados; Carpetas vive en Ajustes; Playlists contextuales desde Inicio, cabecera de Biblioteca y comandos; Cola como panel del player; `LyricsStudio` desde Letras/Now Playing).
- **Barra móvil:** `Inicio · Biblioteca · Buscar · Ajustes` (Artistas y Géneros como pestañas dentro de Biblioteca).
- **Búsqueda global con comandos** (`Ctrl+K` / pestaña Buscar en móvil).
- **Sinestesia y apariencia:** 80 % de identidad visual conservada; Bokeh rediseñado por instrumentos (DSP multi-banda/mid-side/transientes), Lava pulido, Rorschach, intensidad adaptativa y `prefers-reduced-motion`.
- **Post-v5.0:** Wallpaper Engine bridge (Windows), restauración de audio (denoise/declick/derumble), autoajuste automático del EQ, Linux TUI sobre `ciacco-core`, Play Store AAB (flavor sin `REQUEST_INSTALL_PACKAGES`) y Android TV (Compose TV aparte).
