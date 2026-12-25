# Verificación y benches — Ciacco v5

Verifica desde la raíz, con fixtures sintéticos y sin credenciales ni perfiles del usuario. El escritorio Qt ya no forma parte del árbol activo. Sus CTest y Qt Quick Test pertenecen a cortes anteriores; los resultados no acreditan el shell Rust.

## Elegir el modo según el cambio

| Cambio | Modos |
|---|---|
| Core, contrato, CLI | M1; M2/M7 para consumidores afectados |
| Escritorio Rust | M1, M2; M4 si afecta recorrido visible |
| Android / FFI | M1, M7 |
| Fuentes | M1, M8; M2 o M7 según consumidor |
| Distribución | M5 y gates de plataforma; M6 si cambia el modelo |
| Rendimiento | M9 en Release, además de gate de correctitud |

## Revisión documental

Contrastar instrucciones y enlaces con los archivos actuales. No promover capturas o cifras históricas a evidencia de otra revisión. Consulta [qué documentar](README.md#qué-documentar).

## Qué exige el CI

El [workflow](../.github/workflows/ci.yml) es la definición ejecutable. Un push a main no equivale a una release. No crear etiquetas sin aprobación; el APK o ejecutable de desarrollo no certifica distribución firmada.

## M1 - Core Rust y CLI (workspace completo)

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --locked
cargo test --workspace --locked
```

Incluye `ciacco-core`, `ciacco-desktop-ui`, `android-ffi` y la CLI. Los tests automáticos usan audio/servicios de prueba y no requieren un perfil personal.

## M2 - Escritorio Release

En Windows x64 con Rust estable MSVC (toolchain `stable-x86_64-pc-windows-msvc`) y herramientas de compilación C++ instaladas:

```powershell
cargo test -p ciacco-desktop-ui --locked
cargo build --release -p ciacco-desktop-ui --locked
Get-FileHash target/release/ciacco-desktop-rs.exe -Algorithm SHA256
```

La suite Rust valida geometría, estado y recorridos cubiertos. Un binario generado no confirma audio físico, pantalla visible ni accesibilidad.

## M3 — Escritorio Debug (solo iteración de UI)

```powershell
cargo build -p ciacco-desktop-ui --locked
cargo test -p ciacco-desktop-ui --locked
```

## M4 — Smoke visual y recorrido con capturas

Usa [smoke.ps1](../crates/desktop-ui/smoke.ps1) y un perfil sintético separado con medios de prueba; sigue el [README del escritorio](../crates/desktop-ui/README.md). Verifica estados claro/oscuro, ancho compacto/amplio, DPI y las acciones reales de Buscar → Artista → Reproducir → Cola/Letra → volver. Contrasta orden, posición y persistencia. Tab inerte y Espacio global fuera de editores. No expongas tokens, capturas personales o contenidos de perfil real.

## M5 — Empaquetado Windows (no publica)

Consulta [distribución](verificacion/distribucion.md). El empaquetador actual prepara el ejecutable Rust y licencias en un directorio temporal, con el nombre instalado `ciacco_desktop.exe`. Comprueba el cargador sin abrir la interfaz:

```powershell
python -I scripts/windows/package.py target/release/ciacco-desktop-rs.exe --verify-only
```

Con NSIS disponible, y solo si se solicitó producir los artefactos locales:

```powershell
python -I scripts/windows/package.py target/release/ciacco-desktop-rs.exe --output target/Ciacco-setup.exe --portable target/Ciacco-portable.zip
```

La comprobación del cargador no demuestra D3D11, audio ni paridad visual. Firma, actualización entre versiones, desinstalación y Windows limpio requieren evidencia separada.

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
símbolos UniFFI generados coincidan con el puente Rust. Para el APK standalone añade `--require-ytm-bridge` y verifica también el ELF/huellas y la procedencia del sidecar. Un APK válido no demuestra
reproducción en segundo plano, autonomía, TalkBack ni sync entre dos equipos.

## M8 — Plugins

```powershell
cargo test -p ciacco-core --locked --lib plugins::
```

Prueba catálogo, identidad, paginación y errores ante fuente sintética y permisos revocados, búsqueda offline con cero solicitudes, cola/reintentos y warmup cancelable. Los sidecars externos se prueban según su propio repo, sin enlazar al core.

## M9 — Benches (no gate de correctitud)

Sigue el [protocolo](../bench/README.md) y `crates/desktop-ui/measure.ps1`; solo Release, ventana expuesta, mismo perfil/carga/DPI/Hz. Tres rondas, mediana y rango. Los prototipos y números de Qt son antecedentes; no equivalen a pruebas del escritorio actual.

## Índice de desarrollo

Al cambiar el [MCP](desarrollo/flujo.md#navegar-el-código-con-ciacco_v5), reconstruye el índice y ejecuta `python scripts/test-graph-mcp.py`.

## Plantilla de reporte

Todo agente que diga “verificado” debe poder responder con esto:

```text
Fecha / rama / commit:
Modo(s) ejecutado(s): M1 | M2 | M3 | M4 | M5 | M6 | M7 | M8 | M9
Entorno: SO, rustc, toolchain Rust o JDK/Gradle/NDK, perfil Debug/Release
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
