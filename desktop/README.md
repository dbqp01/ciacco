# `ciacco-desktop` (Windows Qt 6.12.1 / QML + `desktop-ffi`)

Shell nativo Windows en C++17 / Qt Quick 6.12.1 sobre `ciacco-core` vía `desktop-ffi` (`cxx 1.0.206`).

## Compilar (MinGW local actual)

```powershell
$env:PATH = "C:\Qt\6.12.1\mingw_64\bin;C:\Qt\Tools\mingw1510_64\bin;$env:PATH"
cargo build -p desktop-ffi
cmake -S desktop -B desktop/build -G Ninja -DCMAKE_BUILD_TYPE=Debug
cmake --build desktop/build
```

Para Release: compilar `cargo build -p desktop-ffi --release` y pasar `-DCMAKE_BUILD_TYPE=Release`
(`CIACCO_RUST_PROFILE` sigue al tipo de build; se puede forzar con la variable de caché).
El build Debug enlaza el core sin optimizar y no sirve para medir rendimiento.
Si se usa MSVC (`win64_msvc2022_64` + `x86_64-pc-windows-msvc`), configurar desde Developer PowerShell for VS 2022.

Cargo genera los encabezados CXX para CMake junto a la biblioteca estática del perfil,
en `target/<perfil>/ciacco-ffi/include`. No apuntes CMake al árbol compartido
`target/cxxbridge`: puede contener enlaces que MinGW no puede abrir.
Si necesitas otra ruta de encabezados, exporta `CIACCO_DESKTOP_BRIDGE_INCLUDE`
con una ruta absoluta antes de ejecutar Cargo y configurar CMake.
