# Rendimiento del shell Qt/QML (2026-12-14)

> [!NOTE]
> **Informe de medición y correcciones aplicadas.** No es normativo: describe lo
> medido en el equipo del autor y los arreglos que ya están en el árbol de trabajo.
> La arquitectura vigente está en `docs/arquitectura.md` y el estado de producto en
> `docs/checklist-producto-1.0.md`. Sirve para que otro agente priorice el trabajo
> pendiente sin repetir el diagnóstico.

## Cómo se midió

Equipo: i5-12450HX, RTX 3050 Laptop 6 GB, Windows 11 26300, 1920×1080 @125 %
(144 Hz), Qt 6.12.1 MinGW.

- **Perfil de medición:** copia local del perfil real (`%APPDATA%\Ciacco`, 416
  pistas) en `desktop/build/look/real-perf`, ruta ignorada por git, con
  `volume = 0` para medir con audio real sin sonido; portadas copiadas de
  `Cache/Covers`. Es válido para mediciones locales de rendimiento con una
  biblioteca de campo siempre que la copia no se versione, no se modifique el
  original y no se publiquen capturas/logs con datos personales. Para tests/CI
  usar fixtures sintéticos.
- `QSG_RENDER_TIMING=1`, `QT_ASSUME_STDERR_HAS_CONSOLE=1` y
  `QT_MESSAGE_PATTERN="%{time process} %{message}"` para tener tiempos de frame y
  de hilo GUI (`Frame prepared: polish/lock/blockedForSync/animations`) y del
  renderer. No mide tiempo de ejecución del kernel GPU.
- Tour determinista reutilizando el smoke (`--smoke [--smoke-hold=ms]`), con y sin
  `--capture-dir`; la mtime de cada PNG da el tiempo de pared por paso.
- CPU y RAM con `Get-Process`: CPU = delta en segundos / tiempo de pared;
  **1,0 núcleo equivalente = 100 % de un hilo lógico** (12 hilos en este equipo).
  La RAM de este informe es `WorkingSet64`, **no `PrivateUsage`**: no es
  comparable con el gate de `docs/estandares-skills-por-capa.md` ni con
  `bench/native`; hay que repetirla con `PrivateUsage`.
- **Builds:** todo lo comparable se midió con `desktop/build-release`
  (`-DCMAKE_BUILD_TYPE=Release`, core Rust `--release`). El build `desktop/build`
  es Debug y enlazaba el core Rust debug por defecto; sus números no sirven.

## Línea base (Release, perfil real de 416 pistas)

| Escenario | CPU (núcleos equiv.) | Frame (`QSG_RENDER_TIMING`) | RAM (`WorkingSet64`*) |
|---|---:|---:|---:|
| En reposo (Inicio, sin reproducir) | 0,002 núcleos | 0,16 s primer frame | 264 MB |
| Reproduciendo (tour completo) | ~0,47 núcleos | 6,4 ms estables a 144 fps | 319 MB |
| Reproduciendo, `liteMode` | 0,11 núcleos | — | — |
| Reproduciendo, sin sinestesia (`bloomIntensity: "off"`) | 0,46 núcleos | — | — |

\* RAM medida con `WorkingSet64`, no comparable con el gate `PrivateUsage`.
`0,16 s` es el primer frame medido tras el arranque; no es un cold start completo.

Lectura: en reposo la app no renderiza (Qt Quick render-on-demand). Reproduciendo
renderiza de forma continua a la frecuencia del monitor por animaciones infinitas
(anillo del play, vinilo de la barra); la sinestesia pesa ~0,06 núcleos y el resto
es el coste de presentar la escena completa a 144 fps. No se observaron frames
perdidos en estado estable, pero el tour completo tiene p95 ≈ 13 ms: esa cifra
incluye transiciones y cargas de vista y no cumple por sí sola el gate
(p95 <= 7,9 ms, 143–144 fps). Hay que repetir la medición separando estado
estable de transiciones y documentando la métrica exacta.

## Hallazgos corregidos

### 1. Ajustes repintaba la ventana a 144 Hz con la barra de Mood oculta

- **Dónde:** `desktop/qml/views/SettingsView.qml`, `SequentialAnimation on x`.
- **Qué pasaba:** `running: parent.visible` se refería al rectángulo interior
  (siempre visible), no a la fila de progreso
  (`store.installingMood && !store.moodJob`). Mientras `SettingsView` estuviera
  cargada, la escena se renderizaba a 144 fps aunque no hubiera nada que ver.
- **Evidencia:** con `--smoke-hold=2500` y `QSG_RENDER_TIMING`, Ajustes producía
  bloques continuos de 144 frames/s durante 20+ s; tras el arreglo, ningún segundo
  supera 60 frames.
- **Arreglo:** `running: root.store.installingMood && !root.store.moodJob`.

