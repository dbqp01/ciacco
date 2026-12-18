# Verificación y benches — Ciacco v5

Runbook único para comprobar la rama `v5`. Ejecutar desde la raíz del repo. El
workspace Cargo no incluye `src-tauri` (app de referencia 4.6.2).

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
[ciclo local de desarrollo](iteracion-local.md). No sustituye los modos de entrega.

## Elegir el modo según el cambio

| Cambio | Modo mínimo |
|---|---|
| Solo documentación | Revisar enlaces y rutas; no hace falta build |
| `ciacco-core` (audio, DB, player, settings, sync, integrations, plugins, `agent_api`) | **M1** |
| Modelos ONNX / Mood / alineado | **M1** + **M6** si hay red/modelo |
| CLI / contrato agéntico | **M1** (incluye tests de CLI y API) |
| `desktop/` C++/QML / `desktop-ffi` | **M2**; añadir **M4** si cambia una vista o interacción |
| Empaquetado Windows | **M5** tras **M2** |
| Android (`devices/`, `android-ffi`) | **M7** (o dejar evidencia del job de CI) |
| Rendimiento / efectos | **M2** Release + **M9**; nunca medir con Debug |
| Plugins | **M1** + **M8** |

## M1 — Core Rust y CLI (rápido)

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo test --workspace --locked
```

Cubre: lógica de `ciacco-core`, FFI de escritorio/Android (compilación), CLI, API
loopback, plugins, sync en loopback, DSP/EQ, DB y tests de no-regresión. La prueba de
CLI concurrente inicia un daemon temporal. No cubre la UI Qt, la salida de audio
física, Android en dispositivo ni rendimiento.

## M2 — Escritorio Release (gate local de Qt)

Requiere Rust `x86_64-pc-windows-gnu`, CMake, Ninja, Python 3.11+, Qt 6.12.1 con
ShaderTools/ImageFormats y el MinGW de Qt **antes** que cualquier WinLibs en `PATH`.

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"

cargo build --locked --release -p desktop-ffi
cmake -S desktop -B target/qt-release -G Ninja `
  -DCMAKE_BUILD_TYPE=Release `
  -DCIACCO_RUST_PROFILE=release `
  -DBUILD_TESTING=ON `
  -DCIACCO_UI_TESTS=ON `
  -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR"
cmake --build target/qt-release --parallel 2
ctest --test-dir target/qt-release --output-on-failure --no-tests=error
python -I scripts/test-quick.py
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

## M3 — Escritorio Debug (solo iteración de UI)

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"

cargo build --locked -p desktop-ffi
cmake -S desktop -B target/qt-debug -G Ninja `
  -DCMAKE_BUILD_TYPE=Debug `
  -DCIACCO_RUST_PROFILE=debug `
  -DBUILD_TESTING=ON `
  -DCIACCO_UI_TESTS=ON `
  -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR"
cmake --build target/qt-debug --parallel 2
ctest --test-dir target/qt-debug --output-on-failure --no-tests=error
python -I scripts/test-quick.py
```

No usar para benchmarks ni para afirmar el estado de rendimiento del release.

## M4 — Smoke visual y recorrido con capturas

Complementa a M2 cuando cambia una vista o interacción. Para el smoke automático
crea un fixture sintético con FFmpeg. Si no hay FFmpeg, omite el fixture y anota
que las pantallas dependientes de pista no quedaron comprobadas. Para una
inspección manual con biblioteca real puedes usar una copia en una ruta ignorada
(`desktop/build*/...` o `%TEMP%`), sin guardar capturas con datos personales en
el repo. Ejecuta una variante por vez; repite con un perfil nuevo y añade
`--smoke-compact` para el tamaño mínimo.

