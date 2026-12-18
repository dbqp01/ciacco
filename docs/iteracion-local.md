# Iteración local de Ciacco v5

Desde la raíz del repositorio, con Python 3.11+, Cargo y el entorno Qt/MinGW
de [M2 o M3](verificacion-v5.md). No modifica el perfil del usuario, no instala
la aplicación y no ejecuta acciones de publicación.

| Cambio durante el desarrollo | Comando |
|---|---|
| Controles QML aislados, sin compilar Rust ni C++ | `python -I scripts/dev.py controls` |
| Tipos y tests del núcleo, sin enlazar ni ejecutar | `python -I scripts/dev.py check` |
| Pruebas unitarias con «opus» en el nombre | `python -I scripts/dev.py rust opus` |
| Otra capa de Rust | `python -I scripts/dev.py check -p desktop-ffi` |
| Aplicación Debug incremental, sin compilar QML a C++ | `python -I scripts/dev.py app` |
| Archivos de prueba disponibles | `python -I scripts/dev.py list` |
| Recorrido real de Studio, con datos sintéticos | `python -I scripts/dev.py ui studiosidecar` |

El límite por defecto es de **dos trabajos de compilación** y dos hilos del
ejecutor de tests Rust. Para reducir la carga mientras haces otra cosa, usa
`python -I scripts/dev.py -j 1 rust opus`. No es un límite de CPU para todos
los procesos: algunos enlazadores y pruebas gestionan sus propios hilos.

- **Rust:** `check` y `rust` aceptan `-p ciacco-core` (por defecto),
  `-p desktop-ffi`, `-p android-ffi` o `-p ciacco`. El filtro de `rust` es
  opcional. Un filtro sin pruebas aprobadas se considera un error. Para las
  pruebas de integración y la validación del workspace completo, usa M1.
- **Aplicación:** `app` crea o reutiliza `target/qt-dev` con Ninja, Debug
  y `CIACCO_DEV_QML=ON`. Solo construye `ciacco_desktop`. Se conserva el
  QML embebido, pero no se genera y compila C++ por cada QML. La primera
  compilación todavía necesita Rust, C++, recursos y enlazado. Este modo
  es para desarrollar, no para medir el rendimiento de la versión final.
- **Interfaz:** `ui` prioriza `target/qt-dev`. Si no está configurado, usa el
  árbol de Qt con tests habilitados que se configuró más recientemente.
  Para fijarlo: `python -I scripts/dev.py ui studiosidecar
  --build-dir target/qt-dev`. Comprueba la vigencia del FFI con Cargo, compila
  solo `ciacco_ui_tests` y abre un archivo de pruebas con el mismo entorno
  offscreen y proveedores simulados de CTest. Si cambió Rust y el árbol es
  Release, Cargo tendrá que reconstruir el motor en Release.

No mezcles compilaciones Debug y Release: comparten `target/cxxbridge`.
El script detecta un bloqueo activo de Ninja en los árboles conocidos, pero
no coordina trabajos de compilación iniciados por otras herramientas.
Conserva las cachés incrementales: no hace falta `cargo clean` entre cambios.

**Antes de entregar**, ejecuta los [controles completos](verificacion-v5.md)
que correspondan. Estas pruebas cortas no sustituyen M1, M2, el recorrido
visual ni las pruebas del paquete. Para verificar el propio comando:
`python -I -B scripts/tests/test_dev.py`.
