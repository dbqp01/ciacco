# Verificación y benches — Ciacco v5

Ejecuta los comandos desde la raíz del repositorio. El
código de Tauri/Svelte queda en la etiqueta histórica `v4.6.2`.

Reglas generales:

- Para QA y tests usa perfiles temporales o fixtures sintéticos. Para mediciones
  locales de rendimiento puedes copiar un perfil real a una ruta ignorada
  (`desktop/build*/...` o `%TEMP%`), sin modificar el original ni versionar la
  copia; no uses ni publiques `agent.json`, tokens, sesiones o cookies.
- Los builds locales no firman, instalan ni publican releases.
- No ejecutes un build Debug y uno Release a la vez: ambos regeneran cabeceras CXX en
  `target/cxxbridge`.
- Un modo inferior no demuestra lo que cubre uno superior. No declares “listo” sin
  ejecutar el modo que corresponde al cambio.
- Los benches miden; no son gate de correctitud. Su protocolo vive en `bench/README.md`.

Para iterar con menos CPU y probar solo la parte que cambió, usa el
[ciclo local de desarrollo](desarrollo/flujo.md). No sustituye los modos de entrega.

## Elegir el modo según el cambio

| Cambio | Modo mínimo |
|---|---|
| Solo documentación | [Comprobar enlaces, ejemplos y referencias](#revisión-documental). No requiere recompilar el producto. |
| Sitio Astro | [Compilación y diagnóstico de tipos del sitio](../website/README.md). Verificar que se analicen los componentes de `website/`. |
| `ciacco-core` (audio, DB, player, settings, sync, integrations, plugins, `agent_api`) | **M1** |
| Modelos ONNX / Mood / alineado | **M1** + **M6** si hay red/modelo |
| CLI / contrato agéntico | **M1** (incluye tests de CLI y API) |
| `desktop/` C++/QML / `desktop-ffi` | **M2**; añadir **M4** si cambia una vista o interacción |
| Empaquetado Windows | **M5** tras **M2** |
| Android (`devices/`, `android-ffi`) | **M7** (o dejar evidencia del job de CI) |
| Rendimiento / efectos | **M2** Release + **M9**; nunca medir con Debug |
| Plugins | **M1** + **M8** |

## Revisión documental

1. Comprueba `git diff --check` y `git status --short`. Incluye en la revisión los archivos nuevos, que no aparecen en un diff sin preparar.
2. Abre el [índice](README.md). Cada guía debe tener un destino claro y enlaces relativos a archivos que viajen con el repositorio. Comprueba mayúsculas y anclas. Deja las rutas a resultados locales como texto y describe cómo reproducirlos.
3. Contrasta nombres de controles con las vistas, opciones con `--help` o el código y versiones con sus manifiestos y lockfiles. Prueba los ejemplos que no modifiquen el perfil ni publiquen nada. Si una receta crea artefactos, señala destino y requisitos.
4. Comprueba que cada cambio significativo tenga una entrada en [Cambios](cambios.md) según la [regla de documentación](README.md#qué-documentar). Conserva el entorno y los límites de cada [ensayo](verificacion/resultados.md).

## Qué exige el CI

El [flujo nativo](../.github/workflows/ci.yml) se ejecuta en push y pull request.

- **Rust (Linux).** Comprueba el formato de todo el workspace, pero Clippy y los tests de este job se limitan a `ciacco-core` y `ciacco` (CLI). M1 sigue siendo la verificación local del workspace completo.
- **Windows.** Clippy de `desktop-ffi`; [pruebas de FFI, crossfade, gapless y reanudación de seek con el búfer lleno](../scripts/windows/test-ci-rust.py); escritorio Release, tres suites de M2 y controles QML. La caché Cargo reutiliza dependencias y solo se guarda en pushes a `main`, incluso si falla un paso posterior. No almacena un instalador como sustituto de las pruebas.
- **Despliegue Windows.** Con compilación correcta, la auditoría de dependencias y el despliegue aislado pueden ejecutarse aunque falle la interfaz. En pull request se ensaya además un instalador sin firma tras validar el despliegue. Un despliegue correcto no compensa una suite fallida.
- **Android.** M7 compila dos ABI y valida el APK. Las pruebas de dispositivo físico se registran aparte.
- **Etiquetas.** Un push de una etiqueta `v5*` añade la prueba CLAP y prepara el instalador Windows sin firma, un ZIP portable y `SHA256SUMS.txt`. Solo si pasan Rust, Windows y Android, `publish-v5` crea o actualiza la GitHub Release de esa etiqueta. Un push a `main` sin etiqueta no publica. No crear ni reenviar etiquetas para probar este procedimiento.

## M1 - Core Rust y CLI (workspace completo)

```powershell
cargo fmt --all -- --check
if ($LASTEXITCODE) { throw 'Falló el formato de Rust' }
cargo clippy --workspace --locked -- -D warnings
if ($LASTEXITCODE) { throw 'Falló Clippy' }
cargo test --workspace --locked
if ($LASTEXITCODE) { throw 'Fallaron las pruebas de Rust' }
```

Cubre: lógica de `ciacco-core`, FFI de escritorio/Android (compilación), CLI, API
loopback, plugins, sync en loopback, DSP/EQ, DB y tests de no-regresión. La prueba de
CLI concurrente inicia un daemon temporal. No cubre la UI Qt, la salida de audio
física, Android en dispositivo ni rendimiento.

**Windows con sandbox:** si dos pruebas de letras fallan al crear enlaces físicos (error 5) o la prueba del servicio de plugins no inicia su ejecutable temporal (error 267), conserva el registro. En una sesión de prueba permitida, apunta `TEMP` y `TMP` a una carpeta corta existente en NTFS, con permiso para crear enlaces físicos y ejecutar el servicio de prueba. Repite `cargo test --workspace --locked` completo sin desactivar protecciones ni omitir pruebas. En la Ola 1 esa repetición dio 540 aprobadas, 0 fallidas y 3 ignoradas por defecto. Si el fallo persiste, M1 no pasa.

## M2 - Escritorio Release (gate local de Qt)

Requiere Rust `x86_64-pc-windows-gnu`, CMake, Ninja, Python 3.11+, Qt 6.12.1 con
ShaderTools/ImageFormats y el MinGW de Qt **antes** que cualquier WinLibs en `PATH`.

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"

cargo build --locked --release -p desktop-ffi
if ($LASTEXITCODE) { throw 'Falló desktop-ffi' }
cmake -S desktop -B target/qt-release -G Ninja `
  -DCMAKE_BUILD_TYPE=Release `
  -DCIACCO_RUST_PROFILE=release `
  -DBUILD_TESTING=ON `
  -DCIACCO_UI_TESTS=ON `
  -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR"
if ($LASTEXITCODE) { throw 'Falló la configuración de Qt' }
cmake --build target/qt-release --parallel 2
if ($LASTEXITCODE) { throw 'Falló la compilación de Qt' }
$tests = (ctest --test-dir target/qt-release --show-only=json-v1 | ConvertFrom-Json).tests.name
foreach ($suite in 'desktop_startup','desktop_ui','desktop_smoke') {
    if ($suite -notin $tests) { throw "Falta la suite $suite" }
}
ctest --test-dir target/qt-release --output-on-failure --no-tests=error
if ($LASTEXITCODE) { throw 'Falló CTest' }
python -I scripts/test-quick.py
if ($LASTEXITCODE) { throw 'Fallaron los controles QML' }
Get-FileHash target/qt-release/ciacco_desktop.exe,target/qt-release/ciacco_ui_tests.exe -Algorithm SHA256
```

Qué ejecuta:

- `ctest` con `CIACCO_UI_TESTS=ON`: `desktop_startup` (instancia/lanzamiento),
  `desktop_ui` (suite de integración QML) y `desktop_smoke` (arranque offscreen con
  radio de prueba). En Windows usa el directorio de fuentes del sistema y una
  pantalla offscreen de 1920 × 1080 a 96 DPI. El runner de UI inicia proveedores
  sintéticos separados en loopback, asigna sus puertos y los cierra al terminar;
  no necesita cuentas, red externa ni un perfil real. Sin `CIACCO_UI_TESTS=ON`,
  `ctest` solo corre `desktop_smoke`.
- `scripts/test-quick.py`: ejecuta `qmltestrunner` sobre los controles aislados
  (geometría/teclado de la barra de posición, roles y acciones accesibles, contraste
  de tokens en ambos temas).

El perfil de Rust por defecto en el árbol actual sigue a `CMAKE_BUILD_TYPE`, pero
pasarlo explícito evita ambigüedad. No midas rendimiento con un build Debug: el core
sin optimizar distorsiona las cifras.

Si reutilizas un árbol de CMake entre revisiones, comprueba que Ninja
regeneró los recursos de QML y enlazó ambos ejecutables. Una exportación
de Git puede conservar fechas de archivo anteriores al binario existente.
Ante la duda configura un directorio de compilación nuevo. CTest escribe
`desktop-startup-results.txt` y `desktop-ui-results.txt` dentro del árbol
de compilación. Guarda los resultados antes de repetir el pase.

### Detección de archivos en Windows

El smoke no activa el observador. Hay dos pruebas complementarias.

En un volumen NTFS de Windows, [el puente](../crates/desktop-ffi/src/lib.rs)
crea su propio directorio temporal con una unión de directorios (`junction`).
La prueba comprueba que el indexador no siga la unión, respete las referencias
existentes y detecte archivos que llegan a subcarpetas. M1 la omite por defecto.
Ejecútala fuera de cualquier compilación Release.

```powershell
cargo test --locked -p desktop-ffi watched_library_reconciles_incrementally_and_never_follows_a_junction -- --ignored
```

El caso nativo de [Ajustes](../desktop/tests/quick/tst_library_watch_settings.qml)
requiere una variable explícita y usa su propia carpeta temporal. Con M2
configurado y las herramientas de Qt en la consola, ejecuta solo ese archivo.

```powershell
$prev = $env:CIACCO_TEST_LIBRARY_WATCH
try {
    $env:CIACCO_TEST_LIBRARY_WATCH = '1'
    python -I scripts/dev.py ui library_watch_settings --build-dir target/qt-release
    if ($LASTEXITCODE) { throw 'Falló la prueba de detección' }
} finally {
    $env:CIACCO_TEST_LIBRARY_WATCH = $prev
}
```

Exige que pase `test_switch_watches_new_files_and_keeps_manual_scan_available`.
El resultado debe mostrar la segunda pista sin ordenar un escaneo y la tercera
solo tras pedirlo con el interruptor apagado. Para cuentas usa
`python -I scripts/dev.py ui native_account_library --build-dir target/qt-release`.
El proveedor simulado comprueba lectura, permiso denegado, paginación y reintento.

### Álbum remoto y desenfoque de la letra

Si el pase general omite un caso, registra el motivo y repítelo con las
condiciones que exige. Conserva por separado los totales del pase general y
de cada repetición. Un `SKIP` puede dejar el código de salida en cero. Comprueba
que el informe muestre `PASS` para el método concreto.

Para probar el [guardado de un álbum](../desktop/tests/quick/tst_unified_library.qml)
con servicios temporales nuevos, usa una consola aparte con el PATH de M2.

```powershell
python -I scripts/dev.py ui unified_library --build-dir target/qt-release `
  --test UnifiedLibrary::test_save_remote_album_downloads_tracks_and_reuses_them
if ($LASTEXITCODE) { throw 'Falló la prueba de guardado del álbum' }
```

El [desenfoque de la letra](../desktop/tests/quick/tst_lyric_depth.qml) requiere
renderizar el shader. Ejecuta desde Windows con el PATH de M2. Este ejemplo abre
una ventana de prueba. Para aislarla en otro escritorio existe el auxiliar
[PrivateQaDesktop](../scripts/windows/PrivateQaDesktop.cs). Pedir D3D11 no
identifica la GPU ni mide el rendimiento.

```powershell
$env:QT_ASSUME_STDERR_HAS_CONSOLE = '1'
$env:QT_QPA_PLATFORM = 'windows'
$env:QT_QUICK_BACKEND = $null
$env:QSG_RHI_BACKEND = 'd3d11'
.\target\qt-release\ciacco_ui_tests.exe -input desktop/tests/quick/tst_lyric_depth.qml `
  -o -,txt LyricDepth::test_rendered_blur_has_no_needle_at_its_center
if ($LASTEXITCODE) { throw 'Falló la prueba de desenfoque' }
```

### Comprobar la bienvenida

Con el árbol Release de M2 ya configurado, desde la raíz del repositorio:

```powershell
python -I scripts/dev.py ui onboarding --build-dir target/qt-release
python -I scripts/dev.py ui onboarding_workshop --build-dir target/qt-release
```

La primera suite cubre la ruta rápida con una carpeta de prueba, navegación manual, foco, muestras sin audio, accesibilidad, plugins opcionales y aceptación o rechazo del plan de agente. La segunda recorre el mapa completo, avanza y retrocede con cambios, verifica el arranque visual, la pausa, el salto y la persistencia solo mediante acciones explícitas. Ambas usan el perfil temporal del ejecutor. Ninguna requiere una cuenta externa.

## M3 — Escritorio Debug (solo iteración de UI)

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"

cargo build --locked -p desktop-ffi
if ($LASTEXITCODE) { throw 'Falló desktop-ffi Debug' }
cmake -S desktop -B target/qt-debug -G Ninja `
  -DCMAKE_BUILD_TYPE=Debug `
  -DCIACCO_RUST_PROFILE=debug `
  -DBUILD_TESTING=ON `
  -DCIACCO_UI_TESTS=ON `
  -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR"
if ($LASTEXITCODE) { throw 'Falló la configuración Debug' }
cmake --build target/qt-debug --parallel 2
if ($LASTEXITCODE) { throw 'Falló la compilación Debug' }
ctest --test-dir target/qt-debug --output-on-failure --no-tests=error
if ($LASTEXITCODE) { throw 'Falló CTest Debug' }
python -I scripts/test-quick.py
if ($LASTEXITCODE) { throw 'Fallaron los controles QML' }
Get-FileHash target/qt-debug/ciacco_desktop.exe,target/qt-debug/ciacco_ui_tests.exe -Algorithm SHA256
```

No usar para benchmarks ni para afirmar el estado de rendimiento del release.

## M4 — Smoke visual y recorrido con capturas

Ejecuta esta receta en una **consola PowerShell aparte** con el PATH de M2 y
FFmpeg. Las variables de renderizado permanecen en esa consola. Se crean diez
FLAC silenciosos de 30 s con marcas LRC, dos perfiles temporales sin Internet
y capturas en 1536 × 864 y 960 × 620. Si usas otro árbol Release, ajusta
`$build`. Mantén siempre la ruta de perfil explícita.

```powershell
$build = 'target/qt-release'
$exe = (Resolve-Path (Join-Path $build 'ciacco_desktop.exe')).Path
$qa = Join-Path $env:TEMP ("ciacco-ui-qa-" + [guid]::NewGuid().ToString('N'))
$music = Join-Path $qa 'Music'
New-Item -ItemType Directory -Path $music | Out-Null
$screen = '{"screens":[{"name":"QA","x":0,"y":0,"width":1920,"height":1080,"logicalDpi":96,"logicalBaseDpi":96,"dpr":1.0}]}'
[IO.File]::WriteAllText((Join-Path $qa 'screen.json'), $screen)
foreach ($i in 1..10) {
    $base = Join-Path $music ('Pista-{0:D2}' -f $i)
    ffmpeg -hide_banner -loglevel error -f lavfi -i 'anullsrc=r=48000:cl=stereo' -t 30 `
        -metadata "title=Pista $i de prueba" -metadata 'artist=Ciacco QA' `
        -metadata 'album=Ensayo local' -c:a flac "$base.flac"
    if ($LASTEXITCODE) { throw "Falló la pista $i" }
    [IO.File]::WriteAllLines("$base.lrc", [string[]]@('[00:04.00]Marca uno', '[00:07.00]Marca dos'))
}
$env:QT_ASSUME_STDERR_HAS_CONSOLE = '1'
$env:QT_QPA_PLATFORM = 'offscreen:configfile=screen.json'
$env:QT_QUICK_BACKEND = 'software'
$env:QT_QPA_FONTDIR = Join-Path $env:WINDIR 'Fonts'
foreach ($size in 'normal','compact') {
    $profile = Join-Path $qa "$size/Profile"
    $shots = Join-Path $qa "$size/Capturas"
    New-Item -ItemType Directory -Path $profile,$shots | Out-Null
    [IO.File]::WriteAllText((Join-Path $profile 'v5-settings.json'), '{"internetEnabled":false}')
    $launchArgs = '--smoke --smoke-journey --no-audio --no-agent-api --no-sync --app-data "{0}" --capture-dir "{1}" --import "{2}"' -f $profile,$shots,$music
    if ($size -eq 'compact') { $launchArgs += ' --smoke-compact' }
    $run = Start-Process -FilePath $exe -ArgumentList $launchArgs -WorkingDirectory $qa `
        -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput "$qa/$size.out" `
        -RedirectStandardError "$qa/$size.err"
    if ($run.ExitCode) { throw "Falló $size ($($run.ExitCode)). Revisar $qa" }
    $images = @(Get-ChildItem -LiteralPath $shots -Filter '*.png')
    $log = Get-Content -LiteralPath "$qa/$size.err" -Raw
    $journey = 'journey-search','journey-play-result','journey-lyrics','journey-seek','journey-return','journey-light-reduced'
    foreach ($step in $journey) {
        if ($log -notmatch "Ciacco smoke: $step ok") { throw "Revisar $step en $qa/$size.err" }
    }
    foreach ($step in (@('home','nowplaying') + $journey)) {
        if (-not ($images.Name -match "^\d+-$step\.png$")) { throw "Falta $step en $shots" }
    }
    "$size · $($images.Count) capturas en $shots"
}
```

Revisa ambos archivos `.err` y compara los PNG siguiendo la [matriz de pantallas](producto/diseno.md#revisión-por-pantalla).
El adaptador offscreen puede indicar que no admite `raise()`. Para comprobar
el foco entre ventanas hace falta el escritorio nativo. Investiga por separado
los errores de carga, propiedades o señales que aparezcan.
El recorrido `--smoke-journey` comprueba búsqueda, reproducción simulada, contexto
de cola, salto a un verso, retorno del foco y cambio al tema claro con movimiento
reducido. Las fichas sin portada ejercitan el color de reserva. Repite con
portadas sintéticas claras y oscuras para evaluar el acento. Esta ejecución
usa `--no-audio` y renderizado por software.

### Repetir con una portada de prueba

Para comparar el fondo de reserva con un color de álbum reconocible, repite M4
con **otra carpeta temporal**. Inserta el siguiente bloque justo después de
crear los diez FLAC y sus LRC, antes de configurar Qt. Utiliza únicamente las
pistas silenciosas recién creadas en `$music`. El bloque añade la portada a
esas copias. Comprueba después la carátula, los botones y la lectura de la
[misma línea](producto/diseno.md#capturas-de-referencia) a los cuatro segundos.

```powershell
$cover = Join-Path $qa 'cover.jpg'
$colors = 'c0=0xFFEEC9:c1=0xFF8950:c2=0xC82C62:c3=0x481E5D:c4=0x170F2B'
$pattern = "gradients=size=768x768:type=radial:x0=540:y0=208:x1=70:y1=740:n=5:${colors}:seed=17"
ffmpeg -nostdin -hide_banner -loglevel error -f lavfi -i $pattern -frames:v 1 -q:v 3 $cover
if ($LASTEXITCODE) { throw 'Falló el patrón de color' }
foreach ($i in 1..10) {
    $base = Join-Path $music ('Pista-{0:D2}' -f $i)
    $out = "$base-con-portada.flac"
    ffmpeg -nostdin -hide_banner -loglevel error -i "$base.flac" -i $cover -map 0:a -map 1:v -c copy -disposition:v attached_pic $out
    if ($LASTEXITCODE) { throw "Falló la portada de la pista $i" }
    Move-Item -LiteralPath $out -Destination "$base.flac" -Force
}
```

### Capturas de una vista durante las pruebas

Para comparar **Servicios** con distintas cantidades de filas, ejecuta el
[caso de Plugins](../desktop/tests/quick/tst_sources.qml) con el árbol de M2
y el entorno de Qt. El [auxiliar de captura](../desktop/tests/quick/FolderCase.qml)
solo escribe imágenes cuando existe `CIACCO_TEST_CAPTURES`. El inventario que
se ve en ellas es de prueba. Para otra pantalla elige una suite que llame
a `capture()`, como [Ajustes](../desktop/tests/quick/tst_settings.qml).

```powershell
$prev = $env:CIACCO_TEST_CAPTURES
$shots = Join-Path $env:TEMP ("ciacco-vistas-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $shots | Out-Null
try {
    $env:CIACCO_TEST_CAPTURES = $shots
    python -I scripts/dev.py ui sources --build-dir target/qt-release
    if ($LASTEXITCODE) { throw 'Revisa el resultado de la suite de Plugins' }
    if (-not (Test-Path "$shots/plugins-lista-960-claro.png")) { throw 'Falta la captura compacta' }
    Get-ChildItem -LiteralPath $shots -Filter '*.png'
} finally {
    $env:CIACCO_TEST_CAPTURES = $prev
}
```

### Verificación manual que el smoke no sustituye

Con perfil nuevo, en una consola sin las variables offscreen/software, abrir el
binario nativo y revisar:

| Superficie | Prueba de aceptación |
|---|---|
| Navegación y teclado | En la ventana propia, Tab/Shift+Tab no recorren ni seleccionan controles, Espacio pausa/reanuda aunque el último clic fuera un botón, Enter conserva las acciones explícitas; Esc cierra solo la capa superior, Ctrl+K enfoca búsqueda; escribir con IME o Espacio en el campo no alterna la reproducción. Los diálogos nativos conservan sus teclas propias. |
| DPI y plano visual | 960×620 y 1536×864 en 100 %, 125 %, 150 % y 200 % si están disponibles; mover entre pantallas distintas y reabrir el flotante. Buscar recortes de título, texto, sliders, fila inferior y scroll detrás de controles. |
| Contraste y accesibilidad | Tema claro/oscuro, portada clara y oscura, acento dinámico, foco, error/advertencia/éxito y movimiento reducido. Con Narrator, confirmar nombre, rol, estado, foco y acción; el harness offscreen no representa al lector de pantalla. |
| Reproducción | Con autorización de salida de audio y solo el fixture: reproducir, pausar, buscar inicio/fin, avanzar, reordenar cola, repetir y comprobar EOF en bandeja. Con dos pistas distintas, verificar avance. Confirmar que el flotante comparte pista/cola y que reabrir la ventana no reinicia audio. |
| Rendimiento | Misma pista, resolución, renderizador y ajustes: medir reposo, reproducción, cambio de pista y animaciones con el protocolo de `bench/README.md` (Release). Distinguir GPU de la app QML y de Wallpaper Engine. Verificar que movimiento reducido detiene animaciones decorativas. |

Registra commit, SHA-256 del ejecutable, plataforma/Qt, resolución, escala y resultado
por caso; usa «no probado» cuando falte entorno gráfico, audio físico, hardware o
lector de pantalla.

## M5 — Empaquetado Windows (no publica)

Para comprobar el despliegue local usa el `windeployqt` del mismo kit Qt que
compiló la aplicación. El modo de verificación comprueba que el EXE contiene
un icono nativo de Windows, prepara una copia temporal y prueba su arranque
sin las DLL del entorno de desarrollo en PATH. No comprueba el aspecto del icono en la barra de tareas.

```powershell
python -I scripts/windows/package.py target/qt-release/ciacco_desktop.exe --verify-only
```

Conserva los avisos de `windeployqt` aunque termine con código cero. Revisa las
traducciones, la procedencia de las bibliotecas del compilador y los requisitos
del renderizador elegido en la máquina limpia.

La prueba aporta el adaptador offscreen por separado. El contenido desplegado
conserva el adaptador de Windows. **Solo cuando se haya solicitado un instalador**,
omite `--verify-only` y proporciona NSIS 3 (`makensis` en PATH o `--makensis`).
El resultado predeterminado se escribe en `target/` y queda sin firmar.

`--output` permite escribir el instalador en una ruta de ensayo. El instalador
rechaza antes de copiar los destinos que exceden la longitud admitida por el
contenido, y un error de extracción impide el registro de la instalación.
El desinstalador enumera solo los archivos distribuidos; no borra el perfil.

Para comprobar instalación, actualización y desinstalación completas, usa un
Windows desechable: incluso con `/D` el instalador de producción registra la app
en HKCU y crea un acceso en el menú Inicio. Comprueba que un destino demasiado
largo falla sin extraer archivos y que los datos existentes se conservan.

## M6 — Modelos ONNX (opcional; CI en tags `v5*`)

La prueba CLAP está excluida del pase normal para que el workspace se pruebe sin red.
Para probar instalación desde cero:

```powershell
$env:CIACCO_MODELS_DIR = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$env:CIACCO_TEST_INSTALL_CLAP = '1'
cargo test --locked -p ciacco-core clap_onnx_smoke -- --ignored
```

Con un directorio ya preparado, define solo `CIACCO_MODELS_DIR`. El modelo
`Xenova/clap-htsat-unfused` cuantizado corre en CPU: la sesión DirectML con ONNX
Runtime 1.24.4 produjo una violación de acceso en las pruebas. No cuentes esta prueba
como validación de GPU. El alineado de letras conserva su propia selección de
proveedor.

Para regenerar `text_anchors.json`: `scripts/clap-anchors.py` con el directorio que
contiene `text.onnx` y `tokenizer.json` de la revisión fijada en el script, seguido de
la ruta de salida. El generador verifica ambos archivos; el preprocesado de audio de
referencia usa 50–14 000 Hz, no el mínimo predeterminado de 0 Hz.

## M7 — Android

El trabajo `android` del [CI](../.github/workflows/ci.yml) prepara Gradle 9.6.0.
En local, usa el wrapper del repositorio con JDK 21, SDK 37.1, build-tools
36.0.0, NDK 30.0.16248370, los destinos de Rust y `cargo-ndk`. En Linux,
desde la raíz, ejecuta estos pasos.

```bash
bash devices/tools/build-native.sh --release
bash devices/gradlew -p devices :app:testGithubDebugUnitTest :app:assembleGithubDebug
python3 -I scripts/check-apk.py devices/app/build/outputs/apk/github/debug/*.apk \
  --readelf "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf" \
  --zipalign "$ANDROID_HOME/build-tools/36.0.0/zipalign"
```

En Windows usa la [secuencia completa de PowerShell](../devices/README.md) con las rutas de herramientas de Windows.
El chequeo verifica alineación de 16 KB de todos los `.so` y del ZIP, y que los
símbolos UniFFI generados coincidan con el puente Rust. Un APK válido no demuestra
reproducción en segundo plano, autonomía, TalkBack ni sync entre dos equipos.

## M8 — Plugins

- El host de plugins y sus contratos se cubren en **M1** (`cargo test --workspace --locked`).
- `desktop_smoke` de **M2** incluye `--smoke-radio` con el plugin
  [Internet Radio](../plugins/internet-radio). Comprueba la apertura del catálogo de prueba en silencio.
- En un perfil temporal, verifica el [ejemplo JS](integraciones/proveedores.md#comprobar-el-ejemplo-sin-reproducir-audio)
  tanto desactivado como habilitado. Para la [cuenta de prueba](integraciones/plugins.md#lectura-de-la-biblioteca-de-una-cuenta)
  usa el caso `native_account_library` de M2. Registra por separado la prueba de cualquier servicio externo.
- Revisa en M2 los recorridos de [catálogo](../desktop/tests/quick/tst_native_registry.qml), [gestión de plugins](../desktop/tests/quick/tst_sources.qml) y [continuidad desde Buscar](../desktop/tests/quick/tst_search_queue_continuation.qml). Contrasta el caso de radio con las [condiciones de extensión](integraciones/plugins.md#continuidad-de-la-cola-remota).
- Para cola, reintentos y descargas usa `python -I scripts/dev.py ui functional_regressions --build-dir target/qt-release`. El proveedor simulado mantiene el mismo ID remoto en dos orígenes. Comprueba la copia que corresponde a cada uno y el rechazo de una transferencia simultánea.
- Para `sessionOnly` revisa en M1 los casos `session_only_provider_keeps_local_and_durable_rows_but_never_saves_remote_content`, `session_only_js_errors_use_exact_host_notices_without_formatting_exceptions` y `retired_audius_does_not_restore_session_rows_or_remove_manual_install` del [host](../crates/ciacco-core/src/plugins/tests.rs).
- Los sidecars externos (por ejemplo `ciacco-ytm-bridge`, fuera de este repo) se
  prueban según su propio README. No forman parte del gate MIT de Ciacco.

**Prueba histórica de Audius.** [El script anterior](../scripts/test-audius.py)
presupone que el adaptador queda habilitado al instalarlo. Hoy el host lo deja
desactivado por su política de sesión. El script falla antes de comprobar las
respuestas simuladas. Conserva el rechazo y registra ese resultado aparte.
Audius está fuera del catálogo incluido.

## M9 — Benches (no gate de correctitud)

El [protocolo de medición](../bench/README.md) separa el [escritorio real](../bench/README.md#medir-la-memoria-del-escritorio-real-en-windows) de los prototipos. Para Windows usa `bench/windows-memory.ps1` con el ejecutable Release.
Resumen:

- Solo Release; ventana expuesta; `QT_ASSUME_STDERR_HAS_CONSOLE=1` en Qt.
- 3 corridas, mediana y rango; anotar commit, build, SO, GPU/CPU, resolución, DPI, Hz
  y cargas de fondo.
- El bench nativo actual (`bench/native/`) mide el QML del mock, no la app C++ real
  con audio. No presentes esas cifras como medición final del binario.

```powershell
$env:QT_ROOT_DIR = "C:\Qt\6.12.1\mingw_64"
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
cmake -S bench/native -B bench/native/build-release -G Ninja `
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR"
cmake --build bench/native/build-release
$env:QT_ASSUME_STDERR_HAS_CONSOLE = "1"
.\bench\native\build-release\ciacco_bench.exe --suite
```

## Índice de desarrollo

Al cambiar el [MCP de navegación](desarrollo/flujo.md#navegar-el-código-con-ciacco_v5),
reconstruye el índice si procede y ejecuta `python scripts/test-graph-mcp.py`.
Comprueba el protocolo stdio, el rechazo de una entrada vacía y las rutas de
escritorio y Android. El resultado solo valida la herramienta de desarrollo.

## Plantilla de reporte

Todo agente que diga “verificado” debe poder responder con esto:

```text
Fecha / rama / commit:
Modo(s) ejecutado(s): M1 | M2 | M3 | M4 | M5 | M6 | M7 | M8 | M9
Entorno: SO, rustc, Qt/MinGW o JDK/Gradle/NDK, perfil Debug/Release
Resultado: PASS | FAIL | PARCIAL (por qué)
Evidencia: comandos, salida relevante, rutas de capturas/logs/SHA-256
No cubierto / no probado:
```

## Lo que ninguna prueba automatizada demuestra

- Salida de audio física, latencia audible, gapless percibido ni device switching real.
- FPS/CPU/RAM de la app real con motor de audio si se midió solo el mock.
- Accesibilidad con Narrator/TalkBack, IME, DPI mixto o multitáctil real.
- Reproducción Android en segundo plano, batería, temperatura y sync entre dos equipos.
- Sellado de release, firma, updater o instalación real.
