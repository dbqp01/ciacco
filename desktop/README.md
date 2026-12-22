# Ciacco para Windows · Qt Quick

El [escritorio nativo](../docs/README.md) combina Qt Quick, QML y
C++17 con [desktop-ffi](../crates/desktop-ffi) y el núcleo Rust. Ejecuta los
comandos desde la raíz del repositorio en PowerShell.

## Preparar el entorno

Usa Rust estable GNU x64, Qt 6.12.1 para MinGW con ShaderTools e ImageFormats,
el MinGW del mismo kit, CMake 3.21 o posterior, Ninja y Python 3.11 o posterior.
Ajusta las rutas si tu instalación está en otro directorio.

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
rustc -vV
Get-Command g++,cmake,ninja,python,qmltestrunner,windeployqt
```

Comprueba que `g++` sale del MinGW de Qt antes que WinLibs. Si eliges MSVC,
usa el kit Qt MSVC y Rust MSVC en una consola de desarrollo de Visual Studio
con un árbol de compilación separado. La referencia de CI es MinGW.

## Ciclo corto

```powershell
python -I scripts/dev.py controls
python -I scripts/dev.py app
$perfil = Join-Path $env:TEMP ("ciacco-dev-" + [guid]::NewGuid().ToString('N'))
.\target\qt-dev\ciacco_desktop.exe --app-data $perfil --no-agent-api --no-sync
```

`app` construye el ejecutable Debug. La última línea lo abre con datos y listas
aislados. Los dos interruptores desactivan la API de agentes y la sincronización.
El acceso a Internet mantiene su valor normal. Para pruebas automatizadas usa
[la receta sin red de M4](../docs/verificacion-v5.md#m4--smoke-visual-y-recorrido-con-capturas).

## Pruebas dirigidas

```powershell
python -I scripts/dev.py audio
python -I scripts/dev.py controls
python -I scripts/dev.py ui search_top_result --build-dir target/qt-release --no-build
python -I scripts/dev.py ui search_top_result --build-dir target/qt-release --no-build --test SearchTopResult::test_local_song_keeps_desktop_hero_while_typing
```

`audio` verifica crossfade y gapless sin usar el dispositivo de audio. `ui` usa
las mismas fuentes simuladas y el mismo modo offscreen de CI. Con `--no-build`
reutiliza el ejecutable local; quita esa opción si cambiaste QML o código nativo.
No sustituye las comprobaciones de entrega.

## Verificar antes de entregar

Sigue [M2 para Release](../docs/verificacion-v5.md#m2--escritorio-release-gate-local-de-qt).
El binario resultante es `target/qt-release/ciacco_desktop.exe`. Si CTest
enumera únicamente `desktop_smoke`, revisa `BUILD_TESTING` y `CIACCO_UI_TESTS`.
Activa ambos y reconstruye las suites. No midas rendimiento en Debug ni
compiles Debug y Release a la vez.

> **Error `No se encontró Qt6Network.dll` al abrir el `.exe` directamente:**
> `target/qt-release/ciacco_desktop.exe` es una salida de compilación sin
> despliegue; no copia las DLL de Qt ni de MinGW junto al ejecutable. Ábrelo
> desde PowerShell con el `PATH` del kit (`$env:QT_ROOT_DIR\bin` y
> `C:\Qt\Tools\mingw1510_64\bin`). Para distribuirlo, [M5](../docs/verificacion-v5.md#m5--empaquetado-windows-no-publica) verifica un despliegue temporal o crea el instalador NSIS. El [workflow de tags](../.github/workflows/ci.yml) genera el ZIP portable aparte.

Cargo genera los encabezados CXX junto a la biblioteca de cada perfil, en
`target/<perfil>/ciacco-ffi/include`. Evita apuntar CMake al árbol compartido
`target/cxxbridge`. Para otra ruta, exporta `CIACCO_DESKTOP_BRIDGE_INCLUDE`
con una ruta absoluta antes de ejecutar Cargo y configurar CMake.

[Iteración local](../docs/desarrollo/flujo.md) · [Dirección visual](../docs/producto/diseno.md) · [Avisos](LICENSES/NOTICE.md)
