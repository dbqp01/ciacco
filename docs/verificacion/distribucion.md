# Distribución y aceptación en Windows

## Descarga publicada

La [release v5.0.1](https://github.com/dbqp01/ciacco/releases/tag/v5.0.1) corresponde a `e25d1ed4`. Contiene `Ciacco_5.0.1_x64-setup.exe`, `Ciacco_5.0.1_x64-portable.zip` y `SHA256SUMS.txt`. Compara el SHA-256 del archivo descargado con el de esa misma etiqueta. La suma identifica los bytes; no sustituye la firma Authenticode.

El [CI de la etiqueta](https://github.com/dbqp01/ciacco/actions/runs/50976087505) completó Rust, Windows y Android y generó los archivos de Windows. Falló el paso posterior de publicación; se publicaron esos mismos artefactos, sin recompilarlos. El [CI de `main`](../verificacion-v5.md#qué-exige-el-ci) no publica un instalador por cada cambio.

## Evidencia histórica

Un instalador local sin firma tuvo SHA-256 `8eededca3889be988080fb5fff4ad45944dc21c872d63db6b798549cc925dd11`. La extracción NSIS pasó integridad; el ejecutable coincidió con Release y el portable ensayado, incluía la plataforma Qt de Windows y licencias Opus, y pasó smoke con perfil temporal sin DLL de desarrollo en PATH. Extraer no equivale a instalar.

En el equipo de desarrollo se instaló y sobrescribió en una ruta temporal con perfiles aislados. Se comprobaron registro y acceso directo por usuario, arranque y desinstalación; se conservaron datos de prueba, audio y un archivo ajeno. Una base sintética abrió con el mismo identificador de pista. Ambas compilaciones declaraban la misma versión, por lo que no se probó una actualización entre versiones distintas ni un retorno semántico. Los perfiles reales v4/v5 mantuvieron sus hashes en ese ensayo.

Otro instalador QA sin firma tuvo SHA-256 `e9f47d833f0d38d6358bdc80aedee1866ead394fda5428d1b73453eebc4fb583`; la comprobación estructural con 7-Zip pasó. Su ejecutable Release histórico tuvo SHA-256 `0f15e197bbbbd5c41e428cd70d097bed8954a4d640aad4bb68a6085c4f231d72`. CTest pasó 3/3 en esa ronda; no se repitió todo el gate del núcleo. Ninguno de estos resultados prueba el artefacto futuro.

## Aceptación de una distribución firmada

Usar Windows limpio en VM, sin Qt ni herramientas de desarrollo, con instantáneas y medios sintéticos. No usar cuentas o instalación personales.

1. Instalar como usuario normal y verificar acceso directo, versión registrada, arranque, búsqueda local, audio y letra.
2. Comprobar coexistencia con 4.6.2 y que sus datos permanecen intactos. v5 no importa automáticamente su base.
3. Actualizar desde una v5 anterior distinta y verificar ajustes, cola con pista repetida, lista y LRC. Reinstalar la misma versión no acredita esta prueba.
4. Desinstalar y comprobar retirada de binarios, acceso y registro, conservando perfil y originales. Validar retorno con una copia del perfil; no abrir a ciegas una base más nueva con una versión anterior.
5. Firmar el instalador final con identidad aprobada, verificar Authenticode y sello de tiempo, recalcular SHA-256 tras firmar y repetir los gates sobre esa distribución. El flujo Tauri de v4 no publica v5.
6. Probar cambio físico de salida, pista dañada, uso local sin Internet, minimizar y reabrir con Sinestesia, foco y Narrator. Verificar al menos un proveedor musical real de extremo a extremo antes de anunciarlo. Android tiene aceptación independiente.

Contrastar las notas de entrega con evidencia del corte. Lectura de TTML no acredita exportación; no anunciar WMA ni conectores sin pruebas reales. La firma, Windows limpio, escucha humana y actualización entre versiones siguen pendientes salvo evidencia nueva documentada.

## Errores frecuentes en builds aisladas o portables

### `No se encontró Qt6Network.dll` (u otras `Qt6*.dll`)

Ocurre cuando se ejecuta `target/qt-release/ciacco_desktop.exe` directamente desde el Explorador, o al armar una carpeta portable/aislada sin desplegar las bibliotecas dinámicas de Qt y el runtime de MinGW junto al ejecutable.

- **Causa:** Este build enlaza Qt dinámicamente y no copia `Qt6Core.dll`, `Qt6Gui.dll`, `Qt6Network.dll`, `Qt6Qml.dll`, `Qt6Quick.dll`, `Qt6Widgets.dll`, `Qt6Svg.dll`, los plugins de plataforma/QML ni `libgcc_s_seh-1.dll` / `libstdc++-6.dll` / `libwinpthread-1.dll` en `target/qt-release/`.
- **Solución para desarrollo:** lanzar desde PowerShell con `C:\Qt\Tools\mingw1510_64\bin` y `C:\Qt\6.12.1\mingw_64\bin` al inicio de `PATH`.
- **Solución para distribución:** [M5](../verificacion-v5.md#m5--empaquetado-windows-no-publica) documenta `package.py --verify-only` sobre un despliegue temporal y el modo que produce el instalador NSIS. El ZIP portable se crea en un paso separado del [workflow de tags](../../.github/workflows/ci.yml), con las DLL, plugins y licencias, no comprimiendo el `.exe` suelto.