```powershell
$build = 'target/qt-release'
$qa = Join-Path $env:TEMP ("ciacco-ui-qa-" + [guid]::NewGuid().ToString('N'))
$music = Join-Path $qa 'Music'
$profile = Join-Path $qa 'Profile'
$playlists = Join-Path $profile 'Playlists'
$shots = Join-Path $qa 'Capturas'
New-Item -ItemType Directory -Path $music,$profile,$playlists,$shots | Out-Null

ffmpeg -hide_banner -loglevel error -f lavfi -i 'sine=frequency=440:duration=8' `
  -metadata 'title=Pulso de prueba' -metadata 'artist=Ciacco QA' `
  -metadata 'album=Fixture local' -c:a flac (Join-Path $music '01.flac')
if ($LASTEXITCODE) { throw 'Falló fixture sintético' }

$exe = (Resolve-Path (Join-Path $build 'ciacco_desktop.exe')).Path
$screen = '{"screens":[{"name":"QA","x":0,"y":0,"width":1920,"height":1080,"logicalDpi":96,"logicalBaseDpi":96,"dpr":1.0}]}'
[IO.File]::WriteAllText((Join-Path $qa 'screen.json'), $screen, [Text.UTF8Encoding]::new($false))

$env:QT_QPA_PLATFORM = 'offscreen:configfile=screen.json'
$env:QT_QUICK_BACKEND = 'software'
$env:QT_QPA_FONTDIR = Join-Path $env:WINDIR 'Fonts' # Solo para el proceso offscreen.
$launchArgs = '--smoke --no-audio --no-agent-api --no-sync --app-data "{0}" --playlists "{1}" --capture-dir "{2}" --import "{3}"' -f $profile,$playlists,$shots,$music
$run = Start-Process -FilePath $exe -ArgumentList $launchArgs -WorkingDirectory $qa -WindowStyle Hidden -Wait -PassThru `
  -RedirectStandardOutput (Join-Path $qa 'stdout.log') -RedirectStandardError (Join-Path $qa 'stderr.log')
if ($run.ExitCode) { throw "Falló smoke visual: $($run.ExitCode). Revisar $qa." }