### 2. Abrir Ajustes bloqueaba el hilo GUI ~1 s enumerando WASAPI

- **Dónde:** `desktop/qml/views/SettingsView.qml` (`Component.onCompleted`),
  `desktop/qml/Store.qml`, `crates/desktop-ffi` → `ciacco-core`
  `audio::list_output_devices`.
- **Qué pasaba:** `core.outputDevices()` (CPAL/WASAPI) se llamaba al construir la
  vista, en cada visita. El paso "settings-biblioteca" del tour medía ~2,1 s frente
  a ~0,9 s de media.
- **Arreglo:** enumeración perezosa al abrir el menú de salidas
  (`onAboutToShow`), resultado cacheado en `Store.outputDevicesList` +
  `outputDevicesLoaded`; el botón "Actualizar" pasa `force = true`.
- **Pendiente:** la primera apertura del menú sigue bloqueando ~0,5–1 s. Si molesta,
  mover la enumeración a un hilo y publicar la lista con una señal.

### 3. `sampleVisualMeters` serializaba JSON a 60 Hz

- **Dónde:** `desktop/src/core_bridge.cpp`, `crates/desktop-ffi/src/lib.rs`.
- **Qué pasaba:** `EffectCanvas` muestrea la envolvente cada 16 ms (33 ms en el
  shell). Cada llamada invocaba `playback_progress_json`, que serializa todo
  `PlaybackProgress` con serde, y el C++ lo volvía a parsear con `QJsonDocument`
  y a convertir a `QVariantMap`, en el hilo GUI.
- **Arreglo:** struct compartida cxx `VisualMeters` y función `visual_meters` que
  lee `get_progress()` sin construir JSON. `sampleVisualMeters` solo copia floats.
- **Nota:** el struct también devuelve `track_id` y `playing`; la comprobación de
  sesión que hacía el JSON se mantiene.

### 4. Los builds Release enlazaban el core Rust debug

- **Dónde:** `desktop/CMakeLists.txt`, `.github/workflows/ci.yml`,
  `desktop/README.md`.
- **Qué pasaba:** `CIACCO_RUST_PROFILE` tenía valor por defecto `debug`; un
  `-DCMAKE_BUILD_TYPE=Release` producía shell optimizado con core sin optimizar
  (y el CI compilaba `cargo build` sin `--release`). Todo el trabajo de DB, audio,
  análisis y JSON de evento iba a velocidad de debug.
- **Arreglo:** el perfil por defecto sigue a `CMAKE_BUILD_TYPE`; el CI compila
  `cargo build --locked --release -p desktop-ffi`. Las cachés CMake existentes
  conservan su valor; para corregirlas, borrar la entrada o pasar
  `-DCIACCO_RUST_PROFILE=release`.

### 5. El glass re-renderizaba toda la ventana en cada frame

- **Dónde:** `desktop/qml/components/GlassSurface.qml`
  (`ShaderEffectSource { live: true }`).
- **Qué pasaba:** sidebar, barra de reproducción y paneles capturaban
  `glassScene` (la escena completa) en cada frame renderizado y le aplicaban
  `MultiEffect` de blur. Con reproducción activa eso son 144 capturas de escena
  por segundo por superficie.
- **Arreglo:** `live: false` y `scheduleUpdate()` desde un `Timer` de 33 ms que
  corre solo con la ventana activa. Medido: ~0,05 núcleos y trabajo de GPU menos;
  capturas comparadas antes/después sin diferencias visibles (Home idéntica,
  diferencia máxima 3/255).
- **Riesgo:** durante scroll con la app pausada el fondo difuminado va 30 ms por
  detrás. Es invisible con blur 40 px; si se quiere refresco exacto, actualizar
  también en los cambios de vista.

### 6. Modelo negativo en la regla de tiempo de Lyrics Studio

- **Dónde:** `desktop/qml/views/LyricsStudio.qml`.
- **Qué pasaba:** `Math.floor((windowEnd - firstTick) / tickStep) + 1` podía dar
  negativo (visto `Model size of -21 is less than 0`), cargando un `Repeater`
  inválido.
- **Arreglo:** `Math.max(0, ...)`.

## Hallazgos abiertos (por prioridad)

1. **144 fps continuos mientras suena música.** El anillo del play
   (`PlaybackBar.qml`, `SequentialAnimation` infinita con `running:
   playPulseRing.visible`) y el giro del vinilo (`BrandMark.qml`, `spinAnim`)
   mantienen la ventana renderizando a la frecuencia del monitor en cualquier
   vista. Coste medido: ~0,35 núcleos equivalentes (0,47 con efectos frente a
   0,11 en lite; ≈3 % del total de los 12 hilos).
   Qt no expone un tope de FPS por ventana (`QSurfaceFormat::setSwapInterval` no es
   fiable en D3D). Alternativa sin quitar animación: sustituir esos dos
   `NumberAnimation` infinitos por un `Timer` compartido a 16/33 ms que actualice
   `scale`/`opacity`/`rotation` con la misma curva. Requiere comparar el resultado
   visual y decidir si 60 fps basta en un monitor de 144 Hz.
