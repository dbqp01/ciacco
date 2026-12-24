# Benches de Ciacco

Para [Windows](../docs/README.md) mide el ejecutable
real. El resto de los bancos permite aislar costes o consultar prototipos.
Registra las pruebas funcionales en el [checklist](../docs/verificacion/aceptacion.md).

## Qué bench usar

| Carpeta | Qué es | Uso actual |
|---|---|---|
| `bench/native/` | Arnés C++/Qt Quick que carga el QML del mock; mide FPS, p95, CPU y RAM sin el suelo de Python | **Solo UI del mock QML**. Ver [guía del banco nativo](native/README.md) |
| `bench/windows-memory.ps1` | Tour del ejecutable real de Windows con FLAC, biblioteca sintética y telemetría por vista | Línea base de memoria del escritorio Release |
| [Now Playing en Rust](rust-renderer/README.md) | Maqueta interactiva de Windows con reloj simulado | Diseño y controles. La comparación con Qt Release sigue pendiente |
| [Comparativa de composición](arena/README.md) | Ocho variantes Release de la escena Flores con el mismo contenido | Direct2D/DXGI cumple el corte; QPainter queda como referencia de mínima memoria y Qt Quick aislado supera el presupuesto |
| [Prototipo Rust integrado](arena/rust-shell/README.md) | Núcleo real, audio, 416 pistas, portadas, letras y Direct2D/DirectWrite | Verificar el ahorro de memoria fuera de la escena aislada antes de migrar más vistas |
| [Mock](mock/README.md) | Mock funcional de la UI en PySide6; hizo falta para validar la experiencia antes del shell C++ | Histórico de investigación; no usar como gate |
| [Efectos](effects/README.md) | Medición aislada de bloom, glass, karaoke y flotante en PySide6 | Histórico de investigación |
| [Prototipo móvil](mobile/README.md) | Prototipo QML en Android | Histórico: la app móvil v5 es Jetpack Compose en `devices/` |
| [Bocetos de Sinestesia](sinestesia-mocks/) | Muestras HTML independientes | Referencia visual; no miden el shader ni el audio de la app |

El mock usa bandas simuladas. Las mediciones del ejecutable real se toman con
el arnés de Windows y se comprueban por separado de las del mock.

## Protocolo común de medición

1. Medir sobre un build **Release**, nunca Debug. En el shell Qt, `CMAKE_BUILD_TYPE`
   fija el perfil de Rust por defecto; si fuerzas `CIACCO_RUST_PROFILE`, documenta el
   valor.
2. Anotar en el reporte: commit, rama, fecha, perfil de build, sistema operativo,
   GPU/CPU, resolución, DPI, refresco de pantalla, condiciones de energía y si había
   otras cargas compitiendo por CPU/GPU.
3. Ventana visible y expuesta. En Qt/QML exportar `QT_ASSUME_STDERR_HAS_CONSOLE=1`
   para ver errores de QML; una corrida con warnings de carga no es válida.
4. Misma configuración de tema/efectos entre corridas comparables. En el banco
   nativo del mock, `--no-effects`, `--no-syn`, `--stopped` y variantes `-nosyn`
   sirven para A/B, no para promediarlos en una sola cifra.
5. Tres corridas completas; reportar **mediana** y rango (p05/p95 de FPS, p95 de
   frame, CPU por núcleo y total, RAM privada). Mantener las corridas comparables.
6. En Windows registra memoria privada (`PrivateUsage`) y residente por separado,
   sin confundirla con `WorkingSetSize`. En Android
   físico se reporta PMF (`RssAnon + swap`), no solo PSS de emulador.
7. No uses una corrida con FPS anormalmente altos y CPU casi nula: suele ser una
   ventana ocluida o un present omitido. Repite.
8. **Perfiles:** para reproducibilidad usa un fixture sintético; para medir con
   biblioteca de campo puedes usar una copia local de un perfil real en una ruta
   ignorada (`%TEMP%` o `desktop/build*/...`), sin modificar el original ni
   versionar la copia. No publiques capturas/logs con datos personales y no uses
   `agent.json`, tokens o cookies de la copia. Indica en el reporte qué perfil
   usaste (sintético o copia real, número de pistas).

