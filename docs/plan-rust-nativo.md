# Plan de migración de Ciacco: Android Compose + escritorio Qt/Avalonia + core Rust

> [!WARNING]
> **Documento histórico de investigación.** Las decisiones vigentes están en
> `docs/plan-core-desktop-devices.md` y el mapa actual en `docs/arquitectura.md`.
> La app 4.6.2 (Tauri/Svelte) se conserva como referencia de producto y diseño; no
> debe retirarse automáticamente.

Estado: propuesta para decisión · 2026-12-12 · v4.6.2

> **Actualizado 2026-12-13:** decisiones posteriores en
> `docs/plan-core-desktop-devices.md`: core Rust + CLI + shells QML para
> escritorio y phone (escritorio primero), sin Compose en Android, monorepo y
> shell C++/`cxx`. Este documento queda como investigación de soporte; el plan
> vigente es el otro.

## 0. Resumen ejecutivo

La prioridad sigue siendo Android, pero el escritorio ya no se queda en Tauri: **Tauri queda fuera por decisión del usuario**. El motor Rust se conserva; se reemplazan las dos capas WebView.

Decisión verificada por dos workflows (17 agentes para Android; 16 para escritorio; confianza media):

- **Android:** Jetpack Compose 1.13.1 + Kotlin, con el core Rust compartido vía UniFFI y el JNI actual para `PlaybackForegroundService`, `SyncForegroundService` y rutas calientes. Puntuación 4,75/5.
- **Escritorio, cero pérdida literal:** **Qt 6.12 LTS / Qt Quick (QML + C++)**. Es el único framework, aparte de C++ puro, que reproduce todos los efectos con APIs documentadas: bloom multipaso con QRhi, blur de fondo con `ShaderEffectSource` + `MultiEffect` (incluye saturación), karaoke por palabra con `QTextLayout`, ventana flotante transparente, bandeja, updater y SMTC. Ventana nativa + renderer GPU, sin navegador. Coste: C++/QML, LGPLv3, 20–28 semanas, RAM estimada 120–220 MB sin medir.
- **Escritorio, alternativa pragmática:** **Avalonia 12.2 (C#/.NET 10)**. MIT, NativeAOT, 86,2 MB privados medidos en una app mínima y 10,48 MB de instalador; `BackdropEffect` first-party para los 6 blur sin saturación. Pierde `saturate()` en Titlebar, PlaybackBar y MobileBottomNav salvo que un panel Skia custom pase el spike; el bloom es SKSL propio; `BackdropEffect` salió el 2026-11-13. 20–28 semanas.
- **Combinación:** Android Compose + escritorio Qt/Avalonia, un core Rust, un protocolo y unos tokens. Dos frontends, no dos productos.
- **Una sola base de UI:** aplazada. Compose Multiplatform Desktop solo si Android estable y se exige una sola base; hoy falla RAM (250–400 MB) y accesibilidad UIA.

Cero pérdida literal no existe en ningún stack sin navegador: los efectos CSS/WebGL se reimplementan y el texto se rasteriza distinto. «Cero pérdida» significa aquí: **todos los efectos y funciones se reproducen con APIs documentadas, cada sustitución se nombra y no se elimina nada**. Con esa definición, Qt pasa limpio; Avalonia pasa con un gap nombrado (saturación en 3 paneles).

El resto de candidatos no cumple el gate: WinUI 3 no tiene ventana transparente por píxel (#1247) y sus shaders no entran en `CompositionEffectBrush`; WPF no tiene backdrop blur por elemento y el bloom exige D3D9Ex; Flutter no tiene ventana transparente (#71735) ni multi-ventana estable y su `FragmentShader` en Windows cae a ~33 fps (#192994); Compose Desktop mide 250–400 MB y usa JAB, no UIA; iced/egui no tienen backdrop blur de contenido ajeno ni la máscara de karaoke; Freya es 0.x con un mantenedor; C++ nativo es el único pase incondicional, pero cuesta 24–36 persona-meses más 0,5–1 FTE permanente.

Spike de 3 semanas sobre el esqueleto real, con gates medidos: core Rust por C ABI, ventana/tray, bloom de 4 pasadas a 60 fps, 9 superficies de blur a 60 fps, karaoke CJK/RTL, ventana flotante transparente, RAM privada ≤200 MB en reposo/≤250 MB reproduciendo, arranque ≤1,5 s a ventana, IME/UIA y shell (updater firmado, asociaciones, single-instance, SMTC). Sin ese spike, las cifras son estimaciones.

Por qué esta es la apuesta segura en Android:

| Criterio | Compose + core Rust | Makepad |
|---|---|---|
| 1. Se verá increíble | 4,5/5: UI propia, Canvas, blur de superficie, AGSL, bloom en GL, texto de Android | 4,5/5 teórico: shaders propios, pero texto/layout jóvenes |
| 2. Rendimiento | 4,5/5: UI nativa; Compose 1.9+ iguala a Views en jank; sin medición Ciacco todavía | 3,5/5: renderer propio, sin benchmarks comparables |
| 3. Compatibilidad | 5/5: minSdk 24, teléfonos/tablets/foldables/ChromeOS, IME, a11y, MediaSession | 1,5/5: sin MediaSession, FGS, notificación, audio focus ni wakelock: no reproduce en background |
| 4. Mantenimiento y docs | 5/5: Google/AndroidX, Kotlin oficial, docs, codelabs, samples | 1,5/5: 2.0 sin publicar, docs ~5,9 %, bus factor mínimo |
| **Total** | **4,75/5** | **2,75/5** |

**Conclusión:** Compose es la apuesta segura y la más ligera que conserva el diseño. Makepad tiene el techo visual más alto, pero no puede reproducir en background sin construir fuera del framework MediaSession, foreground service, notificación, audio focus y wakelock. No es una opción para un reproductor.

Lo que ya existe y reduce el trabajo: motor Rust con cpal/Oboe, JNI, `PlaybackForegroundService` y `SyncForegroundService` en Kotlin, MediaSession, audio focus, notificación, ML Kit QR, sync LAN, indexado en `/storage/emulated/0/Music`. La migración reemplaza la capa WebView; no reescribe el motor ni los servicios.

Spike de 2–3 semanas en dispositivo real, compilado en GitHub Actions, con gates: **PMF (RssAnon+swap) ≤200 MB, objetivo 150** —no PSS—, 60 fps p95 <16,7 ms, jank ≤1 %, audio en background 1 h, controles en pantalla bloqueada, IME/TalkBack, paridad visual con diff ≤2–3 %, 16 KB.

Esfuerzo: **Android 24–30 semanas** (beta 16–18); **escritorio 20–28 semanas**; **core compartido 2–4 semanas**. Con una persona no se pueden hacer las dos reescrituras en paralelo: 44–58 semanas de desarrollo (~10–13 meses) secuenciales. El orden recomendado es spike de escritorio + extracción del core, luego escritorio (Tauri está rechazado) y después Android; o Android primero si el escritorio puede esperar. Con un segundo desarrollador, en paralelo.

## 0.1 Resultados de los workflows

Android: 17 agentes (4 investigadores + 3 verificadores por rama, 2 jueces, 1 síntesis), 2,18 M tokens, 996 herramientas, 28 minutos. El ranking móvil no cambia: Compose 4,75; Compose Multiplatform 4,50; Flutter 4,25; Views 4,00; React Native 3,88; Tauri 3,00; Slint 2,88; Makepad 2,75.

Escritorio: 16 agentes (9 investigadores, 4 verificadores adversariales, 2 jueces, 1 síntesis), 2,13 M tokens, 919 herramientas, 36 minutos. Un juez de diseño no emitió ranking por un fallo de longitud; la síntesis usó el juez de ingeniería y las 4 verificaciones.

| Candidato | Ranking ing. | Paridad visual | Veredicto |
|---|---:|---|---|
| Avalonia 12.2 | 4,00 | Pasa con gap (4/5) | Primario pragmático; pierde saturate en 3 paneles |
| Qt 6.12/QML | 3,58 | Pasa limpio (4/5) | Primario si cero pérdida es literal |
| C++ nativo | 3,28 | Pasa (5/5) | Solo con 2 seniors y 24–36 persona-meses |
| Freya 0.5/0.6 | 3,08 | Pasa con gaps (4/5) | 0.x, un mantenedor; no apuesta |
| Compose Desktop | 2,50 | Pasa con gaps (3/5) | Falla RAM y UIA |
| WinUI 3 | 2,00 | Falla | Sin ventana transparente #1247 |
| iced/egui | 1,73 | Falla | Sin backdrop blur/feather |
| WPF | 1,65 | Falla | Sin backdrop blur; bloom D3D9Ex |
| Flutter 3.50 | 1,46 | Falla | Sin ventana transparente; Impeller #192994 |

El ranking ponderado favorece Avalonia por coste de migración; la paridad estricta favorece Qt. La decisión real es si se acepta el gap de saturación o se paga C++/QML.

**Confianza media.** No hay build like-for-like de ninguno de los dos finalistas: las cifras de RAM, 60 fps y arranque son gates, no mediciones. Qt ya tiene un harness C++ con la UI completa animada (143–144 fps, 129–183 MB; ver 5.3), pero no la app con audio; Avalonia tiene 86,2 MB en una app mínima y 166–332 MB en una UI pesada. Android sigue sin baseline propia en dispositivo.

**Prototipo móvil QML (2026-12-13).** La misma UI del mock ya corre en Android: Qt 6.12.1, APK Release x86_64, emulador Pixel 4a (API 35, 60 Hz). Reproduciendo: 60 fps estables, 14,6–14,8 % de un núcleo y 86 MB PSS; en pausa: 0–1 fps y 0,2 %. Es un emulador x86_64 con WHPX, no un teléfono, así que no decide batería ni temperatura; pero demuestra que la base QML única para escritorio y móvil es viable y deja un baseline para comparar con Compose en un dispositivo real. Detalles y comandos en `bench/mobile/README.md`.

## 1. Punto de partida

### 1.1 Lo que ya está en Rust

- Motor de audio: decoder, resampler, EQ, limiter, medidores, loudness; en Android usa cpal 0.15 con Oboe.
- Indexador SQLite, análisis, alineado de letras, sync LAN, jobs, wallpaper bridge, API agéntica.
- Los comandos Tauri son envoltorios finos (`#[tauri::command]` + `generate_handler!`); el core casi no depende de Tauri (3 referencias en `wallpaper_bridge`, 2 en `agent_api`, 1 en `media_controls`).

### 1.2 Lo que ya está en Kotlin (Android)

El proyecto Android se genera en CI (`tauri android init`) y se parchea con `scripts/patch-android-project.mjs`. Ya existen:

- `PlaybackForegroundService`: `MediaSession`, `Notification.MediaStyle`, audio focus, becoming-noisy, controles de pantalla bloqueada, JNI a Rust.
- `SyncForegroundService`: tipo `dataSync`, wake lock, cancelación, timeout de Android 15+.
- `MainActivity`: edge-to-edge, cutout, permisos (`READ_MEDIA_AUDIO`, `POST_NOTIFICATIONS`, storage ≤32, red local API 37), back, instalador APK, multicast lock para mDNS.
- Manifest: tipos de foreground service `mediaPlayback` y `dataSync`, FileProvider, `allowBackup=false`, keep rules de R8 para JNI y ML Kit.

Esto es la parte más difícil de Android y ya está resuelta. La migración no empieza de cero.

### 1.3 Lo que es WebView

- 42 archivos Svelte, ≈38.438 líneas: UI, animaciones, bloom, letras, ajustes, onboarding, sync.
- Windows: WebView2 (baseline a retirar). Android: WebView + Tauri (baseline a retirar).
- El bug de la ventana en blanco se vio en Windows; Android no se ha medido todavía.

### 1.4 Medición Windows actual (baseline a retirar)

Reproduciendo con Now Playing visible y foco: **≈1,6 % de un núcleo** en todo el árbol. Acumulado en ~2 h de uso activo: renderer ≈757 s (**10,5 %** de un núcleo), GPU ≈612 s (**8,5 %**), host ≈120 s (1,7 %). La diferencia entre 1,6 % y 10,5/8,5 es interacción, scroll, hover y cambios de vista, no audio.

Memoria medida: **≈513 MB privados** (renderer 186, GPU 184, host 85, browser 35). Advertencia de medición: los componentes suman 490 MB, «GPU 184 MB» es memoria privada del proceso, no VRAM, y se mezclan PWS/private bytes/working set. Antes de comparar, hay que fijar un solo contador y un solo alcance de árbol de procesos. Aun así, ~0,5 GB para un reproductor es excesivo y el peso está en el WebView, no en Rust.

Android no tiene baseline propia. **Fase 0 la mide en dispositivo real**: PMF, CPU, jank, arranque, batería y memoria del WebView. Los números de Windows orientan, no deciden.

## 2. La decisión en Android: Compose + core Rust

### 2.1 Los cuatro criterios, uno por uno

**1) Se verá increíble.** Compose no obliga a Material. Se puede construir un design system propio con Canvas, gradientes, tipografía bundleada, animaciones y transiciones. Los efectos del escritorio se rehacen con gráficos de Android:

- `Modifier.blur` es **blur de superficie**, no `backdrop-filter`: desenfoca el contenido propio, no el fondo. Ciacco usa `backdrop-filter` en 9 archivos Svelte (PlaybackBar 22 px, Titlebar 28 px, MobileBottomNav 18 px, AlbumCard, HomeView, SettingsView, OnboardingView, LyricsStudio, FolderPickerModal); FloatingPlayer usa un `filter` propio de 52 px, no backdrop. Para el fondo hay que capturarlo y desenfocarlo, pre-desenfocarlo o usar GLES.
- blur uniforme en Android 12 (API 31); radio variable en Android 13 (API 33); por debajo de esas versiones el modificador se ignora y hace falta fallback.
- AGSL/`RuntimeShader` en Android 13+ para filtros personalizados; es una etapa de fragmento, no un renderer multipaso: el bloom real sigue necesitando GLES o assets precalculados.
- bloom en OpenGL ES 3.0 dentro de un `AndroidExternalSurface`/`GLSurfaceView` detrás de la UI. `AndroidExternalSurface` es una SurfaceView en una capa aparte: no respeta clipping, alpha ni transforms de Compose, solo va en Behind/MediaOverlay/OnTop y no aparece en Preview. Sirve para un bloom de fondo a pantalla completa, no para un efecto inline.
- karaoke con `AnnotatedString` por palabra y máscara de progreso; texto, fuentes variables, CJK y RTL con el motor de texto de Android (Minikin/HarfBuzz/FreeType/Skia).

El diseño puede quedar igual de bien que en el escritorio. Lo que cambia es que los efectos se implementan con APIs de Android, no con WGSL, y que la paridad visual no es gratis: hay que presupuestar el fondo desenfocado, los fallbacks API 24–30 y el bloom por GLES.

**2) Rendimiento.** La UI es nativa, no WebView. El benchmark oficial de Google (Pokedex, Pixel 6/Android 17, release con R8) muestra que desde Compose 1.9.0 el jank de scroll iguala a Views: **0 pp de exceso**. Números de la misma prueba: TTID 147,65 vs 152,87 ms (Compose 3,4 % más rápido), TTFD 202,79 vs 180,32 ms (Compose 12,5 % más lento) y P50 de frame 3,51 vs 3,06 ms. No hay memoria ni CPU publicadas con ese benchmark. Un estudio independiente en emulador (debug, lista de 1.000 filas) midió arranque en frío 353,9 vs 300,7 ms (~18 % más lento) y p95 8,1 vs 8,0 ms; es un aviso, no una medición comparable.

