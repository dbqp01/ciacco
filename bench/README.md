# Benches de Ciacco

Estado: 2026-12-14. Un bench **mide**; no sustituye las pruebas de correctitud ni
marca por sí solo el checklist de producto.

## Qué bench usar

| Carpeta | Qué es | Uso actual |
|---|---|---|
| `bench/native/` | Arnés C++/Qt Quick que carga el QML del mock; mide FPS, p95, CPU y RAM sin el suelo de Python | **Canónico para UI/mock**. Ver `bench/native/README.md` |
| `bench/mock/` | Mock funcional de la UI en PySide6; hizo falta para validar la experiencia antes del shell C++ | Histórico de investigación; no usar como gate |
| `bench/effects/` | Medición aislada de bloom, glass, karaoke y flotante en PySide6 | Histórico de investigación |
| `bench/mobile/` | Prototipo QML en Android | Histórico: la app móvil v5 es Jetpack Compose en `devices/` |

Ningún bench mide todavía la app C++ real completa con audio del motor; el mock usa
bandas simuladas. No presentes resultados del mock como medición final de la app.

## Protocolo común de medición

1. Medir sobre un build **Release**, nunca Debug. En el shell Qt, `CMAKE_BUILD_TYPE`
   fija el perfil de Rust por defecto; si fuerzas `CIACCO_RUST_PROFILE`, documenta el
   valor.
2. Anotar en el reporte: commit, rama, fecha, perfil de build, sistema operativo,
   GPU/CPU, resolución, DPI, refresco de pantalla, condiciones de energía y si había
   otras cargas compitiendo por CPU/GPU.
3. Ventana visible y expuesta. En Qt/QML exportar `QT_ASSUME_STDERR_HAS_CONSOLE=1`
   para ver errores de QML; una corrida con warnings de carga no es válida.
4. Misma configuración de tema/efectos entre corridas comparables. `--no-effects`,
   `--no-syn`, `--stopped` y variantes `-nosyn` sirven para A/B, no para promediarlos
   en una sola cifra.
5. Tres corridas completas; reportar **mediana** y rango (p05/p95 de FPS, p95 de
   frame, CPU por núcleo y total, RAM privada). Mantener las corridas comparables.
6. En Windows la memoria del gate es `PrivateUsage`, no `WorkingSetSize`. En Android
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

Opciones y método detallado: `bench/native/README.md`.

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