## Compilar y ejecutar el bench nativo

```powershell
$env:QT_ROOT_DIR = "C:\Qt\6.12.1\mingw_64"
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
cmake -S bench/native -B bench/native/build-release -G Ninja `
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR"
cmake --build bench/native/build-release
$env:QT_ASSUME_STDERR_HAS_CONSOLE = "1"
.\bench\native\build-release\ciacco_bench.exe --suite
```

Opciones y método detallado: [guía del banco nativo](native/README.md).

## Medir la memoria del escritorio real en Windows

Compilar Release según [M2](../docs/verificacion-v5.md#m2--escritorio-release-gate-local-de-qt).
Ejecutar con PowerShell 7, el runtime Qt del build y FFmpeg en `PATH`.

```powershell
.\bench\windows-memory.ps1 -Executable .\target\qt-release\ciacco_desktop.exe `
  -Variant full,empty,no-art,no-bloom
```

El arnés crea un perfil aislado y genera 416 FLAC, 104 álbumes y 104 portadas de
768 × 768. Prepara el índice antes de medir y vuelve a arrancar el proceso entre
corridas. Usa volumen de Ciacco en cero y ejecuta el tour con WASAPI y D3D11 en
un escritorio privado. Cada corrida produce `startup.log`, `samples.json` y
`phases.csv` en `target/bench-memory-*`. Los CSV descartan el primer punto de
cada fase para el promedio. El pico incluye todos los puntos de esa fase.
Compara medianas de las tres corridas y anota su rango.

`empty` mide el suelo sin biblioteca. `no-art` conserva las pistas y metadatos
y omite las portadas. `no-bloom` cambia solo la intensidad de Sinestesia a
«off». Las dos últimas variantes son diagnósticas. Para guardar capturas de
referencia, usa una pasada aparte con `-Rounds 1 -Capture`. La captura añade
trabajo de lectura de la GPU. El conteo en escritorio privado registra trabajo
de Qt y no acredita cadencia visible a 144 Hz, p95 de cuadros ni ausencia de
cortes audibles. El test de PCM/EOF sigue en `scripts/windows/runtime-baseline.ps1`.

### Scroll y latencia del escritorio visible (sin audio)

[Resultados de la Ola 2](../docs/verificacion/rendimiento-ola2.md). Para medir la
biblioteca sin entrar en Now Playing, abre PowerShell 7 en una sesión interactiva
con el runtime Qt/MinGW del **Release** en `PATH`. Usa el fixture `art` generado
por `windows-memory.ps1`, nunca tu carpeta de música. La ventana se hace visible:
déjala al frente hasta que terminen las tres rondas.

```powershell
pwsh -NoProfile -File bench/windows-library.ps1 `
  -Executable target/qt-release/ciacco_desktop.exe `
  -FixtureRoot target/bench-memory-<id> -Rounds 3
```

Cada ronda abre un perfil sintético nuevo, comprueba 416 pistas y 104 carátulas,
visita Álbumes/Canciones dos veces y desplaza la lista real. Los resultados y
trazas quedan en `target/bench-library-<id>/`; no se versionan. El p95 es el
intervalo entre cuadros completados por **Qt**, no la cadencia de escaneo del
monitor. «Fría» y «caliente» son la primera y segunda apertura en el mismo
proceso; no se vacían las cachés de Windows.

Para atribuir CPU del scroll sin iniciar una sesión ETW, añade `-ProfileScroll`:
se muestrean los tiempos de los hilos de la ventana justo antes y después del
recorrido. El JSON separa GUI, hilos denominados `QSGRenderThread` y los demás;
si Qt no publica ese nombre, **no** se puede separar el render de «los demás».
La suma de hilos comunes no sustituye a la CPU del proceso (los hilos pueden
terminar entre muestras). `hostBusyPct` mide toda la máquina, no solo Ciacco.
Para medir el coste del propio observador, empareja esa ejecución con otra
idéntica añadiendo `-WithoutRenderTrace`. Se conserva el recorrido y la
comprobación de ventana activa, pero **no** se producen FPS ni p95 al desactivar
la escritura por cuadro. No compares sus intervalos con los de una ronda trazada.

