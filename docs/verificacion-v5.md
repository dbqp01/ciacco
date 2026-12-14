# Verificación local de Ciacco v5

Ejecutar desde la raíz. El workspace nativo no incluye `src-tauri`. Usar un perfil temporal en las pruebas, no la biblioteca personal. Los builds locales no firman ni publican releases.

## Núcleo, CLI y puentes

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo test --workspace --locked
```

La prueba de CLI concurrente inicia un daemon temporal. La sincronización se prueba en loopback, con audio generado, una descarga interrumpida, una segunda pasada incremental y la importación de letras sin sobrescribir el `.lrc` del usuario.

### Mood en Windows

La prueba con ONNX está excluida del pase normal para que el workspace pueda probarse sin conexión. Para probar también la instalación desde cero, usar una consola nueva:

```powershell
$env:CIACCO_MODELS_DIR = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$env:CIACCO_TEST_INSTALL_CLAP = '1'
cargo test --locked -p ciacco-core clap_onnx_smoke -- --ignored
```

Con un directorio ya preparado, definir solo `CIACCO_MODELS_DIR`. La prueba no necesita música personal. El modelo `Xenova/clap-htsat-unfused` cuantizado corre en CPU: la creación de la sesión DirectML con ONNX Runtime 1.24.4 produjo una violación de acceso. El alineado de letras conserva su propia selección de proveedor. No contabilizar esta prueba como validación de GPU.

Para regenerar `text_anchors.json`, usar `scripts/clap-anchors.py` con el directorio que contiene `text.onnx` y `tokenizer.json` de la revisión fijada en el script, seguido de la ruta de salida. El generador verifica ambos archivos. El preprocesado de audio de referencia usa 50–14 000 Hz, no el mínimo predeterminado de 0 Hz.

## Escritorio Qt en Windows

Usar Rust `x86_64-pc-windows-gnu` y el MinGW de Qt antes de cualquier WinLibs en PATH. Requiere CMake, Ninja, Python 3.11+ y Qt 6.12.1 con ShaderTools e ImageFormats.

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
cargo build --locked -p desktop-ffi --release
cmake -S desktop -B target/qt-release -G Ninja -DCMAKE_BUILD_TYPE=Release -DCIACCO_RUST_PROFILE=release -DBUILD_TESTING=ON -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR"
cmake --build target/qt-release --parallel 2
ctest --test-dir target/qt-release --output-on-failure --no-tests=error
python -I scripts/test-quick.py
```

El empaquetado requiere NSIS 3 en PATH o `--makensis` con la ruta a `makensis.exe`. Despliega las DLL y módulos QML, arranca la copia sin el Qt del entorno de desarrollo y genera un instalador por usuario en `target/`. La desinstalación enumera los archivos distribuidos, sin borrar el perfil. No ejecutar el instalador para verificar la compilación.

```powershell
python -I scripts/windows/package.py target/qt-release/ciacco_desktop.exe
```

## QA de interfaz QML en Windows

CMake detecta el compilador de la primera configuración. Si ya hay un caché de otro compilador o perfil, usar un directorio de build nuevo; no borrar el árbol existente. No ejecutar Debug y Release a la vez: ambos regeneran las cabeceras de CXX bajo `target/cxxbridge`. Estos comandos no instalan el programa ni publican nada.

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
rustup target list --installed # Debe incluir x86_64-pc-windows-gnu.
c++.exe --version
cmake --version
ninja --version
python --version

