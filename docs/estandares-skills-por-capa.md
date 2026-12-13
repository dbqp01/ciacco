# Skills, plugins y estándares por capa — Ciacco v5

Estado: **2026-12-13** (actualizado a la arquitectura v5). Complementa `docs/plan-core-desktop-devices.md` y `docs/checklist-producto-1.0.md`: fija herramientas, reglas de UI nativa, presupuestos de rendimiento y prácticas de build para Windows (Qt/QML), Android (Jetpack Compose) y Core (Rust).

Regla general: no instalar un plugin por capa. Se usa lo ya disponible y solo se crea una skill propia cuando el conocimiento es específico de Ciacco y se repite.

## 1. Inventario instalado por capa

| Capa | Herramientas actuales | Para qué |
|---|---|---|
| Core Rust | `audio-reviewer` (agente), `test-driven-development`, `requesting-code-review`, `systematic-debugging`, `ponytail`, MCP `codebase-memory`, MCP `context7` | invariantes de audio, tests primero, revisión, grafos de llamadas, docs de crates |
| CLI / API agéntica | plugin `ciacco` (`plugins/ciacco/`), `docs/reglas-uso-agentico.md` | contratos loopback, CLI headless/daemon y MCP |
| Desktop Qt/QML | `context7`, `codebase-memory`, `ponytail`, `qt-development-skills` (BSD-3, opcional) | docs de Qt 6.12, revisión QML/C++, limpieza |
| Devices Android (Compose) | `context7`, `release`, `android-skills` (Google, opcional) | Jetpack Compose 1.13, Media3, CameraX, Play/16 KB |
| Build/CI | `release`, GitHub Actions (`ci.yml` + release) | versiones, firmas, chequeo 16 KB, despliegue |

**Fuera de QML y Compose:** `taste-design`, `hallmark` y `design-taste-frontend` son para web (HTML/CSS/JSX). Su criterio visual sirve de referencia, pero sus checkers no aplican a QML ni a Compose.

**Nota legal sobre herramientas de Qt:** `TheQtCompanyRnD/agent-skills` lleva licencia dual `BSD-3-Clause` / comercial, pero su README advierte que usar las skills o el MCP `QmlPreviewMcpServer` implica aceptar los **Qt AI Services Terms & Conditions** (que exigen acuerdo y licencia activa para servicios de Qt). Por tanto, `QmlPreviewMcpServer` **no es requisito** del flujo ni debe activarse `QT_QML_DEBUG` en builds de release.

## 2. Criterio anti-slop para UI nativa (QML y Compose)

- **Nada de trucos web:** evitar glassmorphism genérico, sombras difusas grandes, nav flotante en píldora y botones circulares sueltos sin función. Las acciones viven en filas; radios pequeños (`4–12` / escala fija).
- **Geometría con escala:** radios `4/8/12/16`; separación `4/8/12/16/24/32`; gutter de página `18–24` en móvil y `32` en desktop.
- **Tipografía:** máximo dos familias (sans + serif para títulos). Escala `10/11/12/13/15/17/23/26`; pesos `400/500/600/700`. No animar tamaños de fuente (`font.pixelSize` / `fontSize` rompe layout).
- **Color por tokens:** ningún `#hex` suelto en vistas ni componentes; todo sale de `Theme.qml` (desktop) o `CiaccoTokens.kt` (Android), derivados del mismo pipeline OKLCH de `ciacco-core`.
- **Contenido real:** portadas y metadatos de la biblioteca; nunca lorem ipsum ni métricas inventadas.
- **Estados completos:** normal, hover (desktop), pressed, focus (teclado), disabled, cargando, vacío y error.
- **Motion con propósito:** animar `transform`/`opacity`, nunca propiedades de layout (`width`/`height`); duraciones `110/190/320 ms`; cero animación en idle; pausar lo que no es visible.
- **Accesibilidad:** objetivos táctiles `>= 48 dp` en Android, contraste WCAG AA (`>= 4,5:1` texto, `>= 3:1` controles/bordes), `Accessible.name`/role en QML (Narrator/UIA) y `semantics` en Compose (TalkBack), más soporte de `prefers-reduced-motion`.

## 3. Colorimetría

1. **Acento desde la portada** (`extract_accent_palette` en `ciacco-core`): color dominante con saturación acotada; nunca el píxel más brillante.
2. **Rampa neutra** derivada del acento (`bg`, `elevated`, `hero`, `text`, `textSecondary`, `muted`, `accent`, `accentSoft`, `border`, `love`, `success`).
3. **Clamps de contraste:** texto normal `>= 4,5:1`; texto grande y bordes `>= 3:1`.
4. **Verificación automática:** test unitario en `ciacco-core` que valida ratios AA de los pares generados en dark y light en cada run de CI.

## 4. Hiperdinamismo con presupuesto

| Entorno | Objetivo | p95 de frame | Idle |
|---|---|---|---|
| Desktop Windows 144 Hz | `143–144 fps` | `<= 7,9 ms` | `<= 2 fps`, CPU total `< 0,5 %` |
| Android 60 Hz | `60 fps` | `< 16,7 ms` | `0–1 fps`, CPU `< 0,5 %` |