Para repetir la comparación y medir además la ficha híbrida (incluidos los píxeles de la portada y fuentes lenta, caída o sin conexión), consulta la [medición Release de Ola 5](../docs/verificacion/rendimiento-ola5.md#flujo-de-artista).

Con `pwsh -NoProfile -File bench/windows-artist.ps1 -Executable <exe> -Rounds 3 -RapidOnly`
se prueba A → B → A: dos artistas locales con dos lanzamientos cada uno y
dos proveedores HTTP en loopback que demoran las cabeceras de búsqueda
2,5 s. El banco espera ver ambas consultas de cada visita y al menos cuatro
cierres de conexión antes de responder, además de la biografía de A al final.
El pico de búsquedas contabilizado por el **servidor** puede incluir un
worker que todavía no ha reconocido el cierre: no es el número de permisos
retenidos por el cliente.

### Rutas dirigidas y reuso del fixture

El tour completo es acumulativo. Para atribuir una vista concreta, reutiliza un
fixture ya generado y ejecuta una ruta por proceso:

```powershell
$env:QT_ROOT_DIR = 'C:\Qt\6.12.1\mingw_64'
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;$env:QT_ROOT_DIR\bin;$env:PATH"
pwsh -NoProfile -File bench/windows-memory.ps1 `
  -Executable target/qt-release/ciacco_desktop.exe `
  -FixtureRoot target/bench-memory-<id> -Routes -Rounds 1 -ProbeMs 150
```

`phases.csv` sale ordenado alfabéticamente por fase, no en el orden del tour:
para interpretar el recorrido usa `samples.json`, que conserva la secuencia real
con `elapsedMs`, `phase`, `privateMiB` y `residentMiB`.

`-FixtureRoot` reutiliza `art/` y `no-art/` (416 FLAC y 104 portadas) sin lanzar
FFmpeg; el índice se reconstruye en un perfil nuevo. `-RouteList` limita las rutas
y `-Cycles N` repite abrir/cerrar N veces dentro del mismo proceso. Cada ruta mide
`route-home`, la apertura, el cierre y la retención a 10 y 60 s, y escribe
`samples.json` y `phases.csv` con privada, residente, CPU, cuadros y GPU dedicada y
compartida por PID. `-ProbeMs` fija el muestreo (150 ms por defecto).

Rutas disponibles: `home-settings-home`, `home-queue-home`,
`home-settings-library-audio-library`, `settings-queue-settings`, `home-eq-home`,
`home-nowplaying-home`, `home-studio-home`, `home-genres-home` y
`home-library-home` (esta última recorre Álbumes, Canciones, Artistas y Géneros).
Necesitan PowerShell 7, Qt 6.12.1 y el MinGW de Qt en `PATH`; FFmpeg solo si no se
usa `-FixtureRoot`.

Sondas de atribución, todas reversibles y solo activas con `--smoke`: `-Gc` fuerza
dos recolecciones JS al salir (`route-gc`), `-DropLatches` descarga los `Loader`
retenidos 3 s después de dejar la vista, `-NoImageCache` desactiva la caché de
imágenes de `CoverArt` y `-HeapTrim` pide a Windows que decomise páginas libres
(`HeapCompact` + limpieza del conjunto residente). Compara siempre la misma ruta
con y sin la sonda: la retención a +60 s y el residente se mueven juntos solo si
el recurso era real.

## Salida esperada de un reporte

```text
Commit / rama:
Modo: bench-nativo (Release) | bench-efectos (histórico) | ...
Máquina / SO / Qt / GPU / resolución / DPI / Hz:
Variant / escenarios:
Corridas: 3
Resultado (mediana [rango]): FPS, p95 frame, CPU 1 núcleo, CPU total, RAM privada
Errores QML: ninguno | detalle
Límites de la medición:
```