# Elegir 'Debug'/'debug' o 'Release'/'release' (añadir --release al comando Rust).
$buildType = 'Debug'
$rustProfile = 'debug'
$build = "target/qt-qa-$rustProfile"
$cargoArgs = @('build', '--locked', '--offline', '-p', 'desktop-ffi')
if ($rustProfile -eq 'release') { $cargoArgs += '--release' }
cargo @cargoArgs
if ($LASTEXITCODE) { throw 'Falló desktop-ffi' }
cmake -S desktop -B $build -G Ninja "-DCMAKE_BUILD_TYPE=$buildType" "-DCIACCO_RUST_PROFILE=$rustProfile" -DBUILD_TESTING=ON "-DCMAKE_PREFIX_PATH=$env:QT_ROOT_DIR"
if ($LASTEXITCODE) { throw 'Falló configurar Qt' }
cmake --build $build --parallel 2
if ($LASTEXITCODE) { throw 'Falló compilar Qt' }
ctest --test-dir $build --output-on-failure --no-tests=error
if ($LASTEXITCODE) { throw 'Falló desktop_smoke' }
python -I scripts/test-quick.py
if ($LASTEXITCODE) { throw 'Falló Qt Quick Test' }
Get-FileHash (Join-Path $build 'ciacco_desktop.exe')
```

`--offline` exige el caché de Rust ya preparado. No reemplazar dependencias ni instalar componentes para silenciar un error. La suite de Qt Quick prueba la geometría y teclado de la barra de posición, los roles, nombres y acciones accesibles (incluidos controles deshabilitados) y una relación mínima de 4,5:1 para los tokens de texto sobre fondos opacos en ambos temas. No mide la legibilidad sobre arte y vidrio ni la experiencia de Narrator.

### Recorrido con capturas, sin biblioteca personal

Ejecutar solo una variante por vez; repetir con un nuevo perfil y añadir `--smoke-compact` para cubrir el tamaño mínimo. Si no hay FFmpeg, omitir el fixture y anotar que las pantallas dependientes de pista no están comprobadas.

```powershell
$qa = Join-Path $env:TEMP ("ciacco-ui-qa-" + [guid]::NewGuid().ToString('N'))
$music = Join-Path $qa 'Music'
$profile = Join-Path $qa 'Profile'
$playlists = Join-Path $profile 'Playlists'
$shots = Join-Path $qa 'Capturas'
New-Item -ItemType Directory -Path $music,$profile,$playlists,$shots | Out-Null
ffmpeg -hide_banner -loglevel error -f lavfi -i 'sine=frequency=440:duration=8' -metadata 'title=Pulso de prueba' -metadata 'artist=Ciacco QA' -metadata 'album=Fixture local' -c:a flac (Join-Path $music '01.flac')
if ($LASTEXITCODE) { throw 'Falló fixture sintético' }
$exe = (Resolve-Path (Join-Path $build 'ciacco_desktop.exe')).Path
$screen = '{"screens":[{"name":"QA","x":0,"y":0,"width":1920,"height":1080,"logicalDpi":96,"logicalBaseDpi":96,"dpr":1.0}]}'
[IO.File]::WriteAllText((Join-Path $qa 'screen.json'), $screen, [Text.UTF8Encoding]::new($false))
$env:QT_QPA_PLATFORM = 'offscreen:configfile=screen.json'
$env:QT_QUICK_BACKEND = 'software'
$env:QT_QPA_FONTDIR = Join-Path $env:WINDIR 'Fonts' # Solo para el proceso offscreen en Windows.
$launchArgs = '--smoke --no-audio --no-agent-api --no-sync --app-data "{0}" --playlists "{1}" --capture-dir "{2}" --import "{3}"' -f $profile,$playlists,$shots,$music
$run = Start-Process -FilePath $exe -ArgumentList $launchArgs -WorkingDirectory $qa -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput (Join-Path $qa 'stdout.log') -RedirectStandardError (Join-Path $qa 'stderr.log')
if ($run.ExitCode) { throw "Falló smoke visual: $($run.ExitCode). Revisar $qa." }
$images = @(Get-ChildItem -LiteralPath $shots -Filter '*.png')
if (-not ($images.Name -match 'home\.png$') -or -not ($images.Name -match 'nowplaying\.png$')) {
    throw "Smoke incompleto: faltan capturas de Inicio o En reproducción. Revisar $qa."
}
$images | Select-Object Name,Length
```

Para el recorrido de integración, use diez FLAC sintéticos de 30 segundos con títulos distintos y un archivo LRC homónimo por pista (al menos dos líneas, por ejemplo [00:04.00] y [00:07.00]). Añada --smoke-journey al comando, tanto en escritorio como en compacto. El recorrido comprueba foco y reproducción desde búsqueda, contexto de cola, letra local, seek a una línea, restauración de foco y cambio a tema claro con movimiento reducido.

Un código de salida 0 sin capturas no demuestra que se renderizaron las vistas. Si el texto aparece como cuadrados, revisar QT_QPA_FONTDIR antes de valorar la tipografía. Revisar los PNG de escritorio y compacto por superposición con la barra, recortes y orden visual, y las advertencias del log por errores de QML.

### Verificación manual que el smoke no sustituye

Con perfil nuevo, en una consola sin las variables offscreen/software de arriba, abrir el binario nativo y revisar:

| Superficie | Prueba de aceptación |
|---|---|
| Navegación y teclado | Tab/Shift+Tab en ventana y diálogos, foco visible, Enter/Espacio en botones, Esc cierra solo la capa superior y vuelve al disparador, Ctrl+K enfoca búsqueda; escribir con IME o Espacio en el campo no alterna la reproducción. |
| DPI y plano visual | 960×620 y 1536×864 en 100%, 125%, 150% y 200% si están disponibles; mover entre pantallas distintas y reabrir luego el flotante. Buscar recortes de título, texto, sliders, fila inferior y scroll detrás de controles. Anotar escala y tamaño real probados. |
| Contraste y accesibilidad | Tema claro/oscuro, portada clara y oscura, acento dinámico, foco, error/advertencia/éxito y movimiento reducido. Con Narrator, confirmar nombre, rol, estado, foco y acción; una ejecución del harness offscreen no representa al lector de pantalla del sistema. |
| Reproducción | Con autorización para salida de audio y usando solo el fixture, reproducir, pausar, buscar inicio/fin, avanzar, reordenar cola, repetir y comprobar final de pista estando en bandeja. Añadir al menos dos archivos distintos si se prueba avance. Confirmar que el flotante comparte la misma pista/cola y que reabrir la ventana no reinicia audio. |
| Rendimiento | Misma pista, resolución, renderizador y ajustes: medir reposo, reproducción, cambio de pista y animaciones. Registrar mediana y p95 de frame time, y distinguir GPU de la aplicación QML y de Wallpaper Engine. Verificar que movimiento reducido detiene temporizadores/dibujo decorativo; quitar efectos como diagnóstico, no como sustituto de perfilar. |

Registrar commit, SHA-256 del ejecutable, plataforma/Qt, resolución, escala y resultados por caso; usar «no probado» cuando falten entorno gráfico, audio físico, hardware o lector de pantalla.

## Android

El job Android de `.github/workflows/ci.yml` construye primero las bibliotecas de Rust, después ejecuta las pruebas y ensambla el APK. `scripts/check-apk.py` recibe el APK y las rutas `--readelf` y `--zipalign`. Comprueba la alineación del ZIP y de cada segmento LOAD de todas las bibliotecas, no solo de Rust.

## Fuera de las pruebas automatizadas

El arranque offscreen no mide FPS, salida de audio física ni accesibilidad con Narrator. Un APK válido no demuestra reproducción en segundo plano, autonomía, TalkBack ni sincronización entre dos equipos. Registrar esas pruebas en `checklist-producto-1.0.md` solo después de medirlas.