Añadir Compose costó 782 KB en el sample Sunflower (2.252 → 3.034 KB); una app Compose-only quedó en 2.966 KB. El peso real de Ciacco serán el core Rust, el alineador ONNX y ML Kit. La memoria esperada es muy inferior a los ~500 MB del WebView, pero **el número exacto se mide en el spike**: el gate es PMF (RssAnon+swap) de host+renderer, no PSS. No es un 5/5 hasta que Ciacco lo mida.

Makepad podría consumir menos RAM en teoría por su renderer propio, pero no hay benchmarks públicos de una app comparable y falla el audio en background. En rendimiento medible y predecible, Compose gana.

**3) Compatibilidad.** Compose 1.13 exige **minSdk 24** (Android 7.0) y compila contra **compileSdk 37.1**; Ciacco puede fijar **targetSdk 36** (Android 16) mientras Android 17/API 37 es el nivel corriente. Google Play exige target 36 para apps nuevas y actualizaciones desde el 31 de agosto de 2026; las apps con código nativo deben soportar páginas de 16 KB para actualizaciones desde el 1 de febrero de 2027.

El toolchain es más nuevo que el CI actual: Kotlin 2.2+, AGP 9.x (9.2.0 mínimo; 9.3.1+ para compileSdk 37.1), Gradle 9, JDK 21 y NDK r28+. El CI actual usa JDK 17, SDK 34 y NDK 26.3, y copia `libc++_shared.so` de ese NDK: es un blocker concreto de 16 KB. Hay que subir el toolchain, verificar cada `.so` con `llvm-readelf`/`zipalign -P 16` y probar que la APK Compose actualiza la APK Tauri firmada sin perder datos.

