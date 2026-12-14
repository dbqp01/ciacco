# `ciacco-desktop` (Windows Qt 6.12.1 / QML + `desktop-ffi`)

Shell nativo Windows en C++17 / Qt Quick 6.12.1 sobre `ciacco-core` vía `desktop-ffi` (`cxx 1.0.206`).

## Personalización y acceso

- **Iconos.** En el primer recorrido, Apariencia permite elegir un estilo sin
  añadir un paso obligatorio. La misma previsualización está en **Ajustes →
  Apariencia → Iconos**. Línea conserva el trazo original; Sólido prioriza la
  silueta; Dúo combina contorno y relleno. Usa flechas o clic para cambiar;
  Inicio/Fin van a los extremos. La elección se guarda en `shell.ini` del perfil
  de escritorio, no en la biblioteca ni en los ajustes sincronizados de Android.
- **Teclado.** Tab y Mayús+Tab recorren solo el tour mientras esté abierto.
  Intro/Espacio activan la opción enfocada. El selector de carpeta y los
  diálogos conservan prioridad. Las tarjetas de motores muestran sus requisitos
  completos; no descargan el modelo por seleccionarlo.
- **Movimiento.** El transporte, los controles y las selecciones tienen señales
  de pulsación independientes. El área que recibe el clic no se desplaza.
  En Apariencia, activa Movimiento reducido o el modo Lite para prescindir de
  esas transiciones. El cristal usa el fondo como fuente, sin un sondeo periódico;
  el renderizador por software y el modo Lite usan el tinte sin desenfoque.
- **Fuentes opcionales.** El tour permite revisar Audius antes de habilitarlo.
  Cancelar o avanzar no concede permiso. Para revisar otro paquete ya instalado
  con el mismo identificador, abre Fuentes. Véase [Plugins](../docs/plugins.md).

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