2. **`pollFast` cada 100 ms construye 3–4 documentos JSON** (eventos, jugador,
   progreso, respuestas) y compara `QVariantMap` completos. Con core release es
   barato; si se quiere bajar, migrar a structs cxx como `VisualMeters`.
3. **Cargas de vista síncronas.** Las vistas grandes (Ajustes ~2300 líneas,
   Ecualizador ~1480, Now Playing ~1150, Lyrics Studio ~1000) se construyen en el
   hilo GUI al navegar. Medido con capturas: ~0,1–0,35 s de más por vista sobre la
   base. `viewLoader` usa `asynchronous: false`; evaluar `asynchronous: true`
   aceptando un hueco hasta que el ítem esté listo, o aligerar las vistas.
4. **Scroll no medido.** La inyección de rueda con `mouse_event` no logró foco de
   ventana en la prueba; falta una medición real de scroll en Canciones/Álbumes
   con la biblioteca real (416 pistas) y con 5k sintéticas (`bench/native` solo
   mide el mock).
5. **RAM 264 MB en reposo / 319 MB reproduciendo** con 416 pistas, medida con
   `WorkingSet64` (hay que repetirla con `PrivateUsage`). No investigado;
   candidatos: cachés de portadas, `Store.lyricsCache/coverPaletteCache`, vistas
   ya instanciadas (Now Playing, Lyrics Studio y Ecualizador se cargan al arrancar
   porque sus `Loader` no tienen `active: false`).
6. **`console.log/info/warn` de QML no llega a stderr** en esta app (Windows GUI),
   ni con `QT_ASSUME_STDERR_HAS_CONSOLE=1`, `QT_LOGGING_RULES` ni
   `QT_MESSAGE_PATTERN`. Los marcadores de paso del smoke se pierden; para
   atribuir tiempos se usaron capturas. Revisar si hay `qt.conf`/filtro de
   logging o añadir un `Q_INVOKABLE` de log en `ShellController` para QA.
7. **`desktop/build` (Debug) sigue siendo el build que se compila en
   `desktop/README.md`.** Un desarrollador que juzgue rendimiento desde ahí medirá
   otra app. Considerar documentar el build Release junto al Debug o un
   `CMakePresets.json`.

## Verificación ejecutada

- `ctest --test-dir desktop/build --output-on-failure --no-tests=error`: 1/1
  (`desktop_smoke`, ~15 s). `desktop/build` es Debug y tiene `CIACCO_UI_TESTS=OFF`:
  no cubre `desktop_startup`/`desktop_ui` ni el comportamiento Release.
- `python -I scripts/test-quick.py`: 14/14.
- Capturas del tour (dark y light, escritorio y compacto) revisadas tras los
  cambios de glass y sinestesia; las capturas de `perf-h*` son del fixture
  sintético.
- No hay commit: los cambios están en el árbol de trabajo de `v5`.

Pendiente para cerrar el gate:

- M1 (`cargo fmt --all -- --check`, `cargo clippy --workspace --locked -- -D
  warnings`, `cargo test --workspace --locked`) tras tocar `desktop-ffi` y el
  puente C++.
- M2 Release con `-DCIACCO_UI_TESTS=ON`: `desktop_startup`, `desktop_ui` y
  `desktop_smoke`.
- M9 con `PrivateUsage`, 3 corridas (mediana y rango), estado estable por vista
  separado de transiciones, ventana expuesta y mismo tema/efectos.

## Archivos tocados por este trabajo

- `desktop/qml/views/SettingsView.qml` — animación de Mood, enumeración perezosa.
- `desktop/qml/Store.qml` — caché de salidas de audio.
- `desktop/qml/components/GlassSurface.qml` — captura del glass a 30 Hz.
- `desktop/qml/Main.qml` — `--smoke-hold`, marcadores de smoke a `console.warn`.
- `desktop/qml/views/LyricsStudio.qml` — modelo de ticks no negativo.
- `desktop/src/core_bridge.cpp` — `sampleVisualMeters` sin JSON.
- `crates/desktop-ffi/src/lib.rs` — struct `VisualMeters` + `visual_meters`.
- `desktop/CMakeLists.txt`, `.github/workflows/ci.yml`, `desktop/README.md` —
  perfil Rust por defecto y build Release.
- `docs/auditoria-rendimiento-desktop-2026-12-14.md` — este informe.
- `docs/README.md` — índice de documentación.