Funcionan teléfonos, tablets, foldables y ChromeOS; IME, accesibilidad, insets, predictive back, multi-window y MediaSession son parte de la plataforma. En Android 12+ el blur es nativo; en Android 13+ AGSL; en versiones viejas el bloom va por GLES, que es el fallback más compatible. Android 17 endurece el audio en background: el FGS `mediaPlayback` necesita una actividad visible o una capacidad while-in-use; el servicio actual ya está diseñado para eso.

Makepad corre en Android (Robrix, API 26+), pero no ofrece MediaSession, foreground service, notificación, audio focus ni wakelock: no puede reproducir en background sin construir todo eso fuera del framework. Para un reproductor, no es compatible. Slint no tiene shaders custom ni styling por glifo/palabra: bloom y karaoke quedan fuera.

**4) Mantenimiento y documentación.** Compose 1.13.1 es estable (2 de diciembre de 2026), con BOM 2026.12.00; Kotlin, AndroidX, Media3, Coil, UniFFI y cargo-ndk son proyectos mantenidos, con documentación y releases públicas. UniFFI 0.33.0 (25 de noviembre de 2026, MPL-2.0) genera Kotlin y se usa en producción en Firefox; añade JNA, con overhead por llamada y JNA 5.17+ para 16 KB en aarch64. El bindgen JNI de UniFFI aún es experimental; si el overhead duele, se amplía el JNI a mano en rutas calientes.

Makepad es un proyecto pequeño, con 2.0 sin publicar en crates.io, documentación escasa y pocas apps de producción. Para «mantenimiento y documentación completa», Compose.

### 2.2 Qué se gana y qué se pierde

Se gana: UI nativa, memoria y CPU, integración con Android, texto/IME/accesibilidad, estabilidad, herramientas de perfilado, documentación y actualizaciones de plataforma.

Se pierde: la UI de Android sería **Kotlin, no Rust**; habría dos frontends (escritorio Qt/Avalonia + Android Compose); los efectos se rehacen con gráficos de Android; no hay un único código de UI para todos los dispositivos. El motor, la librería, las letras y el sync siguen en Rust y se comparten.

«Para TODO» se mantiene a nivel de producto: un solo core, una sola librería, mismas funciones y mismos tokens de diseño; dos frontales. No son dos productos.

### 2.3 Alternativas descartadas

- **Makepad**: todo Rust y el techo visual más alto, pero sin servicios de background, 2.0 sin publicar, docs escasas y a11y no planificada. Solo si «todo Rust» es no negociable y se acepta construir el audio en background fuera del framework.
- **Slint**: UI Rust con Android Skia; sin shaders custom ni styling por glifo/palabra, así que bloom y karaoke no se expresan. Queda como fallback solo-escritorio si se aceptan aproximaciones.
- **iced**: excelente acceso a shaders y medición real en un reproductor Windows (143–149 MB, 1,9 % de CPU), pero sin AccessKit, docs flojas, releases lentas y 553 issues. No es apuesta segura para PC hoy.
- **Flutter**: la alternativa independiente más seria en Android (FragmentProgram, BackdropFilter/ShaderMask, API 24–37), pero añade un engine de ~100–170 MB, Dart+FFI y bugs P2 de Impeller en Windows que castigan bloom/letras. Solo si se prioriza una sola UI Dart Android+PC.
- **React Native**: bloom/blur/karaoke dependen de terceros y el hilo JS añade riesgo; sin ventaja clara frente a Compose.
- **Tauri en Android**: el renderer WebView es un proceso separado; wry #1901 sigue abierto y un kill del renderer mata el proceso y el FGS. Es el status quo que se retira.
- **Optimizar el WebView actual en Windows**: descartado por decisión del usuario. Solo se aplica como stopgap si la reescritura de escritorio se retrasa; no es la solución.

## 3. Arquitectura

### 3.1 Workspace y apps

```text
Cargo.toml                 # workspace Rust
crates/
  ciacco-core/             # audio, db/indexer, integrations, jobs, sync, lyrics (sin tauri)
  ciacco-protocol/         # DTOs y eventos serde compartidos
  ciacco-ffi/              # UniFFI (Android) + C ABI/CXX-Qt (escritorio)
android/                   # proyecto Gradle (sí se commitea)
  app/src/main/java/com/dbqp01/dafhi/
    ui/                    # Compose: tema, componentes, pantallas
    playback/              # PlaybackForegroundService, MediaSession, audio focus
    sync/                  # SyncForegroundService, multicast
    ffi/                   # bindings UniFFI + puente a StateFlow
desktop/                   # proyecto Qt (QML/C++) o Avalonia (C#/XAML)
src-tauri/                 # app Tauri actual, solo durante la transición
```

Un solo módulo Android al principio; se separa solo si los tiempos de build duelen. Se reutilizan los servicios y el manifest que ya genera el script.

### 3.2 Core y FFI

- Extraer `audio/`, `db/`, `integrations/`, `jobs/` y `sync/` a `ciacco-core` (2–3 semanas). Sustituir `AppHandle` por un trait `EventSink` y un `PathProvider`; los comandos Tauri quedan como adaptadores mientras dure la transición.
- `ciacco-ffi` expone el core con **UniFFI 0.33+**, que genera bindings Kotlin. Una interfaz `CiaccoCore` con playback, biblioteca, letras, ajustes y sync; callbacks de estado y posición.
- Los callbacks de Rust se marshalean a `MutableStateFlow` en Kotlin, fuera del hilo principal. La posición se emite a 10–20 Hz y la UI interpola con `withFrameNanos`; no se pollea a 60 Hz por JNI.
- Se mantiene el JNI actual de los servicios (`updateFromRust`, `nativeOnMediaAction`, sync) y sus keep rules de R8. El `.so` sigue exportando esos símbolos.
- JNA: UniFFI añade overhead por llamada; mantener la API gruesa (una llamada por operación, no por píxel). JNA 5.17+ para 16 KB en aarch64. No fijar `panic=abort`: anularía el `catch_unwind` de UniFFI.
- Escritorio: `ciacco-core` se compila como `staticlib`/`cdylib` con C ABI y `cbindgen`. Qt lo enlaza con CXX-Qt 0.10 o C ABI; Avalonia lo consume con `[LibraryImport]`/P-Invoke. El HWND se pasa a souvlaki; Discord y el wallpaper bridge siguen en Rust.
- Errores como `CiaccoError` → sealed class de Kotlin; ningún pánico cruza la FFI.
- Tests: unitarios Rust, instrumentación Kotlin y un smoke test que abre la app y reproduce.

### 3.3 UI Compose

- Design system propio; no Material por defecto. Tokens exportados desde CSS a JSON y generados a Kotlin (`CiaccoTokens`); fuentes bundleadas.
- Navigation Compose, ViewModels con `StateFlow`, `collectAsStateWithLifecycle`, modelos inmutables. DI manual en `Application`; Hilt solo si el árbol crece.
- Biblioteca con `LazyColumn`/`LazyVerticalGrid`, claves estables, búsqueda con debounce, orden y filtros. Portadas con Coil, downsampleadas.
- Now Playing a pantalla completa: portada, controles, cola, letras, bloom de fondo.
- Ajustes, EQ, onboarding, sync/QR y share con componentes propios.
- Accesibilidad: semántica, `contentDescription`, TalkBack, font scale, RTL. Los Canvas custom necesitan semántica manual. Back: predictive back; en la raíz, la app va a background y el audio sigue.

### 3.4 Efectos

- **Blur**: `Modifier.blur` es blur de superficie, no de fondo. API 31+ uniforme; API 33+ radio variable; debajo de 31 se ignora. Para el `backdrop-filter` de los 9 archivos Svelte hay que capturar y desenfocar el fondo, pre-desenfocarlo o usar GLES. No abusar: cada blur crea una capa gráfica aparte y el coste escala con área y radio.
- **Bloom**: GLES 3.0 en `AndroidExternalSurface`/`GLSurfaceView` detrás de Compose; portar el GLSL actual; renders a 360×210 (full) y 240×140 (subtle); 15/24/60 fps según estado; se pausa al ocultar o pausar. La SurfaceView no respeta clipping/alpha/transforms de Compose.
- **AGSL**: API 33+ para filtros livianos; no es un renderer multipaso; no es requisito para la v1.
- **Karaoke**: `AnnotatedString` por palabra + `drawWithContent` con clip/gradiente de progreso; `withFrameNanos` para la interpolación; CJK/RTL con el texto de Android.
- **Transiciones**: `AnimatedContent`/`graphicsLayer`; evitar blur sobre contenido animado.
- **Paleta**: reutilizar `extract_accent_palette` del core para que el acento sea el mismo.

