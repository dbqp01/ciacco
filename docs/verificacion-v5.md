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

## Android

El job Android de `.github/workflows/ci.yml` construye primero las bibliotecas de Rust, después ejecuta las pruebas y ensambla el APK. `scripts/check-apk.py` recibe el APK y las rutas `--readelf` y `--zipalign`. Comprueba la alineación del ZIP y de cada segmento LOAD de todas las bibliotecas, no solo de Rust.

## Fuera de las pruebas automatizadas

El arranque offscreen no mide FPS, salida de audio física ni accesibilidad con Narrator. Un APK válido no demuestra reproducción en segundo plano, autonomía, TalkBack ni sincronización entre dos equipos. Registrar esas pruebas en `checklist-producto-1.0.md` solo después de medirlas.