$images = @(Get-ChildItem -LiteralPath $shots -Filter '*.png')
if (-not ($images.Name -match 'home\.png$') -or -not ($images.Name -match 'nowplaying\.png$')) {
    throw "Smoke incompleto: faltan capturas de Inicio o En reproducción. Revisar $qa."
}
$images | Select-Object Name,Length
```

Para el **recorrido de integración**, usa diez FLAC sintéticos de 30 s con títulos
distintos y un `.lrc` homónimo por pista (al menos dos líneas, por ejemplo
`[00:04.00]` y `[00:07.00]`). Añade `--smoke-journey` al comando anterior, tanto en
escritorio como en compacto. Comprueba foco y reproducción desde búsqueda, contexto
de cola, letra local, seek a una línea, restauración de foco y cambio a tema claro con
movimiento reducido.

Un código de salida 0 sin capturas no demuestra que se renderizaron las vistas. Si el
texto aparece como cuadrados, revisa `QT_QPA_FONTDIR`. Revisa los PNG de escritorio y
compacto por superposición con la barra, recortes y orden visual, y revisa los logs
por errores QML.

### Verificación manual que el smoke no sustituye

Con perfil nuevo, en una consola sin las variables offscreen/software, abrir el
binario nativo y revisar:

| Superficie | Prueba de aceptación |
|---|---|
| Navegación y teclado | Tab/Shift+Tab en ventana y diálogos, foco visible, Enter/Espacio en botones, Esc cierra solo la capa superior y vuelve al disparador, Ctrl+K enfoca búsqueda; escribir con IME o Espacio en el campo no alterna la reproducción. |
| DPI y plano visual | 960×620 y 1536×864 en 100 %, 125 %, 150 % y 200 % si están disponibles; mover entre pantallas distintas y reabrir el flotante. Buscar recortes de título, texto, sliders, fila inferior y scroll detrás de controles. |
| Contraste y accesibilidad | Tema claro/oscuro, portada clara y oscura, acento dinámico, foco, error/advertencia/éxito y movimiento reducido. Con Narrator, confirmar nombre, rol, estado, foco y acción; el harness offscreen no representa al lector de pantalla. |
| Reproducción | Con autorización de salida de audio y solo el fixture: reproducir, pausar, buscar inicio/fin, avanzar, reordenar cola, repetir y comprobar EOF en bandeja. Con dos pistas distintas, verificar avance. Confirmar que el flotante comparte pista/cola y que reabrir la ventana no reinicia audio. |
| Rendimiento | Misma pista, resolución, renderizador y ajustes: medir reposo, reproducción, cambio de pista y animaciones con el protocolo de `bench/README.md` (Release). Distinguir GPU de la app QML y de Wallpaper Engine. Verificar que movimiento reducido detiene animaciones decorativas. |

Registra commit, SHA-256 del ejecutable, plataforma/Qt, resolución, escala y resultado
por caso; usa «no probado» cuando falte entorno gráfico, audio físico, hardware o
lector de pantalla.

## M5 — Empaquetado Windows (no publica)

Requiere NSIS 3 (`makensis` en `PATH` o `--makensis`) y `windeployqt` en `PATH`.
Despliega DLL/módulos QML, arranca la copia desplegada sin el Qt del entorno de
desarrollo y genera un instalador por usuario en `target/`. No firma ni publica.

```powershell
python -I scripts/windows/package.py target/qt-release/ciacco_desktop.exe
```

Usa `--verify-only` para comprobar el despliegue y arranque sin NSIS. La prueba
usa el adaptador offscreen de la misma instalación de Qt como dependencia de
prueba, fuera del contenido desplegado; este conserva el adaptador Windows.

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

El gate canónico es el job `android` de `.github/workflows/ci.yml`. En local, si está
instalado el toolchain (JDK 21, SDK 37.1, build-tools 36.0.0, NDK 30.0.16248370,
targets Rust y `cargo-ndk`), los comandos están en `devices/README.md`:

```bash
bash devices/tools/build-native.sh --release
gradle -p devices :app:testGithubDebugUnitTest :app:assembleGithubDebug
python3 -I scripts/check-apk.py devices/app/build/outputs/apk/github/debug/*.apk \
  --readelf "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf" \
  --zipalign "$ANDROID_HOME/build-tools/36.0.0/zipalign"
```

En PowerShell, sustituye el primer paso por `.\devices\tools\build-native.ps1 --release`.
El chequeo verifica alineación de 16 KB de todos los `.so` y del ZIP, y que los
símbolos UniFFI generados coincidan con el puente Rust. Un APK válido no demuestra
reproducción en segundo plano, autonomía, TalkBack ni sync entre dos equipos.

## M8 — Plugins

- El host de plugins y sus contratos se cubren en **M1** (`cargo test --workspace`).
- `desktop_smoke` de **M2** incluye `--smoke-radio` con el plugin
  `plugins/internet-radio`.
- Prueba histórica del adaptador Audius, ya no incluido, con perfiles temporales
  y respuestas HTTP simuladas:
  `python scripts/test-audius.py -v` (usa la CLI de depuración del repo o
  `CIACCO_CLI`; debe ejecutarse con una compilación que aplique `sessionOnly`).
- Los sidecars externos (por ejemplo `ciacco-ytm-bridge`, fuera de este repo) se
  prueban según su propio README. No forman parte del gate MIT de Ciacco.

## M9 — Benches (no gate de correctitud)

El índice, qué bench es canónico y el protocolo común están en `bench/README.md`.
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

## Plantilla de reporte

Todo agente que diga “verificado” debe poder responder con esto:

```text
Fecha / rama / commit:
Modo(s) ejecutado(s): M1 | M2 | M4 | M5 | M6 | M7 | M8 | M9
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