### 3.5 Servicios Android

- Se conserva `PlaybackForegroundService`: ya maneja MediaSession, audio focus, notificación, becoming-noisy y controles. Se adaptan las llamadas JNI al core extraído.
- Se conserva `SyncForegroundService`: dataSync, wake lock, cancelación y timeout (6 h/24 h en Android 15+).
- Media3 no es necesario para la v1. Migrar a `MediaSessionService` más adelante solo si hace falta; no se añade riesgo ahora.
- Permisos: los actuales del manifest más los tipos de foreground service; target 36. Para target 37, `ACCESS_LOCAL_NETWORK` en el sync LAN.
- Audio en background: el servicio mantiene el motor; la UI puede morir y la música sigue. El render de la UI se pausa al ocultar.

### 3.6 Almacenamiento

- v1 igual que hoy: `/storage/emulated/0/Music` + `READ_MEDIA_AUDIO`; el indexer trabaja con paths.
- Carpetas elegidas por el usuario fuera de Music: SAF. Requiere puente de file descriptors (`ParcelFileDescriptor` → `/proc/self/fd/N`) o copiar a almacenamiento de la app. No entra en la v1; decisión posterior.
- Portadas y caché en almacenamiento de la app; Coil gestiona disco/memoria.

### 3.7 Rendimiento

- Baseline Profile + R8 full mode; Macrobenchmark y Perfetto desde el primer día.
- Modelos inmutables, `StateFlow`, `derivedStateOf`, claves en listas, evitar recomposiciones innecesarias.
- Imágenes downsampleadas; nada de arte completo en listas.
- Bloom y animaciones se pausan al ocultar, pausar o perder foco; la UI no corre a 60 fps cuando no aporta píxeles.
- Arranque: no bloquear el hilo principal con la FFI; inicialización perezosa; splash.
- Memoria: liberar bitmaps, LeakCanary en debug, medir PMF tras 30 min.

### 3.8 Compatibilidad

- minSdk 24, compileSdk 37.1, targetSdk 36 (Play 2026); Android 17/API 37 como nivel corriente.
- API 31 para blur de superficie; API 33 para AGSL; GLES 3.0 como fallback; probar API 24/26/31/33/36.
- ABI principal `arm64-v8a`; `armeabi-v7a` solo si hace falta; `x86_64` para emulador.
- Teléfonos, tablets, foldables y ChromeOS; edge-to-edge, cutouts, insets, predictive back, multi-window.
- 16 KB page size: NDK r28+ o flags de alineación; verificar todos los `.so` con `llvm-readelf` y `zipalign -P 16`, incluido `libc++_shared.so`. El CI actual (NDK 26.3) es un blocker de release.
- Restricciones de fondo de fabricantes (Xiaomi, Samsung, etc.): probar audio en background y documentar ajustes de batería.
- Localización es/en; RTL.

### 3.9 Build y CI

- Nuevo proyecto `android/` commiteado (no generado en cada build), Gradle Kotlin DSL y version catalog.
- GitHub Actions: JDK 21, Gradle 9, Kotlin 2.2+, AGP 9.x, compileSdk 36/37.1, NDK r28+, targets Rust, cargo-ndk, UniFFI bindgen, APK/AAB firmado; caché de Gradle y Rust.
- `cargo-ndk` compila el `.so` para `arm64-v8a` (y `x86_64` para emulador); se copia a `jniLibs`.
- Bindings UniFFI generados en build o commiteados con un check de drift; elegir en el spike.
- Reutilizar el keystore y los secretos actuales; publicar en GitHub Releases y, si se quiere, en Play Internal.
- **Conservar el package `com.dbqp01.dafhi` y la misma firma** para que la app Compose actualice a la Tauri sin perder datos (SQLite, ajustes, sync). Probar el upgrade con la APK actual antes de la beta. Si se cambia el package, hay que migrar los datos o se pierde la biblioteca.
- Mantener el build de escritorio actual (`src-tauri`) solo durante la transición; el nuevo proyecto `desktop/` se commitea.

## 4. Fases y gates de Android

| Fase | Semanas | Entregable | Gate |
|---|---:|---|---|
| 0. Medir | 1–2 | Baseline Android en 3 dispositivos (gama baja/media/alta): PMF host+renderer, CPU, jank, TTID/TTFD, arranque, batería; un solo contador de memoria | Números y presupuestos acordados |
| 0.5. Toolchain | 1–2 | JDK 21, Gradle 9, Kotlin 2.2+, AGP 9.x, compileSdk 37.1, NDK r28+; verificación 16 KB de todos los `.so`; upgrade de la APK Tauri a la Compose sin perder datos | Build verde y 16 KB verificado |
| 1. Core + FFI | 2–3 | `ciacco-core`, `ciacco-protocol`, `ciacco-ffi`; bindings Kotlin; smoke test; Tauri sigue compilando | El core se usa desde Kotlin sin duplicar lógica |
| 2. Shell + playback | 3–4 | Proyecto Compose, tokens, navegación, biblioteca básica, Now Playing básico, servicio y audio en background | PMF ≤250 MB, 60 fps, audio 1 h, controles de lockscreen |
| 3. Biblioteca | 4–6 | Home, álbumes, artistas, playlists, búsqueda, cola, orden, portadas | Scroll de 10k tracks con p95 <16,7 ms y memoria estable |
| 4. Now Playing + letras | 4–6 | Diseño completo, bloom GL, karaoke, transiciones, paleta, estudio de letras | Diff visual ≤2–3 %, bloom 60 fps en gama media, CJK/RTL |
| 5. Ajustes y sync | 3–4 | Ajustes, EQ, onboarding, sync/QR, share, updater | Checklist de paridad funcional |
| 6. Pulido y beta | 3–4 | TalkBack, font scale, RTL, tablets/foldables, Baseline Profile, Macrobenchmark, beta | Crash-free >99,5 %, ANR <0,5 %, batería medida |

Total: **24–30 semanas (6–7 meses)** para Android. Beta usable tras la fase 4 (~16–18 semanas). El escritorio tiene su propio camino (sección 5, 20–28 semanas); con una persona, los dos caminos se secuencian, no se paralelizan.

Gates transversales:

- **Gate de memoria**: PMF (RssAnon+swap) de host+renderer, ≤200 MB típico, objetivo 150; sin crecimiento tras 30 min. No PSS.
- **Gate de frames**: <1 % de frames >16,7 ms; p95 <16,7 ms en scroll y transiciones.
- **Gate de audio**: reproducción 1 h con pantalla apagada, Bluetooth, llamada entrante y becoming-noisy.
- **Gate de paridad**: capturas contra referencias de diseño Android acordadas; no se compara píxel a píxel contra Windows.
- **Gate de accesibilidad**: TalkBack recorre las pantallas principales; font scale 200 % sin cortes.
- **Gate de release**: target 36, 16 KB en todos los `.so`, firma y package actuales.

## 5. Escritorio: salir de Tauri

### 5.1 Qué hay que conservar

El escritorio no es solo «la misma UI en otra tecnología». Hay que preservar:

- **42 archivos Svelte, 38.438 líneas**: 12 vistas, 42 componentes, cola, menús contextuales, modales, onboarding, ajustes, sync.
- **BloomCanvas**: 4 programas WebGL2 (aurora, hasta 28 orbes, blur separable H/V, composite), ping-pong de FBO, textura de portada, bandas kick/low/mid/high, estilos bokeh/aurora, 60/24 fps en escritorio, pausa por visibilidad/foco.
- **9 archivos + `app.css` con `backdrop-filter`** (26 ocurrencias): 6 superficies solo blur y 3 con `saturate`: Titlebar 28 px/1,45, PlaybackBar 22 px/1,15, MobileBottomNav 18 px/1,2.
- **Karaoke**: dos capas de texto con máscara alpha por palabra de 8 px, 90° LTR / 270° RTL, timings y scroll suave, CJK/RTL.
- **81 `@keyframes`**, 37 gradientes radiales, 1 conic, 1 text-shadow, 13 máscaras alpha; `mix-blend-mode` solo aparece una vez y su valor es `normal` (no-op).
- **FloatingPlayer**: ventana secundaria transparente, sin decoración, always-on-top, skip-taskbar, 360×440 (mín. 300×380), tarjeta redondeada, sombra, blur propio de 52 px + saturate + brightness.
- **Shell**: bandeja con menú de reproducción, cerrar-a-bandeja, single-instance, asociaciones flac/mp3/ogg/wav/m4a/aac, updater firmado, SMTC/media keys vía souvlaki, Discord Rich Presence, puente de Wallpaper Engine (archivos `ciacco-live.js`, letras, portada y control loopback), instaladores NSIS/MSI, API loopback del CLI/MCP.
- **Core Rust**: cpal, symphonia, EQ, limiter, medidores, loudness, SQLite, análisis, alineado ONNX/DirectML, sync LAN, jobs. Se queda; solo cambia cómo lo llama la UI.
- **DXGI**: el verificador de compatibilidad no encontró captura de escritorio DXGI en el repo; DXGI solo se usa para enumerar adaptadores. No lo cuentes como función a preservar.