- Animaciones decorativas (sinestesia Bokeh/Lava/Rorschach, pulso kick) solo con pista reproduciéndose y ventana visible/expuesta.
- **Contador único de memoria en Windows:** usar `PrivateUsage` (bytes privados) en `bench/native` y en el gate de app real, nunca mezclar con `WorkingSetSize`.
- **Contador de memoria en Android:** usar **PMF (`RssAnon + swap`)** de dispositivo físico `arm64`, objetivo `<= 150–200 MB`, nunca solo PSS de emulador.
- Medir QML en Windows siempre con `QT_ASSUME_STDERR_HAS_CONSOLE=1` para que ningún warning silencioso de `Loader` o `Behavior` pase desapercibido.

## 5. Construcción en Desktop Windows (`ciacco-desktop`)

- **Qt `6.12.1` LTS** (`2027-04-01` fin de parches OSS; última versión para Windows 10; salto a `6.13+` posterior a abril 2027).
- **Licencia LGPLv3:** solo módulos LGPLv3 (`Quick`, `QuickControls2`, `QuickEffects`, `Svg`, `Widgets`, `qtimageformats`, `QuickTest`; `qtshadertools`/`qsb` solo en build time). **Prohibido en CI:** `QtCanvasPainter`, `QtGraphs`, `QtHttpServer`, `QtQuick3D`, `QtQuickTimeline`, `QtVirtualKeyboard`.
- **Toolchain Windows:** mantener un único ABI entre CMake y Cargo en local y en CI:
  - Opción **MSVC** (`win64_msvc2022_64` + `x86_64-pc-windows-msvc` + VS Build Tools 2022): estándar para PDBs, DirectML y firma Authenticode futura.
  - Opción **MinGW** (`mingw_64` + `mingw1510_64` + `x86_64-pc-windows-gnu`): **ya instalada y verificada en esta PC** (`cxx 1.0.206` `staticlib` enlaza y ejecuta contra `Qt 6.12.1 mingw_64`; sin límite de 65.535 exports porque no es `cdylib`). Si se usa MinGW, anteponer `C:\Qt\Tools\mingw1510_64\bin` (`msvcrt`) a WinLibs (`ucrt`) en `PATH` e instalar `-m qtshadertools`.
- **Empaquetado:** CMake `>= 3.21` + Ninja, `qmlcachegen`, `windeployqt --qmldir`, instalador Inno Setup o NSIS con avisos LGPLv3 y manifiesto `minisign` consumido por `desktop-ffi`.
- **Gate previo a tag `v5*`:** script local de benchmark con audio real (`>= 143 fps`, `idle <= 2 fps`, cero warnings QML).

## 6. Construcción en Android (`ciacco-devices` — Jetpack Compose)

- **Stack verificado (2026-12-13):**
  - **JDK:** `21` (Temurin).
  - **Gradle:** `9.6.0` · **AGP:** `9.4` / `9.5` (built-in Kotlin activo; **no** aplicar `org.jetbrains.kotlin.android`, sí aplicar `org.jetbrains.kotlin.plugin.compose`).
  - **Kotlin:** `2.5.0` (mínimo `2.2+`).
  - **Compose BOM:** `2026.12.00` (Compose UI `1.13.1`, Material 3 `1.5.0`).
  - **SDKs:** `compileSdk = 37` (`minorApiLevel = 1` / `37.1`), `targetSdk = 36`, `minSdk = 26`, **NDK `30.0.16248370`**.
  - **FFI:** `uniffi = "0.33.0"` + `cargo-ndk = "4.1.2"` + `net.java.dev.jna:jna:5.17.0@aar` (`>= 5.16.0` obligatorio para 16 KB).
  - **QR y Media:** **CameraX `1.7.0`** (`camera-core`, `camera-camera2`, `camera-lifecycle`, `camera-compose`, `camera-mlkit-vision`) + **`com.google.mlkit:barcode-scanning:17.3.0`** (bundled) + **Media3 `1.11.1`** (`media3-session`).
- **Regla R8 de AGP 9:** mantener explícitas las reglas `-keep class ... { *; <init>(); }` para ML Kit y clases invocadas por JNI/servicios, ya que AGP 9 activa `strictFullModeForKeepRules`.
- **Páginas de 16 KB (gate CI):** verificar todos los `.so` del APK (`arm64-v8a` y `x86_64`) con `llvm-readelf` (`LOAD` align `0x4000`) y `zipalign -c -P 16 -v 4`.
- **Distribución:** canal **GitHub APK** primero (`REQUEST_INSTALL_PACKAGES` + `FileProvider`); **Play Store AAB** después en un flavor aparte sin `REQUEST_INSTALL_PACKAGES`. Sin ONNX dentro del APK.
- **Medición:** emulador solo para UI/regresiones; batería (`batterystats`), PMF, temperatura, 60/120 Hz y cold start se miden en dispositivo físico `arm64`.

## 7. Reglas de repo y CI (`ci.yml`)

- `ciacco-core` no depende de Tauri, Qt, QML, `HWND` ni JNI de Activities; no hay `cfg!(desktop)` ni rutas hardcoded de plataforma dentro del core.
- `bench/` se versiona solo en fuentes (`CMakeLists.txt`, `main.cpp`, `*.qml`, `*.frag`, `assets/`, `README.md`); `.venv/`, `build*/`, `qt_archives/` y `out/` van en `.gitignore`.
- `.github/workflows/ci.yml` bloquea push/PR y tags `v5*`:
  1. `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`.
  2. Build `ciacco-desktop` (Qt `6.12.1`) + `QtQuickTest` + chequeo de allowlist LGPLv3 (fallar si se enlaza cualquier módulo GPLv3-only).
  3. Build `ciacco-devices` (`arm64-v8a`) + tests Kotlin/Compose + chequeo `llvm-readelf` / `zipalign -P 16`.