### 5.2 Resultado de la evaluación

Se evaluaron 9 familias: Qt 6.12/QML, WinUI 3, Avalonia 12, Compose Desktop 1.13, Flutter Desktop 3.50, iced/egui, Slint/GPUI/Freya/Makepad, C++ nativo y WPF/Uno/MAUI. Cuatro verificadores adversariales (diseño, rendimiento, compatibilidad/shell, migración) y dos jueces.

Conclusión: **cero pérdida literal no existe en ningún stack sin navegador**. Los efectos CSS/WebGL se reimplementan, el texto se rasteriza distinto y ningún framework trae `backdrop-filter`, máscaras por palabra ni bloom de 4 pasadas. La definición útil es: todos los efectos y funciones se reproducen con APIs documentadas, cada sustitución se nombra y no se elimina nada.

Con esa definición hay dos finalistas:

- **Qt 6.12 LTS / Qt Quick**: pasa limpio. Es el único framework, aparte de C++ puro, que puede reproducir todo el inventario con APIs documentadas; el bloom y el karaoke son ítems C++ custom, y el blur de fondo requiere `ShaderEffectSource` + `MultiEffect` por superficie, pero no hay pérdida de color.
- **Avalonia 12.2**: pasa con un gap nombrado. Es C#/MIT, tiene `BackdropEffect` first-party para los 6 blur sin saturación, pero pierde `saturate()` en los 3 paneles de cristal salvo que un panel Skia custom pase el spike. El bloom es SKSL propio.

El resto no cumple el gate:

- **WinUI 3**: no hay ventana transparente por píxel (#1247, abierto desde 2019); los shaders custom no entran en `CompositionEffectBrush`; el floating player se pierde. Es Windows-only.
- **WPF**: no hay backdrop blur por elemento; el bloom exige D3D9Ex/D3DImage; la ventana transparente pierde aceleración. No es zero-loss.
- **Flutter Desktop**: no hay ventana transparente first-party (#71735), no hay multi-ventana estable y `FragmentShader` en Windows cae a ~33 fps frente a 120 fps de Skia (#192994). No es zero-loss.
- **Compose Desktop**: RAM medida 108–296 MB en apps simples y 250–400 MB estimada para Ciacco; accesibilidad JAB, no UIA; backdrop blur es de terceros (Haze); no hay FBO ping-pong público. Falla ligereza y paridad.
- **iced/egui**: no hay backdrop blur de contenido ajeno; iced no tiene AccessKit; egui no tiene bidi. No es zero-loss.
- **Freya**: primera versión con backdrop blur y máscaras, pero 0.x, un mantenedor, sin saturación documentada y máscaras solo en 0.6-alpha. No es apuesta.
- **C++ nativo (Win32 + Direct2D/DirectWrite + D3D12)**: único pase incondicional (5/5), pero 24–36 persona-meses a paridad más 0,5–1 FTE permanente. Solo si «sin framework» es obligatorio y hay dos seniors.
- **WPF/Uno/MAUI**: WPF es Windows-only y falla efectos; Uno no se evaluó a fondo; MAUI no es adecuado para este diseño. No se recomiendan.

### 5.3 Qt 6.12 LTS / Qt Quick (primario si cero pérdida es literal)

**Cómo se hace cada efecto**

- **Bloom**: `QQuickRhiItem` o `QSGRenderNode` con QRhi sobre D3D11/D3D12. Cuatro pipelines (aurora, orbes, blur H/V, composite), dos `QRhiTexture` como FBO ping-pong, textura de portada, uniforms de bandas. Los shaders WebGL2 se portan a Vulkan-GLSL y se compilan a `.qsb`. 28 orbes por instancing; 60/24 fps por timer; pausa por `QWindow` exposed/focus.
- **Backdrop blur**: `ShaderEffectSource` captura el ítem de fondo y `MultiEffect` aplica blur + saturación + máscara. Cada superficie añade un render target; hay que estructurar la UI con un contenedor de fondo, no capturar el padre del efecto. `MultiEffect` documenta blur, saturation, brightness y mask; es la única ruta con saturación first-party.
- **Karaoke**: `QTextLayout`/`QTextLine` para líneas, `glyphRuns` para posiciones exactas, `QPainter` o un shader QSG para la máscara/clip por palabra. CJK y bidi los resuelve el motor de texto de Qt; el feather de 8 px es custom.
- **Ventana**: `QQuickWindow` sin decoración, `startSystemMove`/`startSystemResize`, `setDefaultAlphaBuffer(true)` + color transparente para el floating player; `QSystemTrayIcon`, `QLocalServer` para single-instance, `QTextLayout` para texto, UIA vía `QAccessible` + qwindows.
- **Shell**: bandeja y single-instance nativos; updater propio con minisign/Authenticode (el actual se reescribe, la consulta a GitHub se reutiliza); SMTC pasando el HWND a souvlaki; Discord y wallpaper bridge siguen en Rust.
- **Core Rust**: C ABI con `cbindgen`, o CXX-Qt 0.10. El core se compila como `staticlib`/`cdylib`; no se duplica la lógica.

**Evidencia del bench (2026-12-12)**

`bench/effects/` ejecuta las escenas sobre Qt Quick 6.12.1 (PySide6 solo como harness; el motor es el mismo). RTX 3050 6 GB, Windows 11, 1920×1080 @ 125 %, 144 Hz. No es la app completa.

| Caso | FPS medio | p95 frame | RAM privada |
|---|---:|---:|---:|
| Bloom (5 pases, 28 orbes) | 120,0 | 13,96 ms | 122 MB |
| 9 superficies glass, 1080p | 138,0 | 7,28 ms | 184 MB |
| 9 superficies glass, 1440p | 137,9 | 7,26 ms | 186 MB |
| Karaoke (CJK/árabe/inglés) | 141,4 | 7,28 ms | 149 MB |
| Karaoke a 200 % DPI | 141,4 | 7,36 ms | 159 MB |
| Floating player 360×440 | 142,8 | 7,31 ms | 160 MB |
| Ventana vacía (suelo) | 142,5 | 7,26 ms | 112 MB |

Sustituciones probadas: `ShaderEffect` + QSB para bloom, orbes y ola; `ShaderEffectSource` + `MultiEffect` para las 9 superficies; texto horneado en dos texturas + shader para el feather del karaoke; `setDefaultAlphaBuffer` para la ventana flotante. La ola con Canvas 2D a 60 Hz caía a 14 fps y ~95 % CPU; el shader la devuelve a 141 fps. El suelo de 112 MB es del harness PySide6; la app C++ no paga el intérprete.

**Mock funcional (2026-12-12)**

`bench/mock/` monta la UI completa (Inicio, Álbumes, Artistas, Canciones, Búsqueda, Now Playing, cola, ajustes y flotante) con 13 portadas reales y reproducción simulada; sirve para ver el alcance y la alineación antes del spike. A 1536×864 @ 125 % (1920×1080) sostiene **62,2–62,8 fps** (p05 ≥ 60,3; p95 de frame 23–24 ms) con **0,82–1,14 % del CPU total** (9,8–13,7 % de un núcleo) en vistas activas, **1,55 % de un núcleo en reposo** y **1,51 % total** con el flotante abierto. El blur del backdrop y la ola no añaden CPU medible (9,8 % vs 10,6 % de un núcleo); el coste es refrescar bindings a 60 Hz, más el suelo de PySide6.

**Bench nativo C++ (2026-12-12/13, con sinestesia y animación completa)**

`bench/native/` carga el mismo `Mock.qml` en un binario C++ (Qt 6.12.1, D3D11, sin Python en el proceso), con catálogo sintético de 20/416/5000 pistas, scroll, cola, flotante, ciclo de vistas, **sinestesia** (28 orbes a ¼ de resolución, captura `ShaderEffectSource` con actualización por tick, color del acento de la portada) y la **pasada de animación completa** de la app real (nav 380 ms, iconos 340 ms con spring, héroe 720 ms + 110 ms, entradas de vista 200 ms, hover 190–240 ms, subrayado 340 ms con OutBack, anillo del play 2,8 s, tarjetas escalonadas 35 ms, pulso de portada por kick). Mediana de 3 suites, 6 s por escenario: **143,2–144,1 fps** en las 23 filas con p95 ≤ 7,9 ms (única excepción `cycle-fast-144`, vista nueva cada 450 ms: 142,7 con p05 141 y p95 7,5); **las filas de tick 16 ms presentan a 144**, porque la animación continua mantiene el render loop a vsync — el viejo artefacto «125 con bloom vs 63 sin él» ya no existe, y Lite tampoco baja (apaga efectos, no animaciones); **reposo** 1,3–1,8 fps y 0,15 % del total; RAM 129–183 MB; arranque ~0,75 s. CPU: la suite encadena 23 escenarios en un proceso y la CPU por fila deriva con su edad (4–36 % de un núcleo), así que el coste honesto sale de procesos limpios: 5–12 % de un núcleo con tick de 16 ms y 25–36 % con tick de 6 ms (2,1–3,0 % del total de 12 hilos). El A/B de bloom a 144 queda dentro del ruido. Los efectos no son el cuello: Now Playing con blur + bloom + entrada animada se sostiene en 143,9–144,0. El pase destapó un fallo de QML (un `Behavior` sobre una propiedad inexistente abortaba el Now Playing y el `Loader` en `Error` no imprimía por ser exe GUI; se mide con `QT_ASSUME_STDERR_HAS_CONSOLE=1`). A/B contra el harness de Python: 1,2–5,1 % de un núcleo vs 10,4–10,8 % (suelo del intérprete), 157 MB vs 190 MB. **144 fps con toda la UI animada es viable en esta máquina**; el coste es un solo hilo de QML (el render va aparte). Sigue siendo un mock sin motor de audio: las bandas del bloom son sintéticas y el coste de alimentarlo con audio real está sin medir. La app C++ real tiene que cerrar la medición, pero el suelo ya no es Python.

**Coste y riesgos**

- C++/QML en lugar de TypeScript; el bloom y el karaoke son C++ custom, no widgets.
- LGPLv3: enlace dinámico, avisos, posibilidad de sustituir DLLs; enlace estático effectively requiere publicar la app. Alternativa comercial.
- Sin updater firmado first-party; hay que construir el pipeline.
- 6.12 es la última línea con Windows 10; el soporte OSS termina el 2027-04-01 (comercial hasta 2031-09-30).
- RAM medida en el mock nativo: 133–185 MB; instalador 25–45 MB sin medir. El spike lo confirma con la app real.
- 16–24 semanas con un senior; 20–28 realistas con paridad y pulido.

### 5.4 Avalonia 12.2 (alternativa pragmática)

**Cómo se hace cada efecto**

- **Bloom**: `ICustomDrawOperation` + `ISkiaSharpApiLeaseFeature` + `SKRuntimeEffect` (SKSL) + superficies Skia offscreen en ping-pong. Es custom, pero el acceso a Skia está documentado.
- **Backdrop blur**: `Visual.BackdropEffect` de 12.2 para las 6 superficies solo blur. Para los 3 paneles con `saturate`, un panel Skia custom que relea el fondo y aplique una matriz de color; si no pasa el gate, se acepta un tinte (pérdida nombrada).
- **Karaoke**: `TextLayout`/`GlyphRun` + `OpacityMask` o clip animado; HarfBuzz resuelve shaping; el feather de 8 px y la dirección RTL son custom.
- **Ventana**: `WindowDecorations=None` + `ExtendClientAreaToDecorationsHint` + roles TitleBar/Resize; `TransparencyLevelHint=Transparent`, `Topmost=true`, `ShowInTaskbar=false` para el floating player; `TrayIcon`, UIA, IMM32.
- **Shell**: single-instance con Mutex + named pipe; asociaciones en instalador/HKCU + argv; updater Velopack con verificación de firma explícita (la documentación no la da por hecha); MSI con WiX si hace falta; SMTC con HWND a souvlaki; Discord/wallpaper en Rust.
- **Core Rust**: C ABI + `[LibraryImport]`/P-Invoke; el mismo `ciacco-core`.

**Coste y riesgos**

- `saturate()` no existe en `BackdropEffect`; es el único gap visual y la decisión de producto.
- `BackdropEffect` salió el 2026-11-13; su caché, comportamiento con capas intermedias y coste con 9 superficies no están medidos.
- RAM 150–250 MB estimada; la app mínima NativeAOT mide 86,2 MB privados, pero una UI pesada en macOS mide 166–332 MB. El gate de <200 MB no está probado.
- 12.x tuvo regresiones de drag/resize (#21202/#21367); el chrome custom necesita verificación.
- Windows 10 Home/Pro es Tier 2 y queda fuera del soporte de .NET 10; Windows 11 es el suelo práctico.
- 20–28 semanas con un senior; C#/XAML es más fácil de contratar que C++/QML.

### 5.5 Spike de 3 semanas

Se hace sobre el esqueleto real: biblioteca de 10k tracks, cache de portadas, core Rust, BloomCanvas, una muestra de 42 vistas. Un solo contador (private bytes) y un solo árbol de procesos. Windows 11 24H2 con dGPU media y Windows 10 22H2 en VM.

| Gate | Pasa si |
|---|---|
| 1. Core + shell | Arranca, llama al core por C ABI, reproduce, ventana 1200×800 sin decoración con drag/min/max/close, bandeja y close-to-tray; cold start ≤1,5 s a ventana y ≤3 s a biblioteca pintada |
| 2. Bloom | 4 pasadas + 28 orbes + textura + bandas; ≥60 fps promedio y 1 % low ≥50 a 1200×800; ≥45 fps a 2560×1440; sin hitch de compilación tras prewarm |
| 3. Backdrop | 9 superficies de 3–28 px sobre grid en scroll; ≥60 fps, sin costuras, ≤2 ms extra de GPU por superficie, delta de memoria ≤40 MB; los 3 saturate pasan con panel Skia ≤2 ms o se acepta el tinte |
| 4. Karaoke | Japonés, chino, árabe y hebreo; feather de 8 px a 200 % DPI; shaping y orden correctos; ≤5 % CPU a 60 fps; UIA expone línea/palabra |
| 5. Floating player | 360×440 (mín. 300×380), transparente, sin decoración, always-on-top, skip-taskbar, tarjeta redondeada, sombra, blur 52 px; sin caja negra; 60 fps; Win11 y Win10 |
| 6. Memoria/CPU | Privada ≤200 MB en reposo y ≤250 MB reproduciendo, CPU ≤2 % de un núcleo, sin crecimiento en 10 min |
| 7. IME/a11y/DPI | Pinyin y japonés en búsqueda/rename; Narrator lee titlebar, WavyProgressBar y letra; 200 % y cambio de monitor sin romper |
| 8. Shell | Single-instance, asociación .flac, update firmado desde feed de staging con verificación explícita, SMTC por HWND; todo en Win11 y Win10 limpios |

**Evidencia pre-spike (2026-12-12/13):** el bench de `bench/effects/` cumple los gates 2, 3, 4 y 5 en harness: bloom 120 fps/p95 14 ms, 9 superficies 138 fps/p95 7,3 ms a 1080p y 1440p, karaoke 141 fps/p95 7,3 ms (también a 200 % DPI), flotante 143 fps. La RAM se queda en 112–186 MB, dentro del gate 6, pero sigue siendo memoria del harness, no de la app. El mock nativo en C++ (`bench/native/`) añade la UI completa, con bloom de sinestesia y la animación completa de la app real: **143,2–144,1 fps** (mediana de 3 suites; p95 ≤ 7,9 ms), 129–183 MB, **0,24–3,06 % del CPU total** y 0,15 % en reposo con 1,3–1,8 fps. Las filas con tick de 16 ms presentan a 144 por la animación continua (ya no aplica el 125-vs-63 del bloom: Lite tampoco baja), y la única fila bajo 143 de media es el cambio de vista cada 450 ms (142,7; p95 7,5). El gate 2 (bloom ≥60 fps) y el 3 (144) tienen evidencia sobrada con la UI entera en movimiento. El umbral de 2 % de **un núcleo** reproduciendo sigue sin cumplirse en el mock: 5–12 % con tick de 60 y 25–36 % con tick de 144 en proceso limpio, aunque el total no pasa de 3,1 %; son ventanas de 6 s en Windows sin aislar, así que el spike lo confirma en la app real. Los gates 1, 6 (CPU en reproducción), 7 y 8 necesitan la app real; el arranque medido (0,36–0,64 s del bench, ~0,75 s del mock nativo, 0,75–0,9 s del mock Python) tampoco es el cold start completo.

**Regla de decisión:** Qt si cero pérdida es literal y pasa los gates 1–8; Avalonia si pasa y se acepta el tinte de saturación; si Avalonia falla bloom/backdrop/RAM, se prueba Qt una semana más; si ambos fallan, no hay migración zero-loss con el presupuesto actual y hay que elegir entre C++ nativo (caro) o quedarse en Tauri (rechazado).

### 5.6 Plan de migración (20–28 semanas)

| Fase | Semanas | Entregable |
|---|---:|---|
| 0. Spike + core | 0–3 | Gates 1–8; `ciacco-core` con `EventSink`/`PathProvider`, sin tauri en los 9 archivos acoplados |
| 1. FFI | 2–6 | C ABI/`cbindgen`; wrappers Qt o C#; 50 comandos Tauri reemplazados; audio/position por ring buffer |
| 2. Shell | 4–8 | App, DI, tema, ventana frameless, bandeja, single-instance, close-to-tray, bounds |
| 3. Design system | 5–10 | Tokens, temas, tipografía, iconos, listas virtualizadas, primitivas, 81 animaciones |
| 4. Vertical slice | 6–10 | Home → álbum → playback → PlaybackBar → Now Playing stub; prueba ventana, FFI, audio, blur y frames |
| 5. Vistas | 8–18 | Albums/Artists/Tracks/Playlists/Folders/Genres/Highlights, cola, menús, Settings, Onboarding, Sync, letras |
| 6. Efectos | 8–16 | Bloom 4 pasadas, BlurredArt, WavyProgressBar, 9 superficies de blur, FloatingPlayer |
| 7. Shell completo | 12–20 | Asociaciones, updater firmado, MSI/WiX, SMTC, Discord, wallpaper bridge, crash reporting |
| 8. A11y/IME | 16–24 | AutomationPeers, Narrator/NVDA, Pinyin/japonés, 200 %, multi-monitor, alto contraste |
| 9. Paridad/beta | 20–28 | Diff visual y de tiempos contra Svelte, reduced motion, RDP/software fallback, soak, release firmado |

El core compartido cuesta 2–4 semanas y sirve para Android y escritorio. Android suma 24–30 semanas; con una persona, los dos caminos se secuencian.

### 5.7 Lecciones de la auditoría Tauri

Aunque la app Tauri se retire, su auditoría deja reglas para la nueva UI: un solo reloj por visual, no pollear el estado a 60 Hz, pausar bloom/letras/energía al ocultar o perder foco, reducir resolución del bloom, no leer layout en el RAF, virtualizar listas, precompilar shaders y medir con un solo contador y un solo árbol de procesos. La tabla completa queda en el Apéndice A como referencia histórica.

## 6. Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| La UI Android es nueva y grande (12 vistas, 42 componentes) | Pantalla por pantalla; core y servicios ya existen; beta tras la fase 4; no big-bang |
| La UI de escritorio es una reescritura de ~38k líneas Svelte | Spike y vertical slice primero; portar vista por vista; no big-bang |
| Paridad de efectos: Compose no tiene `backdrop-filter` first-party y `Modifier.blur` es de superficie | Capturar/pre-desenfocar el fondo o GLES; AGSL 33+; bloom por `AndroidExternalSurface`; spike con capturas y diff |
| FFI, hilos y ciclo de vida | UniFFI con callbacks a `StateFlow`; API gruesa; JNA 5.17+ para 16 KB; nada bloquea el main; tests de instrumentación |
| Blocker de release 16 KB | Subir a NDK r28+; verificar `libdafhi_lib.so`, `libc++_shared.so` y dependencias con `llvm-readelf`/`zipalign -P 16`; el CI actual usa NDK 26.3 |
| Migración de toolchain | JDK 21, Gradle 9, Kotlin 2.2+, AGP 9.x, compileSdk 37.1, NDK r28+; gate de 1–2 semanas antes del spike |
| Almacenamiento/SAF | v1 con Music + `READ_MEDIA_AUDIO`; SAF después, con puente de fds |
| Fragmentación y restricciones de fabricantes | Matriz de dispositivos; foreground service; guía de batería; probar audio en background |
| Audio en background en Android 17 | FGS `mediaPlayback` con while-in-use; arrancar desde acción visible; `ACCESS_LOCAL_NETWORK` para sync LAN si target 37 |
| Dos frontends (escritorio Qt/Avalonia + Android Compose) | Core, protocolo y tokens compartidos; CI para ambos; presupuestar paridad continua |
| Escritorio sin medición like-for-like | Spike de 3 semanas con gates medidos antes de comprometer 20–28 semanas; un solo contador y un solo árbol de procesos |
| Qt: C++/QML, LGPL, LTS 2027 | CXX-Qt o C ABI; enlace dinámico y avisos; presupuesto para comercial o actualización a cada minor; Windows 10 congelado en 6.12 |
| Avalonia: saturación y BackdropEffect nuevo | Panel Skia custom para los 3 paneles; si falla, tinte aceptado o se cambia a Qt; spike con 9 superficies en scroll |
| Capacidad: Android + escritorio | 44–58 semanas secuenciales con una persona; spike + core primero; segundo desarrollador si se quiere paralelo |
| Rendimiento en gama baja | Baseline Profile; PMF; reducir efectos; probar en dispositivo de 3 GB |
| Dependencias que cambian | Versiones pinneadas; actualizaciones periódicas; docs enlazadas |

## 7. Métricas de aceptación

### 7.1 Android

- RAM: **PMF (RssAnon+swap) de host+renderer** ≤200 MB típico, objetivo 150; sin crecimiento sostenido tras 30 min. No PSS.
- CPU: idle <0,5 %; reproduciendo con UI <3 %; background con pantalla apagada <2 %.
- Frames: <1 % >16,7 ms; p95 <16,7 ms en scroll y transiciones; p99 registrado.
- Arranque: TTID/TTFD medidos; objetivo <2 s en frío en gama media.
- Batería: <3 %/h reproduciendo con pantalla apagada (medir y ajustar).
- APK/AAB: <30 MB.
- Estabilidad: crash-free >99,5 %; ANR <0,5 %.
- Paridad visual: diff ≤2–3 % contra referencias Android acordadas.
- Audio: 1 h en background, Bluetooth, llamada, becoming-noisy, lockscreen.
- Release: target 36, 16 KB verificado en todos los `.so`, package y firma actuales.

### 7.2 Escritorio

- RAM: private bytes de un solo proceso/árbol, ≤200 MB en reposo y ≤250 MB reproduciendo; sin crecimiento en 10 min.
- CPU: ≤2 % de un núcleo reproduciendo; pausa al ocultar o perder foco.
- Bloom: 60 fps a 1200×800, 1 % low ≥50; 45 fps a 2560×1440.
- Blur: 9 superficies a 60 fps en scroll; ≤2 ms extra de GPU por superficie.
- Arranque: ≤1,5 s a ventana y ≤3 s a biblioteca pintada.
- Instalador: <60 MB; updater firmado y verificado.
- Paridad: diff visual y de tiempos contra la app Svelte; karaoke CJK/RTL; floating player transparente.
- Shell: tray, single-instance, asociaciones, SMTC, Discord, wallpaper bridge.

## 8. Decisiones pendientes

1. **Android**: Compose confirmado por el workflow; Makepad solo si «todo Rust» es no negociable y se acepta construir el audio en background fuera del framework.
2. **UniFFI vs JNI a mano**: UniFFI para la UI; JNI en servicios y rutas calientes; medir el overhead de JNA.
3. **Toolchain**: Kotlin 2.2+, compileSdk 37.1, AGP 9.x, JDK 21, Gradle 9, NDK r28+; es un gate, no una casilla.
4. **Memoria**: PMF, no PSS; definir el alcance del árbol de procesos antes del spike.
5. **Almacenamiento**: Music + `READ_MEDIA_AUDIO` en v1; SAF después.
6. **Media3 vs servicio actual**: conservar el servicio actual en v1; Media3 solo si hace falta.
7. **Bloom**: `AndroidExternalSurface` vs `GLSurfaceView`; se decide en el spike.
8. **Escritorio**: salir de Tauri. Qt 6.12/QML primario si cero pérdida es literal; Avalonia 12.2 si se acepta el gap de saturación o si Qt falla el spike. C++ nativo solo con dos seniors y 24–36 persona-meses. WinUI 3/WPF/Flutter/Compose/iced/egui/Freya descartados por blockers duros.
9. **Una sola base de UI**: aplazada. Compose Multiplatform Desktop solo después de Android estable y con gates de RAM/arranque/paridad/shell.
10. **Canal beta**: GitHub APK, Play Internal o ambos.
11. **Orden de las dos reescrituras**: spike de escritorio + extracción del core ahora; después escritorio (Tauri está rechazado) y Android, o al revés si el escritorio puede esperar. Con una persona, secuencial.

## 9. Recomendación

**Salir de Tauri en escritorio y de WebView en Android; un core Rust, dos frontends.**

1. **Ahora (3 semanas)**: spike de escritorio sobre el esqueleto real, con los gates de 5.5. En paralelo, extraer `ciacco-core` (2–4 semanas), que sirve para las dos rutas. No comprometer 20–28 semanas sin estos números.
2. **Si cero pérdida es literal**: Qt 6.12/QML. Pasa limpio; acepta C++/QML, LGPLv3, updater propio y LTS OSS hasta 2027-04. El spike decide rendimiento, no capacidad.
3. **Si aceptas un gap nombrado** (saturate en 3 paneles) y priorizas menor riesgo medido: Avalonia 12.2. C#, MIT, 86,2 MB mínimos; el panel Skia custom decide si el gap se cierra.
4. **Android**: Compose + core Rust, como en las secciones 2–4; 24–30 semanas, beta 16–18.
5. **Capacidad**: una persona no puede con las dos reescrituras a la vez (44–58 semanas secuenciales). Orden recomendado: spike + core, luego escritorio (porque Tauri está rechazado), luego Android; o Android primero si el escritorio puede esperar. Con un segundo desarrollador, en paralelo.
6. **No elegir**: WinUI 3 (sin ventana transparente), WPF (sin backdrop blur), Flutter (sin ventana transparente/multi-ventana), Compose Desktop (RAM/UIA), iced/egui (sin backdrop), Freya (0.x), C++ nativo (coste) salvo que «sin framework» sea obligatorio.
7. **Cero pérdida literal no existe**: el texto se rasteriza distinto y los efectos se reimplementan. La promesa es: ningún efecto o función se elimina, y cada sustitución está nombrada y medida.

## 10. Documentación de referencia

- Compose: https://developer.android.com/develop/ui/compose/documentation
- Compose 1.13 release notes: https://developer.android.com/jetpack/androidx/releases/compose-ui
- Rendimiento en Compose: https://developer.android.com/develop/ui/compose/performance
- Baseline Profiles: https://developer.android.com/topic/performance/baselineprofiles/overview
- Macrobenchmark: https://developer.android.com/studio/profile/macrobenchmark-overview
- `Modifier.blur` (API 31/33): https://developer.android.com/reference/kotlin/androidx/compose/ui/draw/blur.modifier
- AGSL (Android 13+): https://developer.android.com/develop/ui/views/graphics/agsl
- `RuntimeShader`: https://developer.android.com/reference/android/graphics/RuntimeShader
- `AndroidExternalSurface`: https://developer.android.com/reference/kotlin/androidx/compose/ui/viewinterop/AndroidExternalSurface
- MediaSession: https://developer.android.com/media/media3/session
- Tipos de foreground service: https://developer.android.com/develop/background-work/services/fgs/service-types
- SAF: https://developer.android.com/guide/topics/providers/document-provider
- Páginas de 16 KB: https://developer.android.com/guide/practices/page-sizes
- Requisito de target API de Play: https://developer.android.com/google/play/requirements/target-sdk
- Memoria de la app (PMF): https://developer.android.com/topic/performance/memory
- UniFFI: https://mozilla.github.io/uniffi-rs/
- cargo-ndk: https://github.com/bbqsrc/cargo-ndk
- Coil: https://coil-kt.github.io/coil/
- AndroidX releases: https://developer.android.com/jetpack/androidx/versions
- Tauri: https://v2.tauri.app/
- WebView2 memory: https://learn.microsoft.com/microsoft-edge/webview2/concepts/performance
- Makepad: https://github.com/makepad/makepad
- Robrix (Makepad en Android): https://github.com/project-robius/robrix
- Qt 6.12: https://doc.qt.io/qt-6/
- Qt Quick MultiEffect (blur + saturación): https://doc.qt.io/qt-6/qml-qtquick-effects-multieffect.html
- ShaderEffectSource: https://doc.qt.io/qt-6/qml-qtquick-shadereffectsource.html
- QQuickRhiItem: https://doc.qt.io/qt-6/qquickrhiitem.html
- QTextLayout: https://doc.qt.io/qt-6/qtextlayout.html
- Avalonia: https://docs.avaloniaui.net/
- Avalonia BackdropEffect (API): https://github.com/avaloniaui/avalonia-docs/blob/main/api/avalonia/visual.mdx
- Velopack: https://docs.velopack.io/
- WinUI 3 transparencia #1247: https://github.com/microsoft/microsoft-ui-xaml/issues/1247
- Flutter transparencia #71735: https://github.com/flutter/flutter/issues/71735
- Flutter Impeller FragmentShader #192994: https://github.com/flutter/flutter/issues/192994
- Compose Multiplatform: https://www.jetbrains.com/compose-multiplatform/

## Apéndice A. Auditoría CPU de la app Tauri (histórica)

Estos 15 hallazgos se midieron en la app Tauri. Ya no son el plan, pero sirven como stopgap si la reescritura se retrasa y como lecciones para la nueva UI.

| # | Cambio | Archivo | Ahorro estimado | Nota |
|---|---|---|---|---|
| 1 | Poll de reproducción 16 → 33 ms en Now Playing | `stores/app.svelte.ts:2769` | 0,5–1,5 % | todos los visuales ya interpolan por rAF; si el kick se nota, 20–25 ms |
| 2 | SyncedLyrics: no escribir el reloj si la muestra no adelanta >50 ms | `SyncedLyrics.svelte:98` | 0,3–1 % | el rAF de 30 fps queda como único reloj |
| 3 | Bloom subtle del shell 24 → 15 fps | `BloomCanvas.svelte:1567` | 25 % menos ticks | misma cadencia que Android |
| 4 | Quitar `blur` del footer/rail, conservar `saturate` | `PlaybackBar.svelte:513`, `Titlebar.svelte:548` | 0,1–0,4 % combinado | el blur sobre un fondo ya suave es casi identidad |
| 5 | Poll a 250 ms con ventana visible sin foco | `stores/app.svelte.ts:2756` | 0,3–0,8 % | salvo mini player |
| 6 | Congelar el loop de energía de Now Playing sin foco | `NowPlayingView.svelte:324` | 0,2–1 % | el bloom ya se aparca sin foco |
| 7 | Borrar el blur(3px) del estudio de letras y del folder picker | `LyricsStudio.svelte:494`, `FolderPickerModal.svelte:328` | 0,5–2 % | el scrim del 66 % ya separa |
| 8 | FloatingPlayer: gate de 50 ms en el reloj | `FloatingPlayer.svelte:91` | 0,5–1,5 % con floating abierto | |
| 9 | Congelar el motor de letras tras el modal de timing | `SyncedLyrics.svelte:52` | 0,3–1 % | gate `lyricsStudioOpen` |
| 10 | AuxPlayback a 250 ms en pausa + refresh tras comandos | `floating/aux-playback.svelte.ts:34` | 0,1–0,5 % | solo con floating opt-in |
| 11 | Home: calcular los tres estantes en memoria | `stores/app.svelte.ts:1598` | decenas de ms por visita | elimina 3 IPC + SQL, incluido todo `loved` |
| 12 | Bloom: saltar los passes si la escena está vacía | `BloomCanvas.svelte:1332` | décimas | solo reproducción silenciada |
| 13 | Sello de 24 h para el auto-index de arranque | `stores/app.svelte.ts:1801` | 0,1–0,3 s por arranque | el rescan manual sigue forzando |
| 14 | Cap de 60 s al rescan por foco con librería vacía | `stores/app.svelte.ts:1045` | solo estado roto | |
| 15 | Cuantizar energía de CSS vars | `PlaybackBar.svelte:141` | <0,3 % | no verificado; opcional |
